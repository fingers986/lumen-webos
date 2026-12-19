use crate::anim::{Anim, ButtonPress, InkFades, INK_FADE_MS, Spring, TileTap, TileWobble, EASE_OUT, EASE_SCROLL};
use crate::apps::{background_of, kept_icon_name, tile_backdrop, App, Icon};
use crate::draw::{DEFAULT_SCROLL_FADE, FOCUS_FACE_GRAY, decoded, Decoded, Draw, Plate, Style};
use crate::ffi::*;
use crate::gfx::{Tex, DESIGN_H, DESIGN_W};
use crate::home::{Key, KeySource};
use crate::liquid::{focus_row as animate_row_focus, PressShape};
use crate::livetv::DEFAULT_ROW_CHANNELS;
use crate::settings_options::{self as opts, cities_in, group_named, City, Facts, Group, Kind, Opt, GROUPS};
use crate::settings_tv::{self as tv, Shared};
use crate::text::Shadow;
use crate::thumbs::Thumbs;
use crate::tile_motion::{set_tile_lift, APP_TILE_FOCUS_SCALE};
use crate::{root, store};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{hash_map::DefaultHasher, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

const NATIVE_DIR: &str = "/media/developer/apps/usr/palm/applications/com.fingers986.lumen.native";
const ROWS_EDGE: f32 = 125.0;
const HEADER_TOP: f32 = 84.0;
const HEADER_CONTROL_Y: f32 = HEADER_TOP + 36.0;
const VIEW_X: f32 = 810.0;
const VIEW_TOP: f32 = 170.0;
const VIEW_H: f32 = 840.0;
const LIST_LEFT: f32 = VIEW_X - 40.0;
const LIST_SLIDE: f32 = 64.0;
const TRACK_TOP: f32 = 12.0;
const ROW_X: f32 = VIEW_X + 50.0;
const ROW_W: f32 = DESIGN_W - ROWS_EDGE - 50.0 - ROW_X;
const ROW_H: f32 = 70.0;
const ROW_STEP: f32 = 84.0;
const ROW_PAD: f32 = 34.0;
const SHADOW_ROOM: f32 = 48.0;
const LIST_ROWS_IN_VIEW: usize = ((VIEW_H - SHADOW_ROOM) / ROW_STEP) as usize;
const TILE_VIEW_TOP_ROOM: f32 = 20.0;
const UNINSTALL_CONFIRM: &str = "Press OK again to uninstall";
const VALUE_MAX: f32 = 380.0;
const SIDE_W: f32 = 640.0;
const CARD: f32 = 480.0;
const CARD_TOP: f32 = 210.0;
const DESCRIPTION_W: f32 = 540.0;
const DESCRIPTION_LINE: f32 = 26.0 * 1.45;
const DESCRIPTION_TOP: f32 = CARD_TOP + CARD + 40.0;
const DESCRIPTION_BOTTOM: f32 = VIEW_TOP + VIEW_H;
const SETTINGS_REST_FILL: f32 = 0.09 * 0.50;
const SETTINGS_DONE_FILL: f32 = 0.12;
const FOCUS_SHADOW: [f32; 3] = [8.0, 36.0, 0.18];
const KEY_SHADOW: [f32; 3] = [14.0, 28.0, 0.30];
const GRID_COLUMNS: usize = 6;
const TILE_W: f32 = 236.0;
const TILE_H: f32 = 142.0;
const TILE_GAP: f32 = 28.0;
const TILE_RADIUS: f32 = 34.0;
const TILE_MARGIN: f32 = 28.0;
const GRID_INSET: f32 = (DESIGN_W - 2.0 * ROWS_EDGE - (GRID_COLUMNS as f32 * TILE_W + (GRID_COLUMNS - 1) as f32 * TILE_GAP)) / 2.0;
const GRID_LEFT: f32 = ROWS_EDGE + GRID_INSET;
const HEAD_BOTTOM: f32 = HEADER_TOP + 72.0 + 18.0;
const CONTENT_TOP: f32 = HEAD_BOTTOM + 22.0 * 1.2 + 26.0;
const GRID_VIEW_H: f32 = 720.0;
const GRID_PAD: f32 = 16.0;
const GRID_GAP: f32 = 40.0;
const GRID_STEP: f32 = TILE_H + 22.0 + 18.0 * 2.4 + GRID_GAP;
const GRID_MOVE_MS: f32 = 260.0;
const GRID_SWAY_STOP_MS: u32 = 190;
const SHADOW_REST: [f32; 3] = [8.0, 16.0, 0.30];
const SHADOW_LIFT: [f32; 3] = [26.0, 40.0, 0.46];
const INPUT_TILE: [f32; 3] = [0.19, 0.2, 0.24];
const CHIP_H: f32 = 12.0 + 22.0 * 1.2 + 12.0;
const HEADER_CONTROL_H: f32 = CHIP_H + 12.0;
const WP_COLUMNS: usize = 4;
const WP_THUMB_W: f32 = 360.0;
const WP_THUMB_H: f32 = 203.0;
const WP_COL_STEP: f32 = 360.0 + 66.67;
const WP_ROW_STEP: f32 = 203.0 + 70.0;
const WP_TITLE_GAP: f32 = 14.0;
const WP_ROW_END: f32 = WP_THUMB_H + WP_TITLE_GAP + 22.0 * 1.2;
const WP_GRID_TOP: f32 = CONTENT_TOP + GRID_PAD;
const WP_VIEW_PAD: f32 = 4.0;
const WP_VIEW_H: f32 = 2.0 * WP_ROW_STEP + WP_ROW_END + WP_VIEW_PAD;
const WP_FOCUS_ROOM: f32 = 13.0;
const WP_EDGE_FADE: f32 = DEFAULT_SCROLL_FADE;
// Restore Wallpaper's old physical top cut (y ≈ 204 on the 1080p
// canvas) for all these grids. The crossing-row fade is still 40 px.
const TILE_GRID_FADE_TOP: f32 = CONTENT_TOP - 22.0;
const TILE_GRID_FADE_CORE: f32 = TILE_GRID_FADE_TOP + DEFAULT_SCROLL_FADE;
const GRID_SEATED_TOP: f32 = CONTENT_TOP - 7.0;
const WP_PREVIOUS_END: f32 = WP_GRID_TOP + WP_VIEW_PAD - (WP_ROW_STEP - WP_ROW_END);
const WP_NEXT_TOP: f32 = WP_GRID_TOP + 3.0 * WP_ROW_STEP;
const GRID_VIEW: [f32; 2] = [TILE_GRID_FADE_TOP, CONTENT_TOP + GRID_VIEW_H + 2.0 * GRID_PAD];
const CONTENT_SWAP_MS: f32 = 220.0;
const KEY_W: f32 = 72.0;
const KEY_H: f32 = 64.0;
const KEY_GAP: f32 = 10.0;
const KEY_ROWS: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl:", "zxcvbnm./-"];
const KEY_ACTIONS: [&str; 4] = ["ABC", "Delete", "Clear", "Save"];
const FOLDER_KEYS: [&str; 5] = ["ABC", "Space", "Delete", "Clear", "Done"];
const FOLDER_NAME_ENTRY: &str = "folder-name";
const FOLDER_NAME_ICON: &str = "M3.5 7.5q0-2 2-2h4l2 2.5h7q2 0 2 2v7q0 2-2 2h-13q-2 0-2-2z";
const HINT_SELECT: &str = "OK adds or removes an item · Select Reorder to move items · Back returns";
const HINT_REORDER: &str = "OK picks up or drops an item · Select Done to finish";
const HINT_HOLDING: &str = "Remote or arrows move it · OK puts it down · Back cancels";
const HINT_WALLPAPER: &str = "Left and right change category · OK picks or unpicks · Back returns";
const WALLPAPER_CATEGORIES: [&str; 2] = ["Landscapes", "Art"];
const IMMICH_SOURCES: [(&str, &str); 5] = [("immich:recent", "Recent"), ("immich:recent-people", "Recent, with people"), ("immich:memories", "On this day"), ("immich:favorites", "Favourites"), ("immich:all", "All photos")];
const CHEVRON: &str = "M7.3 2.4L16.7 12 7.3 21.6";
const TICK: &str = "M5 12.5l4.5 4.5L19 7.5";
const SCHEDULE_KEYS: [&str; 9] = ["brightnessOn", "blDayAt", "blDay", "blEveningAt", "blEvening", "blNightAt", "blNight", "blRamp", "blEye"];

const WHITE: [f32; 3] = [1.0, 1.0, 1.0];
const INK_1: [f32; 3] = [0.933, 0.933, 0.933];
const INK_2: [f32; 3] = [0.667, 0.667, 0.667];
const FOCUS_INK: [f32; 3] = [0.067, 0.067, 0.067];
const LABEL_SHADOW: [Shadow; 2] = [Shadow { drop: 2, blur: 14, strength: 0.55 }, Shadow { drop: 0, blur: 2, strength: 0.25 }];
const TITLE: Style = Style { px: 56, weight: "600", spacing_em: -0.02, feature: "", ink: WHITE, shadows: &[] };
const ROW_TEXT: Style = Style { px: 32, weight: "500", spacing_em: -0.012, feature: "", ink: WHITE, shadows: &[] };
const ROW_FOCUS: Style = Style { ink: FOCUS_INK, ..ROW_TEXT };
const DESCRIPTION: Style = Style { px: 26, weight: "400", spacing_em: 0.0, feature: "", ink: WHITE, shadows: &[] };
const HINT: Style = Style { px: 22, weight: "400", spacing_em: 0.0, feature: "", ink: WHITE, shadows: &[] };
const BUTTON: Style = Style { px: 26, weight: "500", spacing_em: 0.0, feature: "", ink: INK_1, shadows: &[] };
const BUTTON_ON: Style = Style { weight: "600", ..BUTTON };
const TILE_LABEL: Style = Style { px: 18, weight: "600", spacing_em: -0.015, feature: "", ink: INK_1, shadows: &LABEL_SHADOW };
const CHIP: Style = Style { px: 22, weight: "500", spacing_em: 0.0, feature: "", ink: INK_1, shadows: &[] };
const CHIP_ON: Style = Style { weight: "600", ..CHIP };
const WP_TITLE: Style = Style { px: 22, weight: "400", spacing_em: 0.0, feature: "", ink: INK_2, shadows: &[] };
const WP_TITLE_FOCUS: Style = Style { ink: INK_1, ..WP_TITLE };
const WP_PLAIN: Style = Style { px: 26, weight: "400", spacing_em: 0.0, feature: "", ink: INK_2, shadows: &[] };
const KEY_TEXT: Style = Style { px: 28, weight: "500", spacing_em: 0.0, feature: "", ink: WHITE, shadows: &[] };
const KEY_FOCUS: Style = Style { ink: FOCUS_INK, ..KEY_TEXT };

#[derive(Clone, PartialEq, Debug)]
pub enum Outcome {
    Stay,
    Close,
    RenamedFolder(String, String),
    CreatedFolder(String, String),
    Setting(String, Value),
    Settings(Vec<(String, Value)>),
    Toast(String, bool),
    Restore,
    GlassLab,
}

#[derive(Clone, Copy, PartialEq, Debug, Eq, Hash)]
enum Tab {
    Apps,
    Sources,
    Channels,
}

pub struct ChannelTile {
    pub id: String,
    pub number: String,
    pub name: String,
    pub logo: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Debug, Eq, Hash)]
enum Page {
    Root,
    Group(Group),
    Grid(Tab),
    Wallpaper,
    Choice(&'static str),
    Text(&'static str),
}

struct Entry {
    page: Page,
    focus: usize,
    scroll_top: usize,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Zone {
    Button,
    Content,
    Chips,
}

struct Held {
    index: usize,
    order: Vec<String>,
    key: String,
    since: u32,
}

struct Unwobble {
    key: String,
    since: u32,
    pose: TileWobble,
}

#[derive(Clone, Copy, PartialEq)]
enum TilePressTarget {
    Grid(Tab, u64),
    Wallpaper(u64),
}

fn tile_key(id: &str) -> u64 {
    let mut hash = DefaultHasher::new();
    id.hash(&mut hash);
    hash.finish()
}

#[derive(Clone)]
enum Look {
    App(Icon, Option<[f32; 3]>, String),
    Input(String),
    Channel(String, Option<String>),
}

#[derive(Clone)]
struct Item {
    key: String,
    label: String,
    look: Look,
}

#[derive(Clone)]
struct WpEntry {
    key: String,
    title: String,
    on: bool,
    thumb: Option<(String, String)>,
    plain: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum SettingButton {
    Navigation(Page),
    Option(&'static str),
    Choice(&'static str, u64),
    Reorder(Tab),
    Category(&'static str),
    Keyboard(&'static str, usize, usize),
}

fn choice_button(id: &'static str, value: Option<&Value>, label: &str) -> SettingButton {
    let mut hash = DefaultHasher::new();
    // TV replies can reindex this list; the pulse follows the same choice value.
    match value {
        Some(v) => v.hash(&mut hash),
        None => label.hash(&mut hash),
    }
    SettingButton::Choice(id, hash.finish())
}

fn category_button(label: &str) -> Option<SettingButton> {
    WALLPAPER_CATEGORIES.into_iter().chain(["Immich"]).find(|name| *name == label).map(SettingButton::Category)
}

struct Row {
    disabled: bool,
    button: SettingButton,
    label: String,
    value: Option<String>,
    chevron: bool,
    ticked: Option<bool>,
}

enum Activate {
    Push(Page, usize),
    Option(&'static str),
}

struct ListPage {
    title: String,
    glyph: &'static str,
    rows: Vec<Row>,
    descriptions: Vec<String>,
    acts: Vec<Activate>,
}

impl ListPage {
    fn enabled(&self, index: usize) -> bool {
        self.rows.get(index).is_some_and(|row| !row.disabled)
    }

    fn enabled_at_or_near(&self, index: usize) -> Option<usize> {
        (index..self.rows.len()).find(|&i| self.enabled(i))
            .or_else(|| (0..index.min(self.rows.len())).rev().find(|&i| self.enabled(i)))
    }
}

// Sidebar descriptions and icon keys change in place, with at most one
// value visible. Preserve the painted alpha on rapid navigation.
struct DescriptionFade {
    from: String,
    target: String,
    from_alpha: f32,
    target_start_alpha: f32,
    progress: Anim,
}

impl DescriptionFade {
    fn steady(text: &str) -> Self {
        Self { from: String::new(), target: text.into(), from_alpha: 0.0, target_start_alpha: 0.0, progress: Anim::still(1.0) }
    }

    fn visible(&self, now: u32) -> (&str, f32) {
        let t = self.progress.at(now);
        if t < 0.5 {
            (&self.from, self.from_alpha * (1.0 - 2.0 * t))
        } else {
            (&self.target, self.target_start_alpha + (1.0 - self.target_start_alpha) * (2.0 * t - 1.0))
        }
    }

    fn retarget(&mut self, text: &str, ms: f32, now: u32) {
        if ms <= 0.0 {
            *self = Self::steady(text);
        } else if self.target != text {
            let progress = self.progress.at(now);
            let (shown, alpha) = self.visible(now);
            if progress < 0.5 && shown != text {
                // Only the destination changes: don't restart a fade-out.
                self.target = text.into();
                return;
            }
            let same = shown == text;
            self.from = if same { String::new() } else { shown.into() };
            self.target = text.into();
            self.from_alpha = alpha;
            self.target_start_alpha = if same { alpha } else { 0.0 };
            self.progress = Anim::still(if same { 0.5 } else { 0.0 });
            self.progress.go(1.0, ms * if same { 0.5 } else { 1.0 }, &EASE_OUT, now);
        }
    }
}

struct DepartingList {
    page: Page,
    list: ListPage,
    focus: usize,
    offset: f32,
    lift: f32,
    separate_page: bool,
    // +1 for entering a deeper list, -1 when returning to its parent.
    direction: f32,
}

fn list_transition(from: Page, to: Page) -> bool {
    matches!((from, to),
        (Page::Root, Page::Group(_)) | (Page::Group(_), Page::Root)
        | (Page::Group(_), Page::Choice(_)) | (Page::Choice(_), Page::Group(_)))
}

fn sidebar_plate_alpha(incoming: bool, outgoing: bool, entering: f32, leaving: f32) -> f32 {
    match (incoming, outgoing) {
        (true, true) => 1.0,
        (true, false) => entering,
        (false, true) => leaving,
        (false, false) => 0.0,
    }
}

fn list_motion(progress: f32, direction: f32) -> [(f32, f32); 2] {
    [
        (-direction * LIST_SLIDE * progress, 1.0 - progress),
        (direction * LIST_SLIDE * (1.0 - progress), progress),
    ]
}

struct GridScene {
    tab: Tab,
    items: Vec<Item>,
    chosen: Vec<Item>,
    offset: f32,
    focused: Option<usize>,
    selected: usize,
    reorder: bool,
}

struct WallpaperScene {
    category: usize,
    offset: f32,
    focused: Option<usize>,
}

struct ContentSwap<T> {
    old: T,
    direction: f32,
    at: u32,
    start: f32,
}

impl<T> ContentSwap<T> {
    fn progress(&self, now: u32) -> f32 {
        let left = 1.0 - self.start;
        let phase = (now.wrapping_sub(self.at) as f32 / (CONTENT_SWAP_MS * left).max(1.0)).min(1.0);
        self.start + left * crate::anim::eased(&EASE_OUT, phase)
    }

    fn poses(&self, now: u32) -> [(f32, f32); 2] {
        let p = self.progress(now);
        let [mut old, mut new] = list_motion(p, self.direction);
        // Keep adjacent artwork from shining through as doubled logos. The
        // short symmetric handoff preserves continuity on a fast reversal.
        const HANDOFF: f32 = 0.58;
        old.1 = ((HANDOFF - p) / HANDOFF).clamp(0.0, 1.0);
        new.1 = ((p - (1.0 - HANDOFF)) / HANDOFF).clamp(0.0, 1.0);
        [old, new]
    }
}

struct Lift {
    index: usize,
    anim: FocusMotion,
}

enum FocusMotion {
    Row(Spring),
    Grid(Spring),
    Other(Anim),
}

impl FocusMotion {
    fn at(&self, now: u32) -> f32 {
        match self { Self::Row(s) | Self::Grid(s) => s.at(now), Self::Other(a) => a.at(now) }
    }

    fn busy(&self, now: u32) -> bool {
        match self { Self::Row(s) | Self::Grid(s) => s.busy(now), Self::Other(a) => a.busy(now) }
    }

    fn target(&self) -> f32 {
        match self { Self::Row(s) | Self::Grid(s) => s.target(), Self::Other(a) => a.to_value() }
    }

    fn go(&mut self, to: f32, row_timing: (f32, f32), other_ms: f32, directional_departure: bool, now: u32) {
        if self.target() == to { return; }
        match self {
            Self::Row(s) if other_ms <= 1.0 => s.set(to),
            Self::Row(s) => animate_row_focus(s, to, row_timing, now),
            Self::Grid(s) if other_ms <= 1.0 => s.set(to),
            Self::Grid(s) => set_tile_lift(s, to, row_timing, false, directional_departure, now),
            Self::Other(a) => a.go(to, other_ms, &EASE_OUT, now),
        }
    }
}

#[derive(Default)]
struct WallpaperCatalog {
    categories: Vec<String>,
    rows: Vec<Rc<Vec<WpEntry>>>,
    summary: String,
}

struct Picture {
    id: String,
    url: String,
    title: String,
    category: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PointerTarget {
    Row(usize),
    Grid(usize),
    Button,
    Chip(usize),
    Wallpaper(usize),
    Key(usize, usize),
}

enum FolderNameEdit {
    Rename(String),
    Create(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum SettingsInk {
    RowTick(SettingButton),
    GridTick(Tab, u64),
    WallpaperTick(u64),
    WallpaperImage(u64),
    WallpaperTab(usize),
}

pub struct SettingsScreen {
    detail_ink: InkFades<SettingsInk, ()>,
    value_ink: InkFades<SettingButton, String>,
    pointer_hits: crate::pointer::Hits<PointerTarget>,
    config: Value,
    apps: Vec<App>,
    pub channels: Vec<ChannelTile>,
    stack: Vec<Entry>,
    zone: Zone,
    grid_index: usize,
    reordering: bool,
    reorder_return: Option<(usize, f32)>,
    held: Option<Held>,
    reorder_drag: crate::pointer::ReorderDrag,
    wp_cat: usize,
    wp_transition: Option<ContentSwap<WallpaperScene>>,
    grid_transition: Option<ContentSwap<GridScene>>,
    departing_grid: Option<GridScene>,
    departing_wallpaper: Option<WallpaperScene>,
    departing_text: Option<&'static str>,
    entering_from_full: bool,
    page_direction: f32,
    wp_index: usize,
    typed: String,
    folder_name: Option<FolderNameEdit>,
    folder_error: Option<&'static str>,
    caps: bool,
    key_at: (usize, usize),
    live: Shared,
    tv_jobs: Shared,
    side_remove_confirm: Option<(&'static str, String)>,
    started: bool,
    app_dir: String,
    pub online: bool,
    dev: bool,
    cities: Vec<City>,
    pictures: Vec<Picture>,
    wallpaper_catalog: RefCell<Option<(u32, u32, Rc<WallpaperCatalog>)>>,
    cached: Option<(u32, (u32, u32), Rc<Vec<Opt>>)>,
    generation: u32,
    enter: Anim,
    departing: Option<DepartingList>,
    departing_key: Option<(&'static str, usize, usize)>,
    press: ButtonPress<SettingButton>,
    pressed_button: Option<SettingButton>,
    description: Option<DescriptionFade>,
    sidebar_icon: Option<DescriptionFade>,
    scroll: Anim,
    lifts: Vec<Lift>,
    row_timing: (f32, f32),
    grid_scroll: Anim,
    grid_moves: HashMap<String, [Anim; 2]>,
    grid_unwobble: Option<Unwobble>,
    tile_tap: TileTap<TilePressTarget>,
    pill_x: Anim,
    pill_w: Anim,
    chip_lift: Spring,
    button_lift: Spring,
    measures: HashMap<String, f32>,
    wraps: HashMap<String, Vec<String>>,
    tile_colours: HashMap<String, Option<[f32; 3]>>,
    thumbs: Thumbs,
    drop_tiles: bool,
    reduce_motion: bool,
}

fn scaled_tile_box((x, y): (f32, f32), (width, height): (f32, f32), scale: f32) -> (f32, f32, f32, f32) {
    let (w, h) = (width * scale, height * scale);
    (x + width / 2.0 - w / 2.0, y + height / 2.0 - h / 2.0, w, h)
}

fn grid_cell_origin(i: usize) -> (f32, f32) {
    (GRID_LEFT + (i % GRID_COLUMNS) as f32 * (TILE_W + TILE_GAP),
        CONTENT_TOP + GRID_PAD + (i / GRID_COLUMNS) as f32 * GRID_STEP)
}

fn grid_header_control() -> [f32; 4] {
    let (x, _) = grid_cell_origin(GRID_COLUMNS - 1);
    [x, HEADER_CONTROL_Y - HEADER_CONTROL_H / 2.0, TILE_W, HEADER_CONTROL_H]
}

fn wallpaper_cell_x(i: usize) -> f32 {
    ROWS_EDGE + (i % WP_COLUMNS) as f32 * WP_COL_STEP
}

fn wallpaper_header_control() -> [f32; 4] {
    [wallpaper_cell_x(WP_COLUMNS - 1), HEADER_CONTROL_Y - HEADER_CONTROL_H / 2.0, WP_THUMB_W, HEADER_CONTROL_H]
}

fn wallpaper_header_segments(n: usize) -> Vec<(f32, f32)> {
    if n == 0 { return Vec::new(); }
    let [x, _, w, _] = wallpaper_header_control();
    let w = w / n as f32;
    (0..n).map(|i| (x + w * i as f32, w)).collect()
}

fn grid_tile_box(x: f32, y: f32, focus: f32, press: f32) -> (f32, f32, f32, f32) {
    scaled_tile_box((x, y), (TILE_W, TILE_H), (1.0 + (APP_TILE_FOCUS_SCALE - 1.0) * focus) * press)
}

fn grid_tile_opacity(focus: f32, checked: bool, reordering: bool) -> f32 {
    if checked || reordering { 1.0 } else { 0.75 + 0.25 * focus.clamp(0.0, 1.0) }
}

fn wallpaper_tile_box(x: f32, y: f32, focus: f32, press: f32) -> (f32, f32, f32, f32) {
    scaled_tile_box((x, y), (WP_THUMB_W, WP_THUMB_H), (1.0 + 0.1 * focus) * press)
}

fn baseline(top: f32, line: f32, px: f32) -> f32 {
    top + (line - 1.2 * px) / 2.0 + 0.95 * px
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn settings_focus_shadow(lift: f32) -> [f32; 3] {
    let [offset, blur, strength] = FOCUS_SHADOW;
    [offset, blur, strength * lift.clamp(0.0, 1.0)]
}

fn header_label_opacity(progress: f32) -> (f32, f32) {
    let incoming = smoothstep(0.0, 1.0, progress);
    (1.0 - incoming, incoming)
}

fn greyed(picture: &Decoded) -> Decoded {
    let mut rgba = picture.rgba.clone();
    for px in rgba.chunks_exact_mut(4) {
        let grey = (0.299 * px[0] as f32 + 0.587 * px[1] as f32 + 0.114 * px[2] as f32) as u8;
        px[0] = grey;
        px[1] = grey;
        px[2] = grey;
    }
    Decoded { rgba, w: picture.w, h: picture.h }
}

fn grey_of(colour: [f32; 3]) -> [f32; 3] {
    let g = 0.299 * colour[0] + 0.587 * colour[1] + 0.114 * colour[2];
    [g, g, g]
}

fn padded_glyph(icon: &Decoded, size: usize, share: f32, brighten: f32) -> Decoded {
    let mut rgba = vec![0u8; size * size * 4];
    let inner = (size as f32 * share) as usize;
    let scale = inner.max(1) as f32 / icon.w.max(icon.h) as f32;
    let (dw, dh) = (((icon.w as f32 * scale).round() as usize).max(1), ((icon.h as f32 * scale).round() as usize).max(1));
    let (left, top) = ((size - dw) / 2, (size - dh) / 2);
    let (sx, sy) = (icon.w as f32 / dw as f32, icon.h as f32 / dh as f32);
    for y in 0..dh {
        for x in 0..dw {
            // Average coverage over the destination pixel rather than
            // discarding source pixels along diagonal and curved outlines.
            let (x0, x1) = (x as f32 * sx, (x + 1) as f32 * sx);
            let (y0, y1) = (y as f32 * sy, (y + 1) as f32 * sy);
            let mut coverage = 0.0;
            let mut ink = [0.0; 3];
            for py in y0.floor() as usize..(y1.ceil() as usize).min(icon.h as usize) {
                let wy = (y1.min(py as f32 + 1.0) - y0.max(py as f32)).max(0.0);
                for px in x0.floor() as usize..(x1.ceil() as usize).min(icon.w as usize) {
                    let wx = (x1.min(px as f32 + 1.0) - x0.max(px as f32)).max(0.0);
                    let from = (py * icon.w as usize + px) * 4;
                    let a = icon.rgba[from + 3] as f32 * wx * wy;
                    coverage += a;
                    for c in 0..3 {
                        ink[c] += icon.rgba[from + c] as f32 * a;
                    }
                }
            }
            if coverage > 0.0 {
                let to = ((top + y) * size + left + x) * 4;
                // The tile shader premultiplies once, after sampling.
                for c in 0..3 {
                    rgba[to + c] = (ink[c] * brighten / coverage).clamp(0.0, 255.0).round() as u8;
                }
                rgba[to + 3] = (coverage / (sx * sy)).clamp(0.0, 255.0).round() as u8;
            }
        }
    }
    Decoded { rgba, w: size as i32, h: size as i32 }
}

fn row_window(count: usize, focus: usize, top: usize, edge_room: usize) -> usize {
    let top = top.min(count.saturating_sub(LIST_ROWS_IN_VIEW));
    let first = top + edge_room;
    let last = top + LIST_ROWS_IN_VIEW - 1 - edge_room;
    if focus < first {
        focus.saturating_sub(edge_room)
    } else if focus > last {
        (top + focus - last).min(count.saturating_sub(LIST_ROWS_IN_VIEW))
    } else {
        top
    }
}

fn grid_offset(count: usize, selected: usize, offset: f32, (columns, step, gap, viewport, end_room): (usize, f32, f32, f32, f32)) -> f32 {
    let rows = count.div_ceil(columns);
    let total = rows as f32 * step - gap;
    if total <= viewport {
        return 0.0;
    }
    let max_offset = total - viewport + end_room;
    let offset = offset.min(max_offset);
    let row = (selected / columns).min(rows - 1);
    let top = row as f32 * step;
    let bottom = top + step - gap;
    if top < offset {
        top
    } else if bottom > offset + viewport {
        if row == rows - 1 { max_offset } else { bottom - viewport }
    } else {
        offset
    }
}

// Tile grids keep their scroll/layout viewport. These are only the painted
// bounds: opaque over the visible faces/labels, then transparent in the gutter.
#[derive(Clone, Copy)]
struct TileFadeWindow {
    core: [f32; 2],
    depth: f32,
}

impl TileFadeWindow {
    fn wallpaper() -> Self {
        Self { core: [TILE_GRID_FADE_CORE, WP_GRID_TOP + WP_VIEW_H], depth: WP_EDGE_FADE }
    }

    fn settings_grid() -> Self {
        Self { core: [TILE_GRID_FADE_CORE, GRID_VIEW[1]], depth: DEFAULT_SCROLL_FADE }
    }

    fn paint_edges(self) -> [f32; 2] {
        [self.core[0] - self.depth, self.core[1] + self.depth]
    }

    // The slot, not the enlarged/rotated picture, decides when a whole row
    // leaves the viewport. This also takes the focus shadow and title away
    // with the row rather than leaving them in the gutter on their own.
    fn slot_opacity(self, top: f32, height: f32) -> f32 {
        let bottom = top + height;
        let [outer_top, _] = self.paint_edges();
        let slot_bottom = self.core[1];
        if bottom <= outer_top || top >= slot_bottom { return 0.0; }
        let upper = smoothstep(outer_top, self.core[0], bottom);
        // The original bottom is also where a row's slot stops participating.
        // Its artwork can still extend into the 40px shader fade while it travels,
        // but an idle fourth row never peeks in just because a shoulder is wider.
        let lower = 1.0 - smoothstep(slot_bottom - self.depth, slot_bottom, top);
        upper * lower
    }

    fn clip(self, d: &Draw, top_bias: f32) {
        let [top, bottom] = self.core;
        d.clip_scroll_faded_with_top_bias((0.0, top, DESIGN_W, bottom - top), self.depth, [true; 2], top_bias);
    }
}

// Keep all 40 pixels of falloff for crossing rows. Ease the upper
// ramp away only while a row is at its visible seat, leaving room for focus
// zoom without changing its position or spilling into the header.
fn tile_grid_top_bias(y: f32, seated_top: f32) -> f32 {
    let relief = TILE_GRID_FADE_CORE - seated_top;
    relief * smoothstep(TILE_GRID_FADE_TOP + WP_FOCUS_ROOM, WP_GRID_TOP, y)
}

fn wallpaper_top_bias(y: f32) -> f32 {
    tile_grid_top_bias(y, WP_GRID_TOP - WP_FOCUS_ROOM)
}

fn settings_grid_top_bias(y: f32) -> f32 {
    // Match Wallpaper's relief but make room for the Apps/Sources/Channels
    // spring overshoot and the carried tile's existing sway in Re-order.
    tile_grid_top_bias(y, GRID_SEATED_TOP)
}

fn wallpaper_row_alpha(y: f32) -> f32 {
    let a = smoothstep(WP_PREVIOUS_END, WP_PREVIOUS_END + WP_EDGE_FADE, y + WP_ROW_END);
    let b = 1.0 - smoothstep(WP_NEXT_TOP - WP_EDGE_FADE, WP_NEXT_TOP, y);
    a * b
}

fn wallpaper_visible_indices(offset: f32, len: usize) -> std::ops::Range<usize> {
    let first = (((offset + WP_VIEW_PAD) / WP_ROW_STEP - 1.0).floor() + 1.0) as usize;
    let last = ((offset / WP_ROW_STEP + 3.0) - 0.00001).ceil() as usize;
    (first * WP_COLUMNS).min(len)..(last * WP_COLUMNS).min(len)
}

fn description_line_height(lines: usize) -> f32 {
    DESCRIPTION_LINE.min((DESCRIPTION_BOTTOM - DESCRIPTION_TOP) / lines.max(1) as f32)
}

impl SettingsScreen {
    pub fn new(config: Value, apps: Vec<App>, now: u32) -> SettingsScreen {
        let reduce_motion = config["reduceMotion"].as_bool() == Some(true);
        let mut enter = Anim::still(0.0);
        enter.go(1.0, if reduce_motion { 1.0 } else { 220.0 }, &EASE_OUT, now);
        SettingsScreen {
            pointer_hits: crate::pointer::Hits::new(),
            config: if config.is_object() { config } else { json!({}) },
            apps,
            channels: Vec::new(),
            stack: vec![Entry { page: Page::Root, focus: 0, scroll_top: 0 }],
            zone: Zone::Content,
            grid_index: 0,
            reordering: false,
            reorder_return: None,
            held: None,
            reorder_drag: Default::default(),
            wp_cat: 0,
            wp_transition: None,
            grid_transition: None,
            departing_grid: None,
            departing_wallpaper: None,
            departing_text: None,
            entering_from_full: false,
            page_direction: 1.0,
            wp_index: 0,
            typed: String::new(),
            folder_name: None,
            folder_error: None,
            caps: false,
            key_at: (1, 0),
            live: Shared::default(),
            tv_jobs: Shared::default(),
            started: false,
            app_dir: String::new(),
            online: true,
            dev: cfg!(feature = "dev"),
            cities: Vec::new(),
            pictures: Vec::new(),
            wallpaper_catalog: RefCell::new(None),
            cached: None,
            generation: 0,
            enter,
            departing: None,
            departing_key: None,
            press: ButtonPress::settings(),
            pressed_button: None,
            side_remove_confirm: None,
            description: Some(DescriptionFade::steady("")),
            sidebar_icon: None,
            scroll: Anim::still(0.0),
            lifts: vec![Lift { index: 0, anim: FocusMotion::Row(Spring::still(1.0)) }],
            row_timing: {
                let look = crate::look::Look::defaults();
                (look.row_lift_ms, look.row_lift_bounce)
            },
            grid_scroll: Anim::still(0.0),
            grid_moves: HashMap::new(),
            grid_unwobble: None,
            detail_ink: InkFades::default(),
            value_ink: InkFades::default(),
            tile_tap: TileTap::new(),
            pill_x: Anim::still(-1.0),
            pill_w: Anim::still(0.0),
            chip_lift: Spring::still(0.0),
            button_lift: Spring::still(0.0),
            measures: HashMap::new(),
            wraps: HashMap::new(),
            tile_colours: HashMap::new(),
            thumbs: Thumbs::default(),
            drop_tiles: false,
            reduce_motion,
        }
    }

    pub(crate) fn with_tv_jobs(mut self, jobs: Shared) -> Self {
        self.tv_jobs = jobs;
        self
    }

    pub(crate) fn rename_folder(config: Value, name: String, now: u32) -> Self {
        Self::folder_editor(config, FolderNameEdit::Rename(name), now)
    }

    pub(crate) fn new_folder(config: Value, app_id: String, now: u32) -> Self {
        Self::folder_editor(config, FolderNameEdit::Create(app_id), now)
    }

    fn folder_editor(config: Value, action: FolderNameEdit, now: u32) -> Self {
        let mut screen = Self::new(config, Vec::new(), now);
        screen.stack[0].page = Page::Text(FOLDER_NAME_ENTRY);
        if let FolderNameEdit::Rename(name) = &action {
            screen.typed = name.clone();
        }
        screen.folder_name = Some(action);
        screen.lifts = vec![Lift { index: screen.focus_code(), anim: FocusMotion::Row(Spring::still(1.0)) }];
        screen
    }

    fn keyboard_actions(&self) -> &'static [&'static str] {
        if self.folder_name.is_some() { &FOLDER_KEYS } else { &KEY_ACTIONS }
    }

    fn start(&mut self, d: &Draw) {
        self.row_timing = (d.look.row_lift_ms, d.look.row_lift_bounce);
        if self.started {
            return;
        }
        self.started = true;
        self.app_dir = d.app_dir.clone();
        if self.folder_name.is_some() {
            return;
        }
        self.cities = cities_in(&std::fs::read_to_string(format!("{}/assets/cities.tsv", d.app_dir)).unwrap_or_default());
        self.pictures = std::fs::read_to_string(format!("{}/assets/wallpapers.tsv", d.app_dir))
            .unwrap_or_default()
            .lines()
            .filter_map(|line| {
                let f: Vec<&str> = line.split('\t').collect();
                (f.len() >= 5 && WALLPAPER_CATEGORIES.contains(&f[4])).then(|| Picture { id: f[0].into(), url: f[1].into(), title: f[2].into(), category: f[4].into() })
            })
            .collect();
        // An input event may have built an empty catalogue before asset loading.
        self.wallpaper_catalog.get_mut().take();
        let tv_dir = if cfg!(feature = "webos") { NATIVE_DIR.to_string() } else { d.app_dir.clone() };
        tv::read_tv(&self.tv_jobs, &tv_dir);
        tv::read_side(&self.tv_jobs, self.online);
        tv::read_inputs(&self.live);
        tv::read_immich(&self.live);
    }

    pub(crate) fn refresh_remote_settings(&self) {
        if self.page() == Page::Group(Group::SideApps) {
            tv::read_tv(&self.tv_jobs, &self.tv_dir());
        }
    }

    fn tv_dir(&self) -> String {
        if cfg!(feature = "webos") {
            NATIVE_DIR.to_string()
        } else {
            self.app_dir.clone()
        }
    }

    fn selected_tile_press_target(&self) -> Option<TilePressTarget> {
        if self.zone != Zone::Content { return None; }
        match self.page() {
            Page::Grid(tab) => self.grid_list(tab).0.get(self.grid_index)
                .map(|item| TilePressTarget::Grid(tab, tile_key(&item.key))),
            Page::Wallpaper => self.wp_list(self.wp_cat).get(self.wp_index)
                .map(|entry| TilePressTarget::Wallpaper(tile_key(&entry.key))),
            _ => None,
        }
    }

    pub(crate) fn begin_tile_press(&mut self, now: u32) -> bool {
        let Some(target) = self.selected_tile_press_target() else { return false; };
        self.tile_tap.begin(target, now);
        true
    }

    pub(crate) fn tile_press_is_current(&self) -> bool {
        self.tile_tap.held_target().is_some_and(|held| self.selected_tile_press_target() == Some(held))
    }

    pub(crate) fn cancel_tile_press(&mut self, now: u32) -> bool {
        self.tile_tap.release(now)
    }

    fn selected_button(&mut self) -> Option<SettingButton> {
        match self.page() {
            Page::Root | Page::Group(_) | Page::Choice(_) => {
                let focus = self.focus();
                self.list_page()?.rows.get(focus).filter(|row| !row.disabled).map(|row| row.button)
            }
            Page::Grid(tab) if self.zone == Zone::Button => Some(SettingButton::Reorder(tab)),
            Page::Wallpaper if self.zone == Zone::Chips => {
                self.wallpaper_catalog().categories.get(self.wp_cat).and_then(|name| category_button(name))
            }
            Page::Text(id) => Some(SettingButton::Keyboard(id, self.key_at.0, self.key_at.1)),
            _ => None,
        }
    }

    pub(crate) fn begin_confirmation(&mut self, now: u32) -> bool {
        if self.begin_tile_press(now) { return true; }
        {
            if let Some(button) = self.selected_button().filter(|_| !self.reduce_motion) {
                self.pressed_button = Some(button);
                self.press.begin(button, now);
            }
        }
        false
    }

    pub(crate) fn release_confirmation(&mut self, now: u32) -> bool {
        let a = self.cancel_tile_press(now);
        let b = self.press.release(now);
        a || b
    }

    fn tap_tile(&mut self, target: TilePressTarget, now: u32) {
        if self.reduce_motion { self.tile_tap.clear(); } else { self.tile_tap.trigger(target, now); }
    }

    fn tile_press_scale(&self, target: TilePressTarget, now: u32) -> f32 {
        if self.reduce_motion { 1.0 } else { self.tile_tap.scale_for(target, now) }
    }

    fn grid_tile_pos(&self, i: usize, key: &str, now: u32) -> (f32, f32) {
        let slide = self.grid_moves.get(key).filter(|_| !self.reduce_motion);
        let [dx, dy] = slide.map_or([0.0, 0.0], |a| a.map(|a| a.at(now)));
        let (x, y) = grid_cell_origin(i);
        (x + dx, y + dy - self.grid_scroll.at(now))
    }

    fn unwind_grid_hold(&mut self, held: &Held, now: u32) {
        self.grid_unwobble = (!self.reduce_motion).then(|| Unwobble {
            key: held.key.clone(), since: now, pose: TileWobble::ramped(now.wrapping_sub(held.since)),
        });
    }

    fn grid_tile_wobble(&self, key: &str, now: u32) -> TileWobble {
        if self.reduce_motion { return TileWobble::default(); }
        if let Some(held) = self.held.as_ref().filter(|h| h.key == key) {
            return TileWobble::ramped(now.wrapping_sub(held.since));
        }
        self.grid_unwobble.as_ref().filter(|h| h.key == key).map_or_else(TileWobble::default, |h| {
            let t = (now.wrapping_sub(h.since) as f32 / GRID_SWAY_STOP_MS as f32).clamp(0.0, 1.0);
            h.pose.scaled((1.0 - t).powi(3))
        })
    }

    fn animate_grid_order(&mut self, tab: Tab, before: &[String], now: u32) {
        let (after, _) = self.grid_list(tab);
        let positions: HashMap<&str, usize> = after.iter().enumerate().map(|(i, item)| (item.key.as_str(), i)).collect();
        let old_lifts = std::mem::take(&mut self.lifts);
        self.lifts = old_lifts.into_iter().filter_map(|mut lift| {
            lift.index = *positions.get(before.get(lift.index)?.as_str())?;
            Some(lift)
        }).collect();
        let old_moves = std::mem::take(&mut self.grid_moves);
        if self.reduce_motion { return; }
        for (from, key) in before.iter().enumerate() {
            let Some(&to) = positions.get(key.as_str()) else { continue };
            let (x0, y0) = grid_cell_origin(from);
            let (x1, y1) = grid_cell_origin(to);
            let [dx, dy] = old_moves.get(key).map_or([0.0, 0.0], |a| a.map(|a| a.at(now)));
            let (dx, dy) = (x0 + dx - x1, y0 + dy - y1);
            if dx == 0.0 && dy == 0.0 { continue; }
            let mut move_xy = [Anim::still(dx), Anim::still(dy)];
            for a in &mut move_xy { a.go(0.0, GRID_MOVE_MS, &EASE_SCROLL, now); }
            self.grid_moves.insert(key.clone(), move_xy);
        }
    }

    fn ms(&self, ms: f32) -> f32 {
        if self.reduce_motion {
            1.0
        } else {
            ms
        }
    }

    fn press_button(&mut self, button: SettingButton, now: u32) {
        if !self.reduce_motion {
            self.pressed_button = Some(button);
            self.press.trigger(button, now);
        }
    }

    fn button_axes(&self, button: SettingButton, shape: PressShape, depth: f32, now: u32) -> (f32, f32) {
        shape.axes(if self.reduce_motion { 0.0 } else { self.press.sample_for(button, now) * depth })
    }

    fn header_focus(&mut self, chip: bool, focused: bool, now: u32) {
        let lift = if chip { &mut self.chip_lift } else { &mut self.button_lift };
        let want = f32::from(focused);
        if self.reduce_motion { lift.set(want); } else { animate_row_focus(lift, want, self.row_timing, now); }
    }

    #[cfg(test)]
    fn press_scale(&self, button: SettingButton, now: u32) -> f32 {
        if self.reduce_motion { 1.0 } else { self.press.scale_for(button, now) }
    }

    fn press_active(&self, now: u32) -> bool {
        !self.reduce_motion && self.press.active(now)
    }

    fn options(&mut self) -> Rc<Vec<Opt>> {
        let (Ok(live), Ok(jobs)) = (self.live.lock(), self.tv_jobs.lock()) else { return Rc::new(Vec::new()) };
        let changed = (live.changed, jobs.changed);
        if let Some((generation, seen, all)) = &self.cached {
            if *generation == self.generation && *seen == changed { return all.clone(); }
        }
        let facts = Facts { tv: jobs.tv.as_ref(), tv_failed: jobs.tv_failed, busy: jobs.busy_row(),
            side: jobs.side.as_ref(), side_failed: jobs.side_failed,
            immich: &live.immich, cities: &self.cities, dev: self.dev };
        let all = Rc::new(opts::options(&self.config, &facts));
        self.cached = Some((self.generation, changed, all.clone()));
        all
    }

    fn apply(&mut self, changes: &[(String, Value)]) {
        if let Some(config) = self.config.as_object_mut() {
            for (key, value) in changes {
                config.insert(key.clone(), value.clone());
            }
        }
        self.generation = self.generation.wrapping_add(1);
        self.reduce_motion = self.config["reduceMotion"].as_bool() == Some(true);
        if changes.iter().any(|(key, _)| SCHEDULE_KEYS.contains(&key.as_str())) {
            root::write_brightness_schedule(&opts::brightness_schedule(&self.config), |written| {
                if let Err(why) = written {
                    crate::note!("brightness schedule: {}", why);
                    crate::toast("Couldn’t save the brightness schedule to the TV".into(), true);
                }
            });
        }
    }

    fn changed(&mut self, changes: Vec<(String, Value)>) -> Outcome {
        if changes.is_empty() {
            return Outcome::Stay;
        }
        self.apply(&changes);
        if changes.len() == 1 {
            let (key, value) = changes.into_iter().next().expect("one change");
            Outcome::Setting(key, value)
        } else {
            Outcome::Settings(changes)
        }
    }

    pub fn set_config(&mut self, config: Value) {
        if config.is_object() {
            self.config = config;
            self.generation = self.generation.wrapping_add(1);
        }
    }

    pub(crate) fn showing_app_grid(&self) -> bool {
        self.page() == Page::Grid(Tab::Apps)
    }

    pub(crate) fn holding_app(&self) -> bool {
        self.showing_app_grid() && self.held.is_some()
    }

    pub(crate) fn update_app_list(&mut self, apps: Vec<App>, config: Value, now: u32) {
        let focus = self.showing_app_grid().then(|| {
            let (items, _) = self.grid_list(Tab::Apps);
            items.get(self.grid_index).map(|item| item.key.clone())
        }).flatten();
        self.apps = apps;
        self.set_config(config);
        if self.showing_app_grid() {
            let (items, _) = self.grid_list(Tab::Apps);
            self.grid_index = focus.and_then(|id| items.iter().position(|item| item.key == id))
                .unwrap_or_else(|| self.grid_index.min(items.len().saturating_sub(1)));
            self.pointer_hits.clear();
            self.lifts.clear();
            if self.zone == Zone::Content {
                self.settle_grid(now, true);
            } else {
                // An app refresh while the header is focused does not make
                // the previously focused tile a scroll target again.
                let max = grid_offset(items.len(), items.len().saturating_sub(1), 0.0,
                    (GRID_COLUMNS, GRID_STEP, GRID_GAP, GRID_VIEW_H, 0.0));
                let offset = self.grid_scroll.at(now);
                if self.grid_scroll.to_value() > max {
                    self.grid_scroll.set(offset.min(max));
                }
            }
        }
    }

    fn top(&self) -> &Entry {
        self.stack.last().expect("the top page")
    }

    fn page(&self) -> Page {
        self.top().page
    }

    fn focus(&self) -> usize {
        self.top().focus
    }

    fn strings(&self, key: &str) -> Option<Vec<String>> {
        Some(self.config[key].as_array()?.iter().filter_map(|v| v.as_str().map(String::from)).collect())
    }

    fn inputs(&self) -> Vec<tv::Input> {
        self.live.lock().ok().and_then(|l| l.inputs.clone()).unwrap_or_default()
    }

    fn tab_items(&self, tab: Tab) -> (Vec<Item>, Vec<Item>) {
        let items: Vec<Item> = match tab {
            Tab::Apps => self.apps.iter().map(|a| Item { key: a.id.clone(), label: a.title.clone(), look: Look::App(a.icon.clone(), a.color, a.title.clone()) }).collect(),
            Tab::Sources => self.inputs().into_iter().map(|i| Item { key: i.app_id, label: i.label, look: Look::Input(i.icon) }).collect(),
            Tab::Channels => self.channels.iter().map(|c| Item { key: c.id.clone(), label: format!("{} · {}", c.number, c.name), look: Look::Channel(c.name.clone(), c.logo.clone()) }).collect(),
        };
        let ids = self.held.as_ref().map(|held| held.order.clone())
            .unwrap_or_else(|| self.saved_tab_order(tab));
        let shown = ids.iter().filter_map(|id| items.iter().find(|i| &i.key == id).cloned()).collect();
        (items, shown)
    }

    fn saved_tab_order(&self, tab: Tab) -> Vec<String> {
        self.strings(Self::order_key(tab)).unwrap_or_else(|| match tab {
            Tab::Apps => Vec::new(),
            Tab::Sources => self.inputs().into_iter().map(|i| i.app_id).collect(),
            Tab::Channels => self.channels.iter().take(DEFAULT_ROW_CHANNELS).map(|i| i.id.clone()).collect(),
        })
    }

    fn grid_list(&self, tab: Tab) -> (Vec<Item>, Vec<Item>) {
        let (items, shown) = self.tab_items(tab);
        if self.reordering {
            (shown.clone(), shown)
        } else if tab == Tab::Channels {
            let rest = items.into_iter().filter(|i| !shown.iter().any(|s| s.key == i.key));
            (shown.iter().cloned().chain(rest).collect(), shown)
        } else {
            (items, shown)
        }
    }

    fn wallpaper_catalog(&self) -> Rc<WallpaperCatalog> {
        let kind = opts::text(&self.config, "wallpaperType", "pictures");
        let live_change = if kind == "immich" { self.live.lock().map_or(0, |l| l.changed) } else { 0 };
        if let Some((generation, changed, catalog)) = self.wallpaper_catalog.borrow().as_ref() {
            if (*generation, *changed) == (self.generation, live_change) { return Rc::clone(catalog); }
        }
        let catalog = Rc::new(self.build_wallpaper_catalog(kind));
        *self.wallpaper_catalog.borrow_mut() = Some((self.generation, live_change, Rc::clone(&catalog)));
        catalog
    }

    fn build_wallpaper_catalog(&self, kind: &str) -> WallpaperCatalog {
        if kind == "immich" {
            let live = self.live.lock().map(|l| l.immich.clone()).unwrap_or_default();
            let picks = self.strings("immichPicks").unwrap_or_else(|| vec!["immich:recent".into()]);
            let mut entries = Vec::new();
            if live.ready {
                for (key, title) in IMMICH_SOURCES.iter().map(|(k, t)| (k.to_string(), t.to_string())).chain(live.albums.iter().map(|(id, t)| (format!("immich:album:{id}"), t.clone()))) {
                    entries.push(WpEntry { on: picks.contains(&key), key, title, thumb: None, plain: None });
                }
            } else {
                entries.push(WpEntry { key: "immich:setup".into(), title: "Set up Immich".into(), on: false, thumb: None, plain: Some("Set up".into()) });
            }
            return WallpaperCatalog { categories: vec!["Immich".into()], rows: vec![Rc::new(entries)],
                summary: "Pick which of your Immich photos the home screen shows.".into() };
        }
        if kind == "plain" { return WallpaperCatalog::default(); }
        let picks = self.strings("wallpaperPicks").unwrap_or_default();
        let picked: HashSet<_> = picks.iter().map(String::as_str).collect();
        let rows = WALLPAPER_CATEGORIES.iter().map(|&category| {
            let mut items = Vec::new();
            for p in self.pictures.iter().filter(|p| p.category == category) {
                let key = format!("cloud:{}", p.id);
                items.push(WpEntry { on: picked.contains(key.as_str()), key, title: p.title.clone(),
                    thumb: Some((p.id.clone(), p.url.clone())), plain: None });
            }
            let all = !items.is_empty() && items.iter().all(|p| p.on);
            items.insert(0, WpEntry { key: format!("all:{category}"),
                title: (if all { "Deselect all" } else { "Select all" }).into(),
                on: all, thumb: None, plain: Some("All".into()) });
            Rc::new(items)
        }).collect();
        let summary = match picks.len() {
            0 => "Nothing picked: the default picture shows.".to_string(),
            1 => "1 picture picked.".to_string(),
            n => format!("{n} pictures picked."),
        };
        WallpaperCatalog { categories: WALLPAPER_CATEGORIES.iter().map(|c| c.to_string()).collect(), rows, summary }
    }

    fn wp_list(&self, category: usize) -> Rc<Vec<WpEntry>> {
        self.wallpaper_catalog().rows.get(category).cloned().unwrap_or_default()
    }

    fn pick_wallpaper(&mut self, key: &str) -> Outcome {
        if key == "immich:setup" {
            return Outcome::Toast("Set up Immich first, in Settings > Immich".into(), false);
        }
        if key.starts_with("immich:") {
            let picks = self.strings("immichPicks").unwrap_or_else(|| vec!["immich:recent".into()]);
            if picks.len() == 1 && picks[0] == key {
                return Outcome::Toast("Keep at least one source".into(), false);
            }
            return self.changed(vec![("immichPicks".into(), json!(opts::toggled(&picks, key)))]);
        }
        let picked = self.strings("wallpaperPicks").unwrap_or_default();
        if let Some(category) = key.strip_prefix("all:") {
            let keys: Vec<String> = self.pictures.iter().filter(|p| p.category == category).map(|p| format!("cloud:{}", p.id)).collect();
            let all = keys.iter().all(|k| picked.contains(k));
            let next: Vec<String> = if all { picked.into_iter().filter(|k| !keys.contains(k)).collect() } else { picked.iter().cloned().chain(keys.into_iter().filter(|k| !picked.contains(k))).collect() };
            return self.changed(vec![("wallpaperPicks".into(), json!(next))]);
        }
        self.changed(vec![("wallpaperPicks".into(), json!(opts::toggled(&picked, key)))])
    }

    fn list_page(&mut self) -> Option<ListPage> {
        let all = self.options();
        match self.page() {
            Page::Root => {
                let mut tabs = vec![(Tab::Apps, "Apps", opts::GRID), (Tab::Sources, "Sources", opts::INPUTS)];
                if self.config["liveTvRow"].as_bool() != Some(false) && !self.channels.is_empty() {
                    tabs.push((Tab::Channels, "Channels", opts::GUIDE));
                }
                let groups: Vec<_> = GROUPS.iter().filter(|g| g.0 == Group::Wallpaper || all.iter().any(|o| o.group == g.0)).collect();
                let focus = self.focus();
                let glyph = if focus < tabs.len() { tabs[focus].2 } else { groups.get(focus - tabs.len()).map_or(opts::GEAR, |g| g.2) };
                let mut rows = Vec::new();
                let mut acts = Vec::new();
                for (tab, label, _) in tabs {
                    rows.push(Row { disabled: false, button: SettingButton::Navigation(Page::Grid(tab)), label: label.into(), value: None, chevron: true, ticked: None });
                    acts.push(Activate::Push(Page::Grid(tab), 0));
                }
                for g in groups {
                    rows.push(Row { disabled: false, button: SettingButton::Navigation(Page::Group(g.0)), label: g.1.into(), value: None, chevron: true, ticked: None });
                    acts.push(Activate::Push(Page::Group(g.0), 0));
                }
                Some(ListPage { title: "Settings".into(), glyph, descriptions: vec![String::new(); rows.len()], rows, acts })
            }
            Page::Group(group) => {
                let (title, glyph) = group_named(group);
                let list: Vec<&Opt> = all.iter().filter(|o| o.group == group).collect();
                let mut rows: Vec<Row> = list.iter().map(|o| Row { disabled: o.disabled(), button: SettingButton::Option(o.id), label: o.label.clone(), value: Some(o.value.clone()), chevron: o.opens_a_page(), ticked: None }).collect();
                if let Some((id, version)) = self.side_remove_confirm.as_ref() {
                    let installed = format!("Installed, {version}");
                    if let Some(row) = rows.get_mut(self.focus()).filter(|r| r.button == SettingButton::Option(id)
                        && r.value.as_deref() == Some(installed.as_str()))
                    {
                        row.value = Some(UNINSTALL_CONFIRM.into());
                    } else {
                        self.side_remove_confirm = None;
                    }
                }
                let mut descriptions: Vec<String> = list.iter().map(|o| o.description.clone()).collect();
                let mut acts: Vec<Activate> = list.iter().map(|o| Activate::Option(o.id)).collect();
                if group == Group::Wallpaper {
                    let catalog = self.wallpaper_catalog();
                    if !catalog.categories.is_empty() {
                        let at = list.iter().position(|o| o.id == "wp-type").map_or(0, |i| i + 1);
                        rows.insert(at, Row { disabled: false, button: SettingButton::Navigation(Page::Wallpaper), label: "Choose wallpaper".into(), value: None, chevron: true, ticked: None });
                        descriptions.insert(at, catalog.summary.clone());
                        acts.insert(at, Activate::Push(Page::Wallpaper, 0));
                    }
                }
                Some(ListPage { title: title.into(), glyph, rows, descriptions, acts })
            }
            Page::Choice(id) => {
                let o = all.iter().find(|o| o.id == id)?;
                let Kind::List { labels, values, at, picks } = &o.kind else { return None };
                let rows = labels.iter().enumerate().map(|(i, l)| Row { disabled: false, button: choice_button(id, values.get(i), l), label: l.clone(), value: None, chevron: false, ticked: Some(picks.as_ref().map_or(i == *at, |p| p.contains(&i))) }).collect();
                Some(ListPage { title: o.label.clone(), glyph: group_named(o.group).1, descriptions: vec![o.description.clone(); labels.len()], rows, acts: Vec::new() })
            }
            _ => None,
        }
    }

    fn push(&mut self, page: Page, focus: usize, now: u32) {
        self.side_remove_confirm = None;
        self.entered(page, 1.0, now);
        self.stack.push(Entry { page, focus, scroll_top: 0 });
        match page {
            Page::Grid(_) => {
                self.grid_index = 0;
                self.zone = Zone::Content;
                self.grid_scroll.set(0.0);
            }
            Page::Wallpaper => {
                self.wp_index = 0;
                self.zone = Zone::Chips;
                self.grid_scroll.set(0.0);
                self.pill_x.set(-1.0);
            }
            _ => {}
        }
        self.settle_scroll(now, true);
    }

    fn pop(&mut self, now: u32) -> Outcome {
        self.side_remove_confirm = None;
        if self.stack.len() == 1 {
            return Outcome::Close;
        }
        if matches!(self.page(), Page::Grid(_)) {
            self.drop_tiles = true;
        }
        let parent = self.stack[self.stack.len() - 2].page;
        self.entered(parent, -1.0, now);
        self.stack.pop();
        self.reordering = false;
        self.reorder_return = None;
        self.held = None;
        self.reorder_drag = Default::default();
        self.settle_scroll(now, true);
        Outcome::Stay
    }

    fn entered(&mut self, next: Page, direction: f32, now: u32) {
        let page = self.page();
        self.tile_tap.clear();
        self.grid_moves.clear();
        self.grid_unwobble = None;
        let travelling_list = list_transition(page, next);
        self.page_direction = direction;
        self.entering_from_full = matches!(page, Page::Grid(_) | Page::Wallpaper | Page::Text(_));
        self.departing_grid = match page {
            Page::Grid(tab) if !self.reduce_motion => Some(self.grid_scene(tab, now)),
            _ => None,
        };
        self.departing_wallpaper = (page == Page::Wallpaper && !self.reduce_motion)
            .then(|| self.wallpaper_scene(now));
        self.departing_text = match page {
            Page::Text(id) if !self.reduce_motion => Some(id),
            _ => None,
        };
        self.grid_transition = None;
        self.wp_transition = None;
        if !travelling_list {
            self.description = None;
        }
        self.departing_key = None;
        let start = if self.departing.as_ref().is_some_and(|old| !old.separate_page && old.page == next) {
            1.0 - self.enter.at(now)
        } else {
            0.0
        };
        self.departing = if !self.reduce_motion && (travelling_list || next != page) {
            let focus = self.focus();
            self.list_page()
                .map(|list| DepartingList {
                    page, list, focus, offset: self.scroll.at(now), lift: self.lift_of(focus, now), separate_page: !travelling_list, direction,
                })
        } else {
            None
        };
        self.enter = Anim::still(if self.reduce_motion { 1.0 } else { start });
        self.enter.go(1.0, self.ms(220.0) * (1.0 - start), &EASE_OUT, now);
        self.pointer_hits.clear();
        self.lifts.clear();
    }

    fn set_focus(&mut self, focus: usize, now: u32) {
        if focus != self.focus() { self.side_remove_confirm = None; }
        if let Some(top) = self.stack.last_mut() {
            top.focus = focus;
        }
        self.settle_scroll(now, false);
    }

    fn track_description(&mut self, list: &ListPage, now: u32) {
        let text = list.descriptions.get(self.focus()).map(String::as_str).unwrap_or("");
        let ms = if self.reduce_motion { 0.0 } else { self.ms(220.0) };
        self.description.get_or_insert_with(|| DescriptionFade::steady(text)).retarget(text, ms, now);
    }

    fn settle_scroll(&mut self, now: u32, at_once: bool) {
        let Some(list) = self.list_page() else { return };
        self.settle_list_scroll(&list, now, at_once);
    }

    fn settle_list_scroll(&mut self, list: &ListPage, now: u32, at_once: bool) {
        if let Some(focus) = list.enabled_at_or_near(self.focus()) {
            if let Some(entry) = self.stack.last_mut() { entry.focus = focus; }
        }
        if self.side_remove_confirm.as_ref().is_some_and(|(id, _)| {
            !list.rows.get(self.focus()).is_some_and(|row| row.button == SettingButton::Option(id) && !row.disabled)
        }) { self.side_remove_confirm = None; }
        self.track_description(list, now);
        let count = list.rows.len();
        let Some(entry) = self.stack.last_mut() else { return };
        // Keep one row ahead during navigation; returning to a page restores its viewport.
        entry.scroll_top = row_window(count, entry.focus, entry.scroll_top, usize::from(!at_once));
        let top = entry.scroll_top as f32 * ROW_STEP;
        if at_once {
            self.scroll.set(top);
        } else {
            self.scroll.scroll_to(top, self.ms(260.0), now);
        }
    }

    fn lift_to(&mut self, index: usize, now: u32) {
        self.lift_to_from(index, None, now);
    }

    fn lift_to_from(&mut self, index: usize, departed: Option<usize>, now: u32) {
        let page = self.page();
        let make = |value| match page {
            Page::Grid(_) => FocusMotion::Grid(Spring::still(value)),
            Page::Wallpaper => FocusMotion::Other(Anim::still(value)),
            _ => FocusMotion::Row(Spring::still(value)),
        };
        if self.lifts.is_empty() {
            self.lifts.push(Lift { index, anim: make(1.0) });
            return;
        }
        let ms = self.ms(160.0);
        let timing = self.row_timing;
        for lift in &mut self.lifts {
            let want = f32::from(lift.index == index);
            lift.anim.go(want, timing, ms, Some(lift.index) == departed, now);
        }
        if !self.lifts.iter().any(|l| l.index == index) {
            let mut anim = make(0.0);
            anim.go(1.0, timing, ms, false, now);
            self.lifts.push(Lift { index, anim });
        }
        self.lifts.retain(|l| l.index == index || l.anim.busy(now) || l.anim.target() > 0.0);
    }

    fn focus_code(&self) -> usize {
        match self.page() {
            Page::Grid(_) if self.zone == Zone::Content => self.grid_index,
            Page::Wallpaper if self.zone == Zone::Content => self.wp_index,
            Page::Grid(_) | Page::Wallpaper => usize::MAX,
            Page::Text(_) => self.key_at.0 * 100 + self.key_at.1,
            _ => self.focus(),
        }
    }

    fn lift_of(&self, index: usize, now: u32) -> f32 {
        self.lifts.iter().find(|l| l.index == index).map_or(0.0, |l| l.anim.at(now))
    }

    fn activate_option(&mut self, id: &'static str, now: u32) -> Outcome {
        let all = self.options();
        let Some(o) = all.iter().find(|o| o.id == id).cloned() else { return Outcome::Stay };
        match &o.kind {
            Kind::Text { value, .. } => {
                self.typed = value.clone();
                self.key_at = (1, 0);
                self.caps = false;
                self.push(Page::Text(id), 0, now);
                Outcome::Stay
            }
            Kind::List { at, .. } if o.flips() => {
                let next = if *at == 1 { 0 } else { 1 };
                self.choose(&o, next)
            }
            Kind::List { at, labels, .. } if !labels.is_empty() => {
                self.push(Page::Choice(id), *at, now);
                Outcome::Stay
            }
            Kind::Switch => {
                let changes = opts::switched(id, &self.config).unwrap_or_default();
                self.changed(changes)
            }
            _ => self.action(id),
        }
    }

    fn choose(&mut self, o: &Opt, index: usize) -> Outcome {
        match opts::chosen(o, index, &self.config, &self.cities) {
            Ok(changes) => self.changed(changes),
            Err(why) => Outcome::Toast(why, false),
        }
    }

    fn confirm_side_remove(&mut self, id: &'static str, version: &str) -> bool {
        let previous = self.side_remove_confirm.take();
        if previous.as_ref().is_some_and(|(row, old)| *row == id && old == version) { return true; }
        self.side_remove_confirm = Some((id, version.into()));
        false
    }

    fn action(&mut self, id: &'static str) -> Outcome {
        let (state, side) = match self.tv_jobs.lock() {
            Ok(l) if l.has_pending_job() && !matches!(id, "immich-test" | "glass-lab") => return Outcome::Stay,
            Ok(l) => (l.tv.clone(), (!l.side_failed).then(|| l.side.clone()).flatten()),
            Err(_) => return Outcome::Stay,
        };
        let dir = self.tv_dir();
        let jobs = self.tv_jobs.clone();
        match id {
            "immich-test" => {
                tv::test_immich(&self.live);
                Outcome::Stay
            }
            "restore-backup" => Outcome::Restore,
            "glass-lab" => Outcome::GlassLab,
            "tv-scripts" => match state {
                None => Outcome::Toast((if cfg!(feature = "webos") { "Still checking the TV" } else { "Only on the TV" }).into(), false),
                Some(s) if s.scripts == "unshipped" => Outcome::Toast("This build has no TV scripts in it".into(), true),
                // Re-check the actual status at dispatch too, including a
                // release that was queued before the row became disabled.
                Some(s) if s.scripts_ready() => Outcome::Stay,
                Some(tv) => {
                    let at = dir.clone();
                    let notice = if tv.scripts == "old" { "Updating TV scripts…" } else { "Installing TV scripts…" };
                    tv::run_job(&jobs, id, &dir, Some(notice.into()), tv::Verify::Scripts, move |done| {
                        root::install_tv_scripts(&at, move |ok| done(ok.map(|ok| {
                            (if ok { "TV scripts installed" } else { "Could not install the TV scripts" }).into()
                        })));
                    });
                    Outcome::Stay
                }
            },
            "side-overlay" | "side-update" => {
                let Some(side) = side else { return Outcome::Toast("Still checking the side apps".into(), false) };
                if id == "side-update" {
                    if side.latest.is_none() {
                        return Outcome::Toast("Could not check for side app updates".into(), false);
                    }
                    if side.latest.as_ref().is_some_and(Vec::is_empty) {
                        return Outcome::Toast("No side apps in the release catalogue yet".into(), false);
                    }
                    let behind = side.behind();
                    if behind.is_empty() { return Outcome::Toast("The side apps are up to date".into(), false); }
                    let expected = behind.iter().filter_map(|&app| side.latest(app).map(|r| (app, Some(r.version.clone())))).collect();
                    tv::run_job(&jobs, id, &dir, Some("Updating side apps…".into()), tv::Verify::Side { expected, first_install: false },
                        move |done| install_each(side, behind, Vec::new(), done));
                    return Outcome::Stay;
                }
                let app = root::SIDE_APPS[opts::SIDE_OPTIONS.iter().position(|o| *o == id).unwrap_or(0)];
                let title = tv::side_title(app);
                if let Some(version) = side.installed(app) {
                    if !self.confirm_side_remove(id, version) { return Outcome::Stay; }
                    tv::run_job(&jobs, id, &dir, Some(format!("Removing {title}…")), tv::Verify::Side { expected: vec![(app, None)], first_install: false },
                        move |done| root::uninstall_side_app(app, move |gone| done(gone.map(|gone| {
                            if gone { format!("{title} removed") } else { format!("Could not remove {title}") }
                        }))));
                } else {
                    self.side_remove_confirm = None;
                    let Some(next) = side.latest(app).cloned() else {
                        return Outcome::Toast(if side.offline { "Could not reach GitHub for the side apps".into() } else { format!("{title} is not in a release yet") }, false);
                    };
                    let expected = vec![(app, Some(next.version.clone()))];
                    tv::run_job(&jobs, id, &dir, Some(format!("Installing {title}…")), tv::Verify::Side { expected, first_install: true },
                        move |done| root::install_side_app(app, &next.url, &next.sha256, move |out| done(out.map(|r| {
                            if r == "installed" { format!("{title} {} installed", next.version) } else { format!("Could not install {title}: {r}") }
                        }))));
                }
                Outcome::Stay
            }
            _ => self.tv_action(id, state, &jobs, &dir),
        }
    }

    fn tv_action(&mut self, id: &'static str, state: Option<tv::TvState>, live: &Shared, dir: &str) -> Outcome {
        let Some(s) = state else { return Outcome::Toast((if cfg!(feature = "webos") { "Still checking the TV" } else { "Only on the TV" }).into(), false) };
        if !s.scripts_ready() {
            return Outcome::Toast("Install the TV scripts first, in Settings > System > TV scripts.".into(), false);
        }
        let lumen = |app: &str| ["com.samrenfrew.lumen", "com.samrenfrew.lumen.dev", crate::APP_ID, crate::LEGACY_APP_ID].contains(&app);
        let action = match id {
            "tv-restart" => {
                tv::run_job(live, id, dir, Some("Requesting a TV restart…".into()), tv::Verify::None,
                    |done| root::reboot(move |r| done(r.map(|_| "Restart requested".into()))));
                return Outcome::Stay;
            }
            "lg-home" => "lgHome",
            "retire-web" if s.web == "pending" => return Outcome::Toast("The old Lumen goes when the TV next restarts".into(), false),
            "retire-web" => "retireWeb",
            "overlay-guide" if !s.overlay_off.iter().any(|f| f == "guide") => "overlayGuideOff",
            "overlay-guide" => "overlayGuideOn",
            "overlay-quick" if !s.overlay_off.iter().any(|f| f == "quick") => "overlayQuickOff",
            "overlay-quick" => "overlayQuickOn",
            "overlay-inputs" if s.input_shortcut_on() => "overlayInputsOff",
            "overlay-inputs" => "overlayInputsOn",
            "overlay-saver" if !s.overlay_off.iter().any(|f| f == "saver") => "overlaySaverOff",
            "overlay-saver" => "overlaySaverOn",
            "overlay-dock" if !s.overlay_off.iter().any(|f| f == "dock") => "overlayDockOff",
            "overlay-dock" => "overlayDockOn",
            "tv-home" => s.home_button_action(),
            opts::TV_POWER_ON if lumen(&s.power_on) => "powerOnOff",
            opts::TV_POWER_ON if !s.power_on_why().is_empty() => return Outcome::Toast(s.power_on_why().into(), false),
            opts::TV_POWER_ON => "powerOnOn",
            opts::TV_INPUT => match s.tv_input {
                Some(true) => "tvInputOff",
                Some(false) => "tvInputOn",
                None => return Outcome::Toast("Could not read the TV input list.".into(), false),
            },
            "privacy-agreements" if s.agreements == Some(0) && !s.backup => return Outcome::Toast("Already withdrawn. LG's own menus can give them again.".into(), false),
            "privacy-agreements" if s.agreements == Some(0) => "agreementsRestore",
            "privacy-agreements" => "agreementsOff",
            "privacy-lmt" | "privacy-liveplus" if (if id == "privacy-lmt" { &s.lmt } else { &s.live_plus }).is_empty() => return Outcome::Toast("This TV has no such setting".into(), false),
            "privacy-lmt" if s.lmt == "on" => "lmtOff",
            "privacy-lmt" => "lmtOn",
            "privacy-liveplus" if s.live_plus == "on" => "livePlusOff",
            "privacy-liveplus" => "livePlusOn",
            "privacy-hosts" if s.hosts => "hostsOff",
            "privacy-hosts" => "hostsOn",
            "privacy-services" if s.services => "servicesOff",
            "privacy-services" => "servicesOn",
            "privacy-updates" if s.updates => "updatesOff",
            "privacy-updates" => "updatesOn",
            _ => return Outcome::Stay,
        };
        if matches!(action, "overlayQuickOn" | "overlayDockOn" | "overlayInputsOn") {
            if let Some(notice) = s.remote_commands.notice() {
                return Outcome::Toast(notice.into(), false);
            }
        }
        let verify = if id == "lg-home" { tv::Verify::None } else { tv::Verify::Tv(action) };
        let progress = tv::progress_text(action);
        if ["tv-home", opts::TV_POWER_ON, opts::TV_INPUT, "lg-home", "retire-web"].contains(&id) || id.starts_with("overlay-") {
            tv::run_job(live, id, dir, progress, verify, move |done| root::home_setup(action, done));
        } else {
            tv::run_job(live, id, dir, progress, verify, move |done| root::privacy(action, done));
        }
        Outcome::Stay
    }

    fn grid_scene(&self, tab: Tab, now: u32) -> GridScene {
        let (items, chosen) = self.grid_list(tab);
        GridScene { tab, items, chosen, offset: self.grid_scroll.at(now),
            focused: (self.zone == Zone::Content).then_some(self.grid_index),
            selected: self.grid_index, reorder: self.reordering }
    }

    fn wallpaper_scene(&self, now: u32) -> WallpaperScene {
        WallpaperScene { category: self.wp_cat, offset: self.grid_scroll.at(now),
            focused: (self.zone == Zone::Content).then_some(self.wp_index) }
    }

    fn change_wallpaper_category(&mut self, category: usize, now: u32) {
        if self.wp_cat == category { return; }
        let old = self.wallpaper_scene(now);
        let direction = if category > self.wp_cat { 1.0 } else { -1.0 };
        let reversing = self.wp_transition.as_ref().filter(|swap| swap.old.category == category && swap.progress(now) < 1.0);
        let start = reversing.map_or(0.0, |swap| 1.0 - swap.progress(now));
        let original_scroll = reversing.map(|swap| swap.old.offset);
        self.wp_transition = (!self.reduce_motion).then_some(ContentSwap { old, direction, at: now, start });
        self.wp_cat = category;
        self.wp_index = 0;
        if let Some(offset) = original_scroll {
            self.grid_scroll.set(offset);
        } else {
            self.settle_grid(now, true);
        }
    }

    fn set_mode(&mut self, tab: Tab, next: bool, now: u32) {
        if next == self.reordering {
            return;
        }
        let old = self.grid_scene(tab, now);
        if next {
            self.reorder_return = Some((self.grid_index, old.offset));
        }
        let start = self.grid_transition.as_ref().filter(|swap| swap.old.reorder == next && swap.progress(now) < 1.0)
            .map_or(0.0, |swap| 1.0 - swap.progress(now));
        self.grid_transition = (!self.reduce_motion).then_some(ContentSwap { old, direction: if next { 1.0 } else { -1.0 }, at: now, start });
        self.grid_moves.clear();
        self.reordering = next;
        self.held = None;
        self.reorder_drag = Default::default();
        let (target, _) = self.grid_list(tab);
        if next {
            self.grid_index = 0;
            self.grid_scroll.set(0.0);
        } else {
            // Browse and Re-order are separate views. Do not use the tile
            // picked in Re-order to scroll the browse view on the way back.
            let (index, offset) = self.reorder_return.take().unwrap_or((0, 0.0));
            let last = target.len().saturating_sub(1);
            let max_offset = grid_offset(target.len(), last, 0.0, (GRID_COLUMNS, GRID_STEP, GRID_GAP, GRID_VIEW_H, 0.0));
            self.grid_index = index.min(last);
            self.grid_scroll.set(offset.clamp(0.0, max_offset));
        }
        if next && target.is_empty() {
            self.zone = Zone::Button;
        }
        self.lifts.clear();
    }

    fn order_key(tab: Tab) -> &'static str {
        match tab {
            Tab::Apps => "appIds",
            Tab::Sources => "sourceIds",
            Tab::Channels => "liveChannels",
        }
    }

    fn move_held(&mut self, tab: Tab, to: isize, now: u32) -> Outcome {
        let Some(held) = &self.held else { return Outcome::Stay };
        let (_, shown) = self.tab_items(tab);
        if shown.is_empty() {
            return Outcome::Stay;
        }
        let dest = to.clamp(0, shown.len() as isize - 1) as usize;
        if dest == held.index {
            return Outcome::Stay;
        }
        let keys: Vec<String> = shown.iter().map(|i| i.key.clone()).collect();
        let from = held.index;
        if let Some(h) = self.held.as_mut() {
            h.index = dest;
        }
        self.grid_index = dest;
        let mut moved = opts::moved(&keys, from, dest).into_iter();
        if let Some(held) = self.held.as_mut() {
            // Only move visible slots. Preserve Home folders, unavailable
            // inputs and channels which are outside the current catalogue.
            for slot in &mut held.order {
                if keys.contains(slot) {
                    if let Some(next) = moved.next() { *slot = next; }
                }
            }
        }
        self.animate_grid_order(tab, &keys, now);
        Outcome::Stay
    }

    fn activate_grid(&mut self, tab: Tab, now: u32) -> Outcome {
        let (items, shown) = self.grid_list(tab);
        let Some(item) = items.get(self.grid_index) else { return Outcome::Stay };
        self.tap_tile(TilePressTarget::Grid(tab, tile_key(&item.key)), now);
        if !self.reordering {
            let ids: Vec<String> = match tab {
                Tab::Apps => self.strings("appIds").unwrap_or_default(),
                Tab::Sources => self.strings("sourceIds").unwrap_or_else(|| self.inputs().into_iter().map(|i| i.app_id).collect()),
                Tab::Channels => shown.iter().map(|i| i.key.clone()).collect(),
            };
            return self.changed(vec![(Self::order_key(tab).into(), json!(opts::toggled(&ids, &item.key)))]);
        }
        if let Some(held) = self.held.take() {
            self.unwind_grid_hold(&held, now);
            if held.order == self.saved_tab_order(tab) {
                return Outcome::Stay;
            }
            return self.changed(vec![(Self::order_key(tab).into(), json!(held.order))]);
        }
        self.grid_unwobble = None;
        let order = self.saved_tab_order(tab);
        self.reorder_drag = Default::default();
        self.held = Some(Held { index: self.grid_index, order, key: item.key.clone(), since: now });
        Outcome::Stay
    }

    pub(crate) fn wheel(&mut self, rows: i32, now: u32) -> bool {
        if self.held.is_some() || rows == 0 {
            return false;
        }
        let ms = self.ms(260.0);
        let grid = match self.page() {
            Page::Grid(tab) => Some((self.grid_list(tab).0.len(), (GRID_COLUMNS, GRID_STEP, GRID_GAP, GRID_VIEW_H, 0.0))),
            Page::Wallpaper => Some((self.wp_list(self.wp_cat).len(), (WP_COLUMNS, WP_ROW_STEP, WP_ROW_STEP - WP_ROW_END, WP_VIEW_H, 0.0))),
            _ => None,
        };
        if let Some((len, geometry)) = grid {
            let current = self.grid_scroll.to_value();
            let end = grid_offset(len, len.saturating_sub(1), 0.0, geometry);
            let target = (current + rows as f32 * geometry.1).clamp(0.0, end);
            self.grid_scroll.scroll_to(target, ms, now);
            return target != current;
        }
        let Some(count) = self.list_page().map(|list| list.rows.len()) else { return false };
        let Some(entry) = self.stack.last_mut() else { return false };
        let current = entry.scroll_top;
        entry.scroll_top = current.saturating_add_signed(rows as isize).min(count.saturating_sub(LIST_ROWS_IN_VIEW));
        self.scroll.scroll_to(entry.scroll_top as f32 * ROW_STEP, ms, now);
        entry.scroll_top != current
    }

    fn settle_grid(&mut self, now: u32, at_once: bool) {
        let offset = self.grid_scroll.to_value();
        let target = match self.page() {
            Page::Grid(tab) => grid_offset(self.grid_list(tab).0.len(), self.grid_index, offset, (GRID_COLUMNS, GRID_STEP, GRID_GAP, GRID_VIEW_H, 0.0)),
            Page::Wallpaper => grid_offset(self.wp_list(self.wp_cat).len(), self.wp_index, offset, (WP_COLUMNS, WP_ROW_STEP, WP_ROW_STEP - WP_ROW_END, WP_VIEW_H, 0.0)),
            _ => return,
        };
        if at_once {
            self.grid_scroll.set(target);
        } else {
            self.grid_scroll.scroll_to(target, self.ms(260.0), now);
        }
    }

    pub(crate) fn carrying_tile(&self) -> bool {
        self.held.is_some()
    }

    fn grid_drag_centre(&self, held: &Held, now: u32) -> [f32; 2] {
        let (x, y) = self.grid_tile_pos(held.index, &held.key, now);
        [x + TILE_W * 0.5, y + TILE_H * 0.5]
    }

    fn handoff_grid_drag(&mut self, now: u32) {
        if let Some(held) = self.held.as_ref() {
            let centre = self.grid_drag_centre(held, now);
            self.reorder_drag.handoff(tile_key(&held.key), centre,
                if self.reduce_motion { 0.0 } else { GRID_SWAY_STOP_MS as f32 }, now);
        }
    }

    pub(crate) fn drag_reorder(&mut self, point: [f32; 2], now: u32) -> bool {
        let (Page::Grid(tab), Some(held)) = (self.page(), self.held.as_ref()) else { return false; };
        let key = tile_key(&held.key);
        let centre = self.reorder_drag.centre(key, self.grid_drag_centre(held, now), true, now);
        let Some(point) = self.reorder_drag.sample(point, centre, [0.0, GRID_VIEW[0], DESIGN_W, GRID_VIEW[1]]) else {
            return false;
        };
        let offset = self.grid_scroll.at(now);
        let (x0, y0) = grid_cell_origin(0);
        // Do not rebuild the list for every motion sample. Locate the slot
        // geometrically, and validate against the catalogue only on a crossing.
        let col = ((point[0] - x0) / (TILE_W + TILE_GAP)).floor() as isize;
        let row = ((point[1] + offset - y0) / GRID_STEP).floor() as isize;
        if row >= 0 && (0..GRID_COLUMNS as isize).contains(&col) {
            let to = row as usize * GRID_COLUMNS + col as usize;
            let (x, y) = grid_cell_origin(to);
            if to != held.index && crate::pointer::reorder_slot(point, [x, y - offset, TILE_W, TILE_H], GRID_VIEW)
                && to < self.grid_list(tab).0.len()
            {
                self.move_held(tab, to as isize, now);
                self.settle_grid(now, false);
            }
        }
        true
    }

    pub(crate) fn pointer_hit(&self, x: f32, y: f32) -> Option<PointerTarget> {
        let hit = self.pointer_hits.at(x, y)?;
        if let Some(held) = self.held.as_ref() {
            return (hit == PointerTarget::Grid(held.index)).then_some(hit);
        }
        Some(hit)
    }

    pub(crate) fn pointer_row_is_current(&mut self, row: usize) -> bool {
        self.focus() == row && self.list_page().is_some_and(|list| list.enabled(row))
    }

    pub fn point(&mut self, x: f32, y: f32, now: u32) -> bool {
        let Some(target) = self.pointer_hit(x, y) else { return false };
        let before = (self.zone, self.focus(), self.grid_index, self.wp_cat, self.wp_index, self.key_at);
        match target {
            PointerTarget::Row(at) if at != self.focus() => {
                // A result can disable a painted row before its next redraw.
                if self.list_page().is_some_and(|list| list.enabled(at)) { self.set_focus(at, now); }
            }
            PointerTarget::Row(_) => {}
            PointerTarget::Grid(at) => {
                self.zone = Zone::Content;
                self.grid_index = at;
                self.header_focus(false, false, now);
            }
            PointerTarget::Button => {
                self.zone = Zone::Button;
                self.header_focus(false, true, now);
            }
            PointerTarget::Chip(at) => {
                self.zone = Zone::Chips;
                if self.wp_cat != at {
                    self.change_wallpaper_category(at, now);
                }
                self.header_focus(true, true, now);
            }
            PointerTarget::Wallpaper(at) => {
                self.zone = Zone::Content;
                self.wp_index = at;
                self.header_focus(true, false, now);
            }
            PointerTarget::Key(row, col) => self.key_at = (row, col),
        }
        let changed = before != (self.zone, self.focus(), self.grid_index, self.wp_cat, self.wp_index, self.key_at);
        if changed {
            self.lift_to(self.focus_code(), now);
        }
        changed
    }

    fn accepts_key(&self, key: Key, source: KeySource) -> bool {
        // Only D-pad arrows use the discrete move path; pointer motion
        // moves the carried tile directly.
        self.held.is_none() || source == KeySource::Dpad || !key.is_direction()
    }

    pub fn key(&mut self, d: &Draw, key: Key, source: KeySource, now: u32) -> Outcome {
        if !self.accepts_key(key, source) {
            return Outcome::Stay;
        }
        self.pointer_hits.clear();
        self.start(d);
        let page = self.page();
        let focus = self.focus_code();
        let out = self.react_with_grid_scroll(key, source, now);
        let next = self.focus_code();
        let departed = (source == KeySource::Dpad && key.is_direction()
            && matches!(page, Page::Grid(_)) && self.page() == page
            && focus != next && focus != usize::MAX && next != usize::MAX).then_some(focus);
        self.lift_to_from(next, departed, now);
        out
    }

    fn react_with_grid_scroll(&mut self, key: Key, source: KeySource, now: u32) -> Outcome {
        let was_reordering = self.reordering;
        let out = self.react_from(key, source, now);
        // A mode switch already set the incoming view's offset. Header
        // buttons are outside the grid and are not scroll targets.
        let focus_in_grid = matches!(self.page(), Page::Grid(_)) && self.zone == Zone::Content;
        if self.page() == Page::Wallpaper || (focus_in_grid && was_reordering == self.reordering) {
            self.settle_grid(now, false);
        }
        out
    }

    #[cfg(test)]
    fn react(&mut self, key: Key, now: u32) -> Outcome {
        self.react_from(key, KeySource::Dpad, now)
    }

    fn react_from(&mut self, key: Key, source: KeySource, now: u32) -> Outcome {
        let page = self.page();
        if key.is_direction() || matches!(key, Key::Ok | Key::Back) {
            self.handoff_grid_drag(now);
        }
        if key == Key::Back {
            if self.side_remove_confirm.take().is_some() { return Outcome::Stay; }
            if let (true, Page::Grid(tab)) = (self.held.is_some(), page) {
                let before: Vec<_> = self.grid_list(tab).0.into_iter().map(|item| item.key).collect();
                let held = self.held.take().expect("held reorder");
                self.unwind_grid_hold(&held, now);
                self.grid_index = self.grid_list(tab).0.iter().position(|item| item.key == held.key).unwrap_or(held.index);
                self.animate_grid_order(tab, &before, now);
                return Outcome::Stay;
            }
            if let (true, Page::Grid(tab)) = (self.reordering, page) {
                self.set_mode(tab, false, now);
                return Outcome::Stay;
            }
            return self.pop(now);
        }
        match page {
            Page::Text(id) => self.text_key(id, key, now),
            Page::Grid(tab) => self.grid_key(tab, key, now),
            Page::Wallpaper => self.wallpaper_key(key, now),
            _ => self.list_key(key, source, now),
        }
    }

    fn list_key(&mut self, key: Key, source: KeySource, now: u32) -> Outcome {
        let Some(list) = self.list_page() else { return Outcome::Stay };
        let focus = self.focus();
        match key {
            Key::Up => {
                if let Some(at) = (0..focus.min(list.rows.len())).rev().find(|&i| list.enabled(i)) {
                    self.set_focus(at, now);
                }
            }
            Key::Down => {
                if let Some(at) = (focus.saturating_add(1)..list.rows.len()).find(|&i| list.enabled(i)) {
                    self.set_focus(at, now);
                }
            }
            Key::Left if source == KeySource::Dpad && matches!(self.page(), Page::Group(_) | Page::Choice(_)) => return self.pop(now),
            // Right follows any navigation row. Destination pages handle
            // their own arrows; Right does not apply a leaf value or action.
            Key::Ok | Key::Right if key == Key::Ok || (source == KeySource::Dpad
                && list.rows.get(focus).is_some_and(|row| row.chevron)) => {
                let Some(row) = list.rows.get(focus).filter(|row| !row.disabled) else { return Outcome::Stay };
                if key == Key::Ok { self.press_button(row.button, now); }
                if let Page::Choice(id) = self.page() {
                    let all = self.options();
                    let Some(o) = all.iter().find(|o| o.id == id).cloned() else { return Outcome::Stay };
                    let picks = matches!(o.kind, Kind::List { picks: Some(_), .. });
                    let out = self.choose(&o, focus);
                    if !picks && !matches!(out, Outcome::Toast(..)) {
                        self.pop(now);
                    }
                    return out;
                }
                return match list.acts.into_iter().nth(focus) {
                    Some(Activate::Push(page, at)) => {
                        self.push(page, at, now);
                        Outcome::Stay
                    }
                    Some(Activate::Option(id)) => self.activate_option(id, now),
                    None => Outcome::Stay,
                };
            }
            _ => {}
        }
        Outcome::Stay
    }

    fn grid_key(&mut self, tab: Tab, key: Key, now: u32) -> Outcome {
        let count = self.grid_list(tab).0.len();
        let cols = GRID_COLUMNS;
        if key == Key::Ok {
            if self.zone == Zone::Button {
                self.press_button(SettingButton::Reorder(tab), now);
                self.set_mode(tab, !self.reordering, now);
                self.header_focus(false, true, now);
                return Outcome::Stay;
            }
            return self.activate_grid(tab, now);
        }
        if let Some(held) = self.held.as_ref() {
            let to = crate::home::moved(held.index, key, count, cols, cols);
            return self.move_held(tab, to as isize, now);
        }
        if self.zone == Zone::Button {
            if key == Key::Down && count > 0 {
                self.zone = Zone::Content;
                self.header_focus(false, false, now);
            }
            return Outcome::Stay;
        }
        let i = self.grid_index;
        match key {
            Key::Up if i < cols => {
                self.zone = Zone::Button;
                self.header_focus(false, true, now);
            }
            Key::Left | Key::Right | Key::Up | Key::Down => {
                self.grid_index = crate::home::moved(i, key, count, cols, cols);
            }
            _ => {}
        }
        Outcome::Stay
    }

    fn wallpaper_key(&mut self, key: Key, now: u32) -> Outcome {
        let catalog = self.wallpaper_catalog();
        let categories = &catalog.categories;
        if self.zone == Zone::Chips {
            match key {
                Key::Left | Key::Right => {
                    let next = if key == Key::Left { self.wp_cat.saturating_sub(1) } else { (self.wp_cat + 1).min(categories.len().saturating_sub(1)) };
                    if next != self.wp_cat {
                        self.change_wallpaper_category(next, now);
                        if let Some(button) = categories.get(next).and_then(|name| category_button(name)) {
                            self.press_button(button, now);
                        }
                    }
                }
                Key::Down | Key::Ok => {
                    if !self.wp_list(self.wp_cat).is_empty() {
                        if key == Key::Ok {
                            if let Some(button) = categories.get(self.wp_cat).and_then(|name| category_button(name)) {
                                self.press_button(button, now);
                            }
                        }
                        self.zone = Zone::Content;
                        self.header_focus(true, false, now);
                        self.settle_grid(now, true);
                    }
                }
                _ => {}
            }
            return Outcome::Stay;
        }
        let list = self.wp_list(self.wp_cat);
        let i = self.wp_index;
        match key {
            Key::Ok => {
                if let Some(entry) = list.get(i) {
                    let key = entry.key.clone();
                    let outcome = self.pick_wallpaper(&key);
                    if matches!(outcome, Outcome::Setting(..) | Outcome::Settings(..)) {
                        self.tap_tile(TilePressTarget::Wallpaper(tile_key(&key)), now);
                    }
                    return outcome;
                }
            }
            Key::Up if i < WP_COLUMNS => {
                self.zone = Zone::Chips;
                self.header_focus(true, true, now);
            }
            Key::Left | Key::Right | Key::Up | Key::Down => {
                self.wp_index = crate::home::moved(i, key, list.len(), WP_COLUMNS, WP_COLUMNS);
            }
            _ => {}
        }
        Outcome::Stay
    }

    fn key_label(&self, row: usize, col: usize) -> String {
        if row < KEY_ROWS.len() {
            let c = KEY_ROWS[row].chars().nth(col).unwrap_or(' ');
            if self.caps {
                c.to_ascii_uppercase().to_string()
            } else {
                c.to_string()
            }
        } else {
            (if col == 0 && self.caps { "abc" } else { self.keyboard_actions()[col] }).to_string()
        }
    }

    fn text_key(&mut self, id: &'static str, key: Key, now: u32) -> Outcome {
        let (row, col) = self.key_at;
        if key == Key::Ok {
            self.press_button(SettingButton::Keyboard(id, row, col), now);
        }
        let action_keys = self.keyboard_actions();
        let width = |row: usize| if row < KEY_ROWS.len() { KEY_ROWS[row].len() } else { action_keys.len() };
        if self.folder_name.is_some() && matches!(key, Key::Digit(_) | Key::Ok) {
            self.folder_error = None;
        }
        let can_add = self.folder_name.is_none() || self.typed.chars().count() < 24;
        let across = |col: usize, from: usize, to: usize| ((col as f32 + 0.5) * width(to) as f32 / width(from) as f32) as usize;
        match key {
            Key::Left if col > 0 => self.key_at.1 -= 1,
            Key::Right if col + 1 < width(row) => self.key_at.1 += 1,
            Key::Up if row > 0 => self.key_at = (row - 1, across(col, row, row - 1).min(width(row - 1) - 1)),
            Key::Down if row < KEY_ROWS.len() => self.key_at = (row + 1, across(col, row, row + 1).min(width(row + 1) - 1)),
            Key::Digit(n) if can_add => self.typed.push_str(&n.to_string()),
            Key::Ok if row < KEY_ROWS.len() => {
                if can_add {
                    let typed = self.key_label(row, col);
                    self.typed.push_str(&typed);
                }
            }
            Key::Ok => match action_keys[col] {
                "ABC" => self.caps = !self.caps,
                "Space" => { if can_add { self.typed.push(' '); } }
                "Delete" => { self.typed.pop(); }
                "Clear" => self.typed.clear(),
                _ => {
                    let value = self.typed.trim().to_string();
                    if let Some(action) = self.folder_name.as_ref() {
                        let old = match action { FolderNameEdit::Rename(name) => Some(name.as_str()), _ => None };
                        if let Some(reason) = crate::settings::folder_name_error(&self.config, old, &value) {
                            self.folder_error = Some(reason);
                            return Outcome::Stay;
                        }
                        return match action {
                            FolderNameEdit::Rename(name) => Outcome::RenamedFolder(name.clone(), value),
                            FolderNameEdit::Create(id) => Outcome::CreatedFolder(id.clone(), value),
                        };
                    }
                    if let Ok(mut live) = self.live.lock() {
                        if id == "immich-url" {
                            live.immich.url = value;
                        } else {
                            live.immich.key = value;
                        }
                        live.immich.test = tv::Test::Idle;
                        live.changed = live.changed.wrapping_add(1);
                    }
                    let out = self.pop(now);
                    if self.page() != Page::Text(id) && self.press_active(now) {
                        self.departing_key = Some((id, row, col));
                    }
                    return out;
                }
            },
            _ => {}
        }
        Outcome::Stay
    }

    pub fn skip_enter(&mut self) {
        self.enter = Anim::still(1.0);
    }

    pub fn bands(&mut self) -> Vec<[f32; 4]> {
        if self.list_page().is_none() || self.scroll.to_value() != 0.0 {
            return vec![[0.0, 0.0, DESIGN_W, DESIGN_H]];
        }
        let left = ROW_X - 25.0;
        let mut bands = vec![[0.0, 0.0, DESIGN_W, VIEW_TOP], [0.0, VIEW_TOP, left, DESIGN_H - VIEW_TOP]];
        bands.extend(crate::curtain::strips(left, DESIGN_W - left, VIEW_TOP, VIEW_TOP + TRACK_TOP - (ROW_STEP - ROW_H) / 2.0 + ROW_STEP, ROW_STEP));
        bands
    }

    fn wallpaper_painting(&self, now: u32) -> bool {
        self.page() == Page::Wallpaper || (self.departing_wallpaper.is_some() && self.enter.busy(now))
    }

    pub fn moving(&self, now: u32) -> bool {
        let anims = [&self.enter, &self.scroll, &self.grid_scroll, &self.pill_x, &self.pill_w];
        anims.iter().any(|a| a.busy(now))
            || self.detail_ink.busy(now) || self.value_ink.busy(now)
            || (self.wallpaper_painting(now) && self.thumbs.has_ready())
            || self.chip_lift.busy(now) || self.button_lift.busy(now)
            || self.press_active(now) || self.reorder_drag.busy(now)
            || (!self.reduce_motion && (self.tile_tap.active(now) || self.held.is_some()
                || self.grid_unwobble.as_ref().is_some_and(|h| now.wrapping_sub(h.since) < GRID_SWAY_STOP_MS)
                || self.grid_moves.values().any(|v| v.iter().any(|a| a.busy(now)))))
            || self.description.as_ref().is_some_and(|fade| fade.progress.busy(now))
            || self.sidebar_icon.as_ref().is_some_and(|fade| fade.progress.busy(now))
            || self.lifts.iter().any(|l| l.anim.busy(now))
            || self.wp_transition.as_ref().is_some_and(|t| t.progress(now) < 1.0)
            || self.grid_transition.as_ref().is_some_and(|t| t.progress(now) < 1.0)
    }

    pub fn where_now(&mut self) -> Value {
        let page = match self.page() {
            Page::Root => "settings".to_string(),
            Page::Group(g) => group_named(g).0.to_string(),
            Page::Grid(Tab::Apps) => "apps".into(),
            Page::Grid(Tab::Sources) => "sources".into(),
            Page::Grid(Tab::Channels) => "channels".into(),
            Page::Wallpaper => "choose wallpaper".into(),
            Page::Choice(id) | Page::Text(id) => id.to_string(),
        };
        let focused = match self.page() {
            Page::Grid(_) if self.zone == Zone::Button => json!([{"part": "settings__button--focused", "label": if self.reordering { "Done" } else { "Re-order" }}]),
            Page::Grid(tab) => {
                let label = self.grid_list(tab).0.get(self.grid_index).map(|i| i.label.clone()).unwrap_or_default();
                json!([{"part": "tile--focused", "label": label, "index": self.grid_index, "reordering": self.reordering, "holding": self.held.is_some()}])
            }
            Page::Wallpaper if self.zone == Zone::Chips => {
                let label = self.wallpaper_catalog().categories.get(self.wp_cat).cloned().unwrap_or_default();
                json!([{"part": "wp__chip--focused", "label": label, "index": self.wp_cat}])
            }
            Page::Wallpaper => {
                let label = self.wp_list(self.wp_cat).get(self.wp_index).map(|e| e.title.clone()).unwrap_or_default();
                json!([{"part": "wp__item--focused", "label": label, "index": self.wp_index}])
            }
            Page::Text(_) => json!([{"part": "key--focused", "label": self.key_label(self.key_at.0, self.key_at.1), "row": self.key_at.0, "index": self.key_at.1, "typed": self.typed.len()}]),
            _ => {
                let focus = self.focus();
                let label = self.list_page().and_then(|l| l.rows.get(focus).map(|r| r.label.clone())).unwrap_or_default();
                json!([{"part": "slist__row--focused", "label": label, "index": focus}])
            }
        };
        json!({"screen": "settings", "page": page, "depth": self.stack.len(), "focused": focused})
    }

    fn measure(&mut self, d: &Draw, text: &str, style: &Style) -> f32 {
        let key = format!("{}:{}:{}", style.px, style.weight, text);
        if let Some(w) = self.measures.get(&key) {
            return *w;
        }
        let w = d.fonts.line(text, style.px, style.weight, style.spacing_em * style.px as f32, style.feature).map_or(0.0, |l| l.advance as f32);
        if self.measures.len() > 4000 {
            self.measures.clear();
        }
        self.measures.insert(key, w);
        w
    }

    fn fit(&mut self, d: &Draw, text: &str, style: &Style, max: f32) -> String {
        if self.measure(d, text, style) <= max {
            return text.to_string();
        }
        let chars: Vec<char> = text.chars().collect();
        let (mut lo, mut hi) = (0usize, chars.len());
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            let candidate: String = chars[..mid].iter().collect::<String>().trim_end().to_string() + "…";
            if self.measure(d, &candidate, style) <= max {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        chars[..lo].iter().collect::<String>().trim_end().to_string() + "…"
    }

    fn wrap(&mut self, d: &Draw, text: &str, style: &Style, width: f32, most: usize) -> Vec<String> {
        let key = format!("{}:{}:{}:{}", style.px, width, most, text);
        if let Some(lines) = self.wraps.get(&key) {
            return lines.clone();
        }
        let mut lines: Vec<String> = Vec::new();
        let mut line = String::new();
        for word in text.split_whitespace() {
            let next = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if !line.is_empty() && self.measure(d, &next, style) > width {
                lines.push(std::mem::replace(&mut line, word.to_string()));
            } else {
                line = next;
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
        if lines.len() > most {
            let rest = lines[most - 1..].join(" ");
            lines.truncate(most - 1);
            lines.push(self.fit(d, &rest, style, width));
        }
        if self.wraps.len() > 400 {
            self.wraps.clear();
        }
        self.wraps.insert(key, lines.clone());
        lines
    }

    fn write(&self, d: &mut Draw, text: &str, style: &Style, x: f32, base: f32, alpha: f32) -> f32 {
        let Some(t) = d.text(text, style) else { return 0.0 };
        t.draw(d, x, base, alpha);
        t.advance
    }

    fn write_scaled(d: &mut Draw, text: &str, style: &Style, x: f32, base: f32, scale: f32, alpha: f32) {
        if let Some(t) = d.text(text, style) {
            t.draw_scaled(d, x, base, scale, alpha);
        }
    }

    fn write_control(d: &mut Draw, text: &str, style: &Style, x: f32, base: f32, scale: f32, alpha: f32, lift: f32) {
        if let Some(t) = d.text(text, style) {
            let lift = lift.clamp(0.0, 1.0);
            let [r, g, b] = std::array::from_fn(|i| style.ink[i] + (FOCUS_INK[i] - style.ink[i]) * lift);
            d.inked_picture(t.picture, x - t.left * scale, base - t.baseline * scale,
                t.picture.w as f32 * scale, t.picture.h as f32 * scale, [r, g, b, alpha]);
        }
    }

    fn control_plate(d: &Draw, rect: [f32; 4], base: [f32; 2], radius: f32,
        fill: [f32; 4], rim: f32, shadow: [f32; 3], alpha: f32)
    {
        let plate = Plate { h: base[1], radius, fill, rim, shadow, ring: 0.0 };
        d.settings_plate(&plate, rect, rect[2] / base[0], alpha);
    }

    fn flat_plate(d: &Draw, rect: [f32; 4], base: [f32; 2], rest: f32, lift: f32, alpha: f32) {
        let lift = lift.clamp(0.0, 1.0);
        let tone = 1.0 + (FOCUS_FACE_GRAY - 1.0) * lift;
        let fill = [tone, tone, tone, rest + (1.0 - rest) * lift];
        Self::control_plate(d, rect, base, base[1] / 2.0, fill, 0.0, settings_focus_shadow(lift), alpha);
    }

    fn row_plate(d: &Draw, cx: f32, cy: f32, sx: f32, sy: f32, lift: f32, alpha: f32) {
        let (w, h) = (ROW_W * sx, ROW_H * sy);
        Self::flat_plate(d, [cx - w / 2.0, cy - h / 2.0, w, h], [ROW_W, ROW_H], SETTINGS_REST_FILL, lift, alpha);
    }

    pub fn draw(&mut self, d: &mut Draw, now: u32) {
        self.pointer_hits.clear();
        self.start(d);
        if self.drop_tiles {
            d.let_go(|key| key.starts_with("stile:") || key.starts_with("sicon:"));
            self.tile_colours.clear();
            self.drop_tiles = false;
        }
        // At most one allocation/upload per painted frame even if several
        // decodes finished together. moving() keeps draining while idle.
        if self.wallpaper_painting(now) {
            if let Some((id, picture)) = self.thumbs.take_one() {
                let t = d.gfx.upload_rgba(&picture.rgba, picture.w, picture.h);
                d.keep(&format!("thumb:{id}"), t);
            }
        }
        let mut grid_swap = self.grid_transition.take().filter(|t| t.progress(now) < 1.0);
        let mut wallpaper_swap = self.wp_transition.take().filter(|t| t.progress(now) < 1.0);
        let mut outgoing_grid = self.departing_grid.take().filter(|_| self.enter.busy(now));
        let mut outgoing_wallpaper = self.departing_wallpaper.take().filter(|_| self.enter.busy(now));
        let mut outgoing_text = self.departing_text.take().filter(|_| self.enter.busy(now));
        let incoming_grid = match self.page() {
            Page::Grid(tab) => Some(self.grid_scene(tab, now)),
            _ => None,
        };
        self.grid_moves.retain(|_, slide| slide.iter().any(|a| a.busy(now)));
        let prepared = incoming_grid.as_ref().map(|grid| self.prepare_tiles(d, grid, now, true));
        let previous_mode_tiles = grid_swap.as_ref().map(|swap| self.prepare_tiles(d, &swap.old, now, false));
        let outgoing_tiles = outgoing_grid.as_ref().map(|grid| self.prepare_tiles(d, grid, now, false));
        d.gfx.into_screen();
        unsafe {
            glDisable(GL_BLEND);
        }
        if !d.gfx.drawing_layer() {
            d.cover_settings(1.0);
        }
        d.blend_over(GL_ZERO, GL_ONE);
        let alpha = self.enter.at(now);
        if !self.enter.busy(now) {
            self.departing = None;
            self.departing_key = None;
        }
        let [out, input] = list_motion(alpha, self.page_direction);
        let list = self.list_page();
        let glyph = match self.page() {
            Page::Text(FOLDER_NAME_ENTRY) => Some(FOLDER_NAME_ICON),
            Page::Text(id) => self.options().iter().find(|o| o.id == id).map(|o| group_named(o.group).1),
            _ => list.as_ref().map(|list| list.glyph),
        };
        let had_sidebar = self.departing.is_some() || outgoing_text.is_some();
        self.draw_sidebar_art(d, glyph, sidebar_plate_alpha(glyph.is_some(), had_sidebar, alpha, out.1), now);
        // The content is the only moving part; headings and header controls
        // keep their anchors. An outgoing layer is never hit-testable.
        let above = self.page_direction < 0.0;
        if !above {
            self.draw_departures(d, outgoing_grid.as_ref().zip(outgoing_tiles.as_deref()),
                outgoing_wallpaper.as_ref(), outgoing_text, out, now);
        }
        match self.page() {
            Page::Grid(_) => {
                let grid = incoming_grid.as_ref().unwrap();
                let pictures = prepared.as_deref().unwrap_or_default();
                let blend = grid_swap.as_ref().map(|t| (t.old.reorder, t.progress(now)));
                self.draw_grid_header(d, grid, blend, alpha, now, true);
                if let (Some(swap), Some(old)) = (grid_swap.as_ref(), previous_mode_tiles.as_ref()) {
                    let [a, b] = swap.poses(now);
                    self.draw_grid_content(d, &swap.old, old, (a.0, a.1 * alpha), now, false);
                    self.draw_grid_content(d, grid, pictures, (b.0, b.1 * alpha), now, true);
                } else {
                    self.draw_grid_content(d, grid, pictures, input, now, true);
                }
            }
            Page::Wallpaper => {
                self.draw_wallpaper_header(d, 0.0, alpha, now, true);
                let current = self.wallpaper_scene(now);
                if let Some(swap) = wallpaper_swap.as_ref() {
                    let [a, b] = swap.poses(now);
                    self.draw_wallpaper_content(d, &swap.old, (a.0, a.1 * alpha), now, false);
                    self.draw_wallpaper_content(d, &current, (b.0, b.1 * alpha), now, true);
                } else {
                    self.draw_wallpaper_content(d, &current, input, now, true);
                }
            }
            Page::Text(id) => self.draw_text_page(d, id, input.0, alpha, now, true),
            _ => {
                if let Some(list) = list.as_ref() {
                    self.draw_list(d, list, alpha, now);
                }
            }
        }
        if above {
            self.draw_departures(d, outgoing_grid.as_ref().zip(outgoing_tiles.as_deref()),
                outgoing_wallpaper.as_ref(), outgoing_text, out, now);
        }
        self.grid_transition = grid_swap.take();
        self.wp_transition = wallpaper_swap.take();
        self.departing_grid = outgoing_grid.take();
        self.departing_wallpaper = outgoing_wallpaper.take();
        self.departing_text = outgoing_text.take();
        if let Some((id, r, c)) = self.departing_key.filter(|_| self.departing_text.is_none()) {
            self.draw_keyboard_key(d, id, (r, c), 0.0, 1.0 - alpha, now, false);
        }
    }

    fn draw_departures(&mut self, d: &mut Draw,
        frozen_grid: Option<(&GridScene, &[Option<(Tex, Tex, Option<[f32; 3]>)>])>,
        outgoing_wallpaper: Option<&WallpaperScene>, outgoing_text: Option<&'static str>,
        out: (f32, f32), now: u32)
    {
        if out.1 <= 0.0 { return; }
        let (outgoing_grid, outgoing_tiles) = frozen_grid.unzip();
        if let Some(old) = self.departing.take_if(|old| old.separate_page) {
            let detail = old.list.descriptions.get(old.focus).map_or("", String::as_str);
            self.draw_side_text(d, &old.list.title, detail, out.1);
            self.draw_rows(d, &old.list, old.focus, old.offset, out, Some(old.lift), now);
            self.departing = Some(old);
        }
        if let (Some(grid), Some(pictures)) = (outgoing_grid, outgoing_tiles) {
            self.draw_grid_header(d, grid, None, out.1, now, false);
            self.draw_grid_content(d, grid, pictures, out, now, false);
        }
        if let Some(view) = outgoing_wallpaper {
            self.draw_wallpaper_header(d, 0.0, out.1, now, false);
            self.draw_wallpaper_content(d, view, out, now, false);
        }
        if let Some(id) = outgoing_text {
            self.draw_text_page(d, id, out.0, out.1, now, false);
        }
    }

    fn draw_side_text(&mut self, d: &mut Draw, title: &str, description: &str, alpha: f32) {
        self.draw_title(d, title, 0.0, alpha);
        self.draw_description(d, description, 0.0, alpha);
    }

    fn track_sidebar_icon(&mut self, glyph: &str, now: u32) {
        let ms = if self.reduce_motion { 0.0 } else { self.ms(220.0) };
        self.sidebar_icon.get_or_insert_with(|| DescriptionFade::steady(glyph)).retarget(glyph, ms, now);
    }

    fn draw_sidebar_art(&mut self, d: &mut Draw, glyph: Option<&str>, plate_alpha: f32, now: u32) {
        if let Some(glyph) = glyph {
            self.track_sidebar_icon(glyph, now);
        } else if plate_alpha <= 0.0 {
            self.sidebar_icon = None;
        }
        if plate_alpha <= 0.0 { return; }
        // Paint the container once, with no icon transition applied to it.
        self.draw_side_plate(d, 0.0, plate_alpha);
        if let Some(fade) = self.sidebar_icon.as_ref() {
            let (glyph, opacity) = fade.visible(now);
            if !glyph.is_empty() { self.draw_side_icon(d, glyph, 0.0, opacity * plate_alpha); }
        }
    }

    fn draw_title(&self, d: &mut Draw, title: &str, dx: f32, alpha: f32) {
        if alpha > 0.0 {
            if let Some(t) = d.text(title, &TITLE) {
                t.draw(d, DESIGN_W / 2.0 - t.advance / 2.0 + dx, baseline(56.0, 72.0, 56.0), 0.62 * alpha);
            }
        }
    }

    fn draw_side_plate(&self, d: &mut Draw, dx: f32, alpha: f32) {
        let left = ROWS_EDGE + (SIDE_W - CARD) / 2.0 + dx;
        Self::control_plate(d, [left, CARD_TOP, CARD, CARD], [CARD, CARD], 110.0, [1.0, 1.0, 1.0, 0.22], 0.0, [0.0; 3], alpha);
    }

    fn draw_side_icon(&self, d: &mut Draw, glyph: &str, dx: f32, alpha: f32) {
        if alpha <= 0.0 {
            return;
        }
        let left = ROWS_EDGE + (SIDE_W - CARD) / 2.0 + dx;
        let size = (CARD * 0.4) as i32;
        let icon = d.glyph(glyph, size, 1.4);
        d.inked_picture(icon, left + CARD * 0.3, CARD_TOP + CARD * 0.3, size as f32, size as f32, [15.0 / 255.0, 18.0 / 255.0, 28.0 / 255.0, 0.75 * alpha]);
    }

    fn draw_description(&mut self, d: &mut Draw, description: &str, dx: f32, alpha: f32) {
        if description.is_empty() || alpha <= 0.0 {
            return;
        }
        let lines = self.wrap(d, description, &DESCRIPTION, DESCRIPTION_W, 12);
        let line_h = description_line_height(lines.len());
        let scale = line_h / DESCRIPTION_LINE;
        let centre = ROWS_EDGE + SIDE_W / 2.0 + dx;
        for (i, line) in lines.iter().enumerate() {
            if let Some(t) = d.text(line, &DESCRIPTION) {
                let y = baseline(DESCRIPTION_TOP + i as f32 * line_h, line_h, DESCRIPTION.px as f32 * scale);
                t.draw_scaled(d, centre - t.advance * scale / 2.0, y, scale, 0.62 * alpha);
            }
        }
    }

    fn repair_disabled_list_focus(&mut self, list: &ListPage, now: u32) {
        if !list.enabled(self.focus()) && list.enabled_at_or_near(self.focus()).is_some() {
            self.settle_list_scroll(list, now, false);
            self.lift_to(self.focus_code(), now);
        }
    }

    fn draw_list(&mut self, d: &mut Draw, list: &ListPage, alpha: f32, now: u32) {
        // A service reply can disable a row after focus reached it, e.g.
        // when installing TV scripts completes while System stays open.
        self.repair_disabled_list_focus(list, now);
        let focus = self.focus();
        // Also track live text changes that don't go through row navigation.
        self.track_description(list, now);
        let fade = self.description.take().expect("tracked description");
        let (text, opacity) = fade.visible(now);
        self.draw_description(d, text, 0.0, opacity * if self.departing.is_some() { 1.0 } else { alpha });
        self.description = Some(fade);
        if let Some(old) = self.departing.take_if(|old| !old.separate_page) {
            let [outgoing, incoming] = list_motion(alpha, old.direction);
            // Fade through the change at the same coordinates; never slide or double-print text.
            let old_alpha = (1.0 - 2.0 * alpha).max(0.0);
            let new_alpha = (2.0 * alpha - 1.0).max(0.0);
            if old.list.title == list.title {
                self.draw_title(d, &list.title, 0.0, 1.0);
            } else {
                self.draw_title(d, &old.list.title, 0.0, old_alpha);
                self.draw_title(d, &list.title, 0.0, new_alpha);
            }
            // Keep the child list on top in both directions and during a quick reversal.
            if old.direction > 0.0 {
                self.draw_rows(d, &old.list, old.focus, old.offset, outgoing, Some(old.lift), now);
            }
            self.draw_rows(d, list, focus, self.scroll.at(now), incoming, None, now);
            if old.direction < 0.0 {
                self.draw_rows(d, &old.list, old.focus, old.offset, outgoing, Some(old.lift), now);
            }
            self.departing = Some(old);
        } else {
            self.draw_title(d, &list.title, 0.0, alpha);
            let pose = if self.entering_from_full { list_motion(alpha, self.page_direction)[1] } else { (0.0, alpha) };
            self.draw_rows(d, list, focus, self.scroll.at(now), pose, None, now);
        }
    }

    // A frozen lift marks the outgoing list: it paints but never participates in hit testing.
    fn draw_rows(&mut self, d: &mut Draw, list: &ListPage, focus: usize, offset: f32, (dx, alpha): (f32, f32), frozen_lift: Option<f32>, now: u32) {
        let n = list.rows.len();
        let first = ((offset / ROW_STEP).floor() as usize).saturating_sub(1);
        let last = (((offset + VIEW_H + DEFAULT_SCROLL_FADE) / ROW_STEP).ceil() as usize + 1).min(n);
        let view_bottom = VIEW_TOP + VIEW_H;
        d.clip_scroll((LIST_LEFT, VIEW_TOP, DESIGN_W - LIST_LEFT, VIEW_H), [true; 2]);
        let ms = if self.reduce_motion { 0.0 } else { INK_FADE_MS };
        let ticks = list.rows.iter().any(|r| r.ticked.is_some());
        let order: Vec<usize> = (first..last).filter(|i| *i != focus).chain((first..last).filter(|i| *i == focus)).collect();
        for i in order {
            let row = &list.rows[i];
            let y = VIEW_TOP + TRACK_TOP + i as f32 * ROW_STEP - offset;
            let a = alpha * if row.disabled { 0.45 } else { 1.0 };
            if a <= 0.0 {
                continue;
            }
            let focused = i == focus;
            let lift = if row.disabled { 0.0 } else {
                frozen_lift.map_or_else(|| self.lift_of(i, now), |lift| if focused { lift } else { 0.0 })
            };
            let (fx, fy) = PressShape::Bar.focus_axes(ROW_W, ROW_H, lift);
            let opacity = lift.clamp(0.0, 1.0);
            let (px, py) = if row.disabled { (1.0, 1.0) } else {
                self.button_axes(row.button, PressShape::Bar, d.look.row_press_depth, now)
            };
            let (sx, sy) = (fx * px, fy * py);
            let x = ROW_X + dx;
            let (cx, cy) = (x + ROW_W / 2.0, y + ROW_H / 2.0);
            // Paint a single flat face and let the shadow follow the lift.
            Self::row_plate(d, cx, cy, sx, sy, opacity, a);
            if frozen_lift.is_none() && !row.disabled {
                let left = (cx - ROW_W * fx / 2.0).max(LIST_LEFT);
                let right = (cx + ROW_W * fx / 2.0).min(DESIGN_W);
                self.pointer_hits.add(PointerTarget::Row(i), [left, cy - ROW_H * fy / 2.0, right - left, ROW_H * fy], Some([VIEW_TOP, view_bottom]));
            }
            // Press changes the plate only; the foreground follows focus and scroll.
            let scale = PressShape::focus_ink_scale(fx, fy);
            let at = |px: f32| cx + (px - cx) * fx;
            let base = cy + (baseline(y, ROW_H, 32.0) - cy) * scale;
            let ink = FOCUS_INK.map(|ink| 1.0 + (ink - 1.0) * opacity);
            let label_alpha = a * (0.94 + 0.06 * opacity);
            let write = |d: &mut Draw, text: &str, x: f32, alpha: f32, ink: [f32; 3]| {
                if let Some(t) = d.text(text, &ROW_TEXT) {
                    d.inked_picture(t.picture, x - t.left * scale, base - t.baseline * scale,
                        t.picture.w as f32 * scale, t.picture.h as f32 * scale, [ink[0], ink[1], ink[2], alpha]);
                }
            };
            let mut left = x + ROW_PAD;
            if ticks {
                let tick_alpha = if frozen_lift.is_some() { f32::from(row.ticked == Some(true)) } else {
                    self.detail_ink.opacity(SettingsInk::RowTick(row.button), row.ticked == Some(true), ms, now)
                };
                if tick_alpha > 0.0 {
                    let tick = d.glyph(TICK, 30, 2.6);
                    let (tx, ty) = (at(left), cy + (cy - 15.0 - cy) * scale);
                    d.inked_picture(tick, tx, ty, 30.0 * scale, 30.0 * scale, [ink[0], ink[1], ink[2], label_alpha * tick_alpha]);
                }
                left += 48.0;
            }
            let mut right = x + ROW_W - ROW_PAD;
            if row.chevron {
                let chevron = d.glyph(CHEVRON, 24, 3.1);
                let colour = [ink[0], ink[1], ink[2], (0.5 - 0.05 * opacity) * a];
                d.inked_picture(chevron, at(right - 14.0 - 5.0), cy - 12.0 * scale, 24.0 * scale, 24.0 * scale, colour);
                right -= 14.0 + 20.0;
            }
            let (value, value_alpha) = if frozen_lift.is_some() { (row.value.as_ref(), 1.0) } else {
                // Pending feedback is immediate; other value changes keep their existing fade.
                let immediate = |value: &str| matches!(value, opts::WORKING | UNINSTALL_CONFIRM);
                let value_ms = if row.value.as_deref().is_some_and(immediate) { 0.0 } else { ms };
                self.value_ink.get(row.button, row.value.as_ref(), value_ms, now)
            };
            let value = value.cloned();
            let mut value_room: f32 = 0.0;
            if let Some(value) = value.as_ref() {
                let warn = value == UNINSTALL_CONFIRM;
                let shown = self.fit(d, value, &ROW_TEXT, if warn { 520.0 } else { VALUE_MAX });
                let w = self.measure(d, &shown, &ROW_TEXT);
                let (color, strength) = if warn {
                    let red = [1.0, 0.36, 0.40];
                    let dark = [0.72, 0.05, 0.12];
                    (std::array::from_fn(|i| red[i] + (dark[i] - red[i]) * opacity), 1.0)
                } else { (ink, 0.55) };
                if value_alpha > 0.0 { write(d, &shown, at(right) - w * scale, a * strength * value_alpha, color); }
                value_room = w + 24.0;
            }
            if let Some(value) = row.value.as_ref().filter(|&current| Some(current) != value.as_ref()) {
                let shown = self.fit(d, value, &ROW_TEXT, VALUE_MAX);
                value_room = value_room.max(self.measure(d, &shown, &ROW_TEXT) + 24.0);
            }
            let label = self.fit(d, &row.label, &ROW_TEXT, right - value_room - left);
            write(d, &label, at(left), label_alpha, ink);
        }
        d.clip(None);
    }

    fn draw_text_page(&mut self, d: &mut Draw, id: &'static str, dx: f32, alpha: f32, now: u32, interactive: bool) {
        let placeholder = if id == FOLDER_NAME_ENTRY {
            let (title, detail) = if matches!(self.folder_name, Some(FolderNameEdit::Create(_))) {
                ("New Folder", "Name this folder and move the selected app into it.")
            } else {
                ("Rename Folder", "Change how this folder is named on Home and in Move to…")
            };
            self.draw_side_text(d, title, detail, alpha);
            "Folder name"
        } else {
            let all = self.options();
            let Some(o) = all.iter().find(|o| o.id == id).cloned() else { return };
            self.draw_side_text(d, &o.label, &o.description, alpha);
            match &o.kind {
                Kind::Text { placeholder, .. } => *placeholder,
                _ => "",
            }
        };
        let (x, y) = (ROW_X + dx, VIEW_TOP + TRACK_TOP);
        Self::row_plate(d, x + ROW_W / 2.0, y + ROW_H / 2.0, 1.0, 1.0, 1.0, alpha);
        let base = baseline(y, ROW_H, 32.0);
        let shown_text = if self.typed.is_empty() { placeholder.to_string() } else { self.typed.clone() };
        let room = ROW_W - 2.0 * ROW_PAD - 8.0;
        let mut shown = shown_text.clone();
        while !shown.is_empty() && self.measure(d, &shown, &ROW_FOCUS) > room {
            shown.remove(0);
        }
        let w = self.write(d, &shown, &ROW_FOCUS, x + ROW_PAD, base, alpha * if self.typed.is_empty() { 0.4 } else { 1.0 });
        if !self.typed.is_empty() || shown.is_empty() {
            let caret_x = x + ROW_PAD + if self.typed.is_empty() { 0.0 } else { w } + 3.0;
            Self::control_plate(d, [caret_x, y + (ROW_H - 38.0) / 2.0, 3.0, 38.0], [3.0, 38.0], 1.5,
                [0.067, 0.067, 0.067, 1.0], 0.0, [0.0; 3], alpha);
        }
        let hint = if id == FOLDER_NAME_ENTRY { "Arrows and OK type · Done saves · Back cancels" }
            else { "Arrows and OK type · Save keeps it · Back cancels" };
        self.write(d, self.folder_error.unwrap_or(hint), &DESCRIPTION, VIEW_X + 84.0 + dx,
            baseline(VIEW_TOP + 110.0, 26.0 * 1.2, 26.0), if self.folder_error.is_some() { alpha } else { 0.55 * alpha });
        let mut keys: Vec<_> = KEY_ROWS.iter().map(|row| row.len()).chain([self.keyboard_actions().len()])
            .enumerate().flat_map(|(r, width)| (0..width).map(move |c| (r, c))).collect();
        keys.sort_by_key(|key| *key == self.key_at);
        for key in keys {
            self.draw_keyboard_key(d, id, key, dx, alpha, now, interactive);
        }
    }

    fn draw_keyboard_key(&mut self, d: &mut Draw, id: &'static str, (r, c): (usize, usize), dx: f32, alpha: f32, now: u32, interactive: bool) {
        if alpha <= 0.0 {
            return;
        }
        let width = KEY_ROWS[0].len() as f32 * (KEY_W + KEY_GAP) - KEY_GAP;
        let left = ROW_X + (ROW_W - width) / 2.0 + dx;
        let actions = self.keyboard_actions().len() as f32;
        let kw = if r < KEY_ROWS.len() { KEY_W } else { (width - (actions - 1.0) * KEY_GAP) / actions };
        let (kx, ky) = (left + c as f32 * (kw + KEY_GAP), VIEW_TOP + 170.0 + r as f32 * (KEY_H + KEY_GAP));
        let focused = (r, c) == self.key_at;
        let lift = if interactive { self.lift_of(r * 100 + c, now) } else { f32::from(focused) };
        let shape = PressShape::for_button(kw, KEY_H);
        let (fx, fy) = shape.focus_axes(kw, KEY_H, lift);
        let (px, py) = self.button_axes(SettingButton::Keyboard(id, r, c), shape, d.look.row_press_depth, now);
        let (sx, sy) = (fx * px, fy * py);
        let scale = PressShape::focus_ink_scale(fx, fy);
        let (fill, rim, shadow) = if focused { ([FOCUS_FACE_GRAY, FOCUS_FACE_GRAY, FOCUS_FACE_GRAY, 1.0], 0.0, KEY_SHADOW) }
            else { ([1.0, 1.0, 1.0, 0.09], 1.0, [0.0; 3]) };
        let (sw, sh) = (kw * sx, KEY_H * sy);
        Self::control_plate(d, [kx + (kw - sw) / 2.0, ky + (KEY_H - sh) / 2.0, sw, sh],
            [kw, KEY_H], 20.0, fill, rim, shadow, alpha);
        let label = self.key_label(r, c);
        let style = if focused { &KEY_FOCUS } else { &KEY_TEXT };
        let w = self.measure(d, &label, style);
        let (cx, cy) = (kx + kw / 2.0, ky + KEY_H / 2.0);
        if interactive && alpha > 0.05 {
            self.pointer_hits.add(PointerTarget::Key(r, c), shape.focus_rect(cx, cy, kw, KEY_H, lift), None);
        }
        Self::write_scaled(d, &label, style, cx - w / 2.0 * scale, cy + (baseline(ky, KEY_H, 28.0) - cy) * scale, scale, alpha * if focused { 1.0 } else { 0.94 });
    }

    fn head(&mut self, d: &mut Draw, title: &str, left: f32, hint: &str, dx: f32, alpha: f32) {
        self.write(d, title, &TITLE, left + dx, baseline(HEADER_TOP, 72.0, 56.0), 0.62 * alpha);
        self.draw_header_hint(d, hint, left, dx, alpha);
    }

    fn draw_header_hint(&mut self, d: &mut Draw, hint: &str, left: f32, dx: f32, alpha: f32) {
        if hint.is_empty() || alpha <= 0.0 { return; }
        self.write(d, hint, &HINT, left + dx, baseline(HEAD_BOTTOM, 22.0 * 1.2, 22.0), 0.55 * alpha);
    }

    fn icon_picture(&mut self, d: &mut Draw, item: &Item, grey: bool) -> (Tex, Option<[f32; 3]>) {
        let key = format!("sicon:{}:{}", item.key, grey);
        let colour = |this: &Self| this.tile_colours.get(&item.key).copied();
        if let (Some(t), Some(bg)) = (d.pictures.find(&key), colour(self)) {
            return (t, if grey { bg.map(grey_of) } else { bg });
        }
        let (picture, bg) = match &item.look {
            Look::Input(file) => {
                let path = format!("{}/icons/inputs/{}", d.app_dir, file);
                let icon = decoded(&path).or_else(|| decoded(&format!("{}/icons/inputs/hdmigeneric.png", d.app_dir)));
                (icon.map(|i| padded_glyph(&i, TILE_H as usize, 0.64, 2.4)), Some(INPUT_TILE))
            }
            Look::Channel(name, logo) => (Some(crate::card::channel_card(&d.fonts, name, logo.as_deref(), &crate::card::TILE_CARD)), Some(crate::card::colour_of(name))),
            Look::App(icon, colour, title) => {
                let file = match icon {
                    Icon::Bundled(file) => Some(format!("{}/icons/apps/{}", d.app_dir, file)),
                    Icon::OnTv(path) => {
                        let kept = store::path(&format!("icons/{}", kept_icon_name(path)));
                        Some(if std::path::Path::new(&kept).exists() { kept } else { path.clone() })
                    }
                    Icon::Glyph(_) | Icon::Missing => None,
                };
                let picture = file.as_deref().and_then(decoded);
                let bg = picture.as_ref().and_then(|p| background_of(&p.rgba, p.w as usize, p.h as usize)).or(*colour);
                (picture.or_else(|| Some(Self::monogram(d, title))), bg)
            }
        };
        self.tile_colours.insert(item.key.clone(), bg);
        let picture = picture.unwrap_or(Decoded { rgba: vec![0; 4], w: 1, h: 1 });
        let picture = if grey { greyed(&picture) } else { picture };
        let t = d.gfx.upload_rgba(&picture.rgba, picture.w, picture.h);
        d.keep(&key, t);
        (t, if grey { bg.map(grey_of) } else { bg })
    }

    fn monogram(d: &Draw, title: &str) -> Decoded {
        let size = TILE_H as usize;
        let mut rgba = vec![0u8; size * size * 4];
        let letter: String = title.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
        if let Some(line) = d.fonts.line(&letter, 64, "600", 0.0, "") {
            let (left, top) = ((size as i32 - line.advance) / 2 - line.left, (size as i32 + 64 * 7 / 10) / 2 - line.baseline);
            for y in 0..line.h {
                for x in 0..line.w {
                    let (tx, ty) = (x + left, y + top);
                    if tx >= 0 && ty >= 0 && (tx as usize) < size && (ty as usize) < size {
                        let cover = line.rgba[((y * line.w + x) * 4 + 3) as usize];
                        rgba[(ty as usize * size + tx as usize) * 4..][..4].copy_from_slice(&[(238 * cover as u32 / 255) as u8, (238 * cover as u32 / 255) as u8, (238 * cover as u32 / 255) as u8, cover]);
                    }
                }
            }
        }
        Decoded { rgba, w: size as i32, h: size as i32 }
    }

    fn tile_uniforms(d: &Draw, icon: Tex, bg: Option<[f32; 3]>, (x, y, w, h): (f32, f32, f32, f32), shadow: [f32; 3], focus: f32, wide: bool, opacity: f32) {
        let p = &d.p.tile;
        p.bind(0, c"u_icon", icon.tex);
        p.set1(c"u_tile_opacity", opacity);
        p.set1(c"u_cache_face", 0.0);
        // Apps, Sources and Channels use Home's flat-tile lighting, both
        // in the cached resting frame and throughout the focus animation.
        // The light moves with focus; the tile itself stays flat.
        p.set1(c"u_reflect", 1.0);
        p.set1(c"u_pointer_light", 0.0);
        p.set1(c"u_directional_light", 0.0);
        p.set4(c"u_box", x, y, w, h);
        p.set1(c"u_radius", TILE_RADIUS * w / TILE_W);
        let [r, g, b, a] = tile_backdrop(bg, focus);
        p.set4(c"u_bg", r, g, b, a);
        // Settings uses the same program, but keeps its existing tile background.
        p.set4(c"u_gradient_top", 0.0, 0.0, 0.0, 0.0);
        p.set3(c"u_shadow", shadow);
        p.set1(c"u_focus", focus);
        p.set1(c"u_wide", if wide { 1.0 } else { 0.0 });
        p.set2(c"u_icon_fit", 0.0, 0.0);
        p.set1(c"u_turn", 0.0);
        p.set4(c"u_tilt", 0.0, 0.0, 0.0, 0.0);
    }

    fn prepare_tiles(&mut self, d: &mut Draw, grid: &GridScene, now: u32, interactive: bool) -> Vec<Option<(Tex, Tex, Option<[f32; 3]>)>> {
        let (items, shown) = (&grid.items, &grid.chosen);
        let mut out = Vec::with_capacity(items.len());
        for (i, item) in items.iter().enumerate() {
            let y = if interactive { self.grid_tile_pos(i, &item.key, now).1 } else { grid_cell_origin(i).1 - grid.offset };
            let near = y + TILE_H + 300.0 >= CONTENT_TOP && y - 300.0 <= CONTENT_TOP + GRID_VIEW_H + 2.0 * GRID_PAD;
            if !near && (i as isize - grid.selected as isize).unsigned_abs() > GRID_COLUMNS * 4 {
                out.push(None);
                continue;
            }
            let grey = !grid.reorder && !shown.iter().any(|s| s.key == item.key);
            let (icon, bg) = self.icon_picture(d, item, grey);
            let key = format!("stile:{}:{}", item.key, grey);
            let resting = match d.pictures.find(&key) {
                Some(t) => t,
                None => {
                    let (w, h) = (TILE_W + 2.0 * TILE_MARGIN, TILE_H + 2.0 * TILE_MARGIN);
                    let resting = d.gfx.blank(w as i32, h as i32);
                    unsafe { glDisable(GL_BLEND) }
                    d.gfx.at_design_scale_into(&resting);
                    Self::tile_uniforms(d, icon, bg, (TILE_MARGIN, TILE_MARGIN, TILE_W, TILE_H), SHADOW_REST, 0.0, matches!(item.look, Look::Channel(..)), 1.0);
                    d.p.tile.set1(c"u_cache_face", 1.0);
                    d.gfx.quad(&d.p.tile, 0.0, 0.0, w, h);
                    d.keep(&key, resting);
                    resting
                }
            };
            out.push(Some((resting, icon, bg)));
        }
        out
    }

    fn draw_grid_header(&mut self, d: &mut Draw, grid: &GridScene, blend: Option<(bool, f32)>, alpha: f32, now: u32, interactive: bool) {
        let (title, noun) = match grid.tab {
            Tab::Apps => ("Apps", "apps"),
            Tab::Sources => ("Sources", "sources"),
            Tab::Channels => ("Channels", "channels"),
        };
        let holding = interactive && self.held.is_some();
        let hint = |mode| if holding { HINT_HOLDING }
            else if mode { HINT_REORDER } else { HINT_SELECT };
        let label = |mode| if mode { "Done".to_owned() } else { format!("Re-order {noun}") };
        let hint_now = hint(grid.reorder);
        let label_now = label(grid.reorder);
        let old = blend.map(|(mode, t)| (label(mode), t));
        if let Some((mode, t)) = blend {
            let (old_hint, new_hint) = ((1.0 - 2.0 * t).max(0.0), (2.0 * t - 1.0).max(0.0));
            self.head(d, title, GRID_LEFT, "", 0.0, alpha);
            self.draw_header_hint(d, hint(mode), GRID_LEFT, 0.0, alpha * old_hint);
            self.draw_header_hint(d, hint_now, GRID_LEFT, 0.0, alpha * new_hint);
        } else {
            self.head(d, title, GRID_LEFT, hint_now, 0.0, alpha);
        }
        self.draw_button(d, grid.tab, &label_now, old.as_ref().map(|(s, t)| (s.as_str(), *t)),
            grid.reorder, grid.focused.is_none(), alpha, now, interactive);
    }

    fn draw_grid_content(&mut self, d: &mut Draw, grid: &GridScene,
        pictures: &[Option<(Tex, Tex, Option<[f32; 3]>)>], (dx, alpha): (f32, f32), now: u32, interactive: bool)
    {
        if alpha <= 0.0 { return; }
        let (items, shown) = (&grid.items, &grid.chosen);
        if grid.reorder && items.is_empty() {
            self.write(d, "Nothing on the home screen yet.", &HINT, GRID_LEFT + dx,
                baseline(CONTENT_TOP, 22.0 * 1.2, 22.0), 0.55 * alpha);
        }
        let offset = grid.offset;
        let focused = grid.focused;
        let window = TileFadeWindow::settings_grid();
        let [paint_top, paint_bottom] = window.paint_edges();
        let mut last_bias = None;
        let lifted = if interactive { self.held.as_ref().map(|h| h.index) } else { None };
        let order: Vec<usize> = (0..items.len()).filter(|i| Some(*i) != focused && Some(*i) != lifted).chain(focused).chain(lifted.filter(|l| Some(*l) != focused)).collect();
        for i in order {
            let Some(Some((resting, icon, bg))) = pictures.get(i).copied() else { continue };
            let item = &items[i];
            let (x, y) = if interactive { self.grid_tile_pos(i, &item.key, now) } else {
                let (x, y) = grid_cell_origin(i); (x, y - offset)
            };
            let picked = lifted == Some(i);
            let key = tile_key(&item.key);
            let free_pose = interactive && (picked && self.reorder_drag.active() || self.reorder_drag.settling_tile(key, now));
            let [cx, cy] = if interactive {
                self.reorder_drag.centre(key, [x + TILE_W * 0.5, y + TILE_H * 0.5], picked, now)
            } else { [x + TILE_W * 0.5, y + TILE_H * 0.5] };
            let (x, y) = (cx - TILE_W * 0.5 + dx, cy - TILE_H * 0.5);
            let alpha = alpha * if free_pose { 1.0 } else { window.slot_opacity(y, TILE_H) };
            if alpha <= 0.0 {
                continue;
            }
            let checked = !grid.reorder && shown.iter().any(|s| s.key == item.key);
            let f = if interactive { self.lift_of(i, now) } else { f32::from(focused == Some(i)) };
            let ms = if self.reduce_motion { 0.0 } else { INK_FADE_MS };
            let mark = if interactive && !grid.reorder {
                self.detail_ink.opacity(SettingsInk::GridTick(grid.tab, tile_key(&item.key)), checked, ms, now)
            } else { f32::from(checked) };
            let idle_alpha = grid_tile_opacity(f, false, grid.reorder);
            let tile_alpha = alpha * (idle_alpha + (1.0 - idle_alpha) * mark);
            let f = if picked { 1.0 } else { f };
            let scale = if interactive { self.tile_press_scale(TilePressTarget::Grid(grid.tab, tile_key(&item.key)), now) } else { 1.0 };
            let wobble = if interactive { self.grid_tile_wobble(&item.key, now) } else { TileWobble::default() };
            let turn = wobble.angle;
            let (hit_x, hit_y, hit_w, hit_h) = grid_tile_box(x, y, f, 1.0);
            let [drift_x, drift_y] = wobble.offset(hit_w, hit_h);
            let (bx, by, w, h) = grid_tile_box(x + drift_x, y + drift_y, f, scale);
            let focused_lift = f.clamp(0.0, 1.0);
            let content_bottom = if f > 0.0 {
                (y + TILE_H + 22.0 + 18.0 * 2.4).max(by + h)
            } else { by + h };
            let turn_pad = 0.5 * w * turn.sin().abs();
            if by - turn_pad >= paint_bottom || content_bottom + turn_pad <= paint_top {
                continue;
            }
            // Only tiles seated in a real grid slot get focus enlargement
            // relief. Moving across an edge must use the unshifted fade.
            let bias = if free_pose { 0.0 } else { settings_grid_top_bias(y) };
            if last_bias != Some(bias) {
                window.clip(d, bias);
                last_bias = Some(bias);
            }
            if interactive && alpha > 0.05 {
                let rect = [hit_x + drift_x, hit_y + drift_y, hit_w, hit_h];
                if wobble == TileWobble::default() {
                    self.pointer_hits.add(PointerTarget::Grid(i), rect, Some(GRID_VIEW));
                } else {
                    self.pointer_hits.add_rotated_rounded(PointerTarget::Grid(i), rect, TILE_RADIUS * hit_w / TILE_W, turn, Some(GRID_VIEW));
                }
            }
            if f == 0.0 && wobble == TileWobble::default() && scale == 1.0 {
                let [r, g, b, _] = tile_backdrop(bg, 0.0);
                d.cached_tile(resting, [bx, by, w, h], TILE_RADIUS, TILE_MARGIN, [r, g, b], SHADOW_REST, tile_alpha);
            } else {
                let shadow = [0, 1, 2].map(|k| SHADOW_REST[k] + (SHADOW_LIFT[k] - SHADOW_REST[k]) * focused_lift);
                let margin = shadow[0] + shadow[1] + 4.0;
                Self::tile_uniforms(d, icon, bg, (bx, by, w, h), shadow, focused_lift, matches!(item.look, Look::Channel(..)), tile_alpha);
                d.p.tile.set1(c"u_turn", turn);
                d.gfx.quad(&d.p.tile, bx - margin, by - margin, w + 2.0 * margin, h + 2.0 * margin);
                d.p.tile.set1(c"u_turn", 0.0);
            }
            if mark > 0.0 {
                let alpha = alpha * mark;
                let s = w / TILE_W;
                let (kx, ky) = (bx + w - (12.0 + 34.0) * s, by + 12.0 * s);
                Self::control_plate(d, [kx, ky, 34.0 * s, 34.0 * s], [34.0; 2], 17.0, [0.933, 0.933, 0.933, 1.0], 0.0, [0.0; 3], alpha);
                let tick = d.glyph(TICK, 20, 3.0);
                d.inked_picture(tick, kx + 7.0 * s, ky + 7.0 * s, 20.0 * s, 20.0 * s, [0.0, 0.0, 0.0, alpha]);
            }
            if f > 0.0 {
                let lines = self.wrap(d, &item.label, &TILE_LABEL, TILE_W + TILE_GAP - 8.0, 2);
                for (n, line) in lines.iter().enumerate() {
                    let lw = self.measure(d, line, &TILE_LABEL);
                    self.write(d, line, &TILE_LABEL, x + TILE_W / 2.0 - lw / 2.0, baseline(y + TILE_H + 22.0 + n as f32 * 18.0 * 1.15, 18.0 * 1.15, 18.0), alpha * focused_lift);
                }
            }
        }
        d.clip(None);
    }

    fn draw_button(&mut self, d: &mut Draw, tab: Tab, label: &str, old_label: Option<(&str, f32)>, reordering: bool, focused: bool, alpha: f32, now: u32, interactive: bool) {
        let f = if interactive { self.button_lift.at(now) } else { f32::from(focused) };
        let style = if reordering { &BUTTON_ON } else { &BUTTON };
        let [left, top, w, h] = grid_header_control();
        let (cx, cy) = (left + w / 2.0, top + h / 2.0);
        let (fx, fy) = PressShape::Bar.focus_axes(w, h, f);
        let (px, py) = self.button_axes(SettingButton::Reorder(tab), PressShape::Bar, d.look.row_press_depth, now);
        let (sx, sy) = (fx * px, fy * py);
        let scale = PressShape::focus_ink_scale(fx, fy);
        let (sw, sh) = (w * sx, h * sy);
        let (x, y) = (cx - sw / 2.0, cy - sh / 2.0);
        if interactive && alpha > 0.05 {
            self.pointer_hits.add(PointerTarget::Button, PressShape::Bar.focus_rect(cx, cy, w, h, f), None);
        }
        Self::flat_plate(d, [x, y, sw, sh], [w, h], if reordering { SETTINGS_DONE_FILL } else { SETTINGS_REST_FILL }, f, alpha);
        let mut write = |text: &str, opacity: f32| {
            if opacity <= 0.0 { return; }
            let width = self.measure(d, text, style);
            let k = scale.min((w * fx - 24.0) / width.max(1.0));
            let base = cy + (baseline(cy - h / 2.0, h, 26.0) - cy) * k;
            Self::write_control(d, text, style, cx - width * k / 2.0, base, k, alpha * opacity, f);
        };
        if let Some((old, t)) = old_label {
            let (outgoing, incoming) = header_label_opacity(t);
            write(old, outgoing);
            write(label, incoming);
        } else {
            write(label, 1.0);
        }
    }

    fn draw_wallpaper_header(&mut self, d: &mut Draw, dx: f32, alpha: f32, now: u32, interactive: bool) {
        self.head(d, "Wallpaper", ROWS_EDGE, HINT_WALLPAPER, dx, alpha);
        let catalog = self.wallpaper_catalog();
        let categories = &catalog.categories;
        let chips = wallpaper_header_segments(categories.len());
        let [chips_x, chips_y, chips_w, chips_h] = wallpaper_header_control();
        let chips_focused = self.zone == Zone::Chips;
        let selected = chips.get(self.wp_cat).copied();
        if let Some((cx, cw)) = selected {
            if self.pill_x.to_value() < 0.0 {
                self.pill_x.set(cx);
                self.pill_w.set(cw);
                self.chip_lift.set(f32::from(chips_focused));
            } else {
                self.pill_x.go(cx, self.ms(160.0), &EASE_SCROLL, now);
                self.pill_w.go(cw, self.ms(160.0), &EASE_SCROLL, now);
            }
        }
        let lift = if interactive { self.chip_lift.at(now) } else { f32::from(chips_focused) };
        if !chips.is_empty() {
            // Shadow the whole control once, not the moving selection inside it.
            Self::control_plate(d, [chips_x + dx, chips_y, chips_w, chips_h], [chips_w, chips_h], chips_h / 2.0,
                [1.0, 1.0, 1.0, SETTINGS_REST_FILL], 0.0, settings_focus_shadow(lift), alpha);
        }
        // Selection and focus share an edge-to-edge fill for the active segment.
        if selected.is_some() {
            let (px, pw) = (self.pill_x.at(now), self.pill_w.at(now));
            let (sx, sy) = categories.get(self.wp_cat).and_then(|name| category_button(name)).map_or((1.0, 1.0), |button| self.button_axes(button, PressShape::Bar, d.look.row_press_depth, now));
            let (w, h) = (pw * sx, chips_h * sy);
            let lift = lift.clamp(0.0, 1.0);
            let tone = 1.0 + (FOCUS_FACE_GRAY - 1.0) * lift;
            Self::control_plate(d, [px + dx + (pw - w) / 2.0, chips_y + (chips_h - h) / 2.0, w, h],
                [pw, chips_h], chips_h / 2.0, [tone, tone, tone, 1.0], 0.0, [0.0; 3], alpha * (0.22 + 0.78 * lift));
        }
        for (i, name) in categories.iter().enumerate() {
            let Some(&(cx, cw)) = chips.get(i) else { continue };
            if interactive && alpha > 0.05 {
                self.pointer_hits.add(PointerTarget::Chip(i), [cx + dx, chips_y, cw, chips_h], None);
            }
            let on = i == self.wp_cat;
            let ms = if self.reduce_motion { 0.0 } else { INK_FADE_MS };
            let ink = if interactive {
                self.detail_ink.opacity(SettingsInk::WallpaperTab(i), on, ms, now)
            } else { f32::from(on) };
            for (style, weight, focused) in [(&CHIP, 0.75 * (1.0 - ink), 0.0), (&CHIP_ON, ink, lift)] {
                if weight <= 0.0 { continue; }
                let w = self.measure(d, name, style);
                Self::write_control(d, name, style, cx + cw / 2.0 - w / 2.0 + dx,
                    baseline(chips_y, chips_h, 22.0), 1.0, alpha * weight, focused);
            }
        }
    }

    fn draw_wallpaper_content(&mut self, d: &mut Draw, view: &WallpaperScene, (dx, alpha): (f32, f32), now: u32, interactive: bool) {
        if alpha <= 0.0 { return; }
        let top = WP_GRID_TOP;
        let list = self.wp_list(view.category);
        let offset = view.offset;
        let focused = view.focused;
        let window = TileFadeWindow::wallpaper();
        let edges = window.paint_edges();
        let visible = wallpaper_visible_indices(offset, list.len());
        let order: Vec<usize> = visible.clone().filter(|i| Some(*i) != focused).chain(focused.filter(|f| visible.contains(f))).collect();
        let mut last_bias = None;
        for i in order {
            let entry = &list[i];
            let x = wallpaper_cell_x(i) + dx;
            let y = top + (i / WP_COLUMNS) as f32 * WP_ROW_STEP - offset;
            let alpha = alpha * wallpaper_row_alpha(y);
            if alpha <= 0.0 { continue; }
            let bias = wallpaper_top_bias(y);
            if Some(bias) != last_bias {
                window.clip(d, bias);
                last_bias = Some(bias);
            }
            let f = if interactive { self.lift_of(i, now) } else { f32::from(focused == Some(i)) };
            let press = if interactive { self.tile_press_scale(TilePressTarget::Wallpaper(tile_key(&entry.key)), now) } else { 1.0 };
            let scale = (1.0 + 0.1 * f) * press;
            let (tx, ty, w, h) = wallpaper_tile_box(x, y, f, press);
            // Cull at the transparent edge, not at the start of the fade.
            // Otherwise a row pops as soon as it leaves the opaque area.
            if ty >= edges[1] || (y + WP_ROW_END).max(ty + h) <= edges[0] {
                continue;
            }
            if interactive && alpha > 0.05 {
                let (hit_x, hit_y, hit_w, hit_h) = wallpaper_tile_box(x, y, f, 1.0);
                self.pointer_hits.add(PointerTarget::Wallpaper(i), [hit_x, hit_y, hit_w, hit_h], Some([WP_GRID_TOP - WP_FOCUS_ROOM, window.core[1]]));
            }
            if f > 0.0 {
                Self::control_plate(d, [tx, ty, w, h], [WP_THUMB_W, WP_THUMB_H], 22.0, [0.0; 4], 0.0, [26.0, 40.0, 0.42], alpha * f);
            }
            let thumb = entry.thumb.as_ref().and_then(|(id, url)| {
                let found = d.pictures.find(&format!("thumb:{id}"));
                if found.is_none() {
                    self.thumbs.want(id, url, self.online);
                }
                found
            });
            let ms = if self.reduce_motion { 0.0 } else { INK_FADE_MS };
            let id = tile_key(&entry.key);
            let ready = if interactive && thumb.is_some() {
                self.detail_ink.opacity(SettingsInk::WallpaperImage(id), true, ms, now)
            } else if thumb.is_none() {
                // An evicted texture cannot be painted during a fade-out.
                if interactive { self.detail_ink.opacity(SettingsInk::WallpaperImage(id), false, 0.0, now); }
                0.0
            } else { 1.0 };
            if ready < 1.0 {
                let alpha = alpha * (1.0 - ready);
                Self::control_plate(d, [tx, ty, w, h], [WP_THUMB_W, WP_THUMB_H], 22.0, [1.0, 1.0, 1.0, 0.1], 0.0, [0.0; 3], alpha);
                if let Some(plain) = &entry.plain {
                    let pw = self.measure(d, plain, &WP_PLAIN);
                    let (bx, by, bw, bh) = wallpaper_tile_box(x, y, f, 1.0);
                    let ink_scale = 1.0 + 0.1 * f;
                    Self::write_scaled(d, plain, &WP_PLAIN, bx + bw / 2.0 - pw * ink_scale / 2.0, by + bh / 2.0 + 9.0 * ink_scale, ink_scale, alpha);
                }
            }
            if let Some(t) = thumb.filter(|_| ready > 0.0) {
                d.rounded_art(t, [tx, ty, w, h], 22.0 * scale, alpha * ready);
            }
            let mark = if interactive {
                self.detail_ink.opacity(SettingsInk::WallpaperTick(id), entry.on, ms, now)
            } else { f32::from(entry.on) };
            if mark > 0.0 {
                let alpha = alpha * mark;
                let (kx, ky) = (tx + w - (12.0 + 38.0) * scale, ty + 12.0 * scale);
                Self::control_plate(d, [kx, ky, 38.0 * scale, 38.0 * scale], [38.0; 2], 19.0, [1.0; 4], 0.0, [0.0; 3], alpha);
                let mark = d.glyph(TICK, 26, 2.8);
                d.inked_picture(mark, kx + 6.0 * scale, ky + 6.0 * scale, 26.0 * scale, 26.0 * scale, [0.0, 0.0, 0.0, alpha]);
            }
            let style = if Some(i) == focused { &WP_TITLE_FOCUS } else { &WP_TITLE };
            let title = self.fit(d, &entry.title, style, WP_THUMB_W);
            self.write(d, &title, style, x, baseline(y + WP_THUMB_H + WP_TITLE_GAP, 22.0 * 1.2, 22.0), alpha);
        }
        d.clip(None);
    }
}

fn install_each(side: tv::SideApps, mut left: Vec<&'static str>, mut lines: Vec<String>, done: Box<dyn FnOnce(Result<String, String>) + Send>) {
    if left.is_empty() {
        let failed: Vec<&String> = lines.iter().filter(|l| !l.ends_with(" installed")).collect();
        if !failed.is_empty() {
            return done(Err(failed.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(". ")));
        }
        let summary = if lines.len() == 1 { lines[0].clone() } else { format!("{} side apps updated", lines.len()) };
        return done(Ok(summary));
    }
    let app = left.remove(0);
    let title = tv::side_title(app);
    let Some(next) = side.latest(app).cloned() else {
        lines.push(format!("{title} is not in a release yet"));
        return install_each(side, left, lines, done);
    };
    root::install_side_app(app, &next.url, &next.sha256, move |out| {
        lines.push(match out {
            Ok(r) if r == "installed" => format!("{title} {} installed", next.version),
            Ok(r) => format!("{title}: {r}"),
            Err(why) => format!("{title}: {why}"),
        });
        install_each(side, left, lines, done);
    });
}

#[cfg(test)]
mod tests {
    use super::*;


    fn focus_row(screen: &mut SettingsScreen, label: &str, now: u32) {
        let index = screen.list_page().unwrap().rows.iter().position(|row| row.label == label).unwrap();
        screen.set_focus(index, now);
    }

    #[test]
    fn switching_on_a_remote_button_explains_disabled_mahta_without_writing_to_the_tv() {
        let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
        let jobs = screen.tv_jobs.clone();
        let state = tv::parse_tv_state(
            "scripts=ok\nmahta_commands=off\noverlay_quick=off\noverlay_inputs=off\noverlay_dock=off");
        for id in ["overlay-quick", "overlay-inputs", "overlay-dock"] {
            assert!(matches!(screen.tv_action(id, Some(state.clone()), &jobs, ""),
                Outcome::Toast(text, false) if Some(text.as_str()) == tv::RemoteCommands::Disabled.notice()));
        }
    }

    #[test]
    fn side_app_buttons_stay_visible_without_an_online_release_catalogue() {
        let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
        let app = root::SIDE_APPS[0];
        screen.tv_jobs.lock().unwrap().side = Some(tv::SideApps {
            installed: vec![(app.into(), "3.2.0".into())], latest: None, offline: true,
        });
        let options = screen.options();
        let find = |id| options.iter().find(|item| item.id == id).unwrap();
        assert_eq!(find("side-overlay").value, "Installed, 3.2.0");
        assert_eq!(find("side-update").value, "Could not check");
        assert!(!find("side-update").disabled());
        assert_eq!(screen.action("side-update"), Outcome::Toast("Could not check for side app updates".into(), false));
        {
            let mut jobs = screen.tv_jobs.lock().unwrap();
            assert!(!jobs.has_pending_job());
            jobs.side.as_mut().unwrap().installed.clear();
            jobs.changed += 1;
        }
        let options = screen.options();
        let overlay = options.iter().find(|item| item.id == "side-overlay").unwrap();
        assert_eq!(overlay.value, "Needs installation");
        assert!(!overlay.disabled());
    }

    #[test]
    fn installed_overlay_without_a_catalogue_release_is_not_up_to_date() {
        let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
        screen.tv_jobs.lock().unwrap().side = Some(tv::SideApps {
            installed: vec![(root::SIDE_APPS[0].into(), "3.2.0".into())],
            latest: Some(Vec::new()),
            offline: false,
        });
        assert_eq!(screen.action("side-update"), Outcome::Toast("No side apps in the release catalogue yet".into(), false));
        let options = screen.options();
        assert_eq!(options.iter().find(|item| item.id == "side-update").unwrap().value, "No release yet");
    }

    #[test]
    fn removing_an_installed_side_app_arms_the_row_and_back_or_focus_change_cancels() {
        let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
        screen.tv_jobs.lock().unwrap().side = Some(tv::SideApps {
            installed: vec![(root::SIDE_APPS[0].into(), "3.2.0".into())],
            latest: None, offline: true,
        });
        screen.push(Page::Group(Group::SideApps), 0, 1);
        let value = |s: &mut SettingsScreen| s.list_page().unwrap().rows[0].value.clone().unwrap();
        assert_eq!(value(&mut screen), "Installed, 3.2.0");
        assert_eq!(screen.react(Key::Ok, 2), Outcome::Stay);
        assert_eq!(value(&mut screen), UNINSTALL_CONFIRM);
        assert!(!screen.tv_jobs.lock().unwrap().has_pending_job(), "first press must not start removal");
        assert_eq!(screen.react(Key::Back, 3), Outcome::Stay);
        assert_eq!(screen.page(), Page::Group(Group::SideApps));
        assert_eq!(value(&mut screen), "Installed, 3.2.0");
        screen.react(Key::Ok, 4);
        screen.react(Key::Down, 5);
        screen.react(Key::Up, 6);
        assert_eq!(value(&mut screen), "Installed, 3.2.0");
        screen.react_from(Key::Ok, KeySource::Animated, 7);
        assert_eq!(value(&mut screen), UNINSTALL_CONFIRM);
        assert!(!screen.confirm_side_remove("side-overlay", "3.3.0"), "changed version needs a fresh confirmation");
        assert!(screen.confirm_side_remove("side-overlay", "3.3.0"));
        assert!(screen.side_remove_confirm.is_none(), "confirmation is consumed");
    }

    #[test]
    fn home_button_action_switches_to_lg_even_while_dock_owns_the_key() {
        for status in [
            "home_dock=on\nhome_key=dock",
            "home_dock=off\nhome_key=dock",
            "home_dock=off\nhome_key=lumen",
            "home_dock=off\nhome_key=none\nhome=com.fingers986.lumen.native",
        ] {
            assert_eq!(tv::parse_tv_state(status).home_button_action(), "nativeOff");
        }
        assert_eq!(tv::parse_tv_state("home_dock=off\nhome_key=none\nhome=com.webos.app.home").home_button_action(), "nativeOn");
    }

    #[test]
    fn system_focus_skips_inactive_scripts_with_both_installed_states() {
        for status in ["ok", "installed"] {
            let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
            screen.tv_jobs.lock().unwrap().tv = Some(tv::parse_tv_state(&format!("scripts={status}")));
            screen.push(Page::Group(Group::System), 0, 100);
            let list = screen.list_page().unwrap();
            let first = list.rows.iter().position(|row| row.button == SettingButton::Option("tv-scripts")).unwrap();
            assert!(list.rows[first].disabled);
            assert_eq!(screen.selected_button(), Some(SettingButton::Option(opts::TV_INPUT)));
            for key in [Key::Down, Key::Up, Key::Up] {
                assert_eq!(screen.list_key(key, KeySource::Dpad, 200), Outcome::Stay);
                assert_ne!(screen.focus(), first);
            }
            assert_eq!(screen.selected_button(), Some(SettingButton::Option(opts::TV_INPUT)));
            assert_eq!(screen.action("tv-scripts"), Outcome::Stay);
            assert!(!screen.tv_jobs.lock().unwrap().has_pending_job());
        }
    }

    #[test]
    fn a_live_status_change_moves_focus_but_cannot_retarget_a_stale_confirmation() {
        let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
        screen.tv_jobs.lock().unwrap().tv = Some(tv::parse_tv_state("scripts=missing"));
        screen.push(Page::Group(Group::System), 0, 100);
        let installed_row = screen.focus();
        assert_eq!(screen.selected_button(), Some(SettingButton::Option("tv-scripts")));
        assert!(screen.pointer_row_is_current(installed_row));
        {
            let mut jobs = screen.tv_jobs.lock().unwrap();
            jobs.tv = Some(tv::parse_tv_state("scripts=ok"));
            jobs.changed += 1;
        }
        assert!(!screen.pointer_row_is_current(installed_row));
        for source in [KeySource::Dpad, KeySource::Animated] {
            assert_eq!(screen.list_key(Key::Ok, source, 200), Outcome::Stay);
            assert!(!screen.press_active(201));
        }
        let list = screen.list_page().unwrap();
        screen.repair_disabled_list_focus(&list, 210);
        assert_eq!(screen.selected_button(), Some(SettingButton::Option(opts::TV_INPUT)));
        assert!(!screen.pointer_row_is_current(installed_row));
        {
            let mut jobs = screen.tv_jobs.lock().unwrap();
            jobs.tv = Some(tv::parse_tv_state("scripts=old"));
            jobs.changed += 1;
        }
        screen.list_key(Key::Up, KeySource::Dpad, 250);
        assert_eq!(screen.selected_button(), Some(SettingButton::Option("tv-scripts")));
        assert_eq!(screen.list_page().unwrap().rows[screen.focus()].value.as_deref(), Some("Update"));
    }

    #[test]
    fn settings_rows_keep_shared_focus_timing_and_only_confirm_on_release() {
        let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
        let mut reference = Spring::still(0.0);
        let timing = screen.row_timing;
        screen.set_focus(1, 100);
        screen.lift_to(1, 100);
        animate_row_focus(&mut reference, 1.0, timing, 100);
        for now in [100, 116, 200, 320, 800] {
            assert_eq!(screen.lift_of(1, now), reference.at(now));
        }
        let row = screen.list_page().unwrap().rows[1].button;
        screen.press.begin(row, 820);
        let depth = crate::look::Look::defaults().row_press_depth;
        let (x, y) = PressShape::Bar.axes(depth * screen.press.sample_for(row, 820));
        assert!(x > 1.0 && y < 1.0, "physical down paints immediately");
        assert_eq!(screen.page(), Page::Root);
        screen.press_button(row, 890);
        assert!(!screen.press.held(row));
        assert_eq!(PressShape::Bar.axes(depth * screen.press.sample_for(row, 1120)), (1.0, 1.0));
    }

    #[test]
    fn ok_and_click_press_the_same_outgoing_row_without_delaying_navigation() {
        for source in [KeySource::Dpad, KeySource::Animated] {
            let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
            assert_eq!(screen.react_from(Key::Ok, source, 240), Outcome::Stay);
            assert_eq!(screen.page(), Page::Grid(Tab::Apps));
            assert!(screen.departing.as_ref().is_some_and(|old| old.separate_page && old.page == Page::Root));
            assert!(screen.press_scale(SettingButton::Navigation(Page::Grid(Tab::Apps)), 288) < 1.0);
            assert_eq!(screen.press_scale(SettingButton::Reorder(Tab::Apps), 288), 1.0);
        }
        let mut reduced = SettingsScreen::new(json!({"reduceMotion": true}), Vec::new(), 0);
        reduced.react(Key::Ok, 240);
        assert_eq!(reduced.page(), Page::Grid(Tab::Apps));
        assert!(reduced.departing.is_none());
        assert!(!reduced.press_active(288));
    }

    #[test]
    fn a_choice_press_tracks_its_value_not_its_label_or_position() {
        let original = choice_button("night-dim", Some(&json!("dark")), "Dark");
        let same = choice_button("night-dim", Some(&json!("dark")), "Darkened");
        let other = choice_button("night-dim", Some(&json!("dim")), "Dark");
        assert_eq!(original, same);
        assert_ne!(original, other);
        assert_ne!(original, choice_button("other", Some(&json!("dark")), "Dark"));

        let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
        screen.push(Page::Group(Group::Wallpaper), 0, 1);
        screen.push(Page::Choice("night-dim"), 0, 2);
        let button = screen.list_page().unwrap().rows[0].button;
        screen.react(Key::Ok, 240);
        assert_eq!(screen.page(), Page::Group(Group::Wallpaper));
        assert!(screen.press_scale(button, 288) < 1.0);
        assert_eq!(screen.press_scale(SettingButton::Option("night-dim"), 288), 1.0);
    }

    #[test]
    fn settings_header_activates_at_release_even_during_the_press_animation() {
        let target = SettingButton::Reorder(Tab::Sources);
        for source in [KeySource::Dpad, KeySource::Animated] {
            let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
            screen.push(Page::Grid(Tab::Sources), 0, 1);
            screen.zone = Zone::Button;
            screen.begin_confirmation(200);
            assert!(!screen.reordering);
            assert!(screen.press_scale(target, 200) < 1.0);
            let just_before_release = screen.press_scale(target, 233);
            screen.react_from(Key::Ok, source, 233);
            screen.release_confirmation(233);
            assert!(screen.reordering, "reordering starts without waiting for the visual");
            assert_eq!(screen.press_scale(target, 233), just_before_release);
            assert!(screen.press_scale(target, 266) > just_before_release);
            assert_eq!(screen.press_scale(target, 463), 1.0);
        }
    }

    #[test]
    fn reorder_and_category_buttons_have_independent_press_feedback() {
        let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
        screen.push(Page::Grid(Tab::Sources), 0, 1);
        screen.react(Key::Ok, 240);
        assert!(!screen.press_active(288));
        screen.zone = Zone::Button;
        screen.react(Key::Ok, 300);
        assert!(screen.reordering);
        assert!(screen.press_scale(SettingButton::Reorder(Tab::Sources), 348) < 1.0);
        assert_eq!(screen.press_scale(SettingButton::Reorder(Tab::Channels), 348), 1.0);
        screen.react(Key::Ok, 500);
        assert!(!screen.reordering);
        assert!(screen.press_scale(SettingButton::Reorder(Tab::Sources), 548) < 1.0);

        screen.push(Page::Wallpaper, 0, 700);
        screen.react(Key::Right, 1000);
        assert_eq!(screen.wp_cat, 1);
        assert!(screen.press_scale(SettingButton::Category("Art"), 1048) < 1.0);
        assert_eq!(screen.press_scale(SettingButton::Category("Landscapes"), 1048), 1.0);
        screen.react_from(Key::Ok, KeySource::Animated, 1200);
        assert_eq!(screen.zone, Zone::Content);
        assert!(screen.press_scale(SettingButton::Category("Art"), 1248) < 1.0);
        screen.react(Key::Ok, 1400);
        assert!(!screen.press_active(1448));
    }

    #[test]
    fn new_folder_editor_starts_empty_and_returns_the_app_only_after_done() {
        let mut screen = SettingsScreen::new_folder(json!({}), "app.a".into(), 0);
        assert!(screen.typed.is_empty());
        screen.key_at = (KEY_ROWS.len(), 4);
        assert_eq!(screen.react(Key::Ok, 10), Outcome::Stay);
        assert!(screen.folder_error.is_some());
        screen.typed = "Movies".into();
        assert_eq!(screen.react(Key::Ok, 20), Outcome::CreatedFolder("app.a".into(), "Movies".into()));
        assert_eq!(screen.react(Key::Back, 30), Outcome::Close);
    }

    #[test]
    fn standalone_folder_keyboard_supports_spaces_and_validates_before_saving() {
        let config = json!({"folders":[{"name":"Tools","appIds":["a"]},{"name":"Games","appIds":["b"]}]});
        let mut screen = SettingsScreen::rename_folder(config, "Tools".into(), 0);
        assert_eq!(screen.page(), Page::Text(FOLDER_NAME_ENTRY));
        assert_eq!(screen.typed, "Tools");
        screen.key_at = (KEY_ROWS.len(), 1);
        assert_eq!(screen.react(Key::Ok, 100), Outcome::Stay);
        assert_eq!(screen.typed, "Tools ");
        screen.key_at = (2, 0);
        screen.react(Key::Ok, 140);
        screen.key_at = (KEY_ROWS.len(), 4);
        assert_eq!(screen.react(Key::Ok, 220), Outcome::RenamedFolder("Tools".into(), "Tools a".into()));
        screen.typed = " Games ".into();
        assert_eq!(screen.react(Key::Ok, 320), Outcome::Stay);
        assert!(screen.folder_error.is_some());
        assert_eq!(screen.react(Key::Back, 340), Outcome::Close);
    }

    #[test]
    fn keyboards_press_only_the_activated_key_and_save_leaves_without_delay() {
        let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
        screen.push(Page::Group(Group::Photos), 0, 1);
        screen.push(Page::Text("immich-url"), 0, 2);
        screen.react_from(Key::Ok, KeySource::Animated, 240);
        assert_eq!(screen.typed, "q");
        assert!(screen.press_scale(SettingButton::Keyboard("immich-url", 1, 0), 288) < 1.0);
        assert_eq!(screen.press_scale(SettingButton::Keyboard("immich-key", 1, 0), 288), 1.0);

        screen.key_at = (KEY_ROWS.len(), 3);
        screen.react(Key::Ok, 480);
        assert_eq!(screen.page(), Page::Group(Group::Photos));
        assert_eq!(screen.departing_key, Some(("immich-url", KEY_ROWS.len(), 3)));
        assert!(screen.press_scale(SettingButton::Keyboard("immich-url", KEY_ROWS.len(), 3), 528) < 1.0);
    }

    #[test]
    fn print_look_opens_its_own_page_and_saves_only_on_ok() {
        let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
        focus_row(&mut screen, "Wallpaper", 1);
        screen.react(Key::Ok, 2);
        focus_row(&mut screen, "Print Look", 225);
        let row = screen.focus();
        screen.react(Key::Ok, 230);
        assert_eq!(screen.page(), Page::Choice("print-look"));
        assert_eq!(screen.focus(), 1); // Idle & Screensaver is the current mode.
        screen.react(Key::Up, 460);
        assert!(screen.config["printLookMode"].is_null());
        screen.react(Key::Ok, 461);
        assert_eq!(screen.config["printLookMode"], json!("off"));
        assert_eq!((screen.page(), screen.focus()), (Page::Group(Group::Wallpaper), row));
    }

    #[test]
    fn dpad_right_opens_inline_lists_and_left_returns_without_applying_values() {
        let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
        focus_row(&mut screen, "Wallpaper", 1);
        let parent_focus = screen.focus();
        screen.react_from(Key::Right, KeySource::Animated, 2);
        assert_eq!(screen.page(), Page::Root);
        screen.react(Key::Right, 3);
        assert_eq!(screen.page(), Page::Group(Group::Wallpaper));

        focus_row(&mut screen, "Dim the wallpaper", 225);
        let setting_focus = screen.focus();
        screen.react(Key::Right, 230);
        assert_eq!(screen.page(), Page::Choice("night-dim"));
        screen.react(Key::Down, 240);
        screen.react(Key::Right, 241);
        assert_eq!(screen.config["wallpaperDim"], Value::Null);
        screen.react(Key::Left, 245);
        assert_eq!((screen.page(), screen.focus()), (Page::Group(Group::Wallpaper), setting_focus));
        assert_eq!(screen.config["wallpaperDim"], Value::Null);

        // A binary flip still requires OK, rather than changing just by pressing Right.
        focus_row(&mut screen, "Wallpaper type", 510);
        screen.react(Key::Right, 511);
        assert_eq!(screen.page(), Page::Group(Group::Wallpaper));
        assert_eq!(screen.config["wallpaperType"], Value::Null);
        screen.react(Key::Left, 512);
        assert_eq!((screen.page(), screen.focus()), (Page::Root, parent_focus));
        assert_eq!(screen.react(Key::Left, 513), Outcome::Stay);
        assert_eq!(screen.page(), Page::Root);
    }

    fn with_all_settings_tile_grids(mut check: impl FnMut(Tab, &mut SettingsScreen)) {
        for tab in [Tab::Apps, Tab::Sources, Tab::Channels] {
            let apps = ["a", "b"].into_iter().map(|id| App {
                id: id.into(), title: id.into(), icon: Icon::Missing, color: None
            }).collect();
            let mut screen = SettingsScreen::new(json!({"appIds":["b"]}), apps, 0);
            screen.live.lock().unwrap().inputs = Some(["a", "b"].into_iter().map(|id| tv::Input {
                app_id: id.into(), label: id.into(), icon: "tv.png".into()
            }).collect());
            screen.channels = ["a", "b"].into_iter().map(|id| ChannelTile {
                id: id.into(), number: "1".into(), name: id.into(), logo: None
            }).collect();
            screen.push(Page::Grid(tab), 0, 1);
            check(tab, &mut screen);
        }
    }

    #[test]
    fn reorder_modes_use_a_two_way_content_transition_on_every_grid() {
        with_all_settings_tile_grids(|tab, screen| {
            assert!(!screen.reordering);
            let total = screen.grid_list(tab).0.len();
            screen.set_mode(tab, true, 500);
            let enter = screen.grid_transition.as_ref().unwrap();
            assert!(!enter.old.reorder);
            assert_eq!(enter.old.items.len(), total);
            let [a, b] = enter.poses(575);
            assert!(a.0 < 0.0 && b.0 > 0.0 && a.1 > 0.0 && b.1 > 0.0);
            screen.set_mode(tab, false, 900);
            let exit = screen.grid_transition.as_ref().unwrap();
            assert!(exit.old.reorder);
            let [a, b] = exit.poses(975);
            assert!(a.0 > 0.0 && b.0 < 0.0 && a.1 > 0.0 && b.1 > 0.0);
            assert_eq!(exit.progress(1150), 1.0);
            screen.reduce_motion = true;
            screen.set_mode(tab, true, 1250);
            assert!(screen.grid_transition.is_none());
            assert!(screen.reordering);
        });
    }

    #[test]
    fn entering_reorder_keeps_the_old_view_for_transition_but_opens_the_new_grid_at_top() {
        with_all_settings_tile_grids(|tab, screen| {
            screen.grid_index = 1;
            screen.grid_scroll.scroll_to(4.0 * GRID_STEP, 240.0, 5);
            let prior = screen.grid_scroll.at(150);
            assert!(prior > 0.0);
            screen.set_mode(tab, true, 150);
            assert_eq!(screen.grid_transition.as_ref().unwrap().old.offset, prior);
            assert_eq!(screen.grid_index, 0);
            assert_eq!(screen.grid_scroll.at(150), 0.0);
            assert_eq!(screen.grid_scroll.at(800), 0.0);
            assert_eq!(screen.grid_scroll.to_value(), 0.0);
        });
    }

    #[test]
    fn done_and_back_restore_browse_scroll_not_the_reorder_scroll() {
        let ids: Vec<_> = (0..60).map(|i| format!("app.{i:02}")).collect();
        for tab in [Tab::Apps, Tab::Sources, Tab::Channels] {
            for (browse_offset, exit, reduce_motion) in [
                (0.0, Key::Ok, false),
                (GRID_STEP, Key::Ok, true),
                (GRID_STEP, Key::Back, false),
            ] {
                let apps = ids.iter().map(|id| App {
                    id: id.clone(), title: id.clone(), icon: Icon::Missing, color: None
                }).collect();
                let mut screen = SettingsScreen::new(json!({
                    "appIds": &ids, "sourceIds": &ids, "liveChannels": &ids, "reduceMotion": reduce_motion
                }), apps, 0);
                screen.live.lock().unwrap().inputs = Some(ids.iter().map(|id| tv::Input {
                    app_id: id.clone(), label: id.clone(), icon: "tv.png".into()
                }).collect());
                screen.channels = ids.iter().map(|id| ChannelTile {
                    id: id.clone(), number: id.clone(), name: id.clone(), logo: None
                }).collect();
                screen.push(Page::Grid(tab), 0, 1);
                screen.grid_scroll.set(browse_offset);
                let browse_index = 1; // wheel scrolling need not move focus
                screen.grid_index = browse_index;
                screen.zone = Zone::Button;
                screen.react_with_grid_scroll(Key::Ok, KeySource::Dpad, 300);
                assert!(screen.reordering && screen.grid_scroll.to_value() == 0.0);
                assert_eq!(screen.grid_index, 0);
                assert!(screen.wheel(4, 600));
                assert!(screen.grid_scroll.at(1000) > browse_offset);
                screen.grid_index = GRID_COLUMNS * 4;
                screen.zone = if exit == Key::Back { Zone::Content } else { Zone::Button };
                screen.react_with_grid_scroll(exit, KeySource::Dpad, 1000);
                assert!(!screen.reordering);
                assert_eq!(screen.grid_index, browse_index);
                assert_eq!(screen.grid_scroll.at(1000), browse_offset);
                assert_eq!(screen.grid_scroll.at(1500), browse_offset);
                assert_eq!(screen.grid_scroll.to_value(), browse_offset);
                if tab == Tab::Apps && exit == Key::Ok {
                    screen.update_app_list(screen.apps.clone(), screen.config.clone(), 1600);
                    assert_eq!(screen.grid_scroll.to_value(), browse_offset);
                }
            }
        }
    }

    #[test]
    fn reversing_reorder_keeps_both_layers_at_their_current_poses() {
        with_all_settings_tile_grids(|tab, screen| {
            screen.set_mode(tab, true, 500);
            let [old, new] = screen.grid_transition.as_ref().unwrap().poses(575);
            screen.set_mode(tab, false, 575);
            let [from, to] = screen.grid_transition.as_ref().unwrap().poses(575);
            assert!((from.0 - new.0).abs() < 0.001 && (from.1 - new.1).abs() < 0.001);
            assert!((to.0 - old.0).abs() < 0.001 && (to.1 - old.1).abs() < 0.001);
        });
    }

    #[test]
    fn wallpaper_catalogue_and_category_rows_are_reused_until_picks_change() {
        let mut s = SettingsScreen::new(json!({}), Vec::new(), 0);
        s.pictures = vec![Picture { id: "test".into(), url: "local".into(),
            title: "Test picture".into(), category: "Landscapes".into() }];
        let catalogue = s.wallpaper_catalog();
        let rows = s.wp_list(0);
        assert!(Rc::ptr_eq(&catalogue, &s.wallpaper_catalog()));
        assert!(Rc::ptr_eq(&rows, &s.wp_list(0)));
        assert_eq!(rows[1].title, "Test picture");
        assert!(!rows[1].on);
        s.apply(&[("wallpaperPicks".into(), json!(["cloud:test"]))]);
        assert!(!Rc::ptr_eq(&rows, &s.wp_list(0)));
        assert!(s.wp_list(0).iter().all(|r| r.on));
        assert_eq!(s.wp_list(0)[0].title, "Deselect all");
    }

    #[test]
    fn wallpaper_categories_fade_and_slide_without_moving_the_heading() {
        let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
        screen.push(Page::Wallpaper, 0, 0);
        screen.grid_scroll.set(WP_ROW_STEP);
        screen.change_wallpaper_category(1, 350);
        let swap = screen.wp_transition.as_ref().unwrap();
        assert_eq!(screen.wp_cat, 1);
        assert_eq!(swap.old.category, 0);
        assert_eq!(swap.old.offset, WP_ROW_STEP);
        assert_eq!(screen.grid_scroll.at(350), 0.0);
        assert!(screen.moving(400));
        screen.change_wallpaper_category(0, 700);
        assert_eq!(screen.wp_transition.as_ref().unwrap().direction, -1.0);
        screen.reduce_motion = true;
        screen.change_wallpaper_category(1, 1200);
        assert!(screen.wp_transition.is_none());
    }

    #[test]
    fn right_opens_dedicated_pages_from_settings_but_their_arrows_do_not_pop() {
        let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
        screen.channels.push(ChannelTile { id: "test".into(), number: "1".into(), name: "Test".into(), logo: None });
        for (name, tab) in [("Apps", Tab::Apps), ("Sources", Tab::Sources), ("Channels", Tab::Channels)] {
            focus_row(&mut screen, name, 1);
            let selected = screen.focus();
            screen.react(Key::Right, 2);
            assert_eq!(screen.page(), Page::Grid(tab));
            assert!(screen.departing.as_ref().is_some_and(|old| old.separate_page));
            screen.react(Key::Left, 3);
            screen.react(Key::Right, 4);
            assert_eq!(screen.page(), Page::Grid(tab));
            screen.react(Key::Back, 5);
            assert_eq!((screen.page(), screen.focus()), (Page::Root, selected));
            assert!(screen.departing_grid.as_ref().is_some_and(|grid| grid.tab == tab));
        }

        screen.pictures = WALLPAPER_CATEGORIES.iter().enumerate().map(|(i, cat)| Picture {
            id: i.to_string(), url: String::new(), title: format!("Picture {i}"), category: cat.to_string(),
        }).collect();
        focus_row(&mut screen, "Wallpaper", 6);
        screen.react(Key::Right, 7);
        focus_row(&mut screen, "Choose wallpaper", 8);
        screen.react(Key::Right, 9);
        assert_eq!(screen.page(), Page::Wallpaper);
        assert!(screen.departing.as_ref().is_some_and(|old| old.separate_page));
        screen.react(Key::Right, 10);
        assert_eq!(screen.wp_cat, 1);
        screen.react(Key::Left, 11);
        assert_eq!(screen.wp_cat, 0);
        assert_eq!(screen.page(), Page::Wallpaper);
        screen.react(Key::Back, 12);
        assert_eq!(screen.page(), Page::Group(Group::Wallpaper));
        assert!(screen.departing_wallpaper.is_some());

        screen.react(Key::Left, 13);
        focus_row(&mut screen, "Immich", 14);
        screen.react(Key::Right, 15);
        for (label, id) in [("Server address", "immich-url"), ("API key", "immich-key")] {
            focus_row(&mut screen, label, 16);
            screen.react(Key::Right, 17);
            assert_eq!(screen.page(), Page::Text(id));
            assert!(screen.departing.as_ref().is_some_and(|old| old.separate_page));
            assert_eq!(screen.key_at, (1, 0));
            screen.react(Key::Right, 18);
            assert_eq!(screen.key_at, (1, 1));
            screen.react(Key::Left, 19);
            assert_eq!(screen.key_at, (1, 0));
            assert_eq!(screen.page(), Page::Text(id));
            screen.react(Key::Back, 20);
            assert_eq!(screen.page(), Page::Group(Group::Photos));
        }
    }

    #[test]
    fn backing_out_reverses_the_visual_positions_and_reduce_motion_skips_the_slide() {
        let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
        focus_row(&mut screen, "Wallpaper", 250);
        screen.react(Key::Right, 260);
        let before = list_motion(screen.enter.at(310), 1.0);
        assert_eq!(screen.departing.as_ref().unwrap().page, Page::Root);
        screen.react(Key::Left, 310);
        assert_eq!(screen.departing.as_ref().unwrap().page, Page::Group(Group::Wallpaper));
        let after = list_motion(screen.enter.at(310), -1.0);
        for ((x, alpha), (rx, ralpha)) in before.into_iter().zip(after.into_iter().rev()) {
            assert!((x - rx).abs() < 0.0001 && (alpha - ralpha).abs() < 0.0001);
        }
        assert_eq!(screen.enter.at(540), 1.0);
        let mut reduced = SettingsScreen::new(json!({"reduceMotion": true}), Vec::new(), 0);
        focus_row(&mut reduced, "Wallpaper", 1);
        reduced.react(Key::Right, 2);
        assert!(reduced.departing.is_none());
        assert_eq!(reduced.enter.at(2), 1.0);
    }

    #[test]
    fn pointer_focus_ignores_empty_space_below_a_visible_row() {
        let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
        screen.pointer_hits.add(PointerTarget::Row(2), [0.0, 10.0, 100.0, 30.0], Some([20.0, 30.0]));
        assert!(screen.point(30.0, 25.0, 0));
        assert_eq!(screen.focus(), 2);
        assert!(screen.pointer_hit(30.0, 38.0).is_none());
        assert!(!screen.point(30.0, 38.0, 1));
        assert_eq!(screen.focus(), 2);
    }

    #[test]
    fn pointer_focus_uses_the_same_scroll_window_as_dpad_in_both_directions() {
        fn choice() -> SettingsScreen {
            let mut screen = SettingsScreen::new(json!({"brightnessOn": true}), Vec::new(), 0);
            screen.push(Page::Choice("brightness-day"), LIST_ROWS_IN_VIEW - 2, 0);
            screen
        }
        let mut cursor = choice();
        let mut dpad = choice();
        let last_visible = LIST_ROWS_IN_VIEW - 1;
        cursor.pointer_hits.add(PointerTarget::Row(last_visible), [ROW_X, 900.0, ROW_W, 70.0], None);
        assert!(cursor.point(ROW_X + 10.0, 930.0, 300));
        dpad.react(Key::Down, 300);
        assert_eq!(cursor.focus(), dpad.focus());
        assert_eq!(cursor.scroll.to_value(), ROW_STEP);
        assert_eq!(cursor.scroll.at(415), dpad.scroll.at(415));
        assert!(!cursor.point(ROW_X + 10.0, 930.0, 420));

        // Move over the first row of the scrolled viewport; it needs room above.
        cursor.set_focus(2, 600);
        dpad.set_focus(2, 600);
        cursor.pointer_hits.add(PointerTarget::Row(1), [ROW_X, VIEW_TOP, ROW_W, 70.0], None);
        assert!(cursor.point(ROW_X + 10.0, VIEW_TOP + 10.0, 700));
        dpad.react(Key::Up, 700);
        assert_eq!(cursor.focus(), dpad.focus());
        assert_eq!(cursor.scroll.to_value(), 0.0);
        assert_eq!(cursor.scroll.at(815), dpad.scroll.at(815));
    }

    #[test]
    fn pointer_focus_keeps_grid_wallpaper_and_keyboard_scrolling_independent() {
        let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
        for tab in [Tab::Apps, Tab::Sources, Tab::Channels] {
            screen.push(Page::Grid(tab), 0, 0);
            screen.pointer_hits.add(PointerTarget::Grid(7), [0.0, 0.0, 100.0, 100.0], None);
            assert!(screen.point(50.0, 50.0, 100));
            assert_eq!(screen.grid_index, 7);
            assert_eq!(screen.grid_scroll.to_value(), 0.0);
            screen.react(Key::Back, 320);
        }
        screen.push(Page::Wallpaper, 0, 400);
        screen.pointer_hits.add(PointerTarget::Wallpaper(9), [0.0, 0.0, 100.0, 100.0], None);
        assert!(screen.point(50.0, 50.0, 500));
        assert_eq!(screen.wp_index, 9);
        assert_eq!(screen.grid_scroll.to_value(), 0.0);
        screen.react(Key::Back, 620);
        screen.push(Page::Text("immich-url"), 0, 800);
        screen.pointer_hits.add(PointerTarget::Key(2, 0), [0.0, 0.0, 100.0, 100.0], None);
        assert!(screen.point(50.0, 50.0, 900));
        assert_eq!(screen.key_at, (2, 0));
        assert_eq!(screen.scroll.to_value(), 0.0);
    }

    #[test]
    fn all_settings_tile_grids_share_dpad_and_pointer_zoom_and_dimming() {
        let apps: Vec<App> = ["a", "b"].into_iter().map(|id| App {
            id: id.into(), title: id.into(), icon: Icon::Missing, color: None,
        }).collect();
        for tab in [Tab::Apps, Tab::Sources, Tab::Channels] {
            let mut screen = SettingsScreen::new(json!({"sourceIds": [], "liveChannels": []}), apps.clone(), 0);
            screen.live.lock().unwrap().inputs = Some(["a", "b"].into_iter().map(|id| tv::Input {
                app_id: id.into(), label: id.into(), icon: "tv.png".into(),
            }).collect());
            screen.channels = ["a", "b"].into_iter().map(|id| ChannelTile {
                id: id.into(), number: "1".into(), name: id.into(), logo: None,
            }).collect();
            screen.push(Page::Grid(tab), 0, 0);
            screen.lift_to(screen.focus_code(), 0);
            assert_eq!(screen.lift_of(0, 0), 1.0);

            screen.react(Key::Right, 300);
            screen.lift_to_from(screen.focus_code(), Some(0), 300);
            assert_eq!(screen.grid_index, 1, "{tab:?}");
            let old = screen.lift_of(0, 360);
            let new = screen.lift_of(1, 360);
            assert!(old > 0.0 && old < 1.0 && new > 0.0 && new < 1.0);
            assert!(grid_tile_box(0.0, 0.0, old, 1.0).2 > TILE_W);
            assert!(grid_tile_opacity(old, false, false) < 1.0);
            assert!(grid_tile_opacity(old, false, false) > 0.75);
            assert_eq!(grid_tile_opacity(screen.lift_of(0, 2000), false, false), 0.75);
            assert_eq!(grid_tile_opacity(screen.lift_of(1, 2000), false, false), 1.0);
            assert_eq!(grid_tile_opacity(old, true, false), 1.0);
            assert_eq!(grid_tile_opacity(old, false, true), 1.0);

            let look = crate::look::Look::defaults();
            let mut home_in = crate::tile_motion::TileMotion::still(0.0);
            home_in.lift_to(1.0, &look, false, 300);
            let mut home_out = Spring::still(1.0);
            set_tile_lift(&mut home_out, 0.0, (look.row_lift_ms, look.row_lift_bounce), false, true, 300);
            for now in [330, 390, 500, 530, 650] {
                assert!((screen.lift_of(1, now) - home_in.lift.at(now)).abs() < 1e-6);
                assert!((screen.lift_of(0, now) - home_out.at(now)).abs() < 1e-6);
            }
            assert!((480..600).any(|now| screen.lift_of(1, now) > 1.0));
            assert!((480..600).any(|now| screen.lift_of(0, now) < 0.0));

            screen.pointer_hits.add(PointerTarget::Grid(0), [0.0, 0.0, 100.0, 100.0], None);
            assert!(screen.point(50.0, 50.0, 2100));
            let mut home_pointer_out = crate::tile_motion::TileMotion::still(1.0);
            home_pointer_out.lift_to(0.0, &look, false, 2100);
            assert!((screen.lift_of(1, 2160) - home_pointer_out.lift.at(2160)).abs() < 1e-6);
            assert!((screen.lift_of(0, 2160) - new).abs() < 1e-6);
        }
    }

    #[test]
    fn confirming_grid_tiles_presses_only_the_chosen_tile_with_either_input() {
        let apps: Vec<App> = ["a", "b"].into_iter().map(|id| App {
            id: id.into(), title: id.into(), icon: Icon::Missing, color: None,
        }).collect();
        for tab in [Tab::Apps, Tab::Sources, Tab::Channels] {
            let mut screen = SettingsScreen::new(json!({"appIds": [], "sourceIds": [], "liveChannels": []}), apps.clone(), 0);
            screen.live.lock().unwrap().inputs = Some(["a", "b"].into_iter().map(|id| tv::Input {
                app_id: id.into(), label: id.into(), icon: "tv.png".into(),
            }).collect());
            screen.channels = ["a", "b"].into_iter().map(|id| ChannelTile {
                id: id.into(), number: "1".into(), name: id.into(), logo: None,
            }).collect();
            screen.push(Page::Grid(tab), 0, 0);
            for (i, input) in [KeySource::Dpad, KeySource::Animated].into_iter().enumerate() {
                let now = 500 + i as u32 * 500;
                let key = screen.grid_list(tab).0[screen.grid_index].key.clone();
                assert!(matches!(screen.react_from(Key::Ok, input, now), Outcome::Setting(..)));
                let target = TilePressTarget::Grid(tab, tile_key(&key));
                assert!(screen.tile_press_scale(target, now + 42) < 1.0);
                assert_eq!(screen.tile_press_scale(target, now + 450), 1.0);
                assert_eq!(screen.tile_press_scale(TilePressTarget::Grid(tab, tile_key("other")), now), 1.0);
            }
        }
    }

    #[test]
    fn wallpaper_confirmation_bounces_on_select_and_deselect_not_on_setup_toast() {
        let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
        screen.push(Page::Wallpaper, 0, 0);
        screen.zone = Zone::Content;
        let key = screen.wp_list(0)[0].key.clone();
        let target = TilePressTarget::Wallpaper(tile_key(&key));
        for (i, input) in [KeySource::Dpad, KeySource::Animated].into_iter().enumerate() {
            let now = 500 + i as u32 * 500;
            assert!(matches!(screen.react_from(Key::Ok, input, now), Outcome::Setting(..)));
            assert!(screen.tile_press_scale(target, now + 42) < 1.0);
        }
        assert_eq!(screen.tile_press_scale(TilePressTarget::Wallpaper(tile_key("immich:setup")), 1500), 1.0);
    }

    #[test]
    fn physical_wallpaper_press_dips_before_confirmation_and_rebounds_from_the_held_pose() {
        let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
        screen.push(Page::Wallpaper, 0, 0);
        screen.zone = Zone::Content;
        let target = screen.selected_tile_press_target().unwrap();
        let config = screen.config.clone();
        assert!(screen.begin_tile_press(100));
        assert!(screen.tile_press_is_current());
        assert!(screen.tile_press_scale(target, 100) < 1.0);
        assert_eq!(screen.tile_press_scale(target, 600), crate::anim::TILE_DIP);
        assert_eq!(screen.config, config, "pressing down never confirms the tile");
        assert!(matches!(screen.react_from(Key::Ok, KeySource::Dpad, 610), Outcome::Setting(..)));
        assert_eq!(screen.tile_press_scale(target, 610), crate::anim::TILE_DIP);
        assert!(!screen.tile_press_is_current());
        assert_eq!(screen.tile_press_scale(target, 1000), 1.0);
    }

    #[test]
    fn physical_grid_press_cannot_retarget_after_focus_changes() {
        let apps = ["a", "b"].into_iter().map(|id| App {
            id: id.into(), title: id.into(), icon: Icon::Missing, color: None,
        }).collect();
        let mut screen = SettingsScreen::new(json!({"appIds":["a","b"]}), apps, 0);
        screen.push(Page::Grid(Tab::Apps), 0, 0);
        assert!(screen.begin_tile_press(100));
        screen.grid_index = 1;
        assert!(!screen.tile_press_is_current());
        assert!(screen.cancel_tile_press(190));
        assert_eq!(screen.config["appIds"], json!(["a","b"]));
    }

    #[test]
    fn remote_drag_uses_the_same_slot_insertion_and_dpad_handoff_in_every_grid() {
        with_all_settings_tile_grids(|tab, screen| {
            screen.config[SettingsScreen::order_key(tab)] = json!(["a", "b"]);
            screen.set_mode(tab, true, 100);
            screen.zone = Zone::Content;
            assert_eq!(screen.react(Key::Ok, 350), Outcome::Stay);
            let [x, y] = screen.grid_drag_centre(screen.held.as_ref().unwrap(), 360);
            let step = TILE_W + TILE_GAP;
            assert!(!screen.drag_reorder([x, y], 360));
            assert!(screen.drag_reorder([x + step * 0.5, y], 390));
            assert_eq!(screen.held.as_ref().unwrap().order, ["a", "b"]);
            assert!(screen.drag_reorder([x + step + 20.0, y], 420));
            assert_eq!(screen.held.as_ref().unwrap().order, ["b", "a"]);
            screen.react(Key::Left, 440);
            assert!(!screen.reorder_drag.active());
            assert_eq!(screen.held.as_ref().unwrap().order, ["a", "b"]);
            assert!(!screen.drag_reorder([1300.0, y], 460));
            assert!(!screen.drag_reorder([1310.0, y], 470));
            assert_eq!(screen.react(Key::Back, 500), Outcome::Stay);
            assert!(!screen.carrying_tile());
            assert_eq!(screen.saved_tab_order(tab), ["a", "b"]);
        });
    }

    #[test]
    fn reorder_grids_share_the_340_ms_tile_wobble_and_settle() {
        with_all_settings_tile_grids(|tab, screen| {
            screen.config[SettingsScreen::order_key(tab)] = json!(["a", "b"]);
            screen.set_mode(tab, true, 0);
            assert_eq!(screen.grid_tile_wobble("a", 50), TileWobble::default());
            screen.activate_grid(tab, 100);
            assert_eq!(screen.grid_tile_wobble("a", 100), TileWobble::default());
            let t = 100 + 340 + 85;
            let pose = screen.grid_tile_wobble("a", t);
            assert_eq!(pose, TileWobble::sample(85));
            assert_eq!(pose, screen.grid_tile_wobble("a", t + 340));
            assert_eq!(screen.grid_tile_wobble("b", t), TileWobble::default());
            screen.activate_grid(tab, t);
            assert_eq!(screen.grid_tile_wobble("a", t), pose);
            assert_eq!(screen.grid_tile_wobble("a", t + GRID_SWAY_STOP_MS), TileWobble::default());
            screen.reduce_motion = true;
            screen.activate_grid(tab, t + 500);
            assert_eq!(screen.grid_tile_wobble("a", t + 840), TileWobble::default());
        });
    }

    #[test]
    fn settings_reorder_keeps_a_displaced_tile_continuous_across_rows_and_back() {
        let ids = ["a","b","c","d","e","f","g","h","i","j","k","l"];
        let apps = ids.into_iter().map(|id| App {
            id: id.into(), title: id.into(), icon: Icon::Missing, color: None,
        }).collect();
        let mut screen = SettingsScreen::new(json!({"appIds": ids}), apps, 0);
        screen.push(Page::Grid(Tab::Apps), 0, 0);
        screen.set_mode(Tab::Apps, true, 0);
        screen.grid_index = 10;
        screen.activate_grid(Tab::Apps, 100);
        screen.move_held(Tab::Apps, 1, 200);
        assert_eq!(screen.grid_tile_pos(6, "f", 200), grid_cell_origin(5));
        let between = screen.grid_tile_pos(6, "f", 260);
        assert_ne!(between, grid_cell_origin(5));
        assert_ne!(between, grid_cell_origin(6));
        assert_eq!(screen.grid_tile_pos(11, "l", 260), grid_cell_origin(11));
        screen.react(Key::Back, 260);
        let reverse = screen.grid_tile_pos(5, "f", 260);
        assert!((reverse.0 - between.0).abs() < 0.002 && (reverse.1 - between.1).abs() < 0.002);
        assert_eq!(screen.grid_tile_pos(5, "f", 800), grid_cell_origin(5));
        assert_eq!(screen.grid_index, 10);
    }

    #[test]
    fn settings_app_reorder_and_cancel_keep_the_home_folder_slot() {
        let apps = ["a", "b"].into_iter().map(|id| App {
            id: id.into(), title: id.into(), icon: Icon::Missing, color: None,
        }).collect();
        let mut screen = SettingsScreen::new(json!({"appIds":["a","folder:Tools","b"]}), apps, 0);
        screen.push(Page::Grid(Tab::Apps), 0, 0);
        screen.set_mode(Tab::Apps, true, 0);
        screen.grid_index = 0;
        assert_eq!(screen.activate_grid(Tab::Apps, 0), Outcome::Stay);
        assert_eq!(screen.move_held(Tab::Apps, 50, 25), Outcome::Stay);
        assert_eq!(screen.held.as_ref().unwrap().order, ["b", "folder:Tools", "a"]);
        assert_eq!(screen.config["appIds"], json!(["a","folder:Tools","b"]));
        assert_eq!(screen.react(Key::Back, 100), Outcome::Stay);
        assert_eq!(screen.config["appIds"], json!(["a","folder:Tools","b"]));
        assert_eq!(screen.activate_grid(Tab::Apps, 120), Outcome::Stay);
        assert_eq!(screen.move_held(Tab::Apps, 50, 145), Outcome::Stay);
        assert_eq!(screen.activate_grid(Tab::Apps, 170), Outcome::Setting("appIds".into(), json!(["b","folder:Tools","a"])));
    }

    #[test]
    fn refreshing_installed_apps_keeps_the_same_focused_app_in_settings() {
        let list = |ids: &[&str]| ids.iter().map(|&id| App {
            id: id.into(), title: id.into(), icon: Icon::Missing, color: None,
        }).collect();
        let mut screen = SettingsScreen::new(json!({"appIds":["b","a"]}), list(&["a","b"]), 0);
        screen.push(Page::Grid(Tab::Apps), 0, 0);
        screen.grid_index = 1;
        screen.update_app_list(list(&["new","a","b"]), json!({"appIds":["b","a","new"]}), 25);
        assert_eq!(screen.grid_index, 2);
        let (items, chosen) = screen.grid_list(Tab::Apps);
        assert_eq!(items[screen.grid_index].key, "b");
        assert_eq!(chosen.iter().map(|item| item.key.as_str()).collect::<Vec<_>>(), ["b","a","new"]);
    }

    #[test]
    fn picked_up_tile_accepts_cursor_drop_but_not_cursor_retargeting() {
        let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
        screen.pointer_hits.add(PointerTarget::Grid(0), [0.0, 0.0, 80.0, 80.0], None);
        screen.pointer_hits.add(PointerTarget::Grid(1), [100.0, 0.0, 80.0, 80.0], None);
        assert_eq!(screen.pointer_hit(20.0, 20.0), Some(PointerTarget::Grid(0)));
        assert_eq!(screen.pointer_hit(120.0, 20.0), Some(PointerTarget::Grid(1)));
        assert!(screen.accepts_key(Key::Ok, KeySource::Animated));
        assert!(screen.accepts_key(Key::Down, KeySource::Animated));

        screen.held = Some(Held { index: 0, order: vec!["test".into()], key: "test".into(), since: 0 });
        assert_eq!(screen.pointer_hit(20.0, 20.0), Some(PointerTarget::Grid(0)));
        assert!(screen.pointer_hit(120.0, 20.0).is_none());
        assert!(!screen.point(120.0, 20.0, 0));
        assert_eq!(screen.grid_index, 0);
        assert!(screen.accepts_key(Key::Ok, KeySource::Animated));
        assert!(screen.accepts_key(Key::Ok, KeySource::Dpad));
        for key in [Key::Up, Key::Down, Key::Left, Key::Right] {
            assert!(!screen.accepts_key(key, KeySource::Animated));
            assert!(screen.accepts_key(key, KeySource::Dpad));
        }
        assert!(screen.accepts_key(Key::Back, KeySource::Dpad));
    }

    #[test]
    fn the_wheel_leaves_settings_choice_and_wallpaper_focus_unchanged() {
        let mut screen = SettingsScreen::new(json!({"brightnessOn": true}), Vec::new(), 0);
        screen.push(Page::Choice("brightness-day"), 2, 0);
        assert!(screen.wheel(1, 1));
        assert_eq!(screen.scroll.to_value(), ROW_STEP);
        assert_eq!(screen.focus(), 2);
        assert_eq!(screen.config["blDay"], Value::Null);
        screen.wheel(i32::MAX, 2);
        assert_eq!(screen.top().scroll_top, 21 - LIST_ROWS_IN_VIEW);
        assert!(!screen.wheel(1, 3));
        screen.pictures = (0..40).map(|id| Picture {
            id: id.to_string(), url: String::new(), title: format!("Picture {id}"), category: "Landscapes".into(),
        }).collect();
        screen.push(Page::Wallpaper, 0, 4);
        screen.zone = Zone::Content;
        screen.wp_index = 3;
        assert!(screen.wheel(1, 5));
        assert_eq!(screen.grid_scroll.to_value(), WP_ROW_STEP);
        assert_eq!((screen.wp_index, screen.zone), (3, Zone::Content));
        assert!(screen.wheel(-1, 6));
        assert_eq!(screen.grid_scroll.to_value(), 0.0);
    }

    #[test]
    fn settings_grid_wheel_moves_one_row_without_changing_focus_or_reordering() {
        let apps = (0..60).map(|id| App {
            id: format!("app.{id}"), title: format!("App {id:02}"), color: None, icon: Icon::Missing,
        }).collect();
        let mut screen = SettingsScreen::new(json!({}), apps, 0);
        screen.push(Page::Grid(Tab::Apps), 0, 0);
        screen.grid_index = 1;
        assert!(screen.wheel(1, 1));
        assert_eq!(screen.grid_scroll.to_value(), GRID_STEP);
        assert_eq!(screen.grid_index, 1);
        assert_eq!(screen.zone, Zone::Content);
        assert!(screen.wheel(-1, 2));
        assert_eq!(screen.grid_scroll.to_value(), 0.0);
        screen.held = Some(Held { index: 1, order: Vec::new(), key: "test".into(), since: 0 });
        assert!(!screen.wheel(1, 3));
        assert_eq!(screen.held.as_ref().unwrap().index, 1);
    }

    #[test]
    fn settings_header_button_crossfades_without_a_blank_frame() {
        assert_eq!(header_label_opacity(0.0), (1.0, 0.0));
        assert_eq!(header_label_opacity(0.5), (0.5, 0.5));
        assert_eq!(header_label_opacity(1.0), (0.0, 1.0));
        for i in 1..10 {
            let (old, new) = header_label_opacity(i as f32 / 10.0);
            assert!(old > 0.0 && new > 0.0 && (old + new - 1.0).abs() < 0.001);
        }
    }

    #[test]
    fn private_settings_headers_match_the_last_column_and_keep_the_button_centre() {
        let [x, y, w, h] = grid_header_control();
        let (tx, ty) = grid_cell_origin(GRID_COLUMNS - 1);
        let (tile_x, _, tile_w, _) = grid_tile_box(tx, ty, 0.0, 1.0);
        assert_eq!((x, w), (tile_x, tile_w));
        assert_eq!(x + w, DESIGN_W - ROWS_EDGE - GRID_INSET);
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        let [left, top, wide, tall] = PressShape::Bar.focus_rect(cx, cy, w, h, 1.0);
        assert!((left + wide / 2.0 - cx).abs() < 0.001);
        assert!((top + tall / 2.0 - cy).abs() < 0.001);

        let [wx, _, ww, wh] = wallpaper_header_control();
        let (last_card_x, _, last_card_w, _) = wallpaper_tile_box(wallpaper_cell_x(WP_COLUMNS - 1), WP_GRID_TOP, 0.0, 1.0);
        assert_eq!((wx, ww, wh), (last_card_x, last_card_w, h));
        assert_eq!(wallpaper_header_segments(2), [(wx, ww / 2.0), (wx + ww / 2.0, ww / 2.0)]);
        assert_eq!(wallpaper_header_segments(1), [(wx, ww)]);
        assert!(wallpaper_header_segments(0).is_empty());
    }

    #[test]
    fn wallpaper_header_leaves_three_full_rows_with_titles_and_no_fourth_preview() {
        let window = TileFadeWindow::wallpaper();
        let title_end = WP_GRID_TOP + 2.0 * WP_ROW_STEP + WP_ROW_END;
        assert!(title_end < window.core[1] && window.paint_edges()[1] < DESIGN_H);
        assert_eq!(wallpaper_row_alpha(WP_NEXT_TOP), 0.0);
        assert_eq!(wallpaper_visible_indices(0.0, 24), 0..3 * WP_COLUMNS);
    }

    #[test]
    fn header_shadow_uses_the_settings_row_profile_and_fades_with_focus() {
        assert_eq!(settings_focus_shadow(1.0), FOCUS_SHADOW);
        assert_eq!(settings_focus_shadow(0.5), [8.0, 36.0, 0.09]);
        assert_eq!(settings_focus_shadow(-0.1)[2], 0.0);
        assert_eq!(settings_focus_shadow(1.1), FOCUS_SHADOW);
    }

    #[test]
    fn wallpaper_uses_the_grid_top_cut_and_leaves_focused_artwork_opaque() {
        let window = TileFadeWindow::wallpaper();
        let [outer_top, outer_bottom] = window.paint_edges();
        let grid_cut = TileFadeWindow::settings_grid().paint_edges()[0];
        assert!((outer_top - grid_cut).abs() < 0.001);
        assert!((outer_top - (HEAD_BOTTOM + 22.0 * 1.2 + 4.0)).abs() < 0.001);
        let [_, header_y, _, header_h] = wallpaper_header_control();
        assert!(outer_top > header_y + header_h);
        assert!(outer_top < window.core[0] && window.core[1] < outer_bottom);
        assert!(outer_bottom < DESIGN_H);
        for age in 0..=crate::anim::TILE_RELEASE_MS {
            let press = crate::anim::tile_release_scale(crate::anim::TILE_DIP, age);
            let wp = TileFadeWindow::wallpaper();
            let (_, y, _, h) = wallpaper_tile_box(0.0, WP_GRID_TOP, 1.0, press);
            assert_eq!(wp.depth, 40.0);
            assert!(y > wp.core[0] - wallpaper_top_bias(WP_GRID_TOP));
            assert!(y + 2.0 * WP_ROW_STEP + h < wp.core[1]);
            let grid = TileFadeWindow::settings_grid();
            let (_, y, _, _) = grid_tile_box(0.0, CONTENT_TOP + GRID_PAD, 1.0, press);
            assert!(y > grid.core[0] - settings_grid_top_bias(CONTENT_TOP + GRID_PAD));
        }
    }

    #[test]
    fn settings_grid_and_wallpaper_keep_the_same_cuts_at_every_scroll_stop() {
        let grid = TileFadeWindow::settings_grid();
        let wallpaper = TileFadeWindow::wallpaper();
        for window in [grid, wallpaper] {
            assert_eq!(window.depth, 40.0);
            assert!((window.paint_edges()[0] - TILE_GRID_FADE_TOP).abs() < 0.001);
            assert!((window.paint_edges()[1] - window.core[1] - 40.0).abs() < 0.001);
        }
        assert_eq!(grid.core, [TILE_GRID_FADE_CORE, GRID_VIEW[1]]);
        assert_eq!(wallpaper.core, [TILE_GRID_FADE_CORE, WP_GRID_TOP + WP_VIEW_H]);
    }

    #[test]
    fn last_wallpaper_row_keeps_the_original_scroll_stop() {
        let n = 6;
        let previous = (n - 1) as f32 * WP_ROW_STEP + WP_ROW_END - WP_VIEW_H;
        let target = grid_offset(n * WP_COLUMNS, n * WP_COLUMNS - 1, previous,
            (WP_COLUMNS, WP_ROW_STEP, WP_ROW_STEP - WP_ROW_END, WP_VIEW_H, 0.0));
        assert!((target - previous).abs() < 0.001);
    }

    #[test]
    fn focused_settings_faces_and_labels_fit_at_both_scroll_ends() {
        let (_, y) = grid_cell_origin(0);
        let label_h = TILE_H + 22.0 + 18.0 * 2.4;
        let press_peak = (0..=crate::anim::TILE_RELEASE_MS)
            .map(|age| crate::anim::tile_release_scale(crate::anim::TILE_DIP, age))
            .fold(1.0_f32, f32::max);
        let grid = TileFadeWindow::settings_grid();
        let wp = TileFadeWindow::wallpaper();
        for n in [1, 2, 3, 4, 8, 18] {
            let last_grid_y = y + (n - 1) as f32 * GRID_STEP
                - (n as f32 * GRID_STEP - GRID_GAP - GRID_VIEW_H).max(0.0);
            let last_wp_offset = grid_offset(n * WP_COLUMNS, n * WP_COLUMNS - 1, 0.0,
                (WP_COLUMNS, WP_ROW_STEP, WP_ROW_STEP - WP_ROW_END, WP_VIEW_H, 0.0));
            let last_wp_y = WP_GRID_TOP + (n - 1) as f32 * WP_ROW_STEP - last_wp_offset;
            let (_, first_grid_edge, grid_w, _) = grid_tile_box(0.0, y, 1.10, press_peak);
            let (_, last_grid_edge, _, grid_h) = grid_tile_box(0.0, last_grid_y, 1.10, press_peak);
            let wobble = grid_w * 0.5 * 1.6_f32.to_radians().sin() + grid_h * 0.0074;
            assert!(first_grid_edge - wobble > grid.core[0] - settings_grid_top_bias(y));
            assert!((last_grid_edge + grid_h + wobble).max(last_grid_y + label_h) < grid.core[1]);

            let (_, first_wp_edge, _, _) = wallpaper_tile_box(0.0, WP_GRID_TOP, 1.0, press_peak);
            let (_, last_wp_edge, _, wp_h) = wallpaper_tile_box(0.0, last_wp_y, 1.0, press_peak);
            assert!(first_wp_edge > wp.core[0] - wallpaper_top_bias(WP_GRID_TOP));
            assert!(last_wp_edge + wp_h < wp.core[1]);
            // The final title box may meet, but must not cross, the opaque boundary.
            assert!(last_wp_y + WP_ROW_END <= wp.core[1] + 0.001);
        }

        let (_, lift) = PressShape::Bar.focus_axes(ROW_W, ROW_H, 1.10);
        let (_, press) = PressShape::Bar.axes(-0.015);
        let over = ROW_H * (lift * press - 1.0) / 2.0;
        assert!(TRACK_TOP > over + 1.0);
        assert!(TRACK_TOP + (LIST_ROWS_IN_VIEW - 1) as f32 * ROW_STEP + ROW_H + over + 1.0 < VIEW_H);
    }

    #[test]
    fn shared_old_wallpaper_cut_keeps_the_seated_tile_clear_at_peak_focus() {
        let window = TileFadeWindow::settings_grid();
        let [edge, _] = window.paint_edges();
        assert!((edge - 204.4).abs() < 0.01);
        assert_eq!(window.depth, 40.0);
        assert_eq!(settings_grid_top_bias(edge), 0.0, "a crossing row keeps the full fade");
        let (_, y) = grid_cell_origin(0);
        let solid_from = window.core[0] - settings_grid_top_bias(y);
        assert!((solid_from - GRID_SEATED_TOP).abs() < 0.001);
        let press = crate::anim::tile_release_scale(crate::anim::TILE_DIP, 175);
        let (_, painted_top, painted_width, _) = grid_tile_box(0.0, y, 1.10, press);
        let swivel_pad = 0.5 * painted_width * 1.5_f32.to_radians().sin();
        assert!(painted_top - swivel_pad > solid_from);
        assert_eq!(window.slot_opacity(y, TILE_H), 1.0);
    }

    #[test]
    fn a_settings_grid_tile_leaves_with_its_slot_even_if_focus_zoom_still_intersects_the_fade() {
        let window = TileFadeWindow::settings_grid();
        let [top, _] = window.paint_edges();
        let above = top - TILE_H;
        let below = window.core[1];
        let (_, focused_top, _, focused_height) = grid_tile_box(0.0, above, 1.0, 1.0);
        assert!(focused_top + focused_height > top);
        assert!(grid_tile_box(0.0, below, 1.0, 1.0).1 < below);

        // Fade the whole slot on either side, not just the strip of artwork in the mask.
        for (upper, lower, expected) in [
            (above - 1.0, below + 1.0, 0.0),
            (above, below, 0.0),
            (above + window.depth / 2.0, below - window.depth / 2.0, 0.5),
            (above + window.depth, below - window.depth, 1.0),
        ] {
            assert_eq!(window.slot_opacity(upper, TILE_H), expected);
            assert_eq!(window.slot_opacity(lower, TILE_H), expected);
        }
    }

    #[test]
    fn wallpaper_rows_are_painted_in_both_fade_bands_without_showing_a_fourth_at_rest() {
        let len = 6 * WP_COLUMNS;
        let entering_offset = 18.0;
        let (_, next_y, _, _) = wallpaper_tile_box(0.0, WP_GRID_TOP + 3.0 * WP_ROW_STEP - entering_offset, 0.0, 1.0);
        let bottom = TileFadeWindow::wallpaper();
        assert!(next_y > bottom.core[1] && next_y < bottom.paint_edges()[1]);
        assert!(wallpaper_visible_indices(entering_offset, len).contains(&(3 * WP_COLUMNS)));
        assert!((0.0..1.0).contains(&wallpaper_row_alpha(next_y)));

        let leaving_offset = WP_ROW_END + 19.0;
        let prev_title_end = WP_GRID_TOP + WP_ROW_END - leaving_offset;
        let top = TileFadeWindow::wallpaper();
        assert!(prev_title_end < top.core[0] && prev_title_end > top.paint_edges()[0]);
        assert!(wallpaper_visible_indices(leaving_offset, len).contains(&0));
        assert!(!wallpaper_visible_indices(WP_ROW_STEP - WP_VIEW_PAD + 0.001, len).contains(&0));
        let near_previous = WP_GRID_TOP - WP_ROW_STEP + WP_VIEW_PAD;
        assert!(wallpaper_row_alpha(near_previous) < 0.001);
        assert_eq!(wallpaper_top_bias(TILE_GRID_FADE_TOP), 0.0);

        let grid = TileFadeWindow::settings_grid();
        let (_, fourth_y) = grid_cell_origin(3 * GRID_COLUMNS);
        assert_eq!(grid.slot_opacity(fourth_y, TILE_H), 0.0);
    }

    #[test]
    fn hovering_the_third_wallpaper_row_keeps_the_first_row_painted() {
        let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
        screen.push(Page::Wallpaper, 0, 0);
        let third_row = 2 * WP_COLUMNS;
        screen.pointer_hits.add(PointerTarget::Wallpaper(third_row), [100.0, 810.0, WP_THUMB_W, 80.0], None);
        let before = wallpaper_visible_indices(screen.grid_scroll.at(0), 24);
        assert!(before.contains(&0) && before.contains(&third_row));
        assert!(screen.point(150.0, 825.0, 1));
        assert_eq!(screen.wp_index, third_row);
        assert_eq!(screen.grid_scroll.to_value(), 0.0);
        assert_eq!(wallpaper_visible_indices(screen.grid_scroll.at(1), 24), before);
    }

    #[test]
    fn sidebar_icon_fades_when_root_focus_changes_with_a_steady_container() {
        let mut s = SettingsScreen::new(json!({}), Vec::new(), 0);
        s.skip_enter();
        let glyph = s.list_page().unwrap().glyph;
        s.track_sidebar_icon(glyph, 1000);
        assert_eq!(s.sidebar_icon.as_ref().unwrap().visible(1000), (opts::GRID, 1.0));
        s.set_focus(1, 1010);
        let glyph = s.list_page().unwrap().glyph;
        assert_eq!(glyph, opts::INPUTS);
        s.track_sidebar_icon(glyph, 1010);
        assert_eq!(s.sidebar_icon.as_ref().unwrap().visible(1010), (opts::GRID, 1.0));
        assert!(s.moving(1050));
        assert_eq!(s.sidebar_icon.as_ref().unwrap().visible(1230), (opts::INPUTS, 1.0));
        for entering in [0.0, 0.25, 0.5, 0.75, 1.0] {
            assert_eq!(sidebar_plate_alpha(true, true, entering, 1.0 - entering), 1.0);
        }
        s.reduce_motion = true;
        s.track_sidebar_icon(opts::GEAR, 1231);
        assert_eq!(s.sidebar_icon.as_ref().unwrap().visible(1231), (opts::GEAR, 1.0));
    }

    #[test]
    fn description_changes_fade_in_place_and_keep_identical_text_steady() {
        let mut fade = DescriptionFade::steady("First");
        fade.retarget("First", 220.0, 0);
        assert!(!fade.progress.busy(0));
        fade.retarget("Second", 220.0, 10);
        assert_eq!(fade.visible(10), ("First", 1.0));
        let (text, alpha) = fade.visible(40);
        assert_eq!(text, "First");
        assert!(alpha > 0.0 && alpha < 1.0);
        fade.retarget("Third", 220.0, 40);
        assert_eq!(fade.visible(40), ("First", alpha));
        let (text, alpha) = fade.visible(125);
        assert_eq!(text, "Third");
        assert!(alpha > 0.0 && alpha < 1.0);
        assert_eq!(fade.visible(230), ("Third", 1.0));
        fade.retarget("", 220.0, 250);
        assert_eq!(fade.visible(470), ("", 1.0));
    }

    #[test]
    fn description_reverses_without_an_opacity_jump_and_honors_reduce_motion() {
        let mut fade = DescriptionFade::steady("First");
        fade.retarget("Second", 220.0, 0);
        let alpha = fade.visible(20).1;
        fade.retarget("First", 220.0, 20);
        assert_eq!(fade.visible(20), ("First", alpha));
        assert_eq!(fade.visible(130), ("First", 1.0));
        fade.retarget("Second", 220.0, 150);
        let alpha = fade.visible(275).1;
        assert_eq!(fade.visible(275).0, "Second");
        fade.retarget("Third", 220.0, 275);
        assert_eq!(fade.visible(275), ("Second", alpha));
        fade.retarget("Fourth", 0.0, 285);
        assert_eq!(fade.visible(285), ("Fourth", 1.0));
        assert!(!fade.progress.busy(285));
    }

    #[test]
    fn source_icon_downsampling_preserves_thin_stroke_coverage_and_straight_colour() {
        let source = Decoded { w: 2, h: 2, rgba: vec![
            80, 100, 120, 255, 255, 1, 1, 0,
            255, 1, 1, 0, 255, 1, 1, 0,
        ] };
        let small = padded_glyph(&source, 1, 1.0, 2.0);
        assert_eq!((small.w, small.h), (1, 1));
        assert_eq!(small.rgba, [160, 200, 240, 64]);
    }

    #[test]
    fn descriptions_fit_below_the_fixed_settings_icon() {
        assert_eq!(description_line_height(0), DESCRIPTION_LINE);
        assert_eq!(description_line_height(1), DESCRIPTION_LINE);
        assert_eq!(description_line_height(4), DESCRIPTION_LINE);
        assert!(description_line_height(12) < DESCRIPTION_LINE);
        assert!((DESCRIPTION_TOP + 12.0 * description_line_height(12) - DESCRIPTION_BOTTOM).abs() < 0.01);
    }

    #[test]
    fn a_long_list_scrolls_only_when_focus_reaches_the_edges() {
        let near_bottom = LIST_ROWS_IN_VIEW - 1;
        assert_eq!(row_window(30, 0, 0, 1), 0);
        assert_eq!(row_window(30, near_bottom - 1, 0, 1), 0);
        assert_eq!(row_window(30, near_bottom, 0, 1), 1);
        assert_eq!(row_window(30, near_bottom + 1, 1, 1), 2);
        assert_eq!(row_window(30, 5, 2, 1), 2);
        assert_eq!(row_window(30, 3, 2, 1), 2);
        assert_eq!(row_window(30, 2, 2, 1), 1);
        assert_eq!(row_window(30, 29, 1, 1), 30 - LIST_ROWS_IN_VIEW);
        assert_eq!(row_window(5, 4, 0, 1), 0);
        assert_eq!(row_window(30, 2, 2, 0), 2); // Back preserves the parent's viewport.
    }

    #[test]
    fn settings_grid_focus_scales_in_place_and_pickup_still_rises() {
        let (left, top) = (GRID_LEFT, CONTENT_TOP + GRID_PAD);
        let (cx, cy) = (left + TILE_W / 2.0, top + TILE_H / 2.0);
        for focus in [0.0, 0.5, 1.0, 1.10] {
            let (x, y, w, h) = grid_tile_box(left, top, focus, 1.0);
            assert!((x + w / 2.0 - cx).abs() < 0.001);
            assert!((y + h / 2.0 - cy).abs() < 0.001);
            assert!(y + h < top + TILE_H + 22.0, "the zoom stays clear of the label area");
        }
        let (x, y, w, h) = grid_tile_box(left, top, 1.0, 1.0);
        assert!((x + w / 2.0 - cx).abs() < 0.001);
        assert!((y + h / 2.0 - cy).abs() < 0.001);
        assert!((h - TILE_H * APP_TILE_FOCUS_SCALE).abs() < 0.001);
    }

    #[test]
    fn wallpaper_tiles_zoom_in_place_and_leave_room_before_the_title() {
        let (left, top) = (GRID_LEFT, CONTENT_TOP);
        for focus in [0.0, 0.5, 1.0] {
            let (x, y, w, h) = wallpaper_tile_box(left, top, focus, 1.0);
            assert!((x + w / 2.0 - (left + WP_THUMB_W / 2.0)).abs() < 0.001);
            assert!((y + h / 2.0 - (top + WP_THUMB_H / 2.0)).abs() < 0.001);
            assert!(top + WP_THUMB_H + WP_TITLE_GAP - (y + h) > 3.0);
        }
    }

    #[test]
    fn settings_grids_stay_still_for_visible_rows_and_shift_just_enough_for_more() {
        let apps = (GRID_COLUMNS, GRID_STEP, GRID_GAP, GRID_VIEW_H, 0.0);
        assert_eq!(grid_offset(12, 11, 0.0, apps), 0.0);
        assert_eq!(grid_offset(60, 11, 0.0, apps), 0.0); // Middle of the viewport.
        assert_eq!(grid_offset(60, 17, 0.0, apps), 0.0);
        let lower = grid_offset(60, 18, 0.0, apps);
        assert_eq!(lower, 4.0 * GRID_STEP - GRID_GAP - GRID_VIEW_H);
        assert_eq!(grid_offset(60, 12, lower, apps), lower);
        assert_eq!(grid_offset(60, 0, lower, apps), 0.0);
        assert_eq!(grid_offset(60, 59, lower, apps), 10.0 * GRID_STEP - GRID_GAP - GRID_VIEW_H);

        let wallpaper = (WP_COLUMNS, WP_ROW_STEP, WP_ROW_STEP - WP_ROW_END, WP_VIEW_H, 0.0);
        assert_eq!(grid_offset(40, 7, 0.0, wallpaper), 0.0);
        assert_eq!(grid_offset(40, 8, 0.0, wallpaper), 0.0);
        assert!((grid_offset(40, 12, 0.0, wallpaper) - (3.0 * WP_ROW_STEP + WP_ROW_END - WP_VIEW_H)).abs() < 0.001);
    }

    #[test]
    fn dpad_stays_on_its_row_at_horizontal_edges_in_every_settings_grid() {
        let ids: Vec<_> = (0..8).map(|i| i.to_string()).collect();
        let apps = ids.iter().map(|id| App { id: id.clone(), title: id.clone(), icon: Icon::Missing, color: None }).collect();
        let mut screen = SettingsScreen::new(json!({"appIds":ids,"sourceIds":ids,"liveChannels":ids}), apps, 0);
        screen.live.lock().unwrap().inputs = Some(ids.iter().map(|id| tv::Input { app_id: id.clone(), label: id.clone(), icon: "tv.png".into() }).collect());
        screen.channels = ids.iter().map(|id| ChannelTile { id: id.clone(), number: id.clone(), name: id.clone(), logo: None }).collect();
        for tab in [Tab::Apps, Tab::Sources, Tab::Channels] {
            screen.push(Page::Grid(tab), 0, 0);
            for (at, key, after) in [(5, Key::Right, 5), (6, Key::Left, 6), (7, Key::Right, 7), (5, Key::Down, 7), (6, Key::Up, 0)] {
                screen.grid_index = at;
                screen.react(key, 0);
                assert_eq!(screen.grid_index, after, "{tab:?} {key:?}");
            }
            screen.set_mode(tab, true, 0);
            for (at, key) in [(5, Key::Right), (6, Key::Left)] {
                screen.grid_index = at;
                screen.react(Key::Ok, 10);
                assert_eq!(screen.held.as_ref().map(|h| h.index), Some(at), "{tab:?}");
                assert!(matches!(screen.react(key, 20), Outcome::Stay));
                assert_eq!(screen.held.as_ref().map(|h| h.index), Some(at), "{tab:?}");
                screen.react(Key::Ok, 30);
            }
            screen.pop(40);
        }

        screen.pictures = (0..5).map(|id| Picture {
            id: id.to_string(), url: String::new(), title: format!("Picture {id}"), category: "Landscapes".into(),
        }).collect();
        screen.push(Page::Wallpaper, 0, 50);
        screen.zone = Zone::Content;
        screen.wp_index = WP_COLUMNS - 1;
        screen.react(Key::Right, 60);
        assert_eq!(screen.wp_index, WP_COLUMNS - 1);
        screen.wp_index = WP_COLUMNS;
        screen.react(Key::Left, 70);
        assert_eq!(screen.wp_index, WP_COLUMNS);
    }

    #[test]
    fn four_settings_rows_return_to_the_top_with_one_wheel_step_from_the_end() {
        for tab in [Tab::Apps, Tab::Sources, Tab::Channels] {
            let apps = (0..24).map(|id| App {
                id: id.to_string(), title: id.to_string(), icon: Icon::Missing, color: None,
            }).collect();
            let mut screen = SettingsScreen::new(json!({}), apps, 0);
            screen.live.lock().unwrap().inputs = Some((0..24).map(|id| tv::Input {
                app_id: id.to_string(), label: id.to_string(), icon: "tv.png".into(),
            }).collect());
            screen.channels = (0..24).map(|id| ChannelTile {
                id: id.to_string(), number: id.to_string(), name: id.to_string(), logo: None,
            }).collect();
            screen.push(Page::Grid(tab), 0, 0);
            assert!(screen.wheel(1, 400));
            let end = screen.grid_scroll.to_value();
            assert!((end - (4.0 * GRID_STEP - GRID_GAP - GRID_VIEW_H)).abs() < 0.001);
            assert!(!screen.wheel(1, 700), "{tab:?} should not creep at the end");
            assert!(screen.wheel(-1, 1000));
            assert_eq!(screen.grid_scroll.to_value(), 0.0);
            assert!(GRID_PAD + 3.0 * GRID_STEP >= GRID_VIEW_H + 2.0 * GRID_PAD);
        }
    }

    #[test]
    fn where_names_the_focused_row_by_its_part_and_label_on_each_page() {
        let mut screen = SettingsScreen::new(json!({}), Vec::new(), 0);
        let at = |screen: &mut SettingsScreen| {
            let w = screen.where_now();
            (w["page"].as_str().unwrap_or("").to_string(), w["focused"][0]["part"].as_str().unwrap_or("").to_string(), w["focused"][0]["label"].as_str().unwrap_or("").to_string())
        };
        assert_eq!(at(&mut screen), ("settings".into(), "slist__row--focused".into(), "Apps".into()));
        for key in [Key::Down, Key::Down, Key::Down, Key::Ok] {
            screen.react(key, 0);
        }
        assert_eq!(at(&mut screen), ("Wallpaper".into(), "slist__row--focused".into(), "Wallpaper type".into()));
        screen.react(Key::Back, 0);
        screen.react(Key::Up, 0);
        screen.react(Key::Up, 0);
        screen.react(Key::Up, 0);
        screen.react(Key::Ok, 0);
        assert_eq!(at(&mut screen).0, "apps");
        assert_eq!(at(&mut screen).1, "tile--focused");
    }

}
