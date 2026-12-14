// Pointer regions come from the frame actually drawn, not from keyboard focus.
pub struct Hits<T>(Vec<(T, [f32; 4])>);

impl<T: Copy> Hits<T> {
    pub fn new() -> Self {
        Self(Vec::new())
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn add(&mut self, target: T, [x, y, w, h]: [f32; 4], clip_y: Option<[f32; 2]>) {
        let [clip_top, clip_bottom] = clip_y.unwrap_or([f32::NEG_INFINITY, f32::INFINITY]);
        let (top, bottom) = (y.max(clip_top), (y + h).min(clip_bottom));
        if w > 0.0 && top < bottom {
            self.0.push((target, [x, top, x + w, bottom]));
        }
    }

    pub fn at(&self, x: f32, y: f32) -> Option<T> {
        self.0.iter().rev().find_map(|&(target, [l, t, r, b])| {
            (x >= l && x < r && y >= t && y < b).then_some(target)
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
