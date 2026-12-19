// Pointer regions come from the frame actually drawn, not from keyboard focus.
pub struct Hits<T>(Vec<Hit<T>>);

struct Hit<T> {
    target: T,
    bounds: [f32; 4],
    rotated: Option<RotatedHit>,
}

struct RotatedHit {
    rect: [f32; 4],
    radius: f32,
    sin: f32,
    cos: f32,
}

impl<T: Copy> Hits<T> {
    pub fn new() -> Self {
        Self(Vec::new())
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn add(&mut self, target: T, [x, y, w, h]: [f32; 4], clip_y: Option<[f32; 2]>) {
        self.push(target, [x, y, x + w, y + h], clip_y, None);
    }

    pub(crate) fn add_rotated_rounded(&mut self, target: T, rect: [f32; 4], radius: f32, angle: f32, clip_y: Option<[f32; 2]>) {
        let [x, y, w, h] = rect;
        if w <= 0.0 || h <= 0.0 { return; }
        let (sin, cos) = angle.sin_cos();
        let (cx, cy) = (x + w * 0.5, y + h * 0.5);
        let (hw, hh) = (w * 0.5, h * 0.5);
        let rx = hw * cos.abs() + hh * sin.abs();
        let ry = hw * sin.abs() + hh * cos.abs();
        self.push(target, [cx - rx, cy - ry, cx + rx, cy + ry], clip_y,
            Some(RotatedHit { rect, radius, sin, cos }));
    }

    fn push(&mut self, target: T, [l, t, r, b]: [f32; 4], clip_y: Option<[f32; 2]>, rotated: Option<RotatedHit>) {
        let [clip_top, clip_bottom] = clip_y.unwrap_or([f32::NEG_INFINITY, f32::INFINITY]);
        let (top, bottom) = (t.max(clip_top), b.min(clip_bottom));
        if l < r && top < bottom {
            self.0.push(Hit { target, bounds: [l, top, r, bottom], rotated });
        }
    }

    pub fn at(&self, x: f32, y: f32) -> Option<T> {
        self.0.iter().rev().find_map(|hit| {
            let [l, t, r, b] = hit.bounds;
            if !(x >= l && x < r && y >= t && y < b) { return None; }
            if let Some(rotated) = &hit.rotated {
                let [l, t, w, h] = rotated.rect;
                let (cx, cy) = (l + w * 0.5, t + h * 0.5);
                let (dx, dy) = (x - cx, y - cy);
                let qx = cx + rotated.cos * dx + rotated.sin * dy;
                let qy = cy - rotated.sin * dx + rotated.cos * dy;
                if !within_rounded(qx, qy, rotated.rect, rotated.radius) { return None; }
            }
            Some(hit.target)
        })
    }
}

/// Covers the visible controls and the gaps within their enclosing panel.
#[derive(Default)]
pub(crate) struct Bounds(Option<[f32; 4]>);

impl Bounds {
    pub fn add(&mut self, [x, y, w, h]: [f32; 4]) {
        if w > 0.0 && h > 0.0 {
            self.0 = Some(match self.0 {
                Some([l, t, r, b]) => [l.min(x), t.min(y), r.max(x + w), b.max(y + h)],
                None => [x, y, x + w, y + h],
            });
        }
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        self.0.is_some_and(|[l, t, r, b]| (l..r).contains(&x) && (t..b).contains(&y))
    }

    pub fn is_outside(&self, x: f32, y: f32) -> bool {
        self.0.is_some_and(|[l, t, r, b]| x < l || x >= r || y < t || y >= b)
    }
}

pub(crate) fn within_rounded(x: f32, y: f32, [left, top, w, h]: [f32; 4], radius: f32) -> bool {
    if x < left || y < top || x >= left + w || y >= top + h {
        return false;
    }
    let r = radius.min(w / 2.0).min(h / 2.0);
    let dx = ((x - left - w / 2.0).abs() - (w / 2.0 - r)).max(0.0);
    let dy = ((y - top - h / 2.0).abs() - (h / 2.0 - r)).max(0.0);
    dx * dx + dy * dy <= r * r
}

#[cfg(test)]
mod rotated_hit_tests {
    use super::*;

    #[test]
    fn rotated_hit_matches_the_rounded_face_and_screen_clip() {
        let (cx, cy) = (160.0, 130.0);
        let (sin, cos) = 0.15_f32.sin_cos();
        let world = |x: f32, y: f32| (cx + cos * x - sin * y, cy + sin * x + cos * y);
        let mut hits = Hits::new();
        hits.add_rotated_rounded(7, [100.0, 100.0, 120.0, 60.0], 12.0, 0.15, Some([111.0, 170.0]));
        for (x, y, expect) in [(59.9, 0.0, Some(7)), (60.1, 0.0, None), (57.0, 28.5, None), (0.0, -24.0, None)] {
            let (px, py) = world(x, y);
            assert_eq!(hits.at(px, py), expect);
        }
    }
}

/// CSS-equivalent X/Y rotations, packed as cos(X), cos(Y), sin(X), sin(Y).
/// The renderer uses all zeros as the no-tilt sentinel.
pub fn tile_tilt(x: f32, y: f32, [l, t, w, h]: [f32; 4]) -> [f32; 4] {
    if w <= 0.0 || h <= 0.0 || x < l || y < t || x >= l + w || y >= t + h {
        return [0.0; 4];
    }
    let (rx, ry) = (-((y - t) / h - 0.5) * 10.0, ((x - l) / w - 0.5) * 12.0);
    if rx == 0.0 && ry == 0.0 {
        return [0.0; 4];
    }
    let (sx, cx) = rx.to_radians().sin_cos();
    let (sy, cy) = ry.to_radians().sin_cos();
    [cx, cy, sx, sy]
}

// Same cursor path as the PlxNative player: LG's visibility extension on
// supported firmware, or a transparent SDL cursor on older SDL. In particular,
// SDL_ShowCursor(SDL_DISABLE) can stop Magic Remote motion on older sets.
#[cfg(feature = "webos")]
pub(crate) mod saver_cursor {
    use std::cell::RefCell;
    use std::ffi::{c_char, c_int, c_void, CStr};
    use std::ptr::null_mut;

    type Visibility = unsafe extern "C" fn(c_int) -> c_int;
    type Get = unsafe extern "C" fn() -> *mut c_void;
    type Set = unsafe extern "C" fn(*mut c_void);
    type Create = unsafe extern "C" fn(*const u8, *const u8, c_int, c_int, c_int, c_int) -> *mut c_void;

    #[link(name = "dl")]
    extern "C" {
        fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    }

    enum Door {
        Lg(Visibility),
        Sdl { set: Set, get: Get, default: Get, blank: *mut c_void, saved: *mut c_void },
        None,
    }

    thread_local! {
        static CURSOR: RefCell<Option<Door>> = const { RefCell::new(None) };
    }

    unsafe fn symbol(name: &CStr) -> Option<*mut c_void> {
        // RTLD_DEFAULT searches the already-loaded system SDL, without a
        // mandatory symbol import that would break on pre-webOS-4 firmware.
        let ptr = dlsym(null_mut(), name.as_ptr());
        (!ptr.is_null()).then_some(ptr)
    }

    impl Door {
        fn open() -> Self {
            // Only called from the SDL thread, after video initialization.
            unsafe {
                use std::mem::transmute;
                if let Some(f) = symbol(c"SDL_webOSCursorVisibility") {
                    return Self::Lg(transmute::<*mut c_void, Visibility>(f));
                }
                let (Some(set), Some(get), Some(default), Some(create)) = (
                    symbol(c"SDL_SetCursor"),
                    symbol(c"SDL_GetCursor"),
                    symbol(c"SDL_GetDefaultCursor"),
                    symbol(c"SDL_CreateCursor"),
                ) else { return Self::None };
                let create = transmute::<*mut c_void, Create>(create);
                let empty = [0u8];
                let blank = create(empty.as_ptr(), empty.as_ptr(), 8, 1, 0, 0);
                if blank.is_null() {
                    return Self::None;
                }
                Self::Sdl {
                    set: transmute::<*mut c_void, Set>(set),
                    get: transmute::<*mut c_void, Get>(get),
                    default: transmute::<*mut c_void, Get>(default),
                    blank,
                    saved: null_mut(),
                }
            }
        }
    }

    pub(crate) fn hide() {
        CURSOR.with(|door| unsafe {
            match door.borrow_mut().get_or_insert_with(Door::open) {
                Door::Lg(visible) => { visible(0); }
                Door::Sdl { set, get, default, blank, saved } => {
                    let current = get();
                    if current != *blank {
                        *saved = if current.is_null() { default() } else { current };
                        if !saved.is_null() {
                            set(*blank);
                        }
                    }
                }
                Door::None => {}
            }
        });
    }

    pub(crate) fn restore_after_motion() {
        // LG already restores its own pointer on movement; only undo Lumen's
        // transparent-cursor substitution on older firmware.
        CURSOR.with(|door| unsafe {
            if let Some(Door::Sdl { set, blank, get, saved, .. }) = door.borrow_mut().as_mut() {
                let previous = std::mem::replace(saved, null_mut());
                if !previous.is_null() && get() == *blank {
                    set(previous);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{tile_tilt, Hits};

    #[test]
    fn tilts_toward_the_pointer_only_within_the_tile() {
        let rect = [100.0, 40.0, 240.0, 144.0];
        assert_eq!(tile_tilt(220.0, 112.0, rect), [0.0; 4]);
        assert_eq!(tile_tilt(341.0, 110.0, rect), [0.0; 4]);
        let top_right = tile_tilt(327.0, 43.0, rect);
        let bottom_left = tile_tilt(113.0, 181.0, rect);
        assert!(top_right[2] > 0.0 && top_right[3] > 0.0);
        assert!(bottom_left[2] < 0.0 && bottom_left[3] < 0.0);
        let edge = tile_tilt(100.0, 40.0, rect);
        assert!((edge[2].asin().to_degrees() - 5.0).abs() < 0.001);
        assert!((edge[3].asin().to_degrees() + 6.0).abs() < 0.001);
    }

    #[test]
    fn clips_offscreen_rows_and_returns_topmost_drawn_control() {
        let mut hits = Hits::new();
        hits.add(1, [0.0, 10.0, 50.0, 50.0], Some([20.0, 40.0]));
        hits.add(2, [20.0, 25.0, 20.0, 10.0], None);
        assert_eq!(hits.at(25.0, 28.0), Some(2));
        assert_eq!(hits.at(25.0, 38.0), Some(1));
        assert_eq!(hits.at(25.0, 40.0), None);
        assert_eq!(hits.at(25.0, 19.0), None);
    }
}

/// A carried tile is the pointer. After pickup or an arrow, anchor the first
/// real sample (which can be a pointer re-entry) and require deliberate motion.
#[derive(Default)]
pub(crate) struct ReorderDrag {
    probe: Option<[f32; 2]>,
    carried: Option<([f32; 2], [f32; 2])>, // last pointer sample, painted centre
    settling: Option<(u64, [crate::anim::Anim; 2])>,
}

impl ReorderDrag {
    const START: f32 = 20.0;

    pub(crate) fn sample(&mut self, raw: [f32; 2], centre: [f32; 2], [l, t, r, b]: [f32; 4]) -> Option<[f32; 2]> {
        let (last, from) = if let Some(active) = self.carried {
            active
        } else {
            let Some(anchor) = self.probe else {
                self.probe = Some(raw);
                return None;
            };
            let distance = (raw[0] - anchor[0]).hypot(raw[1] - anchor[1]);
            if distance <= Self::START { return None; }
            // Consume the dead zone without a 20 px jump at takeover.
            let k = Self::START / distance;
            ([anchor[0] + (raw[0] - anchor[0]) * k, anchor[1] + (raw[1] - anchor[1]) * k], centre)
        };
        let target = [(from[0] + raw[0] - last[0]).clamp(l, r),
                      (from[1] + raw[1] - last[1]).clamp(t, b)];
        self.carried = Some((raw, target));
        self.settling = None;
        Some(target)
    }

    pub(crate) fn active(&self) -> bool { self.carried.is_some() }

    pub(crate) fn busy(&self, now: u32) -> bool {
        self.settling.as_ref().is_some_and(|(_, anim)| anim.iter().any(|a| a.busy(now)))
    }

    pub(crate) fn centre(&self, tile: u64, base: [f32; 2], picked: bool, now: u32) -> [f32; 2] {
        if let Some((_, centre)) = self.carried.filter(|_| picked) { return centre; }
        self.settling.as_ref().filter(|(id, _)| *id == tile).map_or(base, |(_, a)| {
            [base[0] + a[0].at(now), base[1] + a[1].at(now)]
        })
    }

    pub(crate) fn handoff(&mut self, tile: u64, base: [f32; 2], ms: f32, now: u32) {
        self.probe = None;
        if let Some((_, centre)) = self.carried.take() {
            self.settling = (ms > 0.0).then(|| [0, 1].map(|i| {
                let mut a = crate::anim::Anim::still(centre[i] - base[i]);
                a.go(0.0, ms, &crate::anim::EASE_SCROLL, now);
                a
            })).map(|a| (tile, a));
        }
    }
}

/// Move the preview only after the carried centre has actually entered a
/// destination; a gap, an offscreen row or a sliver of a tile is not a slot.
pub(crate) fn reorder_slot([x, y]: [f32; 2], [l, t, w, h]: [f32; 4], [top, bottom]: [f32; 2]) -> bool {
    let (cx, cy) = (l + w * 0.5, t + h * 0.5);
    (cy - 0.25 * h >= top) && (cy + 0.25 * h <= bottom)
        && (x - cx).abs() <= w * 0.40 && (y - cy).abs() <= h * 0.36
}

pub(crate) fn draw_reorder_slot(d: &crate::draw::Draw, [x, y, w, h]: [f32; 4], radius: f32, alpha: f32) {
    d.fill(x, y, w, h, radius, [1.0, 1.0, 1.0, 0.42 * alpha]);
    d.fill(x + 3.0, y + 3.0, w - 6.0, h - 6.0, radius - 3.0, [0.08, 0.08, 0.08, 0.68 * alpha]);
}

/// Substitute a transparent SDL cursor without disabling pointer events.
/// SDL_ShowCursor(DISABLE) can stop Magic Remote motion on webOS.
pub(crate) struct ReorderCursor {
    blank: *mut std::ffi::c_void,
    saved: *mut std::ffi::c_void,
}

impl Default for ReorderCursor {
    fn default() -> Self { Self { blank: std::ptr::null_mut(), saved: std::ptr::null_mut() } }
}

impl ReorderCursor {
    pub(crate) fn sync(&mut self, carrying: bool, restore: bool) {
        use crate::ffi::*;
        unsafe {
            if carrying {
                if self.blank.is_null() {
                    let empty = [0u8];
                    self.blank = SDL_CreateCursor(empty.as_ptr(), empty.as_ptr(), 8, 1, 0, 0);
                }
                if self.blank.is_null() { return; }
                let current = SDL_GetCursor();
                if current != self.blank {
                    if self.saved.is_null() {
                        self.saved = if current.is_null() { SDL_GetDefaultCursor() } else { current };
                    }
                    SDL_SetCursor(self.blank);
                }
            } else if restore && !self.saved.is_null() {
                if SDL_GetCursor() == self.blank { SDL_SetCursor(self.saved); }
                self.saved = std::ptr::null_mut();
            }
        }
    }
}

impl Drop for ReorderCursor {
    fn drop(&mut self) {
        self.sync(false, true);
        if !self.blank.is_null() { unsafe { crate::ffi::SDL_FreeCursor(self.blank); } }
    }
}

#[cfg(test)]
mod reorder_drag_tests {
    use super::*;

    #[test]
    fn drag_needs_fresh_motion_and_hands_off_from_the_painted_position() {
        let mut drag = ReorderDrag::default();
        let screen = [0.0, 0.0, 1920.0, 1080.0];
        let centre = [500.0, 400.0];
        assert_eq!(drag.sample([100.0, 100.0], centre, screen), None);
        assert_eq!(drag.sample([119.0, 100.0], centre, screen), None);
        assert_eq!(drag.sample([150.0, 100.0], centre, screen), Some([530.0, 400.0]));
        assert_eq!(drag.centre(8, centre, true, 100), [530.0, 400.0]);
        drag.handoff(8, centre, 190.0, 100);
        assert!(!drag.active());
        assert_eq!(drag.centre(8, centre, true, 100), [530.0, 400.0]);
        assert_eq!(drag.centre(8, centre, false, 290), centre);
        assert_eq!(drag.centre(9, centre, false, 100), centre);
        assert_eq!(drag.sample([1600.0, 700.0], centre, screen), None);
        assert_eq!(drag.sample([1610.0, 700.0], centre, screen), None);
        assert_eq!(drag.sample([1630.0, 700.0], centre, screen), Some([510.0, 400.0]));
    }

    #[test]
    fn slots_require_a_visible_face_and_a_deliberate_crossing() {
        let rect = [200.0, 120.0, 240.0, 144.0];
        assert!(reorder_slot([320.0, 192.0], rect, [100.0, 400.0]));
        assert!(!reorder_slot([207.0, 192.0], rect, [100.0, 400.0]));
        assert!(!reorder_slot([320.0, 192.0], rect, [190.0, 400.0]));
    }
}
