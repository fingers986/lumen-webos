use crate::draw::{decoded, decoded_bytes, Decoded};
use crate::{store, wallpaper};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const WIDTH: u32 = 360;
const WAITING_MOST: usize = 40;
const READY_MOST: usize = 12;
const RETRY_AFTER: Duration = Duration::from_secs(5);

struct Job {
    id: String,
    url: String,
    online: bool,
}

#[derive(Default)]
struct Inner {
    wanted: VecDeque<Job>,
    ready: VecDeque<(String, Decoded)>,
    // Covers queued, decoding, and ready-but-not-uploaded.
    pending: HashSet<String>,
    failed: HashMap<String, (Instant, bool)>,
    working: bool,
}

#[derive(Clone, Default)]
pub struct Thumbs {
    inner: Arc<Mutex<Inner>>,
}

fn file_of(id: &str) -> Option<String> {
    let plain = !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    plain.then(|| format!("thumbs/{id}.jpg"))
}

impl Inner {
    fn request(&mut self, id: &str, url: &str, online: bool, now: Instant) {
        if self.failed.get(id).is_some_and(|&(at, was_online)| {
            now.saturating_duration_since(at) < RETRY_AFTER && (!online || was_online)
        }) || !self.pending.insert(id.to_string()) {
            return;
        }
        self.failed.remove(id);
        self.wanted.push_back(Job { id: id.into(), url: url.into(), online });
        if self.wanted.len() > WAITING_MOST {
            if let Some(drop) = self.wanted.pop_front() {
                self.pending.remove(&drop.id);
            }
        }
    }

    fn next(&mut self) -> Option<Job> {
        // Bound decoded memory when the render thread is elsewhere or busy.
        let job = if self.ready.len() < READY_MOST { self.wanted.pop_back() } else { None };
        if job.is_none() { self.working = false; }
        job
    }

    fn finish(&mut self, job: Job, picture: Option<Decoded>, now: Instant) -> bool {
        if let Some(picture) = picture {
            let wake = self.ready.is_empty();
            self.ready.push_back((job.id, picture));
            wake
        } else {
            self.pending.remove(&job.id);
            self.failed.insert(job.id, (now, job.online));
            false
        }
    }

    fn take_one(&mut self) -> Option<(String, Decoded)> {
        let item = self.ready.pop_front()?;
        self.pending.remove(&item.0);
        Some(item)
    }
}

impl Thumbs {
    pub fn want(&self, id: &str, url: &str, online: bool) {
        let Ok(mut inner) = self.inner.lock() else { return };
        inner.request(id, url, online, Instant::now());
        self.start_worker(&mut inner);
    }

    fn start_worker(&self, inner: &mut Inner) {
        if inner.working || inner.wanted.is_empty() || inner.ready.len() >= READY_MOST { return; }
        inner.working = true;
        let shared = self.inner.clone();
        std::thread::spawn(move || loop {
            let next = shared.lock().ok().and_then(|mut inner| inner.next());
            let Some(job) = next else { return; };
            let picture = Self::load(&job);
            let wake = shared.lock().is_ok_and(|mut inner| inner.finish(job, picture, Instant::now()));
            if wake { crate::wake(); }
        });
    }

    fn load(job: &Job) -> Option<Decoded> {
        let file = file_of(&job.id)?;
        // Work on disk, network and decompression stays off the render thread.
        if store::has(&file) {
            if let Some(picture) = decoded(&store::path(&file)) { return Some(picture); }
        }
        if !job.online { return None; }
        let bytes = crate::util::http_get(&wallpaper::resized(&job.url, WIDTH)).ok()?;
        let picture = decoded_bytes(&bytes)?;
        let _ = std::fs::create_dir_all(store::path("thumbs"));
        store::write(&file, &bytes);
        Some(picture)
    }

    pub fn has_ready(&self) -> bool {
        self.inner.lock().is_ok_and(|inner| !inner.ready.is_empty())
    }

    pub fn take_one(&self) -> Option<(String, Decoded)> {
        let mut inner = self.inner.lock().ok()?;
        let item = inner.take_one()?;
        self.start_worker(&mut inner);
        Some(item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel() -> Decoded { Decoded { rgba: vec![0; 4], w: 1, h: 1 } }

    #[test]
    fn repeated_frames_cannot_duplicate_a_queued_decoding_or_ready_thumbnail() {
        let now = Instant::now();
        let mut inner = Inner::default();
        for _ in 0..12 { inner.request("same", "example", true, now); }
        assert_eq!(inner.wanted.len(), 1);
        let job = inner.next().unwrap();
        for _ in 0..12 { inner.request("same", "example", true, now); }
        assert!(inner.wanted.is_empty());
        assert!(inner.finish(job, Some(pixel()), now));
        for _ in 0..12 { inner.request("same", "example", true, now); }
        assert!(inner.wanted.is_empty());
        assert_eq!(inner.ready.len(), 1);
        assert_eq!(inner.take_one().unwrap().0, "same");
        // A later GPU eviction still permits a real new load.
        inner.request("same", "example", true, now);
        assert_eq!(inner.wanted.len(), 1);
    }

    #[test]
    fn limits_decoded_backlog_and_consumes_exactly_one_per_call() {
        let now = Instant::now();
        let mut inner = Inner::default();
        for i in 0..=READY_MOST { inner.request(&i.to_string(), "example", true, now); }
        for _ in 0..READY_MOST {
            let job = inner.next().unwrap();
            inner.finish(job, Some(pixel()), now);
        }
        assert!(inner.next().is_none());
        assert_eq!(inner.wanted.len(), 1);
        assert!(inner.take_one().is_some());
        assert_eq!(inner.ready.len(), READY_MOST - 1);
        assert!(inner.next().is_some());
    }

    #[test]
    fn a_failed_read_waits_before_retry_but_reconnection_retries_an_offline_miss() {
        let now = Instant::now();
        let mut inner = Inner::default();
        inner.request("missing", "example", false, now);
        let job = inner.next().unwrap();
        assert!(!inner.finish(job, None, now));
        inner.request("missing", "example", false, now);
        assert!(inner.wanted.is_empty());
        inner.request("missing", "example", true, now);
        let job = inner.next().unwrap();
        inner.finish(job, None, now);
        inner.request("missing", "example", true, now);
        assert!(inner.wanted.is_empty());
        inner.request("missing", "example", true, now + RETRY_AFTER);
        assert_eq!(inner.wanted.len(), 1);
    }
}
