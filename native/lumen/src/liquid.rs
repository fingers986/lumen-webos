use crate::anim::Spring;
use crate::look::Look;
use std::f32::consts::FRAC_PI_2;

pub const DOWN: f32 = FRAC_PI_2;
pub const UP: f32 = -FRAC_PI_2;

pub(crate) const FOCUS_HEIGHT_PX: f32 = 2.16;
const BAR_FOCUS_WIDTH_PX: f32 = 12.42;

/// Keep press geometry independent of focus, layout, and the pointer hit box.
#[derive(Clone, Copy)]
pub(crate) enum PressShape {
    Bar,
    Circle,
}

impl PressShape {
    pub(crate) fn for_button(w: f32, h: f32) -> Self {
        if w >= 1.4 * h { Self::Bar } else { Self::Circle }
    }

    /// Equal design-pixel outsets around the resting centre. A round or
    /// compact control uses the same increment on both axes; every control
    /// shares the vertical increment, regardless of its width or shape.
    pub(crate) fn focus_axes(self, w: f32, h: f32, lift: f32) -> (f32, f32) {
        let lift = lift.max(0.0);
        let dx = match self { Self::Bar => BAR_FOCUS_WIDTH_PX, Self::Circle => FOCUS_HEIGHT_PX };
        let axis = |size: f32, delta: f32| if size > 0.0 { 1.0 + delta * lift / size } else { 1.0 };
        (axis(w, dx), axis(h, FOCUS_HEIGHT_PX))
    }

    /// Pointer geometry follows focus, but not the brief press squash.
    pub(crate) fn focus_rect(self, cx: f32, cy: f32, w: f32, h: f32, lift: f32) -> [f32; 4] {
        let (sx, sy) = self.focus_axes(w, h, lift);
        let (w, h) = (w * sx, h * sy);
        [cx - w / 2.0, cy - h / 2.0, w, h]
    }

    /// Uniform foreground scale from focus only. Never pass the squash axes:
    /// press/release changes the plate, not its text or icon geometry.
    pub(crate) fn focus_ink_scale(focus_x: f32, focus_y: f32) -> f32 {
        (focus_x * focus_y).sqrt()
    }

    pub(crate) fn axes(self, depth: f32) -> (f32, f32) {
        let p = depth.clamp(-0.015, 0.065);
        match self {
            Self::Bar => (1.0 + p * 0.25, 1.0 - p),
            Self::Circle => (1.0 - p, 1.0 - p),
        }
    }
}

/// Paint-only focus state for a moving group of buttons. Navigation and hit
/// rectangles remain owned by the screen, and old springs die off naturally.
pub(crate) struct FocusSet<T>(Vec<(T, Spring)>);

impl<T> Default for FocusSet<T> {
    fn default() -> Self { Self(Vec::new()) }
}

impl<T: Copy + PartialEq> FocusSet<T> {
    pub(crate) fn select(&mut self, selected: Option<T>, look: &Look, reduced: bool, now: u32) {
        if reduced {
            self.0.clear();
            self.0.extend(selected.map(|key| (key, Spring::still(1.0))));
            return;
        }
        let timing = (look.row_lift_ms, look.row_lift_bounce);
        if let Some(key) = selected.filter(|&key| !self.0.iter().any(|(k, _)| *k == key)) {
            self.0.push((key, Spring::still(0.0)));
        }
        for (key, lift) in &mut self.0 {
            focus_row(lift, f32::from(Some(*key) == selected), timing, now);
        }
        self.0.retain(|(_, lift)| lift.target() > 0.0 || lift.busy(now));
    }

    pub(crate) fn at(&self, key: T, now: u32) -> f32 {
        self.0.iter().find(|(k, _)| *k == key).map_or(0.0, |(_, lift)| lift.at(now))
    }

    pub(crate) fn busy(&self, now: u32) -> bool {
        self.0.iter().any(|(_, lift)| lift.busy(now))
    }
}

pub(crate) fn focus_row(lift: &mut Spring, wanted: f32, (ms, bounce): (f32, f32), now: u32) {
    if lift.target() != wanted {
        lift.to(wanted, if wanted > 0.0 { ms } else { ms * 0.7 }, if wanted > 0.0 { bounce } else { 0.0 }, now);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Bead {
    pub lift: Spring,
    pub press: Spring,
}

impl Bead {
    pub fn still(lift: f32) -> Bead {
        Bead { lift: Spring::still(lift), press: Spring::still(0.0) }
    }

    pub fn busy(&self, now: u32) -> bool {
        self.lift.busy(now) || self.press.busy(now)
    }

    pub fn press(&mut self, depth: f32, look: &Look, now: u32) {
        self.press.kick(depth, look.row_press_ms, look.row_press_bounce, now);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn focus_outsets_match_for_equal_heights_and_keep_the_resting_centre() {
        for lift in [0.0, 0.5, 1.0, 1.12] {
            for h in [32.0, 58.0, 64.0, 72.0, 90.0] {
                let (cx, cy) = (1730.0, 120.0);
                for (shape, w, delta) in [
                    (PressShape::Bar, 74.0, BAR_FOCUS_WIDTH_PX),
                    (PressShape::Bar, 885.0, BAR_FOCUS_WIDTH_PX),
                    (PressShape::Circle, h, FOCUS_HEIGHT_PX),
                    (PressShape::Circle, h + 8.0, FOCUS_HEIGHT_PX),
                ] {
                    let [x, y, fw, fh] = shape.focus_rect(cx, cy, w, h, lift);
                    assert!((fw - w - delta * lift).abs() < 0.001);
                    assert!((fh - h - FOCUS_HEIGHT_PX * lift).abs() < 0.001);
                    assert!((x + fw / 2.0 - cx).abs() < 0.001);
                    assert!((y + fh / 2.0 - cy).abs() < 0.001);
                }
            }
        }
    }

    use super::*;

    #[test]
    fn bars_compress_gently_while_circles_stay_round() {
        let depth = Look::defaults().row_press_depth;
        let (x, y) = PressShape::Bar.axes(depth);
        assert!((x - 1.0125).abs() < 0.0001);
        assert!((y - 0.95).abs() < 0.0001);
        assert_eq!(PressShape::Circle.axes(depth), (y, y));
        assert_eq!(PressShape::Circle.axes(0.0), (1.0, 1.0));
        assert_eq!(PressShape::Bar.axes(1.0), PressShape::Bar.axes(0.065));
    }

    #[test]
    fn focus_moves_to_the_new_button_and_leaves_the_other_geometry_alone() {
        let look = Look::defaults();
        let mut group = FocusSet::default();
        group.select(Some(1), &look, true, 0);
        group.select(Some(2), &look, false, 100);
        assert_eq!(group.at(1, 100), 1.0);
        assert_eq!(group.at(2, 100), 0.0);
        assert!(group.at(1, 200) < 1.0 && group.at(2, 200) > 0.0);
        assert_eq!(group.at(3, 200), 0.0);
        group.select(Some(3), &look, true, 201);
        assert_eq!(group.at(3, 201), 1.0);
        assert_eq!(group.at(1, 201), 0.0);
        assert!(!group.busy(201));
        let (wide, short) = PressShape::for_button(200.0, 60.0).axes(look.row_press_depth);
        assert!(wide > 1.0 && short < 1.0);
        let (x, y) = PressShape::for_button(60.0, 60.0).axes(look.row_press_depth);
        assert_eq!(x, y);
    }

    #[test]
    fn the_press_effect_is_still_available_for_controls_inside_the_panel() {
        let look = Look::defaults();
        let mut bead = Bead::still(1.0);
        bead.press(look.row_press_depth, &look, 0);
        assert!(bead.press.at(50) > 0.0);
        assert_eq!(bead.lift.at(50), 1.0);
        assert!(bead.busy(50));
        assert!(!bead.busy(5000));
    }
}
