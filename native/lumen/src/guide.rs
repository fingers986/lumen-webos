use crate::liquid::{focus_row, FocusSet, PressShape};
use crate::anim::{Anim, ButtonPress, InkFades, INK_FADE_MS, Spring, EASE_OUT, EASE_SCROLL};
use crate::card::{Card, GRID_CARD, GUIDE_CARD};
use crate::clock::clock_text;
use crate::draw::{Draw, Plate, Style};
use crate::ffi::*;
use crate::gfx::{DESIGN_H, DESIGN_W};
use crate::home::Key;
use crate::live::{Live, ScheduleState};
use crate::livetv::{self, Channel, Programme};
use crate::look::Look;
use crate::pointer::Hits;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

const EDGE: f32 = 125.0;
const ROWS_PREVIEW: [f32; 4] = [DESIGN_W - 64.0 - 448.0, DESIGN_H - 56.0 - 252.0, 448.0, 252.0];
const FULL_PREVIEW: [f32; 4] = [DESIGN_W - EDGE - 400.0, 150.0, 400.0, 225.0];
const ROWS_PREVIEW_CARD: Card = Card { w: 448, h: 252, radius: 24.0, logo_box: (112.0, 63.0, 224.0, 126.0), name_px: 36, name_box: (22.0, 0.0, 404.0, 252.0) };
const FULL_PREVIEW_CARD: Card = Card { w: 400, h: 225, radius: 24.0, logo_box: (100.0, 56.0, 200.0, 113.0), name_px: 34, name_box: (20.0, 0.0, 360.0, 225.0) };
const ROW_STEP: f32 = 132.0;
const ROW_H: f32 = 120.0;
const IN_VIEW: usize = 6;
const FOCUS_AT: usize = 2;
const OVER_IN_VIEW: usize = 7;
const OVER_FOCUS_AT: usize = 3;
const TYPED_MS: u32 = 2000;
const TYPED_MAX: usize = 4;
const FG_STEP: f32 = 80.0;
const FG_ROW_H: f32 = 70.0;
const FG_IN_VIEW: usize = 7;
const FG_FOCUS_AT: usize = 3;
const FG_TOP: f32 = 450.0;
const FG_LINE: f32 = EDGE + 372.0;
const HALF_HOUR: u64 = 1800;
const SPAN: u64 = 4 * HALF_HOUR;
const GRID_W: f32 = 1298.0;
const RAIL_W: f32 = 340.0;
const RAIL_ITEM: f32 = 64.0;
const RAIL_STEP: f32 = 76.0;
const SLIDE_MS: f32 = 320.0;
const OVER_ROWS_VIEW: (f32, f32, f32, f32) = (96.0, 136.0, 784.0, 930.0);
const OVER_PANEL_W: f32 = 700.0;
const OVER_FADE_W: f32 = 700.0;
const OVER_TINT: f32 = 0.65;
const OVER_FULL_TINT: f32 = 0.75;
const OVER_TINT_RGB: [f32; 3] = [8.0 / 255.0, 10.0 / 255.0, 18.0 / 255.0];

const WHITE: [f32; 3] = [1.0, 1.0, 1.0];
const FOCUS_INK: [f32; 3] = [0.067, 0.067, 0.067];
const LIST: &str = "M8.5 6.5h12M8.5 12h12M8.5 17.5h12M4 6.5h.01M4 12h.01M4 17.5h.01";
const NEXT: &str = "M4 12h15M13.5 6.5 19 12l-5.5 5.5";
const STARTED_EARLIER: &str = "M15 5.5 8.5 12l6.5 6.5";
const STARTED_EARLIER_W: f32 = 20.0;
const GRID: &str = "M4 4h6.5v6.5H4zM13.5 4H20v6.5h-6.5zM4 13.5h6.5V20H4zM13.5 13.5H20V20h-6.5z";

const ROW: Plate = Plate { h: ROW_H, radius: 30.0, fill: [1.0, 1.0, 1.0, 0.09], rim: 1.0, shadow: [0.0; 3], ring: 0.0 };
const ROW_ON: Plate = Plate { fill: [1.0, 1.0, 1.0, 0.2], ..ROW };
const ROW_FOCUS: Plate = Plate { fill: [1.0, 1.0, 1.0, 1.0], rim: 0.0, shadow: [18.0, 36.0, 0.32], ..ROW };
const CELL: Plate = Plate { h: FG_ROW_H, radius: 18.0, fill: [1.0, 1.0, 1.0, 0.09], rim: 1.0, shadow: [0.0; 3], ring: 0.0 };
const CELL_ON: Plate = Plate { fill: [1.0, 1.0, 1.0, 0.2], ..CELL };
const CELL_FOCUS: Plate = Plate { fill: [1.0, 1.0, 1.0, 1.0], rim: 0.0, shadow: [14.0, 30.0, 0.32], ..CELL };
const METER: Plate = Plate { h: 5.0, radius: 2.5, fill: [1.0, 1.0, 1.0, 0.3], rim: 0.0, shadow: [0.0; 3], ring: 0.0 };
const METER_FILL: Plate = Plate { fill: [1.0, 1.0, 1.0, 1.0], ..METER };
const METER_FOCUS: Plate = Plate { fill: [0.0, 0.0, 0.0, 0.14], ..METER };
const METER_FOCUS_FILL: Plate = Plate { fill: [FOCUS_INK[0], FOCUS_INK[1], FOCUS_INK[2], 1.0], ..METER };
const PH: Plate = Plate { h: 28.0, radius: 8.0, fill: [1.0, 1.0, 1.0, 0.07], rim: 0.0, shadow: [0.0; 3], ring: 0.0 };
const PH_FOCUS: Plate = Plate { fill: [0.0, 0.0, 0.0, 0.12], ..PH };
const RAIL_ON: Plate = Plate { h: RAIL_ITEM, radius: 32.0, fill: [1.0, 1.0, 1.0, 0.09], rim: 1.0, shadow: [0.0; 3], ring: 0.0 };
const RAIL_FOCUS: Plate = Plate { fill: [1.0, 1.0, 1.0, 1.0], rim: 0.0, ..RAIL_ON };
const TYPED: Plate = Plate { h: 84.0, radius: 42.0, fill: [1.0, 1.0, 1.0, 0.16], rim: 1.3, shadow: [12.0, 28.0, 0.3], ring: 0.0 };
const FLAG: Plate = Plate { h: 26.0, radius: 8.0, fill: [1.0, 1.0, 1.0, 0.85], rim: 0.0, shadow: [0.0; 3], ring: 2.0 };
const NOW_LINE: Plate = Plate { h: 12.0, radius: 6.0, fill: [1.0, 1.0, 1.0, 1.0], rim: 0.0, shadow: [0.0; 3], ring: 0.0 };

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum View {
    NowNext,
    Now,
    Next,
    Full,
}

const MAIN_RAIL: [(View, &str, &str); 2] = [(View::NowNext, "Now and Next", LIST), (View::Full, "Full guide", GRID)];
const OVER_RAIL: [(View, &str, &str); 3] = [(View::Now, "Now", LIST), (View::Next, "Next", NEXT), (View::Full, "Full guide", GRID)];

#[derive(Clone, PartialEq, Debug)]
pub enum Outcome {
    Stay,
    Close,
    Open(String),
    OpenAfterPress(String),
    Mode(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PointerTarget {
    Channel(usize),
    Programme { row: usize, start: u64, end: u64 },
    Preview(usize),
    SchedulePlaceholder(usize),
    Rail(usize),
    Block,
}

// A mouse release must still be over the same drawn control as the press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GuidePointerTarget {
    target: PointerTarget,
    view: View,
    channel: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PressTarget {
    Rail(View),
    Channel(u64),
    Programme(u64, u64, u64),
}

#[derive(Clone, PartialEq)]
enum GuideDetails {
    Loading,
    Missing(ScheduleState),
    Programme(livetv::Programme),
}

#[derive(Clone, PartialEq)]
struct RowReading {
    waiting: bool,
    now: Option<livetv::Programme>,
    next: Option<livetv::Programme>,
}

#[derive(Clone, Copy, PartialEq)]
enum GridReading { Loading, Empty, Scheduled }

pub struct Guide {
    over_live_tv: bool,
    view: View,
    started_full: bool,
    at: usize,
    moved: bool,
    on_rail: bool,
    rail_at: usize,
    rail: Anim,
    rail_exit: Anim,
    typed: String,
    typed_ink: InkFades<(), ()>,
    typed_display: String,
    full_detail_ink: InkFades<(), GuideDetails>,
    row_detail_ink: InkFades<(u64, bool), RowReading>,
    schedule_ink: InkFades<u64, GridReading>,
    time_left_ink: InkFades<u64, ()>,
    typed_until: u32,
    scroll: Anim,
    lift: Spring,
    lifted: usize,
    dropping: Spring,
    dropped: usize,
    win: u64,
    anchor: u64,
    wrapped: HashMap<String, (String, String)>,
    pointer_hits: Hits<PointerTarget>,
    pointer_channels: HashMap<usize, String>,
    pending_watch: Option<Arc<()>>,
    button_press: ButtonPress<PressTarget>,
    programme_lift: FocusSet<PressTarget>,
    rail_lift: FocusSet<View>,
    press_tune: Option<(String, u32)>,
    reduce_motion: bool,
    pub preview: Option<bool>,
    pub preview_loading: bool,
}

fn style(px: i32, weight: &'static str, spacing_em: f32, ink: [f32; 3]) -> Style {
    Style { px, weight, spacing_em, feature: "", ink, shadows: &[] }
}

fn channel_key(id: &str) -> u64 {
    let mut h = DefaultHasher::new();
    id.hash(&mut h);
    h.finish()
}

fn centered_press(origin: f32, extent: f32, scale: f32) -> f32 {
    origin + extent * (1.0 - scale) * 0.5
}

fn half_hour(t: u64) -> u64 {
    t - t % HALF_HOUR
}

pub fn typed_next(typed: &str, digit: usize) -> String {
    let kept = if typed.chars().count() >= TYPED_MAX { "" } else { typed };
    format!("{kept}{digit}")
}

fn window_top(count: usize, at: usize, in_view: usize, focus_at: usize) -> usize {
    at.saturating_sub(focus_at).min(count.saturating_sub(in_view))
}

fn rows_in_view(scroll: f32, in_view: usize, count: usize) -> std::ops::Range<usize> {
    let first = (scroll.floor().max(0.0) as usize).min(count);
    first.saturating_sub(1)..(first + in_view + 1).min(count)
}

fn in_window(list: &[Programme], win: u64, win_end: u64) -> Vec<&Programme> {
    list.iter().filter(|p| p.end > win && p.start < win_end).collect()
}

fn starts_in(p: &Programme, t: u64) -> String {
    let min = ((p.start as i64 - t as i64) as f64 / 60.0).ceil().max(1.0) as i64;
    match (min / 60, min % 60) {
        (0, m) => format!("in {m} min"),
        (h, 0) => format!("in {h} hr"),
        (h, m) => format!("in {h} hr {m} min"),
    }
}

fn pick(list: &[Programme], at: u64, win_end: u64) -> Option<usize> {
    list.iter().position(|p| p.start <= at && at < p.end).or_else(|| list.iter().position(|p| p.start > at && p.start < win_end))
}

impl Guide {
    pub fn new(full: bool, over_live_tv: bool, t: u64) -> Guide {
        let view = match (full, over_live_tv) {
            (true, _) => View::Full,
            (false, true) => View::Now,
            (false, false) => View::NowNext,
        };
        Guide {
            over_live_tv,
            view,
            started_full: full,
            at: 0,
            moved: false,
            on_rail: false,
            rail_at: 0,
            rail: Anim::still(0.0),
            rail_exit: Anim::still(0.0),
            typed: String::new(),
            typed_ink: InkFades::default(),
            typed_display: String::new(),
            full_detail_ink: InkFades::default(),
            row_detail_ink: InkFades::default(),
            schedule_ink: InkFades::default(),
            time_left_ink: InkFades::default(),
            typed_until: 0,
            scroll: Anim::still(0.0),
            lift: Spring::still(1.0),
            lifted: 0,
            dropping: Spring::still(0.0),
            dropped: 0,
            win: half_hour(t),
            anchor: t,
            wrapped: HashMap::new(),
            pointer_hits: Hits::new(),
            pointer_channels: HashMap::new(),
            pending_watch: None,
            button_press: ButtonPress::default(),
            programme_lift: FocusSet::default(),
            rail_lift: FocusSet::default(),
            press_tune: None,
            reduce_motion: false,
            preview: None,
            preview_loading: false,
        }
    }

    fn reduce_button_motion(&mut self, reduce_motion: bool) {
        self.reduce_motion = reduce_motion;
        if reduce_motion {
            self.button_press.clear();
            self.rail_exit.set(0.0);
        }
    }

    pub(crate) fn begin_confirmation(&mut self, live: &Live, pointer: Option<GuidePointerTarget>, now: u32, t: u64) {
        if self.reduce_motion || self.press_tune.is_some() || self.pending_watch.is_some() { return; }
        let rail = match pointer {
            Some(GuidePointerTarget { target: PointerTarget::Rail(at), .. }) => Some(at),
            None if self.on_rail => Some(self.rail_at),
            _ => None,
        };
        let target = if let Some(at) = rail {
            self.rail_items().get(at).map(|entry| PressTarget::Rail(entry.0))
        } else {
            match pointer.map(|p| p.target) {
                Some(PointerTarget::Channel(at)) => live.channels.get(at).map(|c| PressTarget::Channel(channel_key(&c.id))),
                Some(PointerTarget::Programme { row, start, end }) => live.channels.get(row)
                    .map(|c| PressTarget::Programme(channel_key(&c.id), start, end)),
                None if !self.on_rail => live.channels.get(self.at).map(|c| {
                    let id = channel_key(&c.id);
                    if self.view == View::Full {
                        let base = half_hour(t);
                        let end = self.win.clamp(base, base.max(base + livetv::SCHEDULE_HOURS * 3600 - SPAN)) + SPAN;
                        let list = live.listings.get(&c.signal).map_or(&[][..], Vec::as_slice);
                        if let Some(i) = pick(list, self.anchor.max(t), end) {
                            return PressTarget::Programme(id, list[i].start, list[i].end);
                        }
                    }
                    PressTarget::Channel(id)
                }),
                _ => None,
            }
        };
        if let Some(target) = target {
            self.button_press.begin(target, now);
        }
    }

    pub(crate) fn release_confirmation(&mut self, now: u32) -> bool {
        self.button_press.release(now)
    }

    fn guide_button_pressed(&mut self, target: PressTarget, now: u32) {
        if !self.reduce_motion {
            self.button_press.trigger(target, now);
        }
    }

    fn pending_tune_wait(&self, now: u32) -> Option<u32> {
        self.press_tune.as_ref().map(|(_, start)| {
            if self.reduce_motion {
                0
            } else {
                ButtonPress::<PressTarget>::ATTACK_MS.saturating_sub(now.wrapping_sub(*start))
            }
        })
    }

    fn activate_channel(&mut self, live: &Live, now: u32, t: u64, pointer: Option<PointerTarget>) -> Outcome {
        if self.press_tune.is_some() || self.pending_watch.is_some() {
            return Outcome::Stay;
        }
        let Some(c) = live.channels.get(self.at) else { return Outcome::Stay };
        let programme = if self.view == View::Full {
            let base = half_hour(t);
            let last_win = base.max(base + livetv::SCHEDULE_HOURS * 3600 - SPAN);
            let win_end = self.win.clamp(base, last_win) + SPAN;
            let list = live.listings.get(&c.signal).map_or(&[][..], Vec::as_slice);
            let selected = pick(list, self.anchor.max(t), win_end).map(|i| &list[i]);
            if self.over_live_tv && !selected.is_some_and(|p| p.start <= t && t < p.end) {
                return Outcome::Stay;
            }
            selected
        } else {
            None
        };
        // Selecting a card or the video preview is not a button press.
        let button = pointer.map_or(programme.is_none(), |target| matches!(target, PointerTarget::Channel(_)));
        if button && !self.reduce_motion {
            let target = PressTarget::Channel(channel_key(&c.id));
            let held = self.button_press.held(target);
            self.guide_button_pressed(target, now);
            return if held { Outcome::Open(c.id.clone()) } else { Outcome::OpenAfterPress(c.id.clone()) };
        }
        Outcome::Open(c.id.clone())
    }

    fn begin_watch(&mut self) -> Option<Arc<()>> {
        if self.pending_watch.is_some() {
            return None;
        }
        let ticket = Arc::new(());
        self.pending_watch = Some(ticket.clone());
        Some(ticket)
    }

    pub(crate) fn finish_watch(&mut self, ticket: &Arc<()>) -> bool {
        if !self.pending_watch.as_ref().is_some_and(|pending| Arc::ptr_eq(pending, ticket)) {
            return false;
        }
        self.pending_watch = None;
        true
    }

    pub fn bands(&self, live: &Live) -> Vec<[f32; 4]> {
        let rail = EDGE - 30.0;
        let mut bands = vec![[0.0, 0.0, rail, DESIGN_H]];
        if self.view == View::Full {
            let split = FULL_PREVIEW[0] - 20.0;
            let head = FULL_PREVIEW[1] + FULL_PREVIEW[3] + 20.0;
            bands.push([rail, 0.0, split - rail, head]);
            bands.push([split, 0.0, DESIGN_W - split, head]);
            bands.push([rail, head, DESIGN_W - rail, FG_TOP - head]);
            bands.extend(crate::curtain::strips(rail, DESIGN_W - rail, FG_TOP, FG_TOP + 10.0 - (FG_STEP - FG_ROW_H) / 2.0 + FG_STEP, FG_STEP));
            return bands;
        }
        let top = 192.0 + 12.0 - (ROW_STEP - ROW_H) / 2.0;
        bands.push([rail, 0.0, DESIGN_W - rail, top]);
        let rows = crate::curtain::strips(rail, DESIGN_W - rail, top, top + ROW_STEP, ROW_STEP);
        if self.preview.is_none() || self.preview_box(live).is_none() {
            bands.extend(rows);
            return bands;
        }
        let split = ROWS_PREVIEW[0] - 20.0;
        let under = rows.iter().position(|r| r[1] + r[3] > ROWS_PREVIEW[1]).unwrap_or(rows.len());
        for (k, r) in rows.iter().enumerate() {
            bands.push(if k >= under { [r[0], r[1], split - r[0], r[3]] } else { *r });
        }
        if let Some(r) = rows.get(under) {
            bands.push([split, r[1], DESIGN_W - split, DESIGN_H - r[1]]);
        }
        bands
    }

    pub fn over_live_tv(&self) -> bool {
        self.over_live_tv
    }

    pub fn preview_box(&self, live: &Live) -> Option<(String, [f32; 4])> {
        if self.over_live_tv {
            return None;
        }
        let channel = live.channels.get(self.at)?;
        Some((channel.id.clone(), if self.view == View::Full { FULL_PREVIEW } else { ROWS_PREVIEW }))
    }

    fn draw_preview(&mut self, d: &mut Draw, live: &Live, now: u32) {
        let (Some(showing), Some((_, [x, y, w, h]))) = (self.preview, self.preview_box(live)) else { return };
        let Some(c) = live.channels.get(self.at) else { return };
        let card = if self.view == View::Full { &FULL_PREVIEW_CARD } else { &ROWS_PREVIEW_CARD };
        let picture = Self::card(d, c, &live.logos, card);
        d.picture(picture, x, y, w, h, 1.0);
        self.pointer_channels.insert(self.at, c.id.clone());
        self.pointer_hits.add(PointerTarget::Preview(self.at), [x, y, w, h], None);
        if showing {
            d.hole(x, y, w, h, card.radius);
        } else if self.preview_loading {
            d.spinner(x + 18.0, y + 18.0, 22.0, 3.0, now);
        }
    }

    pub fn at(&self) -> usize {
        self.at
    }

    fn rail_items(&self) -> &'static [(View, &'static str, &'static str)] {
        if self.over_live_tv {
            &OVER_RAIL
        } else {
            &MAIN_RAIL
        }
    }

    fn list_window(&self) -> (usize, usize) {
        match (self.view, self.over_live_tv) {
            (View::Full, _) => (FG_IN_VIEW, FG_FOCUS_AT),
            (_, true) => (OVER_IN_VIEW, OVER_FOCUS_AT),
            (_, false) => (IN_VIEW, FOCUS_AT),
        }
    }

    fn top_row(&self, count: usize) -> usize {
        let (in_view, focus_at) = self.list_window();
        window_top(count, self.at, in_view, focus_at)
    }

    pub fn tv_channel(&mut self, index: usize, count: usize) {
        if self.moved || index >= count {
            return;
        }
        self.at = index;
        self.lifted = index;
        self.scroll.set(self.top_row(count) as f32);
    }

    fn focus_at(&mut self, at: usize, look: &Look, now: u32) -> bool {
        self.moved = true;
        if at != self.at {
            let returning = if at == self.dropped { self.dropping.at(now) } else { 0.0 };
            self.dropping = self.lift;
            self.dropped = self.lifted;
            self.lift = Spring::still(returning);
            if self.reduce_motion {
                self.dropping.set(0.0);
                self.lift.set(1.0);
            } else {
                let timing = (look.row_lift_ms, look.row_lift_bounce);
                focus_row(&mut self.dropping, 0.0, timing, now);
                focus_row(&mut self.lift, 1.0, timing, now);
            }
            self.lifted = at;
            self.at = at;
            return true;
        }
        false
    }

    fn set_at(&mut self, at: usize, count: usize, look: &Look, now: u32) {
        self.focus_at(at.min(count.saturating_sub(1)), look, now);
        self.scroll.scroll_to(self.top_row(count) as f32, if self.reduce_motion { 1.0 } else { look.scroll_ms }, now);
    }

    pub(crate) fn wheel(&mut self, rows: i32, count: usize, look: &Look, now: u32) -> Option<usize> {
        let (in_view, _) = self.list_window();
        let top = self.scroll.to_value() as usize;
        let next = top.saturating_add_signed(rows as isize).min(count.saturating_sub(in_view));
        if next == top {
            return None;
        }
        self.moved = true;
        self.scroll.scroll_to(next as f32, if self.reduce_motion { 1.0 } else { look.scroll_ms }, now);
        Some((next + in_view / 2).min(count.saturating_sub(1)))
    }

    fn open_rail(&mut self, now: u32) {
        self.rail_at = self.rail_items().iter().position(|r| r.0 == self.view).unwrap_or(0);
        self.on_rail = true;
        self.rail.go(1.0, SLIDE_MS, &EASE_SCROLL, now);
    }

    fn close_rail(&mut self, now: u32) {
        self.on_rail = false;
        self.rail.go(0.0, SLIDE_MS, &EASE_SCROLL, now);
    }

    fn show_view(&mut self, view: View, count: usize, t: u64) {
        self.view = view;
        self.rail_exit.set(0.0);
        self.pointer_hits.clear();
        self.win = half_hour(t);
        self.anchor = t;
        self.scroll.set(self.top_row(count) as f32);
    }

    fn select_rail(&mut self, at: usize, now: u32, count: usize, t: u64) -> Outcome {
        let view = self.rail_items()[at].0;
        self.guide_button_pressed(PressTarget::Rail(view), now);
        self.close_rail(now);
        if view != self.view {
            self.show_view(view, count, t);
            if self.over_live_tv && view == View::Full && !self.reduce_motion {
                self.rail_exit = Anim::still(1.0);
                self.rail_exit.go_after(ButtonPress::<PressTarget>::ATTACK_MS as f32, 0.0, 100.0, &EASE_OUT, now);
            }
            if !self.over_live_tv {
                return Outcome::Mode(view == View::Full);
            }
        }
        Outcome::Stay
    }

    pub(crate) fn backdrop_at(&self, x: f32) -> bool {
        // The tint fades out beyond the channel pane, but it is not a control.
        self.over_live_tv && self.view != View::Full && x >= OVER_ROWS_VIEW.0 + OVER_ROWS_VIEW.2
    }

    pub(crate) fn pointer_hit(&self, x: f32, y: f32) -> Option<GuidePointerTarget> {
        let target = self.pointer_hits.at(x, y)?;
        let row = match target {
            PointerTarget::Channel(row) | PointerTarget::Preview(row) | PointerTarget::SchedulePlaceholder(row) | PointerTarget::Programme { row, .. } => Some(row),
            PointerTarget::Rail(_) => None,
            PointerTarget::Block => return None,
        };
        let channel = row.and_then(|row| self.pointer_channels.get(&row)).map(|id| channel_key(id));
        Some(GuidePointerTarget { target, view: self.view, channel })
    }

    pub fn pointer_target(&self, x: f32, y: f32) -> bool {
        self.pointer_hit(x, y).is_some()
    }

    fn pointer_channel<'a>(&self, live: &'a Live, row: usize) -> Option<&'a Channel> {
        let c = live.channels.get(row)?;
        // If live data reordered the visible rows between draw and click, don't tune the wrong channel.
        (self.pointer_channels.get(&row) == Some(&c.id)).then_some(c)
    }

    fn pointer_programme<'a>(&self, live: &'a Live, row: usize, start: u64, end: u64) -> Option<&'a Programme> {
        let c = self.pointer_channel(live, row)?;
        live.listings.get(&c.signal)?.iter().find(|p| p.start == start && p.end == end)
    }

    pub fn point(&mut self, look: &Look, x: f32, y: f32, now: u32, live: &Live, t: u64) -> bool {
        let Some(hit) = self.pointer_hits.at(x, y) else { return false };
        let (row, anchor) = match hit {
            PointerTarget::Rail(at) => {
                let changed = !self.on_rail || at != self.rail_at;
                if !self.on_rail {
                    self.open_rail(now);
                }
                self.rail_at = at;
                return changed;
            }
            PointerTarget::Channel(row) | PointerTarget::Preview(row) | PointerTarget::SchedulePlaceholder(row) => (row, None),
            PointerTarget::Programme { row, start, end } => {
                if end <= t || self.pointer_programme(live, row, start, end).is_none() {
                    return false;
                }
                (row, Some(start.max(t)))
            }
            PointerTarget::Block => return false,
        };
        if self.pointer_channel(live, row).is_none() {
            return false;
        }
        let mut changed = self.on_rail;
        if self.on_rail {
            self.close_rail(now);
        }
        changed |= self.focus_at(row, look, now);
        if let Some(anchor) = anchor {
            changed |= self.anchor != anchor;
            self.anchor = anchor;
        }
        changed
    }

    fn pointer_click(&mut self, look: &Look, x: f32, y: f32, now: u32, live: &Live, t: u64) -> Option<Outcome> {
        let hit = self.pointer_hits.at(x, y)?;
        Some(match hit {
            PointerTarget::Rail(at) => self.select_rail(at, now, live.channels.len(), t),
            PointerTarget::Channel(row) | PointerTarget::Preview(row) | PointerTarget::SchedulePlaceholder(row) => {
                if self.pointer_channel(live, row).is_some() {
                    self.point(look, x, y, now, live, t);
                    self.activate_channel(live, now, t, Some(hit))
                } else {
                    Outcome::Stay
                }
            }
            PointerTarget::Programme { row, start, end } => {
                if self.press_tune.is_none() && self.pending_watch.is_none()
                    && end > t && self.pointer_programme(live, row, start, end).is_some()
                {
                    self.point(look, x, y, now, live, t);
                    let channel = self.pointer_channel(live, row)?;
                    // Main Guide can open the live channel from a future card; the
                    // live-TV overlay only tunes cards actually on the air.
                    if !self.over_live_tv || start <= t {
                        return Some(Outcome::Open(channel.id.clone()));
                    }
                }
                Outcome::Stay
            }
            PointerTarget::Block => Outcome::Stay,
        })
    }

    pub fn key(&mut self, look: &Look, key: Key, now: u32, live: &Live, t: u64) -> Outcome {
        let count = live.channels.len();
        if let Key::Digit(digit) = key {
            if self.over_live_tv {
                return Outcome::Stay;
            }
            self.typed = typed_next(&self.typed, digit);
            self.typed_until = now.wrapping_add(TYPED_MS);
            if let Some(found) = livetv::find_channel(&live.channels, &self.typed) {
                self.set_at(found, count, look, now);
            }
            return Outcome::Stay;
        }
        if self.on_rail {
            let items = self.rail_items();
            match key {
                Key::Back => return Outcome::Close,
                Key::Up => self.rail_at = self.rail_at.saturating_sub(1),
                Key::Down => self.rail_at = (self.rail_at + 1).min(items.len() - 1),
                Key::Right => self.close_rail(now),
                Key::Ok => return self.select_rail(self.rail_at, now, count, t),
                _ => {}
            }
            return Outcome::Stay;
        }
        if key == Key::Ok {
            return self.activate_channel(live, now, t, None);
        }
        if self.view == View::Full {
            return self.full_key(look, key, now, live, t);
        }
        match key {
            Key::Back => return Outcome::Close,
            Key::Left => self.open_rail(now),
            Key::Up => self.set_at(self.at.saturating_sub(1), count, look, now),
            Key::Down => self.set_at(self.at + 1, count, look, now),
            _ => {}
        }
        Outcome::Stay
    }

    fn full_key(&mut self, look: &Look, key: Key, now: u32, live: &Live, t: u64) -> Outcome {
        let count = live.channels.len();
        let base = half_hour(t);
        let last_win = base.max(base + livetv::SCHEDULE_HOURS * 3600 - SPAN);
        let win = self.win.clamp(base, last_win);
        let win_end = win + SPAN;
        let anchor = self.anchor.max(t);
        let channel = live.channels.get(self.at);
        let list: &[Programme] = channel.and_then(|c| live.listings.get(&c.signal)).map_or(&[], Vec::as_slice);
        let focused = pick(list, anchor, win_end);
        match key {
            Key::Back if self.over_live_tv && !self.started_full => self.show_view(View::Now, count, t),
            Key::Back => return Outcome::Close,
            Key::Up => self.set_at(self.at.saturating_sub(1), count, look, now),
            Key::Down => self.set_at(self.at + 1, count, look, now),
            Key::Left | Key::Right => {
                let right = key == Key::Right;
                let p = match (right, focused) {
                    (true, Some(i)) => list.get(i + 1),
                    (true, None) => list.iter().find(|p| p.start > anchor),
                    (false, Some(i)) => i.checked_sub(1).and_then(|i| list.get(i)),
                    (false, None) => list.iter().filter(|p| p.end <= anchor).last(),
                };
                match p.filter(|p| p.end > t && p.start < last_win + SPAN) {
                    Some(p) => {
                        self.anchor = p.start.max(t);
                        if p.start >= win_end - HALF_HOUR || p.start < win {
                            let back = if p.start >= win_end - HALF_HOUR { HALF_HOUR } else { 0 };
                            self.win = (half_hour(p.start).saturating_sub(back)).clamp(base, last_win);
                        }
                    }
                    None if right && win < last_win => {
                        self.win = win + HALF_HOUR;
                        self.anchor = anchor.max(win + 2 * HALF_HOUR);
                    }
                    None if !right && win > base => {
                        self.win = win - HALF_HOUR;
                        self.anchor = t.max(win - HALF_HOUR);
                    }
                    None if !right && !self.over_live_tv => self.open_rail(now),
                    None => {}
                }
            }
            Key::Ok | Key::Digit(_) => {}
        }
        Outcome::Stay
    }

    pub fn wake_in(&mut self, now: u32) -> Option<u32> {
        if self.typed.is_empty() {
            return None;
        }
        let left = self.typed_until.wrapping_sub(now) as i32;
        if left <= 0 {
            self.typed.clear();
            return Some(0);
        }
        Some(left as u32)
    }

    pub fn moving(&self, now: u32) -> bool {
        self.scroll.busy(now) || self.lift.busy(now) || self.dropping.busy(now) || self.rail.busy(now) || self.rail_exit.busy(now) || self.button_press.active(now) || self.programme_lift.busy(now) || self.rail_lift.busy(now) || self.preview_loading
            || self.typed_ink.busy(now) || self.full_detail_ink.busy(now) || self.row_detail_ink.busy(now)
            || self.schedule_ink.busy(now) || self.time_left_ink.busy(now)
    }

    #[cfg(feature = "dev")]
    pub fn where_now(&self, live: &Live) -> serde_json::Value {
        let screen = if self.over_live_tv { "lumen guide" } else { "guide" };
        let row = match (self.view, self.over_live_tv) {
            (View::Full, _) => "fg__prog",
            (_, true) => "lguide__row",
            (_, false) => "guide__row",
        };
        let view = match self.view {
            View::NowNext => "now and next",
            View::Now => "now",
            View::Next => "next",
            View::Full => "full guide",
        };
        let mut focused = Vec::new();
        if self.on_rail {
            focused.push(serde_json::json!({"part": "rail__item", "label": self.rail_items()[self.rail_at].1, "index": self.rail_at}));
        } else if let Some(c) = live.channels.get(self.at) {
            focused.push(serde_json::json!({"part": row, "label": format!("{} · {}", c.number, c.name), "id": c.id, "index": self.at}));
        }
        serde_json::json!({"screen": screen, "view": view, "typed": self.typed, "focused": focused})
    }

    fn lift_of(&self, i: usize, now: u32) -> f32 {
        if i == self.lifted {
            self.lift.at(now)
        } else if i == self.dropped {
            self.dropping.at(now)
        } else {
            0.0
        }
    }

    fn card(d: &mut Draw, c: &Channel, logos: &HashMap<String, String>, card: &Card) -> crate::gfx::Tex {
        let logo = c.logo_path.as_ref().and_then(|p| logos.get(p)).cloned();
        let key = format!("card:{}:{}:{}", card.w, c.id, logo.as_deref().unwrap_or(""));
        if let Some(picture) = d.pictures.find(&key) {
            return picture;
        }
        let made = crate::card::channel_card(&d.fonts, &c.name, logo.as_deref(), card);
        let picture = d.gfx.upload_rgba(&made.rgba, made.w, made.h);
        d.keep(&key, picture);
        picture
    }

    pub fn draw(&mut self, d: &mut Draw, now: u32, live: &Live, t: u64, twenty_four_hour: bool) {
        self.pointer_hits.clear();
        self.pointer_channels.clear();
        if !self.over_live_tv {
            d.veil();
        }
        let (alpha_from, alpha_kept) = if self.over_live_tv { (GL_ONE, GL_ONE_MINUS_SRC_ALPHA) } else { (GL_ZERO, GL_ONE) };
        d.blend_over(alpha_from, alpha_kept);
        let clock = |at: u64| clock_text(at, twenty_four_hour);
        match (self.view, self.over_live_tv) {
            (View::Full, over) => {
                if over {
                    let tint = Self::tint(d, "full", DESIGN_W as usize, 0.0, OVER_FULL_TINT);
                    d.picture(tint, 0.0, 0.0, DESIGN_W, DESIGN_H, 1.0);
                }
                if let Some(head) = d.text(if over { "Full guide" } else { "Guide" }, &style(56, "700", -0.02, WHITE)) {
                    head.draw(d, EDGE, 112.0, 1.0);
                }
                self.draw_full(d, now, live, t, &clock);
            }
            (_, false) => {
                if let Some(head) = d.text("Guide", &style(56, "700", -0.02, WHITE)) {
                    head.draw(d, EDGE, 112.0, 1.0);
                }
                let cols = style(22, "500", 0.0, WHITE);
                if let Some(text) = d.text(&format!("Now · {}", clock(t)), &cols) {
                    text.draw(d, EDGE + 330.0, 149.0, 0.75);
                }
                if let Some(text) = d.text("Next", &cols) {
                    text.draw(d, EDGE + 1160.0, 149.0, 0.75);
                }
                self.draw_rows(d, now, live, t, &clock);
            }
            (_, true) => {
                let tint = Self::tint(d, "panel", OVER_PANEL_W as usize, OVER_FADE_W, OVER_TINT);
                d.picture(tint, 0.0, 0.0, OVER_PANEL_W + OVER_FADE_W, DESIGN_H, 1.0);
                let head = if self.view == View::Next { "Next".to_string() } else { format!("Now · {}", clock(t)) };
                if let Some(text) = d.text(&head, &style(44, "700", -0.02, WHITE)) {
                    text.draw(d, 150.0, 98.0, 1.0);
                }
                self.draw_rows(d, now, live, t, &clock);
            }
        }
        self.draw_preview(d, live, now);
        let show_rail = !(self.over_live_tv && self.view == View::Full);
        if show_rail || self.rail_exit.at(now) > 0.0 {
            self.draw_rail(d, now, show_rail);
        }
        self.draw_typed(d, live, now);
    }

    fn tint(d: &mut Draw, name: &str, solid: usize, fade: f32, strength: f32) -> crate::gfx::Tex {
        let key = format!("guide:tint:{name}");
        if let Some(picture) = d.pictures.find(&key) {
            return picture;
        }
        let w = solid + fade as usize;
        let mut rgba = vec![0u8; w * 4];
        for x in 0..w {
            let a = if x < solid { strength } else { strength * (1.0 - (x - solid) as f32 / fade).powf(2.2) };
            let px = [OVER_TINT_RGB[0] * a, OVER_TINT_RGB[1] * a, OVER_TINT_RGB[2] * a, a].map(|c| (c * 255.0) as u8);
            rgba[x * 4..][..4].copy_from_slice(&px);
        }
        let picture = d.gfx.upload_rgba(&rgba, w as i32, 1);
        d.keep(&key, picture);
        picture
    }

    fn draw_rows(&mut self, d: &mut Draw, now: u32, live: &Live, t: u64, clock: &dyn Fn(u64) -> String) {
        let over = self.over_live_tv;
        let (view_x, view_y, view_w, view_h) = if over { OVER_ROWS_VIEW } else { (EDGE - 30.0, 192.0, DESIGN_W - 2.0 * EDGE + 60.0, 804.0) };
        let (row_x, row_w) = if over { (120.0, 724.0) } else { (EDGE, DESIGN_W - 2.0 * EDGE) };
        if live.channels.is_empty() {
            if let Some(text) = d.text("No channels yet. Open Live TV once, then come back.", &style(26, "400", 0.0, WHITE)) {
                text.draw(d, view_x + 30.0, view_y + 64.0, 0.8);
            }
            return;
        }
        let (in_view, _) = self.list_window();
        let top = self.scroll.at(now);
        let rows = rows_in_view(top, in_view, live.channels.len());
        d.clip_scroll((view_x, view_y, view_w, view_h), [true; 2]);
        let order: Vec<usize> = rows.clone().filter(|&i| i != self.at).chain(rows.filter(|&i| i == self.at)).collect();
        for i in order {
            let y = view_y + 12.0 + (i as f32 - top) * ROW_STEP;
            let [x, y, w, h] = self.draw_row(d, now, live, t, clock, i, (row_x, y, row_w));
            let l = x.max(view_x);
            let r = (x + w).min(view_x + view_w);
            self.pointer_channels.insert(i, live.channels[i].id.clone());
            self.pointer_hits.add(PointerTarget::Channel(i), [l, y, r - l, h], Some([view_y, view_y + view_h]));
        }
        d.clip(None);
    }

    fn draw_row(&mut self, d: &mut Draw, now: u32, live: &Live, t: u64, clock: &dyn Fn(u64) -> String, i: usize, (x, y, w): (f32, f32, f32)) -> [f32; 4] {
        let over = self.over_live_tv;
        let c = &live.channels[i];
        let focused = i == self.at && !self.on_rail;
        let lift = if focused { self.lift_of(i, now) } else if i == self.dropped { self.dropping.at(now) } else { 0.0 };
        let p = self.button_press.sample_for(PressTarget::Channel(channel_key(&c.id)), now) * d.look.row_press_depth;
        let (fx, fy) = PressShape::Bar.focus_axes(w, ROW_H, lift);
        let (px, py) = PressShape::Bar.axes(p);
        let (sx, sy) = (fx * px, fy * py);
        let s = PressShape::focus_ink_scale(fx, fy);
        let (ox, oy) = (x + w / 2.0, y + ROW_H / 2.0);
        let at_x = |px: f32| ox + (px - ox) * s;
        let at_y = |py: f32| oy + (py - oy) * s;
        let plate = if over && i == self.at && self.on_rail { ROW_ON } else { ROW };
        let bounds = [ox + (x - ox) * sx, oy + (y - oy) * sy, w * sx, ROW_H * sy];
        let hit = PressShape::Bar.focus_rect(ox, oy, w, ROW_H, lift);
        d.plate(&plate, bounds[0], bounds[1], bounds[2], bounds[3], 1.0);
        if focused {
            d.plate(&ROW_FOCUS, bounds[0], bounds[1], bounds[2], bounds[3], 1.0);
        }
        let ink = if focused { FOCUS_INK } else { WHITE };
        let pad = if over { 16.0 } else { 36.0 };
        if let Some(num) = d.text(&c.number, &style(32, "600", 0.0, ink)) {
            num.draw_scaled(d, at_x(x + pad + 32.0 - num.advance / 2.0), at_y(y + 71.0), s, 1.0);
        }
        let card = Self::card(d, c, &live.logos, &GUIDE_CARD);
        let card_x = x + pad + 64.0 + 16.0;
        d.rounded_art(card, [at_x(card_x), at_y(y + 20.0), 132.0 * s, 80.0 * s], GUIDE_CARD.radius * s, 1.0);
        let list = live.listings.get(&c.signal).map(Vec::as_slice);
        let nn = livetv::now_next_at(list, t);
        let waiting = nn.now.is_none() && nn.next.is_none() && live.pending.contains(&c.signal);
        let reading = RowReading { waiting, now: nn.now.cloned(), next: nn.next.cloned() };
        let ms = if self.reduce_motion { 0.0 } else { INK_FADE_MS };
        let (drawn, detail_alpha) = self.row_detail_ink.get((channel_key(&c.id), over && self.view == View::Next), Some(&reading), ms, now);
        let Some(drawn) = drawn.filter(|_| detail_alpha > 0.0) else { return hit };
        let nn = livetv::NowNext { now: drawn.now.as_ref(), next: drawn.next.as_ref() };
        let waiting = drawn.waiting;
        let off_alpha = detail_alpha * if nn.now.is_some() || (over && self.view == View::Next && nn.next.is_some()) { 1.0 } else if focused { 0.8 } else { 0.55 };
        let block_x = card_x + 132.0 + if over { 28.0 } else { 82.0 };
        let block_w = if over { w - 28.0 - (block_x - x) } else { 750.0 };
        let title_style = style(32, "600", -0.015, ink);
        let meta = style(22, "500", 0.0, ink);
        if waiting {
            let ph = if focused { PH_FOCUS } else { PH };
            d.plate(&ph, at_x(block_x), at_y(y + 29.0), block_w * 0.7 * s, 28.0 * s, detail_alpha);
            d.plate(&ph, at_x(block_x), at_y(y + 75.0), 150.0 * s, 18.0 * s, detail_alpha);
            d.plate(&ph, at_x(block_x + 166.0), at_y(y + 81.5), 220.0 * s, 5.0 * s, detail_alpha);
            if !over {
                d.plate(&ph, at_x(x + 1160.0), at_y(y + 31.5), 474.0 * 0.6 * s, 22.0 * s, detail_alpha);
                d.plate(&ph, at_x(x + 1160.0), at_y(y + 70.5), 70.0 * s, 18.0 * s, detail_alpha);
            }
            return hit;
        }
        let shown_next = over && self.view == View::Next;
        let title = match (shown_next, nn.now, nn.next) {
            (true, _, Some(next)) => next.title.clone(),
            (true, _, None) => "No guide data".to_string(),
            (false, Some(on), _) => on.title.clone(),
            (false, None, Some(_)) => "Off air".to_string(),
            (false, None, None) => "No guide data".to_string(),
        };
        if let Some(text) = d.text_fit(&title, &title_style, block_w) {
            text.draw_scaled(d, at_x(block_x), at_y(y + 55.0), s, off_alpha);
        }
        let meta_y = y + 90.0;
        let meta_alpha = 0.8 * off_alpha;
        match (shown_next, nn.now, nn.next) {
            (true, _, Some(next)) | (false, None, Some(next)) => {
                if let Some(text) = d.text(&format!("Starts at {}", clock(next.start)), &meta) {
                    text.draw_scaled(d, at_x(block_x), at_y(meta_y), s, meta_alpha);
                }
            }
            (false, Some(on), _) => {
                let mut mx = block_x;
                if let Some(span) = d.text(&format!("{} – {}", clock(on.start), clock(on.end)), &meta) {
                    span.draw_scaled(d, at_x(mx), at_y(meta_y), s, meta_alpha);
                    mx += span.advance + 16.0;
                }
                let (bg, fill) = if focused { (METER_FOCUS, METER_FOCUS_FILL) } else { (METER, METER_FILL) };
                let meter_w = if over { (block_x + block_w - mx - 16.0 - 130.0).clamp(48.0, 220.0) } else { 220.0 };
                d.plate(&bg, at_x(mx), at_y(meta_y - 10.2), meter_w * s, 5.0 * s, meta_alpha);
                d.plate(&fill, at_x(mx), at_y(meta_y - 10.2), (meter_w * livetv::progress(on, t)).max(5.0) * s, 5.0 * s, meta_alpha);
                mx += meter_w + 16.0;
                let time_alpha = self.time_left_ink.opacity(channel_key(&c.id), i == self.at, ms, now);
                if time_alpha > 0.0 {
                    if let Some(text) = d.text(&livetv::time_left(on, t), &meta) {
                        text.draw_scaled(d, at_x(mx), at_y(meta_y), s, meta_alpha * time_alpha);
                    }
                }
            }
            _ => {}
        }
        if over {
            return hit;
        }
        if let Some(next) = nn.next {
            let nx = x + 1160.0;
            let nw = w - 36.0 - 1160.0;
            if let Some(text) = d.text_fit(&next.title, &style(26, "500", -0.015, ink), nw) {
                text.draw_scaled(d, at_x(nx), at_y(y + 52.0), s, off_alpha);
            }
            if let Some(text) = d.text(&clock(next.start), &meta) {
                text.draw_scaled(d, at_x(nx), at_y(y + 86.0), s, 0.8 * off_alpha);
            }
        }
        hit
    }

    fn draw_full(&mut self, d: &mut Draw, now: u32, live: &Live, t: u64, clock: &dyn Fn(u64) -> String) {
        let base = half_hour(t);
        let last_win = base.max(base + livetv::SCHEDULE_HOURS * 3600 - SPAN);
        let win = self.win.clamp(base, last_win);
        let win_end = win + SPAN;
        let anchor = self.anchor.max(t);
        let loading = live.state == ScheduleState::Loading;
        let list_of = |c: &Channel| live.listings.get(&c.signal).map_or(&[][..], Vec::as_slice);
        let channel = live.channels.get(self.at);
        let focused = channel.and_then(|c| pick(list_of(c), anchor, win_end).map(|i| &list_of(c)[i]));
        let focus_target = if self.on_rail { None } else {
            channel.zip(focused).map(|(c, p)| PressTarget::Programme(channel_key(&c.id), p.start, p.end))
        };
        self.programme_lift.select(focus_target, &d.look, self.reduce_motion, now);
        let white = |px, weight| style(px, weight, 0.0, WHITE);
        if let Some(c) = channel {
            if let Some(text) = d.text(&format!("{} · {}", c.number, c.name), &white(26, "500")) {
                text.draw(d, EDGE, 175.0, 0.8);
            }
        }
        let current = match focused {
            Some(programme) => GuideDetails::Programme(programme.clone()),
            None if loading => GuideDetails::Loading,
            None => GuideDetails::Missing(live.state),
        };
        let ms = if self.reduce_motion { 0.0 } else { INK_FADE_MS };
        let (reading, opacity) = self.full_detail_ink.get((), Some(&current), ms, now);
        match reading.cloned().filter(|_| opacity > 0.0) {
            Some(GuideDetails::Loading) => {
                d.plate(&Plate { h: 50.0, radius: 12.0, ..PH }, EDGE, 201.0, 520.0, 50.0, opacity);
                d.plate(&PH, EDGE, 269.0, 300.0, 22.0, opacity);
            }
            Some(GuideDetails::Missing(state)) => {
                let says = if state == ScheduleState::NowNextOnly { "Only now and next in the guide data" } else { "No guide data" };
                if let Some(text) = d.text_fit(says, &style(56, "700", -0.02, WHITE), 1300.0) {
                    text.draw(d, EDGE, 237.0, opacity);
                }
            }
            Some(GuideDetails::Programme(p)) => {
                if let Some(text) = d.text_fit(&p.title, &style(56, "700", -0.02, WHITE), 1300.0) {
                    text.draw(d, EDGE, 237.0, opacity);
                }
                let meta = white(26, "500");
                let mut mx = EDGE;
                if let Some(span) = d.text(&format!("{} – {}", clock(p.start), clock(p.end)), &meta) {
                    span.draw(d, mx, 287.0, 0.9 * opacity);
                    mx += span.advance;
                }
                if p.start <= t {
                    d.plate(&METER, mx + 16.0, 276.5, 200.0, 5.0, 0.9 * opacity);
                    d.plate(&METER_FILL, mx + 16.0, 276.5, (200.0 * livetv::progress(&p, t)).max(5.0), 5.0, 0.9 * opacity);
                    mx += 232.0;
                    if let Some(text) = d.text(&livetv::time_left(&p, t), &meta) {
                        text.draw(d, mx, 287.0, 0.9 * opacity);
                        mx += text.advance;
                    }
                } else if let Some(text) = d.text(&starts_in(&p, t), &meta) {
                    text.draw(d, mx + 16.0, 287.0, 0.9 * opacity);
                    mx += 16.0 + text.advance;
                }
                for (on, flag) in [(p.subs, "S"), (p.ad, "AD")] {
                    if !on {
                        continue;
                    }
                    if let Some(text) = d.text(flag, &white(18, "600")) {
                        let fw = text.advance + 22.0;
                        d.plate(&FLAG, mx + 14.0, 287.0 - 20.0, fw, 26.0, 0.85 * opacity);
                        text.draw(d, mx + 14.0 + 11.0, 287.0 - 1.0, 0.85 * opacity);
                        mx += 14.0 + fw;
                    }
                }
                if !p.desc.is_empty() {
                    let desc_w = if self.preview.is_some() { 1220.0 } else { 1300.0 };
                    let (one, two) = self.wrap(d, &p.desc, desc_w);
                    for (k, line) in [one, two].iter().enumerate() {
                        if let Some(text) = d.text_fit(line, &white(26, "500"), desc_w) {
                            text.draw(d, EDGE, 334.0 + k as f32 * 35.1, 0.8 * opacity);
                        }
                    }
                }
            }
            None => {}
        }
        for k in 0..4u64 {
            if let Some(text) = d.text(&clock(win + k * HALF_HOUR), &white(22, "500")) {
                text.draw(d, FG_LINE + k as f32 * GRID_W / 4.0, 405.0, 0.75);
            }
        }
        if live.channels.is_empty() {
            if let Some(text) = d.text("No channels yet. Open Live TV once, then come back.", &white(26, "400")) {
                text.draw(d, EDGE, FG_TOP + 64.0, 0.8);
            }
            return;
        }
        let x_of = |at: u64| ((at.clamp(win, win_end) - win) as f32 * GRID_W / SPAN as f32).round();
        let top = self.scroll.at(now);
        let clip_y = Some([FG_TOP, FG_TOP + 570.0]);
        let full_view = (EDGE - 30.0, FG_TOP, DESIGN_W - 2.0 * EDGE + 60.0, 570.0);
        d.clip_scroll(full_view, [true; 2]);
        for i in rows_in_view(top, FG_IN_VIEW, live.channels.len()) {
            let c = &live.channels[i];
            let y = FG_TOP + 10.0 + (i as f32 - top) * FG_STEP;
            let is_at = i == self.at;
            let p = self.button_press.sample_for(PressTarget::Channel(channel_key(&c.id)), now) * d.look.row_press_depth;
            let (sx, sy) = PressShape::Bar.axes(p);
            let x = centered_press(EDGE, 360.0, sx);
            let channel_y = centered_press(y, FG_ROW_H, sy);
            d.plate(if is_at { &CELL_ON } else { &CELL }, x, channel_y, 360.0 * sx, FG_ROW_H * sy, 1.0);
            self.pointer_channels.insert(i, c.id.clone());
            self.pointer_hits.add(PointerTarget::Channel(i), [EDGE, y, 360.0, FG_ROW_H], clip_y);
            if let Some(num) = d.text(&c.number, &white(26, "600")) {
                num.draw_scaled(d, EDGE + 38.0 - num.advance / 2.0, y + 44.0, 1.0, 1.0);
            }
            let card = Self::card(d, c, &live.logos, &GRID_CARD);
            d.rounded_art(card, [EDGE + 76.0, y + 9.0, 84.0, 52.0], GRID_CARD.radius, 1.0);
            if let Some(name) = d.text_fit(&c.name, &white(22, "500"), 360.0 - 14.0 - 174.0) {
                name.draw_scaled(d, EDGE + 174.0, y + 43.0, 1.0, 0.85);
            }
            let list = list_of(c);
            let shown = in_window(list, win, win_end);
            let row_focus = is_at && !self.on_rail;
            let target = if !shown.is_empty() { GridReading::Scheduled }
                else if loading { GridReading::Loading } else { GridReading::Empty };
            let (painted, ink) = self.schedule_ink.get(channel_key(&c.id), Some(&target), ms, now);
            let painted = painted.copied();
            let placeholders = painted.filter(|state| *state != GridReading::Scheduled && ink > 0.0);
            if placeholders.is_some() || shown.is_empty() {
                if shown.is_empty() {
                    let hit_cells: &[(f32, f32)] = if loading { &[(0.0, 0.3), (0.3, 0.72), (0.72, 1.0)] } else { &[(0.0, 1.0)] };
                    for &(a,b) in hit_cells {
                        let x = FG_LINE + (a * GRID_W).round();
                        let width = ((b - a) * GRID_W).round() - 8.0;
                        self.pointer_hits.add(PointerTarget::SchedulePlaceholder(i), [x, y, width, FG_ROW_H], clip_y);
                    }
                }
                let visual_loading = placeholders.unwrap_or(target) == GridReading::Loading;
                let cells: &[(f32, f32)] = if visual_loading { &[(0.0, 0.3), (0.3, 0.72), (0.72, 1.0)] } else { &[(0.0, 1.0)] };
                for (k, (a, b)) in cells.iter().enumerate() {
                    let left = FG_LINE + (a * GRID_W).round();
                    let width = ((b - a) * GRID_W).round() - 8.0;
                    let lit = row_focus && k == 0;
                    if placeholders.is_none() { continue; }
                    d.plate(if lit { &CELL_FOCUS } else { &CELL }, left, y, width, FG_ROW_H, ink * if visual_loading || lit { 1.0 } else { 0.6 });
                    if visual_loading {
                        let ph = if lit { PH_FOCUS } else { PH };
                        d.plate(&ph, left + 18.0, y + 15.0, (width - 36.0) * 0.7, 22.0, ink);
                        d.plate(&ph, left + 18.0, y + 43.0, 60.0, 14.0, ink);
                    } else if let Some(text) = d.text("No guide data", &style(26, "600", -0.01, if lit { FOCUS_INK } else { WHITE })) {
                        text.draw(d, left + 18.0, y + 44.0, ink * if lit { 1.0 } else { 0.6 });
                    }
                }
                if shown.is_empty() { continue; }
            }
            for p in shown {
                let left = x_of(p.start);
                let width = x_of(p.end) - left - 8.0;
                if width <= 0.0 {
                    continue;
                }
                let lit = row_focus && focused.is_some_and(|f| std::ptr::eq(f, p));
                let alpha = if painted == Some(GridReading::Scheduled) { ink } else { 0.0 }
                    * if lit { 1.0 } else if p.end <= t { 0.55 } else { 1.0 };
                let target = PressTarget::Programme(channel_key(&c.id), p.start, p.end);
                let depth = self.button_press.sample_for(target, now) * d.look.row_press_depth;
                let shape = PressShape::for_button(width, FG_ROW_H);
                let (px, py) = shape.axes(depth);
                let (fx, fy) = shape.focus_axes(width, FG_ROW_H, self.programme_lift.at(target, now));
                let (sx, sy) = (fx * px, fy * py);
                let dx = FG_LINE + centered_press(left, width, sx);
                let dy = centered_press(y, FG_ROW_H, sy);
                d.plate(if lit { &CELL_FOCUS } else { &CELL }, dx, dy, width * sx, FG_ROW_H * sy, alpha);
                let target = if p.end <= t { PointerTarget::Block } else { PointerTarget::Programme { row: i, start: p.start, end: p.end } };
                self.pointer_hits.add(target, [FG_LINE + left, y, width, FG_ROW_H], clip_y);
                if width > 60.0 && alpha > 0.0 {
                    let scale = PressShape::focus_ink_scale(fx, fy);
                    let ix = FG_LINE + centered_press(left, width, fx);
                    let iy = centered_press(y, FG_ROW_H, fy);
                    let ink = if lit { FOCUS_INK } else { WHITE };
                    let began_earlier = p.start < win;
                    let indent = if began_earlier { STARTED_EARLIER_W } else { 0.0 };
                    if began_earlier {
                        let chevron = d.glyph(STARTED_EARLIER, 20, 2.4);
                        d.inked_picture(chevron, ix + 14.0 * scale, iy + 14.0 * scale, 20.0 * scale, 20.0 * scale, [ink[0], ink[1], ink[2], alpha]);
                    }
                    if let Some(text) = d.text_fit(&p.title, &style(26, "600", -0.01, ink), width - 36.0 - indent) {
                        text.draw_scaled(d, ix + (18.0 + indent) * scale, iy + 32.0 * scale, scale, alpha);
                    }
                    if let Some(text) = d.text(&clock(p.start), &style(18, "500", 0.0, ink)) {
                        text.draw_scaled(d, ix + 18.0 * scale, iy + 58.0 * scale, scale, 0.75 * alpha);
                    }
                }
            }
        }
        // The current-time ruler is pinned, not part of the scrolling rows.
        d.clip(Some(full_view));
        if (win..win_end).contains(&t) {
            let x = FG_LINE + x_of(t);
            d.plate(&Plate { h: 2.0, radius: 0.0, ..NOW_LINE }, x, FG_TOP, 2.0, 570.0, 1.0);
            d.plate(&NOW_LINE, x - 5.0, FG_TOP, 12.0, 12.0, 1.0);
        }
        d.clip(None);
    }

    fn wrap(&mut self, d: &mut Draw, text: &str, max_w: f32) -> (String, String) {
        if let Some(done) = self.wrapped.get(text) {
            return done.clone();
        }
        let words: Vec<&str> = text.split_whitespace().collect();
        let style = style(26, "500", 0.0, WHITE);
        let (mut lo, mut hi) = (1, words.len());
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            if d.text(&words[..mid].join(" "), &style).is_some_and(|t| t.advance <= max_w) {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        let done = (words[..lo.min(words.len())].join(" "), words[lo.min(words.len())..].join(" "));
        if self.wrapped.len() > 200 {
            self.wrapped.clear();
        }
        self.wrapped.insert(text.to_string(), done.clone());
        done
    }

    fn draw_rail(&mut self, d: &mut Draw, now: u32, interactive: bool) {
        let open = self.rail.at(now);
        if interactive && open > 0.0 {
            let x = -RAIL_W * (1.0 - open);
            d.fill(x, 0.0, RAIL_W, DESIGN_H, 0.0, [12.0 / 255.0, 14.0 / 255.0, 24.0 / 255.0, 0.94]);
            self.pointer_hits.add(PointerTarget::Block, [0.0, 0.0, x + RAIL_W, DESIGN_H], None);
        }
        let target = if interactive && self.on_rail { self.rail_items().get(self.rail_at).map(|i| i.0) } else { None };
        self.rail_lift.select(target, &d.look, self.reduce_motion, now);
        let rail_top = if self.over_live_tv { 150.0 } else { 200.0 };
        for (k, (view, label, glyph)) in self.rail_items().iter().enumerate() {
            let y = rail_top + k as f32 * RAIL_STEP;
            let on = *view == self.view;
            // Overlay Full has no rail. Fade only the outgoing pressed choice;
            // it remains visible through the attack and cannot receive input.
            if !interactive && !on {
                continue;
            }
            let focused = !interactive || (self.on_rail && k == self.rail_at);
            let target = PressTarget::Rail(*view);
            let label_text = d.text(label, &style(30, "600", 0.0, if focused { FOCUS_INK } else { WHITE }));
            let open_w = label_text.map_or(252.0, |t| (72.0 + t.advance + 28.0).max(252.0));
            let w = if self.on_rail { open_w } else if interactive { RAIL_ITEM } else { RAIL_ITEM + (open_w - RAIL_ITEM) * open };
            let hit_w = if self.on_rail || open > 0.0 { open_w } else { RAIL_ITEM };
            let depth = self.button_press.sample_for(target, now) * d.look.row_press_depth;
            let shape = PressShape::for_button(w, RAIL_ITEM);
            let (px, py) = shape.axes(depth);
            let (fx, fy) = shape.focus_axes(w, RAIL_ITEM, self.rail_lift.at(*view, now));
            let (sx, sy) = (fx * px, fy * py);
            let s = PressShape::focus_ink_scale(fx, fy);
            let ink_left = centered_press(16.0, w, fx);
            let ink_top = centered_press(y, RAIL_ITEM, fy);
            let l = centered_press(16.0, w, sx);
            let top = centered_press(y, RAIL_ITEM, sy);
            if interactive {
                self.pointer_hits.add(PointerTarget::Rail(k), [16.0, y, hit_w, RAIL_ITEM], None);
            }
            let opacity = if interactive { 1.0 } else { self.rail_exit.at(now) };
            let alpha = if focused || (on && !self.on_rail) { 1.0 } else if self.on_rail { 0.85 } else { 0.6 };
            if on {
                d.plate(&RAIL_ON, l, top, w * sx, RAIL_ITEM * sy, opacity);
            }
            if focused {
                d.plate(&RAIL_FOCUS, l, top, w * sx, RAIL_ITEM * sy, opacity);
            }
            let icon = d.glyph(glyph, 32, 1.8);
            let ink = if focused { FOCUS_INK } else { WHITE };
            d.inked_picture(icon, ink_left + 16.0 * s, ink_top + 16.0 * s, 32.0 * s, 32.0 * s, [ink[0], ink[1], ink[2], alpha * opacity]);
            if let Some(text) = label_text.filter(|t| open > 0.0 && (interactive || 72.0 + t.advance + 8.0 <= w)) {
                text.draw_scaled(d, ink_left + 72.0 * s, ink_top + 42.5 * s, s, alpha * open * opacity);
            }
        }
    }

    fn draw_typed(&mut self, d: &mut Draw, live: &Live, now: u32) {
        let ms = if self.reduce_motion { 0.0 } else { INK_FADE_MS };
        let visible = !self.typed.is_empty();
        if visible && self.typed_display.is_empty() {
            self.typed_ink.opacity((), false, 0.0, now);
        }
        if visible && self.typed != self.typed_display {
            // Digits follow remote input immediately. The field itself fades.
            self.typed_display.clone_from(&self.typed);
        }
        let alpha = self.typed_ink.opacity((), visible, ms, now);
        if alpha <= 0.0 {
            if !visible { self.typed_display.clear(); }
            return;
        }
        let hit = live.channels.iter().any(|c| c.number == self.typed_display);
        let Some(text) = d.text(&self.typed_display, &style(56, "600", 0.04, WHITE)) else { return };
        let w = (text.advance + 68.0).max(150.0);
        let (x, y) = (DESIGN_W / 2.0 - w / 2.0, 50.0);
        d.plate(&TYPED, x, y, w, 84.0, alpha);
        text.draw(d, DESIGN_W / 2.0 - text.advance / 2.0, y + 42.0 + 20.0, alpha * if hit { 1.0 } else { 0.55 });
    }
}

impl crate::App {
    pub fn open_guide(&mut self, full: bool) {
        let t = self.unix_minute();
        let mut guide = Guide::new(full, self.over_live_tv, t);
        guide.reduce_button_motion(self.settings.reduce_motion);
        self.guide = Some(guide);
        if !self.over_live_tv {
            self.raise_curtain(Some(self.draw.look.guide_wait_ms));
        }
        self.live.focus.store(0, std::sync::atomic::Ordering::Relaxed);
        self.live.guide_opened(true, &self.settings, crate::clock::unix_now());
        self.redraw = true;
        livetv::read_current_channel(|got| match got {
            Ok(Some(id)) => crate::post(move |app| {
                let count = app.live.channels.len();
                if let (Some(guide), Some(at)) = (app.guide.as_mut(), app.live.channels.iter().position(|c| c.id == id)) {
                    guide.tv_channel(at, count);
                    app.live.focus.store(guide.at(), std::sync::atomic::Ordering::Relaxed);
                }
                app.curtain_ready();
            }),
            Ok(None) => crate::post(|app| app.curtain_ready()),
            Err(why) => {
                crate::note!("guide: current channel: {}", why);
                crate::post(|app| app.curtain_ready());
            }
        });
    }

    pub fn close_guide(&mut self) {
        if let Some(guide) = self.guide.take().filter(|_| !self.over_live_tv) {
            self.lower_curtain(crate::curtain::Leaving::Guide(Box::new(guide)));
        }
        self.live.guide_opened(false, &self.settings, crate::clock::unix_now());
        self.redraw = true;
        if self.over_live_tv {
            self.close_side();
        }
    }

    pub fn guide_key(&mut self, key: Key) {
        let t = self.unix_minute();
        let Some(guide) = self.guide.as_mut() else { return };
        self.redraw = true;
        guide.reduce_button_motion(self.settings.reduce_motion);
        let outcome = guide.key(&self.draw.look, key, crate::ticks(), &self.live, t);
        self.guide_outcome(outcome);
    }

    pub fn guide_point(&mut self, x: f32, y: f32) {
        let t = self.unix_minute();
        let Some(guide) = self.guide.as_mut() else { return };
        if guide.point(&self.draw.look, x, y, crate::ticks(), &self.live, t) {
            self.live.focus.store(guide.at(), std::sync::atomic::Ordering::Relaxed);
            self.redraw = true;
        }
    }

    pub fn guide_pointer_click(&mut self, x: f32, y: f32) {
        let t = self.unix_minute();
        let Some(guide) = self.guide.as_mut() else { return };
        guide.reduce_button_motion(self.settings.reduce_motion);
        if let Some(outcome) = guide.pointer_click(&self.draw.look, x, y, crate::ticks(), &self.live, t) {
            self.redraw = true;
            self.guide_outcome(outcome);
        }
    }

    fn guide_outcome(&mut self, outcome: Outcome) {
        let Some(guide) = self.guide.as_ref() else { return };
        self.live.focus.store(guide.at(), std::sync::atomic::Ordering::Relaxed);
        match outcome {
            Outcome::Stay => {}
            Outcome::Close => self.close_guide(),
            Outcome::Mode(_) if self.over_live_tv => {}
            Outcome::Mode(full) => self.edit_settings(|c| {
                c.insert("guideFull".into(), serde_json::json!(full));
            }),
            Outcome::OpenAfterPress(id) => {
                if let Some(guide) = self.guide.as_mut() {
                    guide.press_tune = Some((id, crate::ticks()));
                }
            }
            Outcome::Open(id) => {
                if !guide.over_live_tv() {
                    self.watch(id);
                } else if let Some(ticket) = self.guide.as_mut().and_then(Guide::begin_watch) {
                    // Keep this overlay visible until the TV accepts the tune.
                    // A failing tune leaves the Guide open to show its notice.
                    self.watch_from_overlay_guide(id, ticket);
                }
            }
        }
    }

    pub fn guide_wait_ms(&mut self) -> Option<u32> {
        let now = crate::ticks();
        let guide = self.guide.as_mut()?;
        guide.reduce_button_motion(self.settings.reduce_motion);
        let tune_wait = guide.pending_tune_wait(now);
        let typed_wait = guide.wake_in(now);
        if let Some(0) = tune_wait {
            if let Some((id, _)) = guide.press_tune.take() {
                self.guide_outcome(Outcome::Open(id));
            }
        }
        let waited = tune_wait.into_iter().chain(typed_wait).min()?;
        if waited == 0 {
            self.redraw = true;
        }
        Some(waited.max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT_21_17: u64 = 1_795_555_020;
    const AT_21_00: u64 = 1_795_554_000;

    #[test]
    fn overlay_guide_accepts_only_one_tune_and_ignores_a_previous_guides_result() {
        let mut closed = Guide::new(false, true, AT_21_17);
        let old = closed.begin_watch().unwrap();
        let mut reopened = Guide::new(false, true, AT_21_17);
        let current = reopened.begin_watch().unwrap();
        assert!(reopened.begin_watch().is_none());
        assert!(!reopened.finish_watch(&old));
        assert!(reopened.finish_watch(&current));
        assert!(reopened.begin_watch().is_some());
    }

    fn channel(n: usize) -> Channel {
        Channel { id: format!("1_41_{n}_1_1_1_1"), signal: format!("{n}_1_1"), number: n.to_string(), name: format!("Channel {n}"), logo_path: None }
    }

    fn programme(title: &str, from_min: u64, to_min: u64) -> Programme {
        Programme { title: title.into(), start: AT_21_00 + from_min * 60, end: AT_21_00 + to_min * 60, subs: false, ad: false, desc: String::new() }
    }

    fn live_with(listing: Vec<Programme>) -> Live {
        let mut live = Live::new();
        live.channels = (1..=3).map(channel).collect();
        live.listings = [("1_1_1".to_string(), listing)].into();
        live
    }

    #[test]
    fn listing_and_schedule_focus_faces_fit_between_the_fade_shoulders() {
        for (count, view_h, pad, step, h) in [
            (IN_VIEW, 804.0, 12.0, ROW_STEP, ROW_H),
            (OVER_IN_VIEW, OVER_ROWS_VIEW.3, 12.0, ROW_STEP, ROW_H),
            (FG_IN_VIEW, 570.0, 10.0, FG_STEP, FG_ROW_H),
        ] {
            // Above the default lift overshoot; include the most expansive
            // permitted press rebound and one display-independent AA pixel.
            let (_, lift) = PressShape::Bar.focus_axes(200.0, h, 1.10);
            let (_, press) = PressShape::Bar.axes(-0.015);
            let over = h * (lift * press - 1.0) / 2.0 + 1.0;
            assert!(pad > over);
            assert!(pad + (count - 1) as f32 * step + h + over < view_h);
        }
    }

    #[test]
    fn guide_draws_one_neighbor_per_side_for_fixed_edge_fades() {
        assert_eq!(rows_in_view(0.0, 6, 40), 0..7);
        assert_eq!(rows_in_view(12.5, 6, 40), 11..19);
        assert_eq!(rows_in_view(36.0, 6, 40), 35..40);
        assert_eq!(rows_in_view(0.0, 6, 3), 0..3);
        assert_eq!(rows_in_view(0.0, 6, 0), 0..0);
    }

    #[test]
    fn guide_wheel_scrolls_the_visible_rows_without_changing_channel_or_airtime() {
        let look = Look::defaults();
        for (full, over) in [(false, false), (false, true), (true, true)] {
            let mut guide = Guide::new(full, over, AT_21_17);
            guide.tv_channel(2, 32);
            let before = (guide.at, guide.win, guide.anchor, guide.on_rail);
            let start = guide.scroll.to_value();
            assert!(guide.wheel(1, 32, &look, 0).is_some());
            assert_eq!(guide.scroll.to_value(), start + 1.0);
            assert_eq!((guide.at, guide.win, guide.anchor, guide.on_rail), before);
            guide.wheel(i32::MAX, 32, &look, 1);
            assert_eq!(guide.scroll.to_value(), (32 - guide.list_window().0) as f32);
            assert!(guide.wheel(i32::MAX, 32, &look, 2).is_none());
            guide.wheel(i32::MIN, 32, &look, 3);
            assert_eq!(guide.scroll.to_value(), 0.0);
        }
    }

    #[test]
    fn the_focused_row_stays_at_its_place_until_the_list_runs_out() {
        assert_eq!(window_top(40, 1, 6, 2), 0);
        assert_eq!(window_top(40, 10, 6, 2), 8);
        assert_eq!(window_top(40, 39, 6, 2), 34);
        assert_eq!(window_top(4, 3, 6, 2), 0);
    }

    #[test]
    fn the_full_guide_draws_only_programmes_that_overlap_its_two_hours() {
        let list = vec![programme("Before", 0, 30), programme("Across", 20, 40), programme("In", 40, 60), programme("At the end", 150, 180), programme("After", 160, 200)];
        let titles: Vec<&str> = in_window(&list, AT_21_00 + 30 * 60, AT_21_00 + 150 * 60).iter().map(|p| p.title.as_str()).collect();
        assert_eq!(titles, ["Across", "In"]);
    }

    #[test]
    fn a_programme_later_on_says_how_long_until_it_starts() {
        assert_eq!(starts_in(&programme("Film", 43, 90), AT_21_17), "in 26 min");
        assert_eq!(starts_in(&programme("Film", 137, 180), AT_21_17), "in 2 hr");
        assert_eq!(starts_in(&programme("Film", 140, 180), AT_21_17), "in 2 hr 3 min");
    }

    #[test]
    fn typed_digits_build_a_number_of_up_to_four_and_the_fifth_starts_again() {
        assert_eq!(typed_next("", 1), "1");
        assert_eq!(typed_next("10", 1), "101");
        assert_eq!(typed_next("1011", 7), "7");
    }

    #[test]
    fn a_typed_number_moves_the_focus_to_that_channel_and_ok_opens_it() {
        let live = live_with(Vec::new());
        let mut guide = Guide::new(false, false, AT_21_17);
        assert_eq!(guide.key(&Look::defaults(), Key::Digit(3), 0, &live, AT_21_17), Outcome::Stay);
        assert_eq!(guide.at(), 2);
        assert_eq!(guide.key(&Look::defaults(), Key::Ok, 0, &live, AT_21_17), Outcome::OpenAfterPress("1_41_3_1_1_1_1".into()));
    }

    #[test]
    fn right_in_the_full_guide_steps_through_programmes_and_left_past_now_opens_the_rail() {
        let live = live_with(vec![programme("News", 0, 30), programme("Film", 30, 150), programme("Late", 150, 180)]);
        let mut guide = Guide::new(true, false, AT_21_17);
        let look = Look::defaults();
        guide.key(&look, Key::Right, 0, &live, AT_21_17);
        assert_eq!((guide.anchor, guide.win), (AT_21_00 + 30 * 60, AT_21_00));
        guide.key(&look, Key::Right, 0, &live, AT_21_17);
        assert_eq!((guide.anchor, guide.win), (AT_21_00 + 150 * 60, AT_21_00 + 120 * 60));
        for _ in 0..4 {
            guide.key(&look, Key::Left, 0, &live, AT_21_17);
        }
        assert!(guide.on_rail);
        assert_eq!(guide.key(&look, Key::Ok, 0, &live, AT_21_17), Outcome::Stay);
        guide.key(&look, Key::Left, 0, &live, AT_21_17);
        guide.key(&look, Key::Up, 0, &live, AT_21_17);
        assert_eq!(guide.key(&look, Key::Ok, 0, &live, AT_21_17), Outcome::Mode(false));
    }
    #[test]
    fn only_the_small_live_tv_guide_has_a_clickable_backdrop() {
        let guide = Guide::new(false, true, AT_21_17);
        assert!(!guide.backdrop_at(879.0));
        assert!(guide.backdrop_at(880.0));
        assert!(!Guide::new(true, true, AT_21_17).backdrop_at(1800.0));
        assert!(!Guide::new(false, false, AT_21_17).backdrop_at(1800.0));
    }

    #[test]
    fn pointer_hover_uses_only_the_drawn_row_without_scrolling() {
        let mut live = live_with(Vec::new());
        live.channels = (1..=20).map(channel).collect();
        let mut guide = Guide::new(false, false, AT_21_17);
        let look = Look::defaults();
        guide.scroll.set(3.5);
        guide.pointer_channels.insert(8, live.channels[8].id.clone());
        guide.pointer_hits.add(PointerTarget::Channel(8), [120.0, 910.0, 724.0, 120.0], Some([200.0, 960.0]));

        assert!(!guide.pointer_target(350.0, 975.0));
        assert_eq!(guide.pointer_click(&look, 350.0, 975.0, 5, &live, AT_21_17), None);
        assert!(guide.point(&look, 350.0, 945.0, 5, &live, AT_21_17));
        assert_eq!(guide.at(), 8);
        assert_eq!(guide.scroll.at(5), 3.5);
        assert_eq!(guide.pointer_click(&look, 350.0, 945.0, 6, &live, AT_21_17), Some(Outcome::OpenAfterPress(live.channels[8].id.clone())));

        let old_target = guide.pointer_hit(350.0, 945.0);
        live.channels.swap(7, 8);
        assert_eq!(guide.pointer_click(&look, 350.0, 945.0, 7, &live, AT_21_17), Some(Outcome::Stay));
        guide.pointer_channels.insert(8, live.channels[8].id.clone());
        assert_ne!(guide.pointer_hit(350.0, 945.0), old_target);
    }

    #[test]
    fn full_guide_pointer_respects_the_overlay_tuning_rule() {
        let live = live_with(vec![programme("News", 0, 30), programme("Film", 30, 90)]);
        let list = &live.listings["1_1_1"];
        let look = Look::defaults();
        for over in [false, true] {
            let mut guide = Guide::new(true, over, AT_21_17);
            guide.pointer_channels.insert(0, live.channels[0].id.clone());
            for (i, p) in list.iter().enumerate() {
                guide.pointer_hits.add(PointerTarget::Programme { row: 0, start: p.start, end: p.end }, [500.0 + i as f32 * 150.0, 460.0, 142.0, 70.0], None);
            }
            assert_eq!(guide.pointer_click(&look, 645.0, 500.0, 5, &live, AT_21_17), None);
            let playing = Some(Outcome::Open(live.channels[0].id.clone()));
            assert_eq!(guide.pointer_click(&look, 700.0, 500.0, 5, &live, AT_21_17), if over { Some(Outcome::Stay) } else { playing.clone() });
            assert_eq!(guide.anchor, list[1].start);
            assert_eq!(guide.pointer_click(&look, 550.0, 500.0, 6, &live, AT_21_17), playing);
            assert_eq!(guide.anchor, AT_21_17);
        }
    }

    #[test]
    fn the_rail_receives_pointer_input_above_covered_rows() {
        let mut guide = Guide::new(false, false, AT_21_17);
        let live = live_with(Vec::new());
        let look = Look::defaults();
        guide.pointer_channels.insert(0, live.channels[0].id.clone());
        guide.pointer_hits.add(PointerTarget::Channel(0), [100.0, 200.0, 800.0, 150.0], None);
        guide.pointer_hits.add(PointerTarget::Block, [0.0, 0.0, 340.0, DESIGN_H], None);
        guide.pointer_hits.add(PointerTarget::Rail(1), [16.0, 276.0, 300.0, 64.0], None);

        assert!(!guide.pointer_target(150.0, 250.0));
        assert_eq!(guide.pointer_click(&look, 150.0, 250.0, 5, &live, AT_21_17), Some(Outcome::Stay));
        assert!(guide.point(&look, 150.0, 310.0, 6, &live, AT_21_17));
        assert!(guide.on_rail);
        assert_eq!(guide.view, View::NowNext);
        assert_eq!(guide.pointer_click(&look, 150.0, 310.0, 7, &live, AT_21_17), Some(Outcome::Mode(true)));
        assert_eq!(guide.view, View::Full);
        assert!(!guide.pointer_target(150.0, 310.0));
    }


    #[test]
    fn a_channel_button_presses_with_ok_or_pointer_but_preview_and_programme_do_not() {
        let live = live_with(vec![programme("News", 0, 30)]);
        let look = Look::defaults();
        let id = live.channels[0].id.clone();
        let target = PressTarget::Channel(channel_key(&id));
        let started = 10;
        let peak = started + ButtonPress::<PressTarget>::ATTACK_MS;
        for full in [false, true] {
            let mut guide = Guide::new(full, false, AT_21_17);
            guide.pointer_channels.insert(0, id.clone());
            guide.pointer_hits.add(PointerTarget::Channel(0), [100.0, 200.0, 250.0, 70.0], None);
            let _ = guide.point(&look, 150.0, 250.0, started, &live, AT_21_17);
            assert!(!guide.button_press.active(peak));
            if full {
                assert_eq!(guide.key(&look, Key::Ok, started, &live, AT_21_17), Outcome::Open(id.clone()));
                assert!(!guide.button_press.active(peak));
            } else {
                assert_eq!(guide.key(&look, Key::Ok, started, &live, AT_21_17), Outcome::OpenAfterPress(id.clone()));
                assert!(guide.button_press.scale_for(target, peak) < 1.0);
                guide.button_press.clear();
            }
            assert_eq!(guide.pointer_click(&look, 150.0, 250.0, started, &live, AT_21_17), Some(Outcome::OpenAfterPress(id.clone())));
            assert!(guide.button_press.scale_for(target, peak) < 1.0);
            assert_eq!(guide.button_press.scale_for(PressTarget::Rail(View::Full), peak), 1.0);
            guide.press_tune = Some((id.clone(), started));
            assert_eq!(guide.pending_tune_wait(peak - 1), Some(1));
            assert_eq!(guide.pending_tune_wait(peak), Some(0));

            guide.press_tune = None;
            guide.button_press.clear();
            guide.pointer_hits.add(PointerTarget::Preview(0), [100.0, 280.0, 250.0, 70.0], None);
            assert_eq!(guide.pointer_click(&look, 150.0, 310.0, started, &live, AT_21_17), Some(Outcome::Open(id.clone())));
            assert!(!guide.button_press.active(peak));

            guide.reduce_button_motion(true);
            assert_eq!(guide.pointer_click(&look, 150.0, 250.0, started, &live, AT_21_17), Some(Outcome::Open(id.clone())));
            assert!(!guide.button_press.active(peak));
        }
    }

    #[test]
    fn rail_press_persists_across_immediate_overlay_view_switch_and_respects_reduce_motion() {
        let live = live_with(Vec::new());
        let look = Look::defaults();
        let started = 10;
        let peak = started + ButtonPress::<PressTarget>::ATTACK_MS;
        for reduce in [false, true] {
            let mut guide = Guide::new(false, true, AT_21_17);
            guide.reduce_button_motion(reduce);
            guide.open_rail(0);
            guide.rail_at = 2;
            assert_eq!(guide.key(&look, Key::Ok, started, &live, AT_21_17), Outcome::Stay);
            assert_eq!(guide.view, View::Full);
            assert!(!guide.on_rail);
            assert_eq!(guide.button_press.sample_for(PressTarget::Rail(View::Full), peak) > 0.0, !reduce);
            assert_eq!(guide.button_press.sample_for(PressTarget::Rail(View::Now), peak), 0.0);
            assert_eq!(guide.rail_exit.at(started), if reduce { 0.0 } else { 1.0 });
            assert_eq!(guide.rail_exit.at(peak), guide.rail_exit.at(started));
            assert_eq!(guide.rail_exit.at(peak + 100), 0.0);
        }
    }
}
