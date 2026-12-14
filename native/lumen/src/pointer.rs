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

#[cfg(test)]
mod tests {
    use super::Hits;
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
