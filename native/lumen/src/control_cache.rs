use crate::{bus, root, tvcontrols::Controls};
use serde_json::{json, Value};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const CACHE: &str = "/tmp/lumen-controls-v2.json";
const LIMIT: u64 = 2048;
const MAX_AGE_MS: u64 = 12_000;
const RETRY: Duration = Duration::from_secs(8);
const SETTLE: Duration = Duration::from_millis(140);
const FOREGROUND: &str = "luna://com.webos.applicationManager/getForegroundAppInfo";
const SETTINGS: &str = "luna://com.webos.settingsservice/getSystemSettings";
const PICTURE: (&str, &[&str]) = ("picture", &["pictureMode", "backlight", "eyeComfortMode"]);
const AUDIO: (&str, &[&str]) = ("sound", &["soundMode"]);
const TIME: (&str, &[&str]) = ("time", &["sleepTimer"]);

fn stamp() -> Option<u64> {
    Some(SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_millis().try_into().ok()?)
}

fn word(val: &Value) -> Option<&str> {
    val.as_str().filter(|s| !s.is_empty() && s.len() <= 128 && !s.chars().any(char::is_control))
}

#[derive(Debug, PartialEq, Eq)]
struct Scope {
    app: String,
    input: String,
    range: String,
    picture: String,
    output: String,
}

impl Scope {
    fn current(foreground: &Value, picture: &Value, sound: &Value) -> Option<Self> {
        let d = &picture["dimension"];
        Some(Self {
            app: word(&foreground["appId"])?.into(),
            input: word(&d["input"])?.into(),
            range: word(&d["dynamicRange"])?.into(),
            picture: word(&picture["settings"]["pictureMode"])?.into(),
            output: word(sound)?.into(),
        })
    }

    fn key(&self) -> Value {
        json!([self.app, self.input, self.range, self.picture, self.output])
    }
}

fn fields(picture: &Value, audio: &Value, time: &Value, available: bool) -> Option<Controls> {
    let p = &picture["settings"];
    let s = &audio["settings"];
    let backlight = p["backlight"].as_i64().or_else(|| p["backlight"].as_str()?.parse().ok())?;
    let eye_comfort = match (&p["eyeComfortMode"]).as_str() {
        Some("on" | "true") => true,
        Some("off" | "false") => false,
        _ => p["eyeComfortMode"].as_bool()?,
    };
    let sleep = &time["settings"]["sleepTimer"];
    let sleep = sleep.as_str().map(String::from).or_else(|| sleep.as_u64().map(|n| n.to_string()))?;
    Some(Controls {
        picture: Some(word(&p["pictureMode"])?.into()),
        backlight: Some(i32::try_from(backlight).ok().filter(|level| (0..=100).contains(level))?),
        eye_comfort: Some(eye_comfort),
        sleep: Some(crate::tvcontrols::sleep_readback(&sleep)?),
        sound_mode_available: Some(available),
        sound: if available { Some(word(&s["soundMode"])?.into()) } else { None },
    })
}

fn encode(scope: &Scope, c: &Controls, now: u64) -> Value {
    json!({"at": now, "scope": scope.key(), "state": {
        "backlight": c.backlight, "eyeComfortMode": c.eye_comfort, "sleepTimer": c.sleep,
        "soundMode": c.sound, "soundModeAvailable": c.sound_mode_available,
    }})
}

fn fresh(snapshot: &Value, now: u64) -> bool {
    snapshot["at"].as_u64().and_then(|at| now.checked_sub(at)).is_some_and(|age| age <= MAX_AGE_MS)
}

fn compatible(snapshot: &Value, scope: &Scope, now: u64) -> Option<Controls> {
    if !fresh(snapshot, now) || snapshot["scope"] != scope.key() {
        return None;
    }
    let v = &snapshot["state"];
    fields(
        &json!({"settings": {"pictureMode": scope.picture, "backlight": v["backlight"], "eyeComfortMode": v["eyeComfortMode"]}}),
        &json!({"settings": {"soundMode": v["soundMode"]}}),
        &json!({"settings": {"sleepTimer": v["sleepTimer"]}}),
        !root::routed_to_arc(&scope.output) && v["soundModeAvailable"].as_bool()?,
    )
}

// Both native packages see the TV's /tmp. No persistent writes, new service,
// render surface, or process. A failed read is just a cache miss.
fn shared() -> Option<Value> {
    const NONBLOCK: i32 = 0o4000;
    let expected = fs::symlink_metadata(CACHE).ok()?;
    if !expected.is_file() {
        return None;
    }
    let file = OpenOptions::new().read(true).custom_flags(NONBLOCK).open(CACHE).ok()?;
    let m = file.metadata().ok()?;
    if !m.is_file() || m.len() > LIMIT || (m.dev(), m.ino()) != (expected.dev(), expected.ino()) {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > LIMIT {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

fn publish(value: Value) {
    let part = format!("{CACHE}.{}.part", std::process::id());
    if let Ok(mut file) = OpenOptions::new().create_new(true).write(true).mode(0o644).open(&part) {
        let result = file.write_all(value.to_string().as_bytes()).and_then(|_| fs::rename(&part, CACHE));
        if result.is_err() {
            let _ = fs::remove_file(&part);
        }
    }
}

fn ask((category, keys): (&str, &[&str]), timeout: i32, then: impl FnOnce(bus::Reply) + Send + 'static) {
    bus::call(SETTINGS, json!({"category": category, "keys": keys}), timeout, then);
}

// Collect already parallel bus replies without adding another thread.
type Done = Box<dyn FnOnce(Vec<Value>) + Send>;
struct Replies {
    left: usize,
    values: Vec<Value>,
    then: Option<Done>,
}

impl Replies {
    fn new(count: usize, then: impl FnOnce(Vec<Value>) + Send + 'static) -> Arc<Mutex<Self>> {
        Arc::new(Mutex::new(Self { left: count, values: vec![Value::Null; count], then: Some(Box::new(then)) }))
    }

    fn sink(join: &Arc<Mutex<Self>>, at: usize) -> impl FnOnce(bus::Reply) + Send + 'static {
        let join = Arc::clone(join);
        move |result| {
            let Ok(mut join) = join.lock() else { return };
            join.values[at] = result.unwrap_or(Value::Null);
            join.left -= 1;
            if join.left == 0 {
                let Some(then) = join.then.take() else { return };
                let values = std::mem::take(&mut join.values);
                drop(join);
                then(values);
            }
        }
    }
}

fn sample(full: bool, then: impl FnOnce(Vec<Value>) + Send + 'static) {
    let replies = Replies::new(if full { 6 } else { 3 }, then);
    let timeout = if full { 750 } else { 170 };
    bus::call(FOREGROUND, json!({}), timeout, Replies::sink(&replies, 0));
    ask(if full { PICTURE } else { ("picture", &["pictureMode"]) }, timeout, Replies::sink(&replies, 1));
    let route_reply = Replies::sink(&replies, 2);
    let access_reply = full.then(|| Replies::sink(&replies, 4));
    root::live_sound_output(true, move |result| {
        if let Some(reply) = access_reply {
            match &result {
                Ok(output) => root::sound_mode_access_for_output(output, true, move |access| reply(access.map(Value::Bool))),
                Err(why) => reply(Err(why.clone())),
            }
        }
        route_reply(result.map(Value::String));
    });
    if full {
        ask(TIME, timeout, Replies::sink(&replies, 3));
        ask(AUDIO, timeout, Replies::sink(&replies, 5));
    }
}

fn read_scope(r: &[Value]) -> Option<Scope> {
    Scope::current(&r[0], &r[1], &r[2])
}

pub fn read(then: impl FnOnce(Option<Controls>) + Send + 'static) {
    if shared().is_none_or(|v| stamp().is_none_or(|at| !fresh(&v, at))) {
        return then(None);
    }
    sample(false, move |r| {
        // The settings-change callback may have invalidated the file during
        // the scope check. Read it again instead of applying the old copy.
        then((|| {
            let scope = read_scope(&r)?;
            compatible(&shared()?, &scope, stamp()?)
        })());
    });
}

struct Producer {
    revision: u64,
    next: Instant,
    busy: bool,
}

static PRODUCER: Mutex<Option<Producer>> = Mutex::new(None);

fn invalidate(reply: bus::Reply) {
    if reply.is_err() {
        return;
    }
    if let Ok(mut p) = PRODUCER.lock() {
        if let Some(p) = p.as_mut() {
            p.revision = p.revision.wrapping_add(1);
            p.next = Instant::now() + SETTLE;
            let _ = fs::remove_file(CACHE);
        }
    }
    crate::wake();
}

pub(crate) fn invalidate_sound_output() {
    invalidate(Ok(Value::Null));
}

pub fn start() {
    if !cfg!(feature = "webos") {
        return;
    }
    let Ok(mut producer) = PRODUCER.lock() else { return };
    if producer.is_some() {
        return;
    }
    *producer = Some(Producer { revision: 0, next: Instant::now(), busy: false });
    let _ = fs::remove_file(CACHE);
    drop(producer);
    crate::tvcontrols::watch_sound_output();
    bus::subscribe(FOREGROUND, json!({"subscribe": true}), invalidate);
    for (category, keys) in [PICTURE, AUDIO, TIME] {
        bus::subscribe(SETTINGS, json!({"category": category, "keys": keys, "subscribe": true}), invalidate);
    }
}

pub fn wait_ms() -> Option<u32> {
    let revision = {
        let mut producer = PRODUCER.lock().ok()?;
        let p = producer.as_mut()?;
        if p.busy {
            return None;
        }
        let until = p.next.saturating_duration_since(Instant::now());
        if !until.is_zero() {
            return Some((until.as_millis() as u32).max(1));
        }
        p.busy = true;
        p.next = Instant::now() + RETRY;
        p.revision
    };
    sample(true, move |r| {
        let captured = (|| {
            let scope = read_scope(&r)?;
            let c = fields(&r[1], &r[5], &r[3], r[4].as_bool()?)?;
            Some((scope, c))
        })();
        match captured {
            Some((scope, c)) => sample(false, move |after| {
                let confirmed = read_scope(&after).filter(|live| *live == scope)
                    .and_then(|live| stamp().map(|at| encode(&live, &c, at)));
                finish(revision, confirmed);
            }),
            None => finish(revision, None),
        }
    });
    None
}

fn finish(revision: u64, confirmed: Option<Value>) {
    if let Ok(mut p) = PRODUCER.lock() {
        if let Some(p) = p.as_mut() {
            p.busy = false;
            if p.revision == revision {
                if let Some(value) = confirmed {
                    publish(value);
                } else {
                    let _ = fs::remove_file(CACHE);
                }
            }
        }
    }
    crate::wake();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope() -> Scope {
        Scope { app: "hdmi1".into(), input: "hdmi1".into(), range: "hdr".into(), picture: "cinema".into(), output: "arc".into() }
    }

    #[test]
    fn only_fresh_same_context_snapshots_seed_a_panel() {
        let mut active = scope();
        let values = Controls { picture: Some("cinema".into()), backlight: Some(67), eye_comfort: Some(false),
            sleep: Some("off".into()), sound_mode_available: Some(false), sound: None };
        let kept = encode(&active, &values, 1000);
        assert_eq!(compatible(&kept, &active, 1001), Some(values));
        assert!(compatible(&kept, &active, 30_000).is_none());
        assert!(compatible(&kept, &active, 999).is_none());
        active.range = "sdr".into();
        assert!(compatible(&kept, &active, 1001).is_none());
        active = scope();
        active.input = "hdmi2".into();
        assert!(compatible(&kept, &active, 1001).is_none());
        active = scope();
        active.output = "tv_speaker".into();
        assert!(compatible(&kept, &active, 1001).is_none());
    }

    #[test]
    fn arc_scope_cannot_restore_an_active_saved_sound_mode() {
        let mut active = scope();
        active.output = "external_arc".into();
        let values = Controls { picture: Some("cinema".into()), backlight: Some(67), eye_comfort: Some(false),
            sleep: Some("off".into()), sound_mode_available: Some(true), sound: Some("standard".into()) };
        let kept = encode(&active, &values, 1000);
        let got = compatible(&kept, &active, 1001).unwrap();
        assert_eq!(got.sound_mode_available, Some(false));
        assert!(got.sound.is_none());
    }

    #[test]
    fn missing_tv_values_and_missing_context_never_become_defaults() {
        let p = json!({"settings": {"pictureMode": "normal", "backlight": "72", "eyeComfortMode": "on"}});
        let time = json!({"settings": {"sleepTimer": "0"}});
        assert!(fields(&p, &Value::Null, &time, true).is_none());
        assert!(fields(&p, &Value::Null, &time, false).is_some());
        assert!(fields(&p, &Value::Null, &Value::Null, false).is_none());
        assert!(Scope::current(&json!({"appId":"app"}), &p, &json!({"settings":{"soundOutput":"arc"}})).is_none());
    }
}
