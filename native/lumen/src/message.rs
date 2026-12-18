use crate::anim::{eased, Curve, Spring};
use crate::draw::Shape;
use crate::liquid::{DOWN, UP};
use crate::look::Look;

pub const CX: f32 = 960.0;
pub const CY: f32 = 77.0;
pub const HALF_H: f32 = 29.0;
const BUTTON_R: f32 = 29.0;
const FALL: Curve = [0.5, 0.0, 0.9, 0.6];
const MELT_MS: f32 = 180.0;
const STEP_MS: f32 = 4.0;
const LONGEST_MS: f32 = 4000.0;
const FADE_MS: f32 = 200.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub shown: bool,
    pub hw: f32,
    pub hh: f32,
    pub swell: f32,
    pub bead: Option<(f32, f32, f32)>,
    pub ink: f32,
}

impl Frame {
    pub(crate) fn steady(hw: f32) -> Self {
        Self { shown: true, hw, hh: HALF_H, ink: 1.0, ..Self::default() }
    }


    pub fn shapes(&self, alpha: f32) -> Vec<Shape> {
        let mut shapes = Vec::with_capacity(2);
        if self.shown {
            shapes.push(Shape { cx: CX, cy: CY, hw: self.hw, hh: self.hh, radius: 0.0, focus: 0.4, alpha, list: true, tail: (UP, 0.0), swell: (DOWN, self.swell) });
        }
        if let Some((y, r, tail)) = self.bead.filter(|b| b.1 > 0.3) {
            shapes.push(Shape { cx: CX, cy: y, hw: r, hh: r, radius: 0.0, focus: 0.4, alpha, list: true, tail: (UP, tail), swell: (DOWN, 0.0) });
        }
        shapes
    }
}

fn bead_r(look: &Look) -> f32 {
    BUTTON_R * look.msg_bead
}

pub fn arriving(t: f32, half_w: f32, look: &Look) -> Frame {
    let r = bead_r(look);
    let fall = look.msg_fall_ms.max(1.0);
    let bead = if t < fall {
        let u = (t / fall).max(0.0);
        Some((-2.0 * r + (CY + 2.0 * r) * eased(&FALL, u), r, r * 1.2 * (1.0 - u * u)))
    } else {
        let melt = (t - fall) / MELT_MS;
        (melt < 1.0).then(|| (CY, r * (1.0 - melt), 0.0))
    };
    if t < fall {
        return Frame { shown: false, hw: r, hh: r, swell: 0.0, bead, ink: 0.0 };
    }
    let (spread, bounce) = (look.msg_spread_ms, look.msg_spread_bounce);
    let mut hw = Spring::still(r);
    hw.to(half_w, spread, bounce, 0);
    let mut hh = Spring::still(r * 0.7);
    hh.to_after(look.msg_squash_ms, HALF_H, spread, bounce, 0);
    let mut swell = Spring::still(0.0);
    swell.to(look.msg_splash * HALF_H, 110.0, 0.0, 0);
    swell.to_after(110.0, 0.0, spread * 1.4, bounce, 0);
    let mut ink = Spring::still(0.0);
    ink.to_after(look.msg_ink_wait_ms, 1.0, 200.0, 0.0, 0);
    let s = (t - fall) as u32;
    Frame { shown: true, hw: hw.at(s), hh: hh.at(s), swell: swell.at(s), bead, ink: ink.at(s).clamp(0.0, 1.0) }
}

pub fn leaving(half_w: f32, look: &Look) -> Vec<Frame> {
    let fall = look.msg_fall_ms.max(1.0);
    let r = bead_r(look);
    let mut frames = Vec::new();
    let (mut mw, mut mh, mut sw, mut peak, mut falling) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, false);
    let mut t = 0.0;
    while t <= LONGEST_MS {
        let mut f = arriving(t, half_w, look);
        if t <= fall {
            if let Some(b) = f.bead.as_mut() {
                b.0 = -2.0 * r + (CY + 2.0 * r) * (1.0 - eased(&FALL, 1.0 - t / fall));
            }
        }
        if f.shown {
            mw = half_w.min(mw.max(f.hw));
            mh = HALF_H.min(mh.max(f.hh));
            if !falling && f.swell < peak - 0.01 {
                falling = true;
            }
            peak = peak.max(f.swell);
            sw = if falling { sw.min(f.swell.max(0.0)) } else { f.swell };
            f.hw = mw;
            f.hh = mh;
            f.swell = sw;
        }
        frames.push(f);
        let settled = f.shown && f.bead.is_none() && mw > half_w - 0.25 && mh > HALF_H - 0.25 && (falling || peak < 0.01) && sw < 0.25 && f.ink > 0.995;
        if settled {
            break;
        }
        t += STEP_MS;
    }
    frames
}

#[derive(Clone, Debug)]
pub struct Message {
    pub text: String,
    pub error: bool,
    start: u32,
    leave_at: u32,
    waiting: bool,
    settle_ms: Option<u32>,
    settled: bool,
    out: Option<(u32, Vec<Frame>)>,
    next: Option<(String, bool)>,
}

fn since(now: u32, start: u32) -> f32 {
    now.wrapping_sub(start) as i32 as f32
}

impl Message {
    pub fn new(text: &str, error: bool, look: &Look, now: u32) -> Message {
        Message { text: text.to_string(), error, start: now, leave_at: now.wrapping_add((look.msg_fall_ms + look.msg_hold_ms) as u32), out: None, next: None, waiting: false, settle_ms: None, settled: false }
    }

    pub(crate) fn waiting(text: &str, look: &Look, now: u32) -> Self {
        let mut message = Self::new(text, false, look, now);
        message.waiting = true;
        message
    }

    pub(crate) fn finish_wait(&mut self, text: &str, error: bool) {
        self.next = Some((text.into(), error));
    }

    pub(crate) fn moving(&self) -> bool {
        !self.waiting || !self.settled || self.next.is_some()
    }

    pub fn replace(&mut self, text: &str, error: bool, now: u32) {
        self.next = Some((text.to_string(), error));
        if since(now, self.leave_at) < 0.0 {
            self.leave_at = now;
        }
    }

    pub fn frame(&mut self, half_w: f32, look: &Look, reduce_motion: bool, now: u32) -> Option<(Frame, f32)> {
        if self.waiting {
            let settle_ms = if reduce_motion { FADE_MS as u32 } else {
                *self.settle_ms.get_or_insert_with(|| (leaving(half_w, look).len() as f32 * STEP_MS) as u32)
            };
            self.settled = since(now, self.start) >= settle_ms as f32;
            if self.settled && self.next.is_some() {
                self.waiting = false;
                self.leave_at = now;
            } else if self.settled {
                return Some((Frame::steady(half_w), 1.0));
            } else if reduce_motion {
                return Some(Self::faded(half_w, since(now, self.start) / FADE_MS));
            } else {
                return Some((arriving(since(now, self.start), half_w, look), 1.0));
            }
        }
        if reduce_motion {
            return self.plain(half_w, look, now);
        }
        if since(now, self.leave_at) < 0.0 {
            let frame = arriving(since(now, self.start), half_w, look);
            return Some((frame, 1.0));
        }
        if self.out.is_none() {
            self.out = Some((self.leave_at, leaving(half_w, look)));
        }
        let (start, frames) = self.out.as_ref()?;
        let back = (since(now, *start) / STEP_MS) as usize;
        if back >= frames.len() {
            return self.after(half_w, look, reduce_motion, now);
        }
        Some((frames[frames.len() - 1 - back], 1.0))
    }

    fn plain(&mut self, half_w: f32, look: &Look, now: u32) -> Option<(Frame, f32)> {
        let gone = since(now, self.leave_at);
        if gone >= FADE_MS {
            return self.after(half_w, look, true, now);
        }
        let alpha = if gone > 0.0 { 1.0 - gone / FADE_MS } else { since(now, self.start) / FADE_MS };
        Some(Self::faded(half_w, alpha))
    }

    fn faded(half_w: f32, alpha: f32) -> (Frame, f32) {
        let alpha = alpha.clamp(0.0, 1.0);
        (Frame { ink: alpha, ..Frame::steady(half_w) }, alpha)
    }

    fn after(&mut self, half_w: f32, look: &Look, reduce_motion: bool, now: u32) -> Option<(Frame, f32)> {
        let (text, error) = self.next.take()?;
        *self = Message::new(&text, error, look, now);
        self.frame(half_w, look, reduce_motion, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wait_notice_uses_toast_motion_but_stays_until_the_result() {
        let look = Look::defaults();
        for reduce_motion in [false, true] {
            let mut msg = Message::waiting("Installing TV scripts…", &look, 0);
            let mut normal = Message::new(&msg.text, false, &look, 0);
            assert_eq!(msg.frame(HALF_W, &look, reduce_motion, 80),
                normal.frame(HALF_W, &look, reduce_motion, 80));
            assert_eq!(msg.frame(HALF_W, &look, reduce_motion, 50_000),
                Some((Frame::steady(HALF_W), 1.0)));
            assert!(!msg.moving());
            msg.finish_wait("TV scripts installed", false);
            assert!(msg.moving());
            let at = 50_001;
            msg.frame(HALF_W, &look, reduce_motion, at);
            let (exiting, alpha) = msg.frame(HALF_W, &look, reduce_motion, at + 100).unwrap();
            assert!(if reduce_motion { alpha < 1.0 } else { exiting.hw < HALF_W || exiting.ink < 1.0 });
            assert_eq!(msg.text, "Installing TV scripts…");
            let (arriving, alpha) = msg.frame(HALF_W, &look, reduce_motion, at + 5_000).unwrap();
            assert_eq!(msg.text, "TV scripts installed");
            assert!(if reduce_motion { alpha == 0.0 } else { !arriving.shown && arriving.bead.is_some() });
            assert!(msg.frame(HALF_W, &look, reduce_motion, at + 50_000).is_none());
        }
    }

    #[test]
    fn a_fast_job_does_not_snap_the_wait_notice_to_full_size() {
        let look = Look::defaults();
        let mut msg = Message::waiting("Working…", &look, 10);
        msg.finish_wait("Done", false);
        assert_eq!(msg.frame(HALF_W, &look, false, 50).unwrap().0, arriving(40.0, HALF_W, &look));
        assert_eq!(msg.text, "Working…");
    }

    const HALF_W: f32 = 200.0;

    #[test]
    fn a_bead_falls_from_above_the_screen_lands_and_spreads_into_the_message() {
        let look = Look::defaults();
        let start = arriving(0.0, HALF_W, &look);
        assert!(!start.shown && start.bead.unwrap().0 < 0.0, "the bead starts above the top edge");
        let landed = arriving(look.msg_fall_ms, HALF_W, &look);
        assert!(landed.shown && (landed.bead.unwrap().0 - CY).abs() < 0.5);
        let full = arriving(look.msg_fall_ms + 2000.0, HALF_W, &look);
        assert!((full.hw - HALF_W).abs() < 1.0 && (full.hh - HALF_H).abs() < 0.5 && full.ink > 0.99 && full.bead.is_none());
    }

    #[test]
    fn leaving_plays_the_way_in_backwards_without_the_wobble_and_the_bead_speeds_up_as_it_rises() {
        let look = Look::defaults();
        let out = leaving(HALF_W, &look);
        let shown: Vec<&Frame> = out.iter().filter(|f| f.shown).collect();
        assert!(shown.windows(2).all(|w| w[1].hw >= w[0].hw && w[1].hh >= w[0].hh), "it only ever shrinks on the way out");
        assert!(shown.iter().all(|f| f.hw <= HALF_W && f.hh <= HALF_H), "no overshoot to wobble through");
        let last = out.last().unwrap();
        assert!((last.hw - HALF_W).abs() < 0.3 && last.ink > 0.99, "it starts from the message at rest");
        assert!(out[0].bead.unwrap().0 < 0.0, "it ends with the bead off the top edge");
        let fall_steps = (look.msg_fall_ms / STEP_MS) as usize;
        let rise_y = |back: usize| out[fall_steps - back].bead.unwrap().0;
        let early = rise_y(0) - rise_y(5);
        let late = rise_y(fall_steps - 5) - rise_y(fall_steps);
        assert!(late > early * 2.0, "slow off the landing, fast off the screen: {early} then {late}");
    }

    #[test]
    fn a_new_message_waits_for_the_old_one_to_leave() {
        let look = Look::defaults();
        let mut m = Message::new("Uninstalled", false, &look, 0);
        m.frame(HALF_W, &look, false, 2000);
        m.replace("Picture mode: Vivid", false, 2000);
        assert_eq!(m.text, "Uninstalled");
        let out_ms = leaving(HALF_W, &look).len() as u32 * STEP_MS as u32;
        assert!(m.frame(HALF_W, &look, false, 2000 + out_ms / 2).is_some());
        assert!(m.frame(HALF_W, &look, false, 2000 + out_ms + 10).is_some());
        assert_eq!(m.text, "Picture mode: Vivid");
        assert!(m.frame(HALF_W, &look, false, 2000 + out_ms + 10 + 20000).is_none(), "and goes once it has had its time");
    }
}
