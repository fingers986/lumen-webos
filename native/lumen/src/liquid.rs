use crate::anim::Spring;
use crate::look::Look;
use std::f32::consts::FRAC_PI_2;

pub const DOWN: f32 = FRAC_PI_2;
pub const UP: f32 = -FRAC_PI_2;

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
    use super::*;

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
