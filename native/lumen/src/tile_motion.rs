use crate::anim::Spring;
use crate::look::Look;

pub(crate) const APP_TILE_FOCUS_SCALE: f32 = 1.20;

// The geometric lift is shared by Home and Settings grids. Tilt, lighting
// direction and axis stretch intentionally stay out of this helper.
pub(crate) fn set_tile_lift(lift: &mut Spring, want: f32, (ms, bounce): (f32, f32), reduce_motion: bool, directional_departure: bool, now: u32) {
    if lift.target() == want && !directional_departure { return; }
    let returning = want <= 0.0 && !directional_departure;
    let duration = if reduce_motion { 1.0 } else if returning { ms * 0.7 } else { ms };
    let overshoot = if returning { 0.0 } else { bounce };
    lift.to(want, duration, overshoot, now);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Axis {
    Across,
    Down,
}

#[derive(Clone, Copy, Debug)]
pub struct TileMotion {
    pub lift: Spring,
    stretch: Spring,
    axis: Axis,
    toward: f32,
}

impl TileMotion {
    pub fn still(lift: f32) -> TileMotion {
        TileMotion { lift: Spring::still(lift), stretch: Spring::still(0.0), axis: Axis::Across, toward: 1.0 }
    }

    pub fn busy(&self, now: u32) -> bool {
        self.lift.busy(now) || self.stretch.busy(now)
    }

    pub fn resting(&self, now: u32) -> bool {
        !self.stretch.busy(now)
    }

    pub fn lift_to(&mut self, want: f32, look: &Look, reduce_motion: bool, now: u32) {
        set_tile_lift(&mut self.lift, want, (look.row_lift_ms, look.row_lift_bounce), reduce_motion, false, now);
    }

    #[cfg(test)]
    fn snap_focus(&mut self, focus: f32) {
        self.lift.set(focus);
        self.stretch.set(0.0);
    }

    pub fn arrived(&mut self, axis: Axis, toward: f32, look: &Look, now: u32) {
        self.axis = axis;
        self.toward = toward;
        self.stretch.kick(look.row_stretch, look.row_stretch_ms, 0.3, now);
    }

    pub fn hit_the_end(&mut self, axis: Axis, toward: f32, look: &Look, now: u32) {
        self.axis = axis;
        self.toward = -toward;
        self.stretch.kick(-look.row_stretch * 0.8, look.row_stretch_ms, 0.35, now);
    }

    pub fn shape(&self, (x, y, w, h): (f32, f32, f32, f32), now: u32) -> (f32, f32, f32, f32) {
        let st = self.stretch.at(now);
        let (along, side) = (1.0 + st, 1.0 - st * 0.55);
        let (sx, sy) = match self.axis {
            Axis::Across => (along, side),
            Axis::Down => (side, along),
        };
        let (nw, nh) = (w * sx, h * sy);
        let anchored = |at: f32, size: f32, new: f32| if self.toward > 0.0 { at + size - new } else { at };
        let centred = |at: f32, size: f32, new: f32| at + (size - new) / 2.0;
        match self.axis {
            Axis::Across => (anchored(x, w, nw), centred(y, h, nh), nw, nh),
            Axis::Down => (centred(x, w, nw), anchored(y, h, nh), nw, nh),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOX: (f32, f32, f32, f32) = (100.0, 50.0, 240.0, 144.0);

    #[test]
    fn a_tile_focus_lands_on_stretches_back_toward_where_focus_came_from_then_settles() {
        let look = Look::defaults();
        let mut tile = TileMotion::still(1.0);
        tile.arrived(Axis::Across, 1.0, &look, 0);
        let (x, _, w, _) = tile.shape(BOX, 60);
        assert!(w > BOX.2 + 5.0, "it is wider while it stretches");
        assert!((x + w - (BOX.0 + BOX.2)).abs() < 0.01 && x < BOX.0, "moving right, it keeps its right edge and reaches left");
        assert!(tile.busy(60));
        let settled = tile.shape(BOX, 5000);
        assert!((settled.2 - BOX.2).abs() < 0.1 && (settled.3 - BOX.3).abs() < 0.1);
        assert!(!tile.busy(5000));
    }

    #[test]
    fn moving_down_the_grid_stretches_the_tile_up() {
        let look = Look::defaults();
        let mut tile = TileMotion::still(1.0);
        tile.arrived(Axis::Down, 1.0, &look, 0);
        let (_, y, _, h) = tile.shape(BOX, 60);
        assert!(h > BOX.3 && y < BOX.1 && (y + h - (BOX.1 + BOX.3)).abs() < 0.01);
    }

    #[test]
    fn snapping_focus_cancels_arrival_motion() {
        let look = Look::defaults();
        let mut tile = TileMotion::still(0.0);
        tile.lift_to(1.0, &look, false, 0);
        tile.arrived(Axis::Across, 1.0, &look, 0);
        tile.snap_focus(1.0);
        assert_eq!(tile.lift.at(25), 1.0);
        assert_eq!(tile.shape(BOX, 25), BOX);
        assert!(!tile.busy(25));
    }
}
