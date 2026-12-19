pub type Curve = [f32; 4];
pub static EASE: Curve = [0.25, 0.1, 0.25, 1.0];
pub static EASE_VEIL: Curve = [0.45, 0.0, 0.55, 1.0];
pub static EASE_OUT: Curve = [0.0, 0.0, 0.58, 1.0];
pub static EASE_SCROLL: Curve = [0.2, 0.7, 0.2, 1.0];

#[derive(Clone, Copy)]
struct PressMotion {
    attack_ms: u32,
    release_ms: u32,
    pulse_release_ms: u32,
    pulse_release_curve: Curve,
    contact_depth: f32,
    attack_curve: Curve,
    release_curve: Curve,
}

impl PressMotion {
    // Starts and finishes gently. A quick release still rebounds from the
    // actual depth at key-up, not from the fully depressed pose.
    const RELEASE_CURVE: Curve = [0.27, 0.0, 0.50, 1.0];
    const STANDARD: Self = Self {
        attack_ms: 48, release_ms: 215, pulse_release_ms: 132,
        pulse_release_curve: [0.0, 0.0, 0.58, 1.0], contact_depth: 0.22,
        attack_curve: [0.0, 0.0, 0.58, 1.0], release_curve: Self::RELEASE_CURVE,
    };
    const SETTINGS: Self = Self {
        attack_ms: 88, release_ms: 230, pulse_release_ms: 156,
        pulse_release_curve: [0.22, 0.0, 0.43, 1.0], contact_depth: 0.15,
        attack_curve: [0.25, 0.12, 0.43, 1.0], release_curve: Self::RELEASE_CURVE,
    };
}

#[derive(Clone, Copy)]
struct HeldPress<T> {
    target: T,
    down_at: u32,
    from: f32,
    release: Option<(u32, f32)>,
}

/// A brief, target-specific press, separate from hover/focus and input repeat.
#[derive(Clone, Copy)]
pub(crate) struct ButtonPress<T> {
    last: Option<(T, u32)>,
    physical: Option<HeldPress<T>>,
    motion: PressMotion,
}

impl<T> Default for ButtonPress<T> {
    fn default() -> Self {
        Self { last: None, physical: None, motion: PressMotion::STANDARD }
    }
}

impl<T: Copy + PartialEq> ButtonPress<T> {
    // Existing queued actions use the standard pulse; Settings actions don't
    // wait for their separately tuned visual feedback.
    pub(crate) const ATTACK_MS: u32 = PressMotion::STANDARD.attack_ms;

    pub(crate) fn settings() -> Self {
        Self { motion: PressMotion::SETTINGS, ..Self::default() }
    }

    pub(crate) fn trigger(&mut self, target: T, now: u32) {
        if self.held(target) {
            self.release(now);
        } else {
            self.physical = None;
            self.last = Some((target, now));
        }
    }

    pub(crate) fn begin(&mut self, target: T, now: u32) {
        if !self.held(target) {
            let from = self.sample_for(target, now).max(self.motion.contact_depth);
            self.last = None;
            self.physical = Some(HeldPress { target, down_at: now, from, release: None });
        }
    }

    pub(crate) fn held(&self, target: T) -> bool {
        self.physical.is_some_and(|press| press.target == target && press.release.is_none())
    }

    fn attack(&self, age: u32, from: f32) -> f32 {
        from + (1.0 - from) * eased(&self.motion.attack_curve, age as f32 / self.motion.attack_ms as f32)
    }

    fn rebound(&self, age: u32, from: f32) -> f32 {
        from * (1.0 - eased(&self.motion.release_curve, age as f32 / self.motion.release_ms as f32))
    }

    pub(crate) fn release(&mut self, now: u32) -> bool {
        let Some(mut press) = self.physical.filter(|p| p.release.is_none()) else { return false; };
        press.release = Some((now, self.attack(now.wrapping_sub(press.down_at), press.from)));
        self.physical = Some(press);
        true
    }

    pub(crate) fn clear(&mut self) {
        self.last = None;
        self.physical = None;
    }

    pub(crate) fn active(&self, now: u32) -> bool {
        let PressMotion { attack_ms, release_ms, pulse_release_ms, .. } = self.motion;
        self.last.is_some_and(|(_, at)| now.wrapping_sub(at) < attack_ms + pulse_release_ms)
            || self.physical.is_some_and(|press| match press.release {
                None => now.wrapping_sub(press.down_at) < attack_ms,
                Some((up, _)) => now.wrapping_sub(up) < release_ms,
            })
    }

    pub(crate) fn sample_for(&self, target: T, now: u32) -> f32 {
        if let Some(press) = self.physical.filter(|p| p.target == target) {
            return match press.release {
                None => self.attack(now.wrapping_sub(press.down_at), press.from),
                Some((up, depth)) => self.rebound(now.wrapping_sub(up), depth),
            };
        }
        let Some((_, start)) = self.last.filter(|(key, _)| *key == target) else { return 0.0 };
        let age = now.wrapping_sub(start);
        if age < self.motion.attack_ms {
            self.attack(age, 0.0)
        } else {
            // Synthetic pulses still finish on their original schedule.
            let t = (age - self.motion.attack_ms) as f32 / self.motion.pulse_release_ms as f32;
            1.0 - eased(&self.motion.pulse_release_curve, t)
        }
    }

    pub(crate) fn scale_for(&self, target: T, now: u32) -> f32 {
        1.0 - 0.065 * self.sample_for(target, now)
    }
}

// Shared Home press release and Settings tile confirmation. A Settings
// tile commits immediately: the pulse only paints the input feedback.
pub(crate) const TILE_RELEASE_MS: u32 = 350;
pub(crate) const TILE_DIP: f32 = 0.95;

pub(crate) fn tile_release_scale(from: f32, ms: u32) -> f32 {
    if ms >= TILE_RELEASE_MS { return 1.0; }
    let t = ms as f32 / 1000.0;
    let (decay, omega) = (8.30_f32, 16.47_f32);
    1.0 + (from - 1.0) * (-decay * t).exp() *
        ((omega * t).cos() + (decay / omega) * (omega * t).sin())
}

pub(crate) const WOBBLE_PERIOD_MS: u32 = 340;
pub(crate) const WOBBLE_IN_MS: u32 = 150;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct TileWobble {
    pub(crate) angle: f32,
    pub(crate) drift: [f32; 2],
}

impl TileWobble {
    pub(crate) fn scaled(self, amount: f32) -> Self {
        Self { angle: self.angle * amount, drift: self.drift.map(|d| d * amount) }
    }

    pub(crate) fn offset(self, w: f32, h: f32) -> [f32; 2] {
        [self.drift[0] * w, self.drift[1] * h]
    }

    pub(crate) fn ramped(elapsed: u32) -> Self {
        let t = (elapsed as f32 / WOBBLE_IN_MS as f32).min(1.0);
        Self::sample(elapsed).scaled(t * t * (3.0 - 2.0 * t))
    }

    pub(crate) fn sample(elapsed: u32) -> Self {
        // Two measured turns from the reference clip, normalized to the
        // tile size. Entries are (horizontal drift, vertical drift, degrees).
        // Playback was 0.25×: 1.35 s in the clip is about 340 ms here.
        const FRAMES: [[f32; 3]; 12] = [
            [-0.00320, -0.00731, -0.06],
            [-0.00307, -0.00592,  0.25],
            [-0.00281, -0.00320,  0.89],
            [-0.00272,  0.00152,  1.58],
            [-0.00088, -0.00023,  1.11],
            [ 0.00078, -0.00111,  0.80],
            [ 0.00320, -0.00412,  0.14],
            [ 0.00114,  0.00020, -0.36],
            [-0.00148,  0.00531, -1.10],
            [-0.00234,  0.00731, -1.35],
            [-0.00265,  0.00532, -1.19],
            [-0.00311, -0.00003, -0.78],
        ];
        let n = FRAMES.len();
        let phase = (elapsed % WOBBLE_PERIOD_MS) as f32 * n as f32 / WOBBLE_PERIOD_MS as f32;
        let i = phase as usize;
        let t = phase - i as f32;
        let sample = |axis: usize| {
            let a = FRAMES[(i + n - 1) % n][axis];
            let b = FRAMES[i][axis];
            let c = FRAMES[(i + 1) % n][axis];
            let d = FRAMES[(i + 2) % n][axis];
            // Periodic Catmull–Rom keeps the pose and its velocity continuous.
            b + 0.5 * t * ((c - a) + t * ((2.0 * a - 5.0 * b + 4.0 * c - d)
                + t * (-a + 3.0 * b - 3.0 * c + d)))
        };
        Self { angle: sample(2).to_radians(), drift: [sample(0), sample(1)] }
    }
}

pub(crate) struct TileTap<T> {
    last: Option<(T, u32)>,
    held: Option<(T, u32)>,
    released: Option<(T, u32, f32)>,
}

impl<T: Copy + PartialEq> TileTap<T> {
    const IN_MS: u32 = 62;
    pub(crate) const fn new() -> Self { Self { last: None, held: None, released: None } }
    pub(crate) fn clear(&mut self) { *self = Self::new(); }
    pub(crate) fn held_target(&self) -> Option<T> { self.held.map(|(target, _)| target) }

    pub(crate) fn begin(&mut self, target: T, now: u32) {
        if self.held_target() == Some(target) { return; }
        self.clear();
        self.held = Some((target, now));
    }

    fn held_scale(age: u32) -> f32 {
        // The very first paint already shows a shallow dip; only the rest of
        // the travel eases in while the physical input remains down.
        let t = (age as f32 / Self::IN_MS as f32).min(1.0);
        0.984 + (TILE_DIP - 0.984) * eased(&EASE_OUT, t)
    }

    pub(crate) fn release(&mut self, now: u32) -> bool {
        let Some((target, since)) = self.held.take() else { return false; };
        self.released = Some((target, now, Self::held_scale(now.wrapping_sub(since))));
        true
    }

    pub(crate) fn trigger(&mut self, target: T, now: u32) {
        if self.held_target() == Some(target) {
            self.release(now);
        } else {
            self.clear();
            self.last = Some((target, now));
        }
    }

    pub(crate) fn active(&self, now: u32) -> bool {
        self.held.is_some_and(|(_, at)| now.wrapping_sub(at) < Self::IN_MS)
            || self.released.is_some_and(|(_, at, _)| now.wrapping_sub(at) < TILE_RELEASE_MS)
            || self.last.is_some_and(|(_, at)| now.wrapping_sub(at) < Self::IN_MS + TILE_RELEASE_MS)
    }

    pub(crate) fn scale_for(&self, target: T, now: u32) -> f32 {
        if let Some((_, at)) = self.held.filter(|&(key, _)| key == target) {
            return Self::held_scale(now.wrapping_sub(at));
        }
        if let Some((_, at, scale)) = self.released.filter(|&(key, _, _)| key == target) {
            return tile_release_scale(scale, now.wrapping_sub(at));
        }
        let Some((_, at)) = self.last.filter(|&(key, _)| key == target) else { return 1.0; };
        let age = now.wrapping_sub(at);
        if age < Self::IN_MS {
            return 1.0 + (TILE_DIP - 1.0) * eased(&EASE_OUT, age as f32 / Self::IN_MS as f32);
        }
        tile_release_scale(TILE_DIP, age - Self::IN_MS)
    }
}

#[derive(Clone, Copy)]
pub struct Anim {
    from: f32,
    to: f32,
    start: u32,
    dur: u32,
    ease: Curve,
    scroll: Option<Swing>,
}

fn bezier(a: f32, b: f32, t: f32) -> f32 {
    let u = 1.0 - t;
    3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
}

pub fn eased(e: &Curve, x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let (mut lo, mut hi, mut t) = (0.0f32, 1.0f32, x);
    for _ in 0..20 {
        if bezier(e[0], e[2], t) < x {
            lo = t;
        } else {
            hi = t;
        }
        t = (lo + hi) / 2.0;
    }
    bezier(e[1], e[3], t)
}

impl Anim {
    pub fn still(value: f32) -> Anim {
        Anim { from: value, to: value, start: 0, dur: 0, ease: EASE, scroll: None }
    }

    fn since(&self, now: u32) -> i32 {
        now.wrapping_sub(self.start) as i32
    }

    pub fn at(&self, now: u32) -> f32 {
        let since = self.since(now);
        if self.dur == 0 || since >= self.dur as i32 {
            return self.to;
        }
        if since <= 0 {
            return self.from;
        }
        if let Some(spring) = self.scroll {
            return spring.state(now).0;
        }
        self.from + (self.to - self.from) * eased(&self.ease, since as f32 / self.dur as f32)
    }

    pub fn to_value(&self) -> f32 {
        self.to
    }

    pub fn busy(&self, now: u32) -> bool {
        self.dur != 0 && self.since(now) < self.dur as i32
    }

    pub(crate) fn remaining_ms(&self, now: u32) -> u32 {
        if self.dur == 0 { return 0; }
        (self.dur as i64 - self.since(now) as i64).clamp(0, u32::MAX as i64) as u32
    }

    pub fn go(&mut self, to: f32, ms: f32, ease: &Curve, now: u32) {
        self.go_after(0.0, to, ms, ease, now);
    }

    pub fn go_after(&mut self, wait_ms: f32, to: f32, ms: f32, ease: &Curve, now: u32) {
        if self.to == to {
            return;
        }
        self.from = self.at(now);
        self.to = to;
        self.start = now.wrapping_add(wait_ms as u32);
        self.dur = (ms as u32).max(1);
        self.ease = *ease;
        self.scroll = None;
    }

    /// Critically damped scrolling (as in PlxNative). Retarget the existing
    /// motion with both its painted position and velocity, not a new easing
    /// from rest on every wheel notch or D-pad repeat.
    pub(crate) fn scroll_to(&mut self, to: f32, ms: f32, now: u32) {
        if ms <= 1.0 {
            self.set(to);
            return;
        }
        if self.to == to {
            return;
        }
        let from = self.at(now);
        let speed = self.scroll.filter(|_| self.busy(now)).map_or(0.0, |motion| motion.state(now).1);
        let omega = 3400.0 / ms;
        // Critical damping alone can cross a new, nearer target when the
        // incoming velocity is high. Cap the component toward that target
        // so it cannot overshoot the last visible row. Retain reversal momentum.
        let speed = if (to - from) * speed > 0.0 {
            speed.signum() * speed.abs().min(omega * (to - from).abs())
        } else {
            speed
        };
        self.from = from;
        self.to = to;
        self.start = now;
        // Finish exactly at the target after the residual is below 0.1%.
        self.dur = (ms * 3.25).ceil() as u32;
        self.scroll = Some(Swing { start: now, from, speed, to, omega, zeta: 1.0 });
    }

    pub fn target(&self) -> f32 {
        self.to
    }

    pub fn set(&mut self, value: f32) {
        self.from = value;
        self.to = value;
        self.dur = 0;
        self.scroll = None;
    }
}

#[derive(Clone, Copy, Debug)]
struct Swing {
    start: u32,
    from: f32,
    speed: f32,
    to: f32,
    omega: f32,
    zeta: f32,
}

impl Swing {
    fn resting(value: f32) -> Swing {
        Swing { start: 0, from: value, speed: 0.0, to: value, omega: 0.0, zeta: 1.0 }
    }

    fn state(&self, now: u32) -> (f32, f32) {
        let t = (now.wrapping_sub(self.start) as i32).max(0) as f32 / 1000.0;
        if self.omega <= 0.0 {
            return (self.to, 0.0);
        }
        let (w, z, e0, v0) = (self.omega, self.zeta, self.from - self.to, self.speed);
        if z < 0.999 {
            let wd = w * (1.0 - z * z).sqrt();
            let (a, b) = (e0, (v0 + z * w * e0) / wd);
            let fade = (-z * w * t).exp();
            let (c, s) = ((wd * t).cos(), (wd * t).sin());
            let e = fade * (a * c + b * s);
            let v = fade * ((b * wd - z * w * a) * c - (a * wd + z * w * b) * s);
            (self.to + e, v)
        } else {
            let (a, b) = (e0, v0 + w * e0);
            let fade = (-w * t).exp();
            (self.to + (a + b * t) * fade, (b - w * (a + b * t)) * fade)
        }
    }

    fn after(&self, now: u32, to: f32, ms: f32, bounce: f32) -> Swing {
        let (from, speed) = self.state(now);
        Swing { start: now, from, speed, to, omega: std::f32::consts::TAU / (ms.max(1.0) / 1000.0), zeta: 1.0 - bounce.clamp(0.0, 0.95) }
    }

    fn still_at(&self, now: u32) -> bool {
        let (x, v) = self.state(now);
        let reach = (self.from - self.to).abs().max(self.speed.abs() / self.omega.max(1.0)).max(1e-3);
        (x - self.to).abs() < reach * 2e-3 && v.abs() < reach * self.omega.max(1.0) * 2e-3
    }
}

#[derive(Clone, Copy, Debug)]
struct Step {
    at: u32,
    to: f32,
    ms: f32,
    bounce: f32,
    kick: bool,
}

const STEPS: usize = 4;

#[derive(Clone, Copy, Debug)]
pub struct Spring {
    now: Swing,
    next: [Option<Step>; STEPS],
}

impl Spring {
    pub fn still(value: f32) -> Spring {
        Spring { now: Swing::resting(value), next: [None; STEPS] }
    }

    fn swing_at(&self, now: u32) -> Swing {
        let mut swing = self.now;
        for step in self.next.iter().flatten() {
            if (now.wrapping_sub(step.at) as i32) < 0 {
                break;
            }
            swing = Self::apply(&swing, step);
        }
        swing
    }

    fn apply(swing: &Swing, step: &Step) -> Swing {
        if step.kick {
            let mut next = swing.after(step.at, swing.to, step.ms, step.bounce);
            next.speed += step.to * next.omega * 1.6;
            next
        } else {
            swing.after(step.at, step.to, step.ms, step.bounce)
        }
    }

    fn tidy(&mut self, now: u32) {
        self.now = self.swing_at(now);
        let left: Vec<Step> = self.next.iter().flatten().filter(|s| (now.wrapping_sub(s.at) as i32) < 0).copied().collect();
        self.next = [None; STEPS];
        for (slot, step) in self.next.iter_mut().zip(left) {
            *slot = Some(step);
        }
    }

    fn queue(&mut self, step: Step) {
        let mut steps: Vec<Step> = self.next.iter().flatten().copied().collect();
        steps.push(step);
        steps.sort_by_key(|s| s.at.wrapping_sub(self.now.start) as i32);
        if steps.len() > STEPS {
            steps.remove(0);
        }
        self.next = [None; STEPS];
        for (slot, step) in self.next.iter_mut().zip(steps) {
            *slot = Some(step);
        }
    }

    pub fn at(&self, now: u32) -> f32 {
        self.swing_at(now).state(now).0
    }

    pub fn speed(&self, now: u32) -> f32 {
        self.swing_at(now).state(now).1
    }

    pub fn target(&self) -> f32 {
        self.next.iter().flatten().filter(|s| !s.kick).last().map_or(self.now.to, |s| s.to)
    }

    pub fn busy(&self, now: u32) -> bool {
        self.next.iter().flatten().any(|s| (now.wrapping_sub(s.at) as i32) < 0) || !self.swing_at(now).still_at(now)
    }

    pub fn to(&mut self, to: f32, ms: f32, bounce: f32, now: u32) {
        self.tidy(now);
        self.next = [None; STEPS];
        self.now = self.now.after(now, to, ms, bounce);
    }

    pub fn to_after(&mut self, wait: f32, to: f32, ms: f32, bounce: f32, now: u32) {
        if wait <= 0.0 {
            return self.to(to, ms, bounce, now);
        }
        self.tidy(now);
        self.queue(Step { at: now.wrapping_add(wait as u32), to, ms, bounce, kick: false });
    }

    pub fn kick(&mut self, amount: f32, ms: f32, bounce: f32, now: u32) {
        self.kick_after(0.0, amount, ms, bounce, now);
    }

    pub fn kick_after(&mut self, wait: f32, amount: f32, ms: f32, bounce: f32, now: u32) {
        self.tidy(now);
        let step = Step { at: now.wrapping_add(wait.max(0.0) as u32), to: amount, ms, bounce, kick: true };
        if wait <= 0.0 {
            self.now = Self::apply(&self.now, &step);
        } else {
            self.queue(step);
        }
    }

    pub fn set(&mut self, value: f32) {
        *self = Spring::still(value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_scroll_keeps_the_painted_position_and_velocity() {
        let mut scroll = Anim::still(0.0);
        scroll.scroll_to(180.0, 260.0, 100);
        let before = scroll.at(180);
        let velocity = scroll.scroll.unwrap().state(180).1;
        assert!(before > 0.0 && velocity > 0.0);
        scroll.scroll_to(360.0, 260.0, 180);
        assert_eq!(scroll.at(180), before);
        assert!((scroll.scroll.unwrap().state(180).1 - velocity).abs() < 0.01);
        let before = scroll.at(220);
        scroll.scroll_to(0.0, 260.0, 220);
        assert_eq!(scroll.at(220), before);
        assert!(scroll.at(221) > before, "direction reversal brakes rather than restarting");
        for at in 221..1_100 {
            assert!(scroll.at(at) >= 0.0 && scroll.at(at) <= 360.0);
        }
        assert_eq!(scroll.at(1_100), 0.0);
        assert!(!scroll.busy(1_100));
    }

    #[test]
    fn nearer_scroll_stop_does_not_overshoot_and_reduce_motion_snaps() {
        let mut scroll = Anim::still(0.0);
        scroll.scroll_to(400.0, 260.0, 3);
        let near = scroll.at(80) + 1.0;
        scroll.scroll_to(near, 260.0, 80);
        assert!((80..1_000).all(|t| scroll.at(t) <= near));
        scroll.scroll_to(10.0, 1.0, 200);
        assert_eq!(scroll.at(200), 10.0);
        assert!(!scroll.busy(200));
    }

    #[test]
    fn a_curve_starts_at_zero_ends_at_one_and_never_goes_back() {
        for curve in [&EASE_VEIL, &EASE_OUT, &EASE_SCROLL, &EASE] {
            assert_eq!(eased(curve, 0.0), 0.0);
            assert_eq!(eased(curve, 1.0), 1.0);
            let mut last = 0.0;
            for step in 1..=100 {
                let at = eased(curve, step as f32 / 100.0);
                assert!(at >= last - 1e-4, "{curve:?} goes back at {step}");
                last = at;
            }
        }
    }

    #[test]
    fn an_animation_turned_round_mid_way_carries_on_from_where_it_was() {
        let mut slide = Anim::still(0.0);
        slide.go(1.0, 600.0, &EASE_SCROLL, 1000);
        let mid_way = slide.at(1300);
        assert!(mid_way > 0.0 && mid_way < 1.0);
        slide.go(0.0, 600.0, &EASE_SCROLL, 1300);
        assert_eq!(slide.at(1300), mid_way);
        assert!(slide.busy(1899));
        assert!(!slide.busy(1900));
        assert_eq!(slide.at(1900), 0.0);
    }

    #[test]
    fn a_delayed_animation_holds_its_value_and_counts_as_moving_until_it_starts() {
        let mut fade = Anim::still(1.0);
        fade.go_after(150.0, 0.0, 220.0, &EASE, 1000);
        assert_eq!(fade.at(1100), 1.0);
        assert!(fade.busy(1100));
        assert!(fade.at(1260) < 1.0);
        assert_eq!(fade.at(1370), 0.0);
        assert!(!fade.busy(1370));
    }

    #[test]
    fn an_animation_still_works_when_the_millisecond_clock_wraps_round() {
        let mut slide = Anim::still(0.0);
        slide.go(1.0, 600.0, &EASE, u32::MAX - 100);
        assert!(slide.busy(200));
        assert_eq!(slide.at(500), 1.0);
    }

    #[test]
    fn a_spring_with_no_bounce_settles_on_its_target_without_passing_it() {
        let mut s = Spring::still(0.0);
        s.to(1.0, 300.0, 0.0, 1000);
        let mut last = 0.0;
        for t in (1000..2000).step_by(10) {
            let x = s.at(t);
            assert!(x <= 1.0 + 1e-4 && x >= last - 1e-4);
            last = x;
        }
        assert!((s.at(2000) - 1.0).abs() < 1e-3);
        assert!(!s.busy(2500));
    }

    #[test]
    fn a_bouncy_spring_overshoots_then_settles() {
        let mut s = Spring::still(0.0);
        s.to(1.0, 300.0, 0.4, 0);
        let peak = (0..600).map(|t| s.at(t)).fold(0.0f32, f32::max);
        assert!(peak > 1.05, "peak {peak}");
        assert!((s.at(3000) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn a_spring_turned_round_keeps_its_place_and_its_speed() {
        let mut s = Spring::still(0.0);
        s.to(1.0, 400.0, 0.0, 0);
        let (here, just_before) = (s.at(100), s.at(99));
        s.to(0.0, 400.0, 0.0, 100);
        assert!((s.at(100) - here).abs() < 1e-4);
        assert!(s.at(101) > here.min(just_before) - 1e-3, "keeps moving forward for a moment");
    }

    #[test]
    fn a_spring_holds_until_its_wait_is_over_then_runs_each_step_in_turn() {
        let mut s = Spring::still(0.0);
        s.to_after(100.0, 1.0, 200.0, 0.0, 1000);
        s.to_after(600.0, 0.0, 200.0, 0.0, 1000);
        assert_eq!(s.at(1050), 0.0);
        assert!(s.busy(1050));
        assert!(s.at(1500) > 0.9);
        assert!(s.at(2600).abs() < 1e-2);
        assert_eq!(s.target(), 0.0);
    }

    #[test]
    fn a_kick_moves_a_spring_away_and_lets_it_come_back() {
        let mut s = Spring::still(0.0);
        s.kick(1.0, 300.0, 0.3, 0);
        let peak = (0..400).map(|t| s.at(t)).fold(0.0f32, f32::max);
        assert!(peak > 0.3, "peak {peak}");
        assert!(s.at(4000).abs() < 1e-3);
        assert!(!s.busy(4000));
    }

    #[test]
    fn a_spring_set_to_a_value_rests_there() {
        let mut s = Spring::still(0.0);
        s.to(5.0, 200.0, 0.3, 0);
        s.set(2.0);
        assert_eq!(s.at(10), 2.0);
        assert!(!s.busy(10));
    }
}


#[cfg(test)]
mod button_press_tests {
    use super::ButtonPress;

    #[test]
    fn physical_confirmation_dips_on_contact_and_stays_down_until_the_release() {
        let mut press = ButtonPress::default();
        press.begin("a", 100);
        assert!(press.held("a"));
        assert!(press.scale_for("a", 100) < 1.0);
        assert_eq!(press.scale_for("b", 100), 1.0);
        let down = press.scale_for("a", 1000);
        assert!(down < 0.94);
        assert!(!press.active(1000), "a settled hold paints no animation frames");
        press.trigger("a", 1000);
        assert!(!press.held("a"));
        assert_eq!(press.scale_for("a", 1000), down);
        assert_eq!(press.scale_for("a", 1215), 1.0);
    }

    #[test]
    fn settings_press_moves_immediately_and_rebounds_from_the_actual_depth() {
        let mut press = ButtonPress::settings();
        press.begin(1, 100);
        let contact = press.sample_for(1, 100);
        assert!(contact > 0.0);
        assert!(press.sample_for(1, 133) > contact);
        let at_release = press.sample_for(1, 166);
        assert!(at_release < 1.0, "a quick tap need not reach the final held depth");

        assert!(press.release(166));
        assert_eq!(press.sample_for(1, 166), at_release);
        let first = press.sample_for(1, 199);
        let second = press.sample_for(1, 232);
        assert!(at_release > first && first > second && second > 0.0);
        assert_eq!(press.sample_for(2, 199), 0.0);

        press.begin(1, 199);
        assert_eq!(press.sample_for(1, 199), first);
        assert!(press.sample_for(1, 232) > first);
        assert_eq!(press.sample_for(1, 287), 1.0);
        press.release(287);
        assert_eq!(press.sample_for(1, 517), 0.0);
        assert!(!press.active(517));
    }

    #[test]
    fn releasing_a_button_eases_out_of_the_held_pose_and_repress_resumes() {
        let mut press = ButtonPress::default();
        press.begin(1, 100);
        press.release(148);
        assert_eq!(press.sample_for(1, 148), 1.0);
        assert!(press.sample_for(1, 164) > 0.94, "no first-frame jump");
        let moving = press.sample_for(1, 220);
        assert!(moving > 0.5 && moving < 0.9);
        assert!(press.sample_for(1, 280) > 0.0, "still easing past the old cutoff");
        press.begin(1, 220);
        assert_eq!(press.sample_for(1, 220), moving);
        assert!(press.sample_for(1, 236) > moving);
    }

    #[test]
    fn press_is_local_to_one_target_and_recovers_after_wrapping_time() {
        let mut press = ButtonPress::default();
        let start = u32::MAX - 20;
        press.trigger(1, start);
        assert!(press.active(start));
        assert!(press.scale_for(1, start.wrapping_add(24)) < 1.0);
        assert_eq!(press.scale_for(2, start.wrapping_add(24)), 1.0);
        assert!((press.scale_for(1, start.wrapping_add(48)) - 0.935).abs() < 0.001);
        assert!(press.scale_for(1, start.wrapping_add(114)) > 0.935);
        assert_eq!(press.scale_for(1, start.wrapping_add(180)), 1.0);
        assert!(!press.active(start.wrapping_add(180)));
        press.clear();
        assert!(!press.active(start));
    }
}

/// Short opacity-only animations for optional ink. No input or layout waits
/// on these. A replacement fades through transparent, so glyphs never overlap.
pub(crate) const INK_FADE_MS: f32 = 165.0;

pub(crate) struct InkFade<T> {
    before: Option<T>,
    target: Option<T>,
    from_alpha: f32,
    start_alpha: f32,
    phase: Anim,
}

impl<T: Clone + PartialEq> InkFade<T> {
    pub(crate) fn steady(target: Option<T>) -> Self {
        Self { before: None, target, from_alpha: 0.0, start_alpha: 1.0, phase: Anim::still(1.0) }
    }

    pub(crate) fn seen(&self, now: u32) -> (Option<&T>, f32) {
        let x = self.phase.at(now);
        if x < 0.5 {
            (self.before.as_ref(), self.from_alpha * (1.0 - 2.0 * x))
        } else {
            (self.target.as_ref(), self.start_alpha + (1.0 - self.start_alpha) * (2.0 * x - 1.0))
        }
    }

    pub(crate) fn update(&mut self, target: Option<&T>, ms: f32, now: u32) {
        if ms <= 0.0 {
            if self.busy(now) || self.target.as_ref() != target {
                *self = Self::steady(target.cloned());
            }
        } else if self.target.as_ref() != target {
            let (shown, alpha) = self.seen(now);
            if self.phase.at(now) < 0.5 && shown != target && target.is_some() {
                self.target = target.cloned();
                return;
            }
            let retained = shown == target;
            let (start, time) = if retained || shown.is_none() { (0.5, ms) }
                else if target.is_none() { (0.0, 2.0 * ms) } else { (0.0, ms) };
            self.before = if start < 0.5 { shown.cloned() } else { None };
            self.from_alpha = alpha;
            self.start_alpha = if retained { alpha } else { 0.0 };
            self.target = target.cloned();
            self.phase = Anim::still(start);
            // A disappearance has no incoming half to paint.
            if self.target.is_none() && !retained {
                self.phase.go(0.5, time * 0.5, &EASE_VEIL, now);
            } else {
                self.phase.go(1.0, time, &EASE_VEIL, now);
            }
        }
    }

    pub(crate) fn busy(&self, now: u32) -> bool { self.phase.busy(now) }
}

/// The identity is a tile/row key, not the slot it occupies. Keep animation
/// history long enough for scroll reversals; stale/offscreen entries expire.
pub(crate) struct InkFades<K, T> {
    entries: std::collections::HashMap<K, (InkFade<T>, u32)>,
    sweep: u32,
    last_frame: u32,
    active: Option<u32>,
}

impl<K, T> Default for InkFades<K, T> {
    fn default() -> Self { Self { entries: Default::default(), sweep: 0, last_frame: 0, active: None } }
}

impl<K: Eq + std::hash::Hash, T: Clone + PartialEq> InkFades<K, T> {
    pub(crate) fn get(&mut self, key: K, target: Option<&T>, ms: f32, now: u32) -> (Option<&T>, f32) {
        if now.wrapping_sub(self.sweep) >= 16_000 {
            self.sweep = now;
            let last_frame = self.last_frame;
            self.entries.retain(|_, (_, at)| *at == last_frame || now.wrapping_sub(*at) < 16_000);
        }
        self.last_frame = now;
        let (fade, last_seen) = self.entries.entry(key).or_insert_with(|| (InkFade::steady(target.cloned()), now));
        *last_seen = now;
        fade.update(target, ms, now);
        if fade.busy(now) {
            let left = fade.phase.remaining_ms(now);
            if !self.active.is_some_and(|end| (end.wrapping_sub(now) as i32) >= left as i32) {
                self.active = Some(now.wrapping_add(left));
            }
        }
        fade.seen(now)
    }

    pub(crate) fn busy(&self, now: u32) -> bool {
        self.active.is_some_and(|end| (end.wrapping_sub(now) as i32) > 0)
    }
}

impl<K: Eq + std::hash::Hash> InkFades<K, ()> {
    pub(crate) fn opacity(&mut self, key: K, show: bool, ms: f32, now: u32) -> f32 {
        let (ink, alpha) = self.get(key, show.then_some(&()), ms, now);
        if ink.is_some() { alpha } else { 0.0 }
    }
}

#[cfg(test)]
mod ink_fade_tests {
    use super::*;

    #[test]
    fn tick_fades_in_and_out_and_survives_a_rapid_reversal() {
        let mut fades = InkFades::default();
        assert_eq!(fades.opacity(5, false, INK_FADE_MS, 1), 0.0);
        assert_eq!(fades.opacity(5, true, INK_FADE_MS, 100), 0.0);
        let mid = fades.opacity(5, true, INK_FADE_MS, 160);
        assert!(mid > 0.0 && mid < 1.0);
        assert_eq!(fades.opacity(5, false, INK_FADE_MS, 160), mid);
        assert!(fades.busy(160));
        let darker = fades.opacity(5, false, INK_FADE_MS, 214);
        assert!(darker > 0.0 && darker < mid);
        assert_eq!(fades.opacity(5, true, INK_FADE_MS, 214), darker);
        assert_eq!(fades.opacity(5, true, INK_FADE_MS, 400), 1.0);
        assert!(!fades.busy(400));
    }

    #[test]
    fn an_idle_screen_still_animates_the_first_change() {
        let mut fades = InkFades::default();
        assert_eq!(fades.opacity(1, true, INK_FADE_MS, 100), 1.0);
        assert_eq!(fades.opacity(2, true, INK_FADE_MS, 100), 1.0);
        assert_eq!(fades.opacity(1, false, INK_FADE_MS, 90_000), 1.0);
        assert_eq!(fades.opacity(2, false, INK_FADE_MS, 90_000), 1.0);
        assert_eq!(fades.opacity(1, false, INK_FADE_MS, 90_165), 0.0);
    }

    #[test]
    fn replacement_never_paints_two_values_and_reduce_motion_snaps() {
        let mut fade = InkFade::steady(Some("old"));
        fade.update(Some(&"mid"), INK_FADE_MS, 100);
        assert_eq!(fade.seen(100), (Some(&"old"), 1.0));
        fade.update(Some(&"final"), INK_FADE_MS, 110);
        assert_eq!(fade.seen(290), (Some(&"final"), 1.0));
        fade.update(None, 0.0, 291);
        assert_eq!(fade.seen(291).0, None);
        assert!(!fade.busy(291));
    }
}
