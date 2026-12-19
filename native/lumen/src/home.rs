use crate::liquid::{focus_row, FocusSet, PressShape};
use crate::anim::{tile_release_scale, Anim, ButtonPress, InkFade, InkFades, INK_FADE_MS, Spring, TileTap, TileWobble, WOBBLE_IN_MS as REORDER_IN_MS, EASE, EASE_OUT, EASE_SCROLL, EASE_VEIL, TILE_DIP, TILE_RELEASE_MS};
use crate::tile_motion::{set_tile_lift, Axis, TileMotion, APP_TILE_FOCUS_SCALE as LIFT_APP};
use crate::apps::{background_of, tile_backdrop, vertical_icon_gradient, VerticalGradient};
use crate::folder::{Box2, FolderMotion};
use crate::draw::{decoded, Decoded, Draw, Glass, GlassScene, Plate, Shape, Style, FOCUS_FACE_GRAY};
use crate::ffi::*;
use crate::gfx::{Tex, DESIGN_H, DESIGN_W};
use crate::livetv::{self, Programme};
use crate::settings::Forecast;
use crate::text::Shadow;
use crate::weather::{self, Weather};
use serde_json::{json, Value};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

pub const COLS: usize = 6;
const PLATE_MARGIN: f32 = 70.0;
const TILE_MARGIN: f32 = 28.0;
const TILE_W: f32 = 240.0;
const TILE_H: f32 = 144.0;
const TILE_GAP: f32 = 46.0;
const TILE_RADIUS: f32 = 34.0;
const ROWS_EDGE: f32 = 125.0;
const BAR_TILES_TOP: f32 = BAR_TOP + (BAR_H - TILE_H) / 2.0;
const FIRST_GRID_TOP: f32 = 1060.0;
const GRID_ROW_STEP: f32 = 257.0;
const GRID_TOP: f32 = 76.0;
const LIVE_BOTTOM: f32 = 780.0;
const GRID_START_SHIFT: f32 = BAR_TILES_TOP - GRID_TOP;
const GRID_TOP_ROOM: f32 = 28.0;
const GRID_BOTTOM_ROOM: f32 = 30.0;
const BAR_X: f32 = 85.0;
const BAR_ABOVE_TILES: f32 = 40.0;
const BAR_W: f32 = 1750.0;
// Original Dock bounds. Place the resting tile using the glass midpoint
// so focus zoom can grow evenly without changing the Dock size.
const BAR_TOP: f32 = 806.0;
const BAR_H: f32 = 224.0;
const BAR_RADIUS: f32 = 74.0;
const BAR_SHINE_HALF_WIDTH: f32 = 130.0;
// Only the outside edge of the left/right slot moves. Balanced gaps need
// the difference between horizontal and vertical growth, not the full zoom.
const BAR_END_TRAVEL: f32 = (TILE_W - TILE_H) / 2.0 * (LIFT_APP - 1.0);
const BAR_END_CORNER_DELTA: f32 = (TILE_H / 2.0 - TILE_RADIUS) * (LIFT_APP - 1.0);
// Includes the bezel, shadow, and the 200 px diagonal end sheen.
const BAR_REPAINT_END: f32 = PLATE_MARGIN + 320.0;
const GRID_DROP: f32 = 40.0;
const LIFT_SECONDARY: f32 = 1.14;
const REORDER_OUT_MS: u32 = 170;
#[cfg(test)]
#[cfg(test)]
use crate::anim::WOBBLE_PERIOD_MS;
const FREE_TILT_RETURN_MS: f32 = 160.0;
const POINTER_RETURN_SHRINK_LEFT: f32 = 0.40;
const TILT_ENTER_MS: f32 = 100.0;
const SHADOW_REST: [f32; 3] = [8.0, 16.0, 0.30];
const SHADOW_BAR: [f32; 3] = [12.0, 22.0, 0.38];
const SHADOW_GRID: [f32; 3] = [26.0, 40.0, 0.46];
const VEIL_TINT: f32 = 0.26;
const DOCK_EXTRA_TINT: f32 = 0.12;
const WALLPAPER_FADE_MS: f32 = 450.0;
const TILE_WITHOUT_COLOUR: [f32; 3] = [0.16, 0.17, 0.22];
const INK_ON_PHOTO: [f32; 3] = [0.933, 0.933, 0.933];
const WHITE: [f32; 3] = [1.0, 1.0, 1.0];
const TIME_LEFT: f32 = ROWS_EDGE - 6.0;
const TIME_BASELINE: f32 = 132.0;
const PERIOD_GAP: f32 = 7.0;
const SLEEP_MS: f32 = 800.0;
const WAKE_MS: f32 = 600.0;
const SLEEP_CURVE: [f32; 4] = [0.45, 0.0, 0.2, 1.0];
const SLEEP_DROP: f32 = DESIGN_H + 80.0 - BAR_TOP;
const DATE_BASELINE: f32 = 175.0;
const WEATHER_BASELINE: f32 = 211.0;
const WEATHER_ICON_TOP: f32 = 185.0;
const MONOGRAM_PX: i32 = 92;
const GRID_LABEL_BELOW: f32 = 191.5;
const GRID_LABEL_RISE: f32 = 4.5;
pub const PILL: f32 = 58.0;
const PILL_GAP: f32 = 16.0;
const PILL_TOP: f32 = 64.0;
const SHORTCUT_BUTTON: f32 = 68.0;
// Match PlxNative's profile chip (k = 300, critical damping). Spring
// expresses its natural period in milliseconds, not its settle time.
const SHORTCUT_SPRING_PERIOD_MS: f32 = 362.76;
pub const CC_LANDING_Y: f32 = 160.0;
const PILL_LABEL_BASELINE: f32 = 166.0;
const NOTIFICATION_BADGE: Style = Style { px: 14, weight: "700", spacing_em: 0.0, feature: "", ink: WHITE, shadows: &[] };
const PILLS_RIGHT: f32 = DESIGN_W - ROWS_EDGE - PILL_GAP;
const CAPTION_RIGHT: f32 = 1779.0;
const CAPTION_TITLE_BASELINE: f32 = 770.0;
const CAPTION_CREDIT_BASELINE: f32 = 745.0;
const CAST_BOTTOM: f32 = 775.0;
const CAST_COL: f32 = 72.0;
const CAST_GAP: f32 = 6.0;
const CAST_ICON: f32 = 30.0;
const CAST_HOURS: usize = 6;
const RAIN_LIKELY: i32 = 50;
const MENU_W: f32 = 400.0;
const MENU_OPEN_MS: u32 = 180;
const MENU_DIM_ALPHA: f32 = 0.30;
const MENU_ITEM_H: f32 = 58.0;
const MENU_ITEM_STEP: f32 = 58.0;
const MENU_PAD: f32 = 14.0;
const MENU_FADE: f32 = 14.0;
const MENU_SCROLL_PAD: f32 = 20.0;
const MENU_VISIBLE_ROWS: usize = 8;
// Fixed optical spacing: focus grows about centre, so only half the
// width growth consumes the ordinary tile-to-tile gap.
const MENU_GAP_HOME: f32 = TILE_GAP - TILE_W * (LIFT_APP - 1.0) / 2.0;
const MENU_GAP_FOLDER: f32 = MENU_GAP_HOME;
const MENU_EDGE_X: f32 = 96.0;
const MENU_EDGE_Y: f32 = 64.0;
const FOLDER_PANEL_W: f32 = 1216.0;
const FOLDER_PANEL_TOP: f32 = 144.0;
const FOLDER_PANEL_H: f32 = 774.0;
const FOLDER_TILE_W: f32 = TILE_W;
const FOLDER_TILE_H: f32 = TILE_H;
const FOLDER_TILE_GAP: f32 = 160.0;
const FOLDER_COLUMNS: usize = 3;
const FOLDER_ROWS_IN_VIEW: usize = 3;
const FOLDER_PAGE_LEN: usize = FOLDER_COLUMNS * FOLDER_ROWS_IN_VIEW;
const FOLDER_ROW_STEP: f32 = 244.0;
const FOLDER_HEADER_H: f32 = 52.0;
const FOLDER_TITLE_CY: f32 = 71.0;
const FOLDER_TITLE_H: f32 = 96.0;
pub const DOCK_DROP_MS: f32 = 350.0;
pub const HOLD_MS: u32 = 600;
pub const GUIDE_TILE: &str = "livetv:guide";
const CHANNEL_PREFIX: &str = "channel:";
const LIVE_TITLE_H: f32 = 65.0;
const LIVE_TITLE_ABOVE: f32 = 40.5;
const LIVE_BELOW: f32 = 150.0;
const LIVE_INFO_GAP: f32 = 36.0;
const LIVE_INFO_W: f32 = livetv::LIVE_INFO_W;
const GUIDE_GLYPH: &str = "M3.5 5.5h17v13h-17zM3.5 9.5h17M9 9.5v9";
const BAR_PLATE: Plate = Plate { h: 6.0, radius: 3.0, fill: [1.0, 1.0, 1.0, 0.22], rim: 0.0, shadow: [0.0; 3], ring: 0.0 };
const BAR_FILL: Plate = Plate { fill: [1.0, 1.0, 1.0, 1.0], ..BAR_PLATE };
const METER: Plate = Plate { h: 5.0, radius: 2.5, fill: [1.0, 1.0, 1.0, 0.3], rim: 0.0, shadow: [0.0; 3], ring: 0.0 };
const METER_FILL: Plate = Plate { fill: [1.0, 1.0, 1.0, 1.0], ..METER };

const TIME_SHADOW: [Shadow; 1] = [Shadow { drop: 4, blur: 24, strength: 0.28 }];
const STATUS_SHADOW: [Shadow; 2] = [Shadow { drop: 1, blur: 16, strength: 0.5 }, Shadow { drop: 0, blur: 2, strength: 0.22 }];
const LABEL_SHADOW: [Shadow; 2] = [Shadow { drop: 2, blur: 14, strength: 0.55 }, Shadow { drop: 0, blur: 2, strength: 0.25 }];
const TEXT_SHADOW: [Shadow; 1] = [Shadow { drop: 2, blur: 10, strength: 0.8 }];
// Preserve the previous visible shadow when removing the caption's 0.7 group opacity.
const CAPTION_SHADOW: [Shadow; 1] = [Shadow { drop: 2, blur: 14, strength: 0.6 * 0.7 }];
const GLASS_INK_SHADOW: [Shadow; 1] = [Shadow { drop: 1, blur: 8, strength: 0.35 }];
const ROW_TITLE_SHADOW: [Shadow; 1] = [Shadow { drop: 2, blur: 12, strength: 0.45 }];
const INFO_SHADOW: [Shadow; 1] = [Shadow { drop: 2, blur: 12, strength: 0.5 }];

const TIME: Style = Style { px: 80, weight: "600-clock", spacing_em: 0.0, feature: "case", ink: INK_ON_PHOTO, shadows: &TIME_SHADOW };
const TIME_TNUM: Style = Style { feature: "tnum", ..TIME };
const PERIOD: Style = Style { px: 22, weight: "400", spacing_em: -0.012, feature: "", ink: INK_ON_PHOTO, shadows: &TIME_SHADOW };
const DATE: Style = Style { px: 26, weight: "500", spacing_em: -0.012, feature: "", ink: INK_ON_PHOTO, shadows: &STATUS_SHADOW };
const WEATHER_LINE: Style = Style { px: 26, weight: "500", spacing_em: -0.005, feature: "", ink: INK_ON_PHOTO, shadows: &STATUS_SHADOW };
const TILE_LABEL: Style = Style { px: 18, weight: "600", spacing_em: -0.015, feature: "", ink: INK_ON_PHOTO, shadows: &LABEL_SHADOW };
const PILL_LABEL: Style = Style { px: 22, weight: "500", spacing_em: 0.0, feature: "", ink: INK_ON_PHOTO, shadows: &TEXT_SHADOW };
const CAST_TEMP: Style = Style { px: 26, weight: "600", spacing_em: -0.011, feature: "", ink: WHITE, shadows: &STATUS_SHADOW };
const CAST_TIME: Style = Style { px: 18, weight: "400", spacing_em: -0.011, feature: "", ink: WHITE, shadows: &STATUS_SHADOW };
const CAPTION_TITLE: Style = Style { px: 18, weight: "500", spacing_em: 0.01, feature: "", ink: WHITE, shadows: &CAPTION_SHADOW };
const CAPTION_CREDIT: Style = Style { px: 15, weight: "400", spacing_em: 0.0, feature: "", ink: [0.86, 0.86, 0.86], shadows: &CAPTION_SHADOW };
const MENU_NAME: Style = Style { px: 22, weight: "600", spacing_em: 0.0, feature: "", ink: WHITE, shadows: &GLASS_INK_SHADOW };
const MENU_WARN: Style = Style { ink: [1.0, 0.36, 0.40], ..MENU_NAME };
const MENU_FOCUSED: Style = Style { ink: [0.06, 0.06, 0.07], shadows: &[], ..MENU_NAME };
const MENU_WARN_FOCUSED: Style = Style { ink: [0.72, 0.05, 0.12], ..MENU_FOCUSED };
const FOLDER_TITLE: Style = Style { px: 44, weight: "700", spacing_em: -0.02, feature: "", ink: [0.06, 0.06, 0.07], shadows: &[] };
const TOAST: Style = Style { px: 26, weight: "500", spacing_em: 0.0, feature: "", ink: INK_ON_PHOTO, shadows: &TEXT_SHADOW };
const TOAST_ERROR: Style = Style { ink: [0.878, 0.337, 0.31], ..TOAST };
const ROW_TITLE: Style = Style { px: 26, weight: "600", spacing_em: -0.01, feature: "", ink: INK_ON_PHOTO, shadows: &ROW_TITLE_SHADOW };
const INFO_LINE: Style = Style { px: 22, weight: "500", spacing_em: 0.0, feature: "", ink: WHITE, shadows: &INFO_SHADOW };
const INFO_TITLE: Style = Style { px: 32, weight: "600", spacing_em: -0.015, feature: "", ink: WHITE, shadows: &INFO_SHADOW };

pub(crate) const CONTROL_CENTER_GLYPH: &str = "lumen:control-center";
pub(crate) const GEAR: &str = "M19.14 12.94c.04-.3.06-.61.06-.94 0-.32-.02-.64-.07-.94l2.03-1.58c.18-.14.23-.41.12-.61l-1.92-3.32c-.12-.22-.37-.29-.59-.22l-2.39.96c-.5-.38-1.03-.7-1.62-.94l-.36-2.54c-.04-.24-.24-.41-.48-.41h-3.84c-.24 0-.43.17-.47.41l-.36 2.54c-.59.24-1.13.57-1.62.94l-2.39-.96c-.22-.08-.47 0-.59.22L2.74 8.87c-.12.21-.08.47.12.61l2.03 1.58c-.05.3-.09.63-.09.94s.02.64.07.94l-2.03 1.58c-.18.14-.23.41-.12.61l1.92 3.32c.12.22.37.29.59.22l2.39-.96c.5.38 1.03.7 1.62.94l.36 2.54c.05.24.24.41.48.41h3.84c.24 0 .44-.17.47-.41l.36-2.54c.59-.24 1.13-.56 1.62-.94l2.39.96c.22.08.47 0 .59-.22l1.92-3.32c.12-.22.07-.47-.12-.61l-2.01-1.58zM12 15.6c-1.98 0-3.6-1.62-3.6-3.6s1.62-3.6 3.6-3.6 3.6 1.62 3.6 3.6-1.62 3.6-3.6 3.6z";
pub(crate) const INPUTS: &str = "M5 8.9h14a1.7 1.7 0 0 1 1.7 1.7v1.8l-3.4 3.4H6.7l-3.4-3.4v-1.8A1.7 1.7 0 0 1 5 8.9zM6.7 12h10.6";
const EDIT_HOME: &str = "M4 4h16q1 0 1 1v11q0 1-1 1H4q-1 0-1-1V5q0-1 1-1zM8 20h8";
const MENU_NEXT: &str = "m9 5 7 7-7 7";
const MINUS: &str = "M12 3.5a8.5 8.5 0 1 1 0 17 8.5 8.5 0 0 1 0-17zM8 12h8";
const FOLDER: &str = "M3.5 7.5a2 2 0 0 1 2-2h4l2 2.5h7a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z";
const OPEN_DOT: f32 = 10.0;
const BELL: &str = "M18 9a6 6 0 0 0-12 0v4c0 1.4-.8 2.8-2 4h16c-1.2-1.2-2-2.6-2-4zM10 20a2 2 0 0 0 4 0";
// Left to right; these indices also drive D-pad focus, the pointer and panel anchors.
pub(crate) const NOTIFICATIONS_BUTTON: usize = 0;
pub const CONTROLS_BUTTON: usize = 1;
pub(crate) const SETTINGS_BUTTON: usize = 2;
pub const TOP_ITEMS: [(&str, &str, &str); 3] = [
    ("notifications", "Notifications", BELL),
    ("controls", "Control Center", CONTROL_CENTER_GLYPH), ("settings", "Settings", GEAR),
];

#[derive(Clone, PartialEq, Debug)]
pub struct Shown {
    pub id: String,
    pub title: String,
    pub icon_file: Option<String>,
    pub glyph: Option<&'static str>,
    pub color: Option<[f32; 3]>,
    pub inside: Option<Vec<Shown>>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Ok,
    Back,
    Digit(usize),
}

impl Key {
    pub fn is_direction(self) -> bool {
        matches!(self, Self::Left | Self::Right | Self::Up | Self::Down)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum KeySource {
    Dpad,
    Animated,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Action {
    Open(String),
    Top(&'static str),
    Move(String, isize),
    FinishMove(bool),
    Remove(String),
    Uninstall(String),
    FolderAdd(String, String),
    NewFolder(String),
    RenameFolder(String),
    FolderOut(String),
    FolderOrder(String, Vec<String>),
    Guide,
    Channel(String),
}

#[derive(Clone, PartialEq, Debug)]
pub struct LiveShown {
    pub id: String,
    pub number: String,
    pub name: String,
    pub logo: Option<String>,
    pub now: Option<Programme>,
    pub next: Option<Programme>,
    pub loading: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum DockExit {
    Bar,
    Down,
    Up,
    Open,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Zone {
    Rows,
    Top,
    Menu,
    Folder,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum MenuItem {
    Edit,
    Rename,
    Uninstall,
    Remove,
    AddToFolder,
    NewFolder,
    Into(usize),
    TakeOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PointerRegion {
    Tile(usize),
    Lifted(usize),
    Dock(usize),
    Top(usize),
    TopReveal,
    Folder(usize),
    Menu(usize, MenuItem),
    Live(usize),
}

// The identity includes the item, not just the painted slot: replacing a tile
// during a pointer press must not turn its release into a click on another app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HomePointerTarget {
    region: PointerRegion,
    item: u64,
}

struct PointerArea {
    region: PointerRegion,
    rect: [f32; 4],
    radius: f32,
    tilt: Option<[f32; 4]>,
    turn: f32,
}

type PaintedHit = (HomePointerTarget, [f32; 4], [f32; 2]);

impl PointerArea {
    fn unproject(&self, x: f32, y: f32) -> Option<[f32; 2]> {
        if self.tilt.is_none() && self.turn == 0.0 {
            return Some([x, y]);
        }
        let [l, t, w, h] = self.rect;
        let (mx, my) = (l + w * 0.5, t + h * 0.5);
        let (mut x, mut y) = (x - mx, y - my);
        if let Some([cx, cy, sx, sy]) = self.tilt {
            // Invert the same perspective transform as TILE_FRAGMENT.
            let (zx, zy) = (-cx * sy / 900.0, sx / 900.0);
            let (a, b) = (cy + x * zx, x * zy);
            let (c, d) = (sx * sy + y * zx, cx + y * zy);
            let det = a * d - b * c;
            if det.abs() < 1e-6 {
                return None;
            }
            (x, y) = ((d * x - b * y) / det, (a * y - c * x) / det);
        }
        let (sn, cs) = self.turn.sin_cos();
        Some([mx + cs * x + sn * y, my - sn * x + cs * y])
    }

    fn hit(&self, x: f32, y: f32) -> Option<[f32; 2]> {
        let [x, y] = self.unproject(x, y)?;
        crate::pointer::within_rounded(x, y, self.rect, self.radius).then_some([x, y])
    }
}

const MENU_PAGE_X: f32 = MENU_W * 0.22;
const MENU_PAGE_OUT_MS: f32 = 140.0;
const MENU_PAGE_IN_MS: f32 = 220.0;
const MENU_PAGE_GATE: f32 = 0.10;
const MENU_PAGE_SETTLE_MS: u32 = 420;

#[derive(Clone, Copy, Default)]
struct MenuPagePose {
    dx: f32,
    alpha: f32,
}

struct MenuPageMotion {
    since: u32,
    from: [MenuPagePose; 2],
    from_height: f32,
    from_first: f32,
    to_height: f32,
    to_sub: bool,
}

impl MenuPageMotion {
    fn active(&self, now: u32) -> bool {
        now.wrapping_sub(self.since) < MENU_PAGE_SETTLE_MS
    }

    fn spring(now_ms: f32) -> f32 {
        if now_ms >= MENU_PAGE_SETTLE_MS as f32 { return 1.0; }
        let t = 300.0_f32.sqrt() * now_ms / 1000.0;
        1.0 - (1.0 + t) * (-t).exp()
    }

    fn height(&self, now: u32) -> f32 {
        self.from_height + (self.to_height - self.from_height)
            * Self::spring(now.wrapping_sub(self.since) as f32)
    }

    fn poses(&self, now: u32) -> [MenuPagePose; 2] {
        let age = now.wrapping_sub(self.since) as f32;
        let live = usize::from(self.to_sub);
        let old = self.from[1 - live];
        let gate = (old.alpha - MENU_PAGE_GATE).max(0.0) * MENU_PAGE_OUT_MS;
        let direction = if self.to_sub { 1.0 } else { -1.0 };
        let eased = Self::spring(age);
        std::array::from_fn(|j| {
            let from = self.from[j];
            if j == live {
                let alpha = (from.alpha + (age - gate).max(0.0) / MENU_PAGE_IN_MS).clamp(0.0, 1.0);
                MenuPagePose { dx: from.dx * (1.0 - eased), alpha }
            } else {
                MenuPagePose {
                    dx: from.dx + (-direction * MENU_PAGE_X - from.dx) * eased,
                    alpha: (from.alpha - age / MENU_PAGE_OUT_MS).max(0.0),
                }
            }
        })
    }
}

struct Menu {
    pointer_app: Option<String>,
    from_folder: bool,
    folders: bool,
    confirm: bool,
    index: usize,
    anchor: Option<[f32; 4]>,
    align_bottom: bool,
    first: usize,
    scroll: Anim,
    opened_at: Option<u32>,
    slide: Option<MenuPageMotion>,
    lift: FocusSet<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum LaunchTile {
    Home,
    Folder,
    Live,
}

impl LaunchTile {
    fn lifted_scale(self) -> f32 {
        match self { Self::Home | Self::Folder => LIFT_APP, Self::Live => LIFT_SECONDARY }
    }
}

const HOME_RETURN_MS: f32 = 180.0;

// Re-enter at the last painted press size, expressed as a starting focus lift.
struct LaunchTilePose {
    id: String,
    surface: LaunchTile,
    lift: f32,
}

impl LaunchTilePose {
    fn new(id: String, surface: LaunchTile, focus: f32, press: f32) -> Self {
        let extra = surface.lifted_scale() - 1.0;
        let lift = ((1.0 + extra * focus) * press - 1.0) / extra;
        Self { id, surface, lift }
    }
}

// A held press dips the tile. A completed tap or context hold releases
// from the current size using the same existing spring.
struct TilePress {
    id: String,
    began: u32,
    pop: Option<(u32, f32)>,
    launching: bool,
    painted: Cell<Option<(LaunchTile, f32, f32)>>,
}

impl TilePress {
    fn scale(&self, now: u32) -> f32 {
        if let Some((released, from)) = self.pop {
            return tile_release_scale(from, now.wrapping_sub(released));
        }
        let t = now.wrapping_sub(self.began) as f32 * (620.0f32).sqrt() / 1000.0;
        TILE_DIP + (0.984 - TILE_DIP) * (1.0 + t) * (-t).exp()
    }

    fn at_focus(&self, focus: f32, now: u32) -> f32 {
        1.0 + (self.scale(now) - 1.0) * focus.clamp(0.0, 1.0)
    }

    fn painted_scale(&self, surface: LaunchTile, selected: bool, focus: f32, now: u32) -> f32 {
        let scale = self.at_focus(focus, now);
        if selected && focus > 0.0 {
            self.painted.set(Some((surface, focus, scale)));
        }
        scale
    }

    fn handoff(self) -> Option<LaunchTilePose> {
        let (surface, focus, scale) = self.painted.get().filter(|_| self.launching)?;
        Some(LaunchTilePose::new(self.id, surface, focus, scale))
    }

    fn active(&self, now: u32) -> bool {
        self.pop.map_or_else(|| now.wrapping_sub(self.began) < 280, |(at, _)| now.wrapping_sub(at) < TILE_RELEASE_MS)
    }
}

struct Tile {
    app: Shown,
    bg: Option<[f32; 3]>,
    gradient: Option<VerticalGradient>,
    focus: Anim,
    motion: TileMotion,
}

struct LiveTile {
    shown: LiveShown,
    tile: Tile,
}

#[derive(Default)]
struct Move {
    active: bool,
    frames: u32,
    started: u32,
    last: u32,
    slowest: u32,
    gaps: Vec<u32>,
    draw_ms: f64,
    draw_worst: f64,
    name: &'static str,
}

#[derive(Default)]
struct FadingWallpaper {
    sharp: Tex,
    idle_sharp: Tex,
    glass: Tex,
    veil: Tex,
    settings_ambient: Tex,
}

impl FadingWallpaper {
    fn clear(&mut self, d: &Draw) {
        for texture in [&mut self.sharp, &mut self.idle_sharp, &mut self.glass, &mut self.veil, &mut self.settings_ambient] {
            d.gfx.free(texture);
            *texture = Tex::default();
        }
    }

    fn bytes(&self) -> usize {
        self.sharp.bytes() + self.idle_sharp.bytes() + self.glass.bytes() + self.veil.bytes() + self.settings_ambient.bytes()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TileHover {
    Navigation,
    OverTile,
    OutsideTile,
}

const KEY_TILT_ATTACK_MS: u32 = 85;
const KEY_TILT_REBOUND_MS: u32 = 125;
const KEY_FOCUS_HANDOFF_MS: u32 = KEY_TILT_ATTACK_MS + KEY_TILT_REBOUND_MS;
const DEPARTING_TILT_SETTLE_MS: u32 = 180;
const HOME_TILT_DEGREES: f32 = 10.0;
const HOME_TILT_ORBIT_RADIUS: f32 = 3.0;
const HOME_TILT_ORBIT_SWEEP: f32 = 1.22; // radians from centre to either end of the arc

fn tilt_from_sines(sx: f32, sy: f32) -> Option<[f32; 4]> {
    if sx.abs().max(sy.abs()) < 0.0001 { return None }
    Some([(1.0 - sx * sx).sqrt(), (1.0 - sy * sy).sqrt(), sx, sy])
}

// Keep the projected tile rotated about its own moving centre. With either
// axis alone, the centre traces an arc around a separate point, radius 3 px.
fn tile_travel_arc([_, _, sx, sy]: [f32; 4]) -> (f32, f32) {
    let limit = HOME_TILT_DEGREES.to_radians();
    let turn_x = (-sy.asin() / limit).clamp(-1.0, 1.0) * HOME_TILT_ORBIT_SWEEP;
    let turn_y = (sx.asin() / limit).clamp(-1.0, 1.0) * HOME_TILT_ORBIT_SWEEP;
    let (sin_x, cos_x) = turn_x.sin_cos();
    let (sin_y, cos_y) = turn_y.sin_cos();
    let x = sin_x + 1.0 - cos_y;
    let y = sin_y + 1.0 - cos_x;
    (x * HOME_TILT_ORBIT_RADIUS, y * HOME_TILT_ORBIT_RADIUS)
}

// Pitch and yaw encode offsets on the tile's normalized rectangle. Undo that
// aspect ratio for the screen direction; limit the distance radially instead
// of giving the two axes separate pixel budgets at diagonals.
fn tile_hover_orbit([_, _, sx, sy]: [f32; 4], w: f32, h: f32) -> (f32, f32) {
    let limit = HOME_TILT_DEGREES.to_radians();
    let x = (-sy.asin() / limit).clamp(-1.0, 1.0);
    let y = (sx.asin() / limit).clamp(-1.0, 1.0);
    let (dx, dy) = (x * w, y * h);
    let direction_length = dx.hypot(dy);
    if direction_length < 0.0001 {
        return (0.0, 0.0);
    }
    let distance = HOME_TILT_ORBIT_RADIUS * x.hypot(y).min(1.0);
    (dx * distance / direction_length, dy * distance / direction_length)
}

fn directional_tilt_ease(p: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    p * p * (3.0 - 2.0 * p)
}

struct DirectionalTilt {
    tile: usize,
    target: [f32; 4],
    started: u32,
    edge_key: Option<Key>,
    departing: bool,
    from: [f32; 2],
    from_light: f32,
}

impl DirectionalTilt {
    fn new(tile: usize, key: Key, started: u32) -> Option<Self> {
        let limit = HOME_TILT_DEGREES.to_radians().sin();
        let (sx, sy) = match key {
            Key::Left => (0.0, limit),
            Key::Right => (0.0, -limit),
            Key::Up => (-limit, 0.0),
            Key::Down => (limit, 0.0),
            _ => return None,
        };
        Some(Self { tile, target: tilt_from_sines(sx, sy)?, started, edge_key: None, departing: false, from: [0.0; 2], from_light: 0.0 })
    }

    fn leaving(tile: usize, key: Key, now: u32) -> Option<Self> {
        let mut pulse = Self::new(tile, Self::opposite(key), now)?;
        pulse.departing = true;
        Some(pulse)
    }

    fn phase_times(&self) -> (u32, u32) {
        if self.departing {
            (KEY_TILT_REBOUND_MS, KEY_TILT_ATTACK_MS)
        } else {
            (KEY_TILT_ATTACK_MS, KEY_TILT_REBOUND_MS)
        }
    }

    fn opposite(key: Key) -> Key {
        match key {
            Key::Left => Key::Right,
            Key::Right => Key::Left,
            Key::Up => Key::Down,
            Key::Down => Key::Up,
            _ => key,
        }
    }

    fn at_edge(tile: usize, key: Key, now: u32) -> Option<Self> {
        // An arrival leans back toward the previous tile; pushing an edge
        // leans toward the pressed direction instead, like a pointer there.
        let mut pulse = Self::new(tile, Self::opposite(key), now)?;
        pulse.edge_key = Some(key);
        Some(pulse)
    }

    fn starting_at(mut self, pose: Option<[f32; 4]>) -> Self {
        if let Some([_, _, sx, sy]) = pose {
            self.from = [sx, sy];
        }
        self
    }

    fn continuing_light(mut self, blend: f32) -> Self {
        self.from_light = blend;
        self
    }

    fn light_blend(&self, now: u32) -> f32 {
        let elapsed = now.wrapping_sub(self.started);
        let (attack, rebound) = self.phase_times();
        let ease = |elapsed, span| directional_tilt_ease(elapsed as f32 / span as f32);
        if self.edge_key.is_some() {
            // Hold the same cursor-like light for as long as the lean is pinned.
            // The normal tilt-return path carries this amount through key-up.
            return self.from_light + (1.0 - self.from_light) * ease(elapsed, attack / 2);
        }
        if self.departing {
            let reversed = KEY_FOCUS_HANDOFF_MS.saturating_sub(elapsed);
            let light = if elapsed >= KEY_FOCUS_HANDOFF_MS {
                0.0
            } else if reversed < KEY_TILT_ATTACK_MS / 2 {
                ease(reversed, KEY_TILT_ATTACK_MS / 2)
            } else {
                1.0 - ease(reversed.saturating_sub(KEY_TILT_ATTACK_MS), KEY_TILT_REBOUND_MS)
            };
            return light + (1.0 - light) * self.from_light * (1.0 - ease(elapsed, attack));
        }
        // Reach cursor lighting during the lean, then return to the static
        // light while the tile straightens.
        if elapsed < attack / 2 {
            let t = ease(elapsed, attack / 2);
            self.from_light + (1.0 - self.from_light) * t
        } else {
            1.0 - ease(elapsed.saturating_sub(attack), rebound)
        }
    }

    fn active(&self, now: u32) -> bool {
        let (attack_ms, rebound_ms) = self.phase_times();
        self.edge_key.is_some() || now.wrapping_sub(self.started) < attack_ms + rebound_ms
    }

    fn animating(&self, now: u32) -> bool {
        if self.edge_key.is_some() {
            now.wrapping_sub(self.started) < KEY_TILT_ATTACK_MS
        } else {
            self.active(now)
        }
    }

    fn at(&self, now: u32) -> Option<[f32; 4]> {
        let t = now.wrapping_sub(self.started);
        let ease = |at: u32, length: u32| directional_tilt_ease(at as f32 / length as f32);
        let (attack_ms, rebound_ms) = self.phase_times();
        if self.edge_key.is_some() || t <= attack_ms {
            let n = ease(t, attack_ms);
            let angle = |from: f32, goal: f32| (from.asin() * (1.0 - n) + goal.asin() * n).sin();
            return tilt_from_sines(angle(self.from[0], self.target[2]), angle(self.from[1], self.target[3]));
        }
        let amount = 1.0 - ease(t - attack_ms, rebound_ms);
        // Scale the angle, not its sine. Neither Home nor Dock leans past flat.
        tilt_from_sines((self.target[2].asin() * amount).sin(), (self.target[3].asin() * amount).sin())
    }
}

struct HoverTilt {
    tile: usize,
    target: [f32; 4],
    from: [f32; 2],
    enter: Anim,
}

impl HoverTilt {
    fn new(tile: usize, target: [f32; 4], from: Option<[f32; 4]>, now: u32) -> Self {
        let mut enter = Anim::still(0.0);
        enter.go(1.0, TILT_ENTER_MS, &EASE_VEIL, now);
        Self { tile, target, from: from.map_or([0.0; 2], |t| [t[2], t[3]]), enter }
    }

    fn at(&self, lift: f32, now: u32) -> Option<[f32; 4]> {
        // Reverse of tilt return: let the first half of the lift remain flat,
        // then ease toward the current pointer. The timer also softens
        // entering a tile that D-pad already enlarged.
        let p = (2.0 * lift - 1.0).clamp(0.0, 1.0);
        let by = (p * p * (3.0 - 2.0 * p)).min(self.enter.at(now));
        if by >= 1.0 { return Some(self.target) }
        let sx = self.from[0] + (self.target[2] - self.from[0]) * by;
        let sy = self.from[1] + (self.target[3] - self.from[1]) * by;
        if sx.abs().max(sy.abs()) < 0.0001 { return None }
        Some([(1.0 - sx * sx).sqrt(), (1.0 - sy * sy).sqrt(), sx, sy])
    }
}

struct TiltReturn {
    tile: usize,
    tilt: [f32; 4],
    pointer: bool,
    directional_light: f32,
    shrink: Option<(Spring, f32)>,
    fallback: Anim,
}

impl TiltReturn {
    fn new(tile: usize, tilt: [f32; 4], lift: Option<Spring>, directional_light: f32, now: u32) -> Self {
        let shrink = lift.and_then(|s| {
            let start = s.at(now);
            (s.target() == 0.0 && start >= 0.08).then_some((s, start))
        });
        let mut fallback = Anim::still(1.0);
        fallback.go(0.0, FREE_TILT_RETURN_MS, &EASE_VEIL, now);
        Self { tile, tilt, pointer: false, directional_light, shrink, fallback }
    }

    fn from_pointer(tile: usize, tilt: [f32; 4], lift: Option<Spring>, now: u32) -> Self {
        // Start returning once 60% of the shrink has elapsed in size.
        // Keep the same scale spring and the same return duration.
        let wait = lift.filter(|s| s.target() == 0.0).map_or(0, |s| {
            let threshold = s.at(now).max(0.0) * POINTER_RETURN_SHRINK_LEFT;
            (0..=2_000).find(|dt| s.at(now.wrapping_add(*dt)) <= threshold || !s.busy(now.wrapping_add(*dt))).unwrap_or(2_000)
        });
        let mut fallback = Anim::still(1.0);
        fallback.go_after(wait as f32, 0.0, DEPARTING_TILT_SETTLE_MS as f32, &EASE_VEIL, now);
        Self { tile, tilt, pointer: true, directional_light: 0.0, shrink: None, fallback }
    }

    fn amount(&self, now: u32) -> f32 {
        if let Some((spring, initial)) = self.shrink {
            // Remain tilted until half the extra size is gone. Use the exact
            // same spring as the tile so the return cannot lag its shrink.
            let p = (2.0 * spring.at(now) / initial).clamp(0.0, 1.0);
            return p * p * (3.0 - 2.0 * p);
        }
        self.fallback.at(now)
    }

    fn at(&self, now: u32) -> Option<[f32; 4]> {
        let n = self.amount(now);
        if n >= 1.0 {
            return Some(self.tilt);
        }
        if n < 0.0001 {
            return None;
        }
        let [_, _, sx, sy] = self.tilt;
        let (sx, sy) = (sx * n, sy * n);
        Some([(1.0 - sx * sx).sqrt(), (1.0 - sy * sy).sqrt(), sx, sy])
    }
}

#[derive(Default)]
struct TileTilts {
    pointer_tilt: Option<HoverTilt>,
    directional_tilt: Option<DirectionalTilt>,
    departing_tilts: Vec<DirectionalTilt>,
    returning_tilts: Vec<TiltReturn>,
}

impl TileTilts {
    fn clear(&mut self) -> bool {
        let changed = self.pointer_tilt.take().is_some() | self.directional_tilt.take().is_some()
            | !self.returning_tilts.is_empty() | !self.departing_tilts.is_empty();
        self.returning_tilts.clear();
        self.departing_tilts.clear();
        changed
    }

    fn moving(&self, now: u32) -> bool {
        self.pointer_tilt.as_ref().is_some_and(|p| p.enter.busy(now))
            || self.directional_tilt.as_ref().is_some_and(|p| p.animating(now))
            || self.departing_tilts.iter().any(|p| p.animating(now))
            || self.returning_tilts.iter().any(|r| r.at(now).is_some())
    }

    fn hover_light(&self, at: usize, now: u32) -> bool {
        self.pointer_tilt.as_ref().is_some_and(|p| p.tile == at)
            || self.returning_tilts.iter().any(|p| p.tile == at && p.pointer && p.at(now).is_some())
    }

    fn travel(&self, at: usize, now: u32) -> bool {
        !self.pointer_tilt.as_ref().is_some_and(|p| p.tile == at)
            && self.directional_tilt.iter().chain(self.departing_tilts.iter())
                .any(|p| p.tile == at && p.edge_key.is_none() && p.active(now))
    }

    fn release_edge(&mut self, tiles: &[Tile], key: Key, now: u32) -> bool {
        if !self.directional_tilt.as_ref().is_some_and(|p| p.edge_key == Some(key)) { return false; }
        self.release_directional_tilt(tiles, now);
        true
    }

    fn navigate(&mut self, tiles: &mut [Tile], from: usize, to: usize, key: Key, look: &crate::look::Look, now: u32) {
        if from >= tiles.len() || to >= tiles.len() { return; }
        let prior = self.tilt_at(tiles, to, now);
        let prior_light = self.directional_light_at(to, now);
        self.returning_tilts.retain(|r| r.tile != to);
        if from != to {
            let departing = self.tilt_at(tiles, from, now);
            let departing_light = self.directional_light_at(from, now);
            self.release_directional_tilt(tiles, now);
            self.returning_tilts.retain(|r| r.tile != from && r.tile != to);
            self.departing_tilts.retain(|p| p.tile != from && p.tile != to && p.active(now));
            set_tile_lift(&mut tiles[from].motion.lift, 0.0, (look.row_lift_ms, look.row_lift_bounce), false, true, now);
            self.directional_tilt = DirectionalTilt::new(to, key, now).map(|p| p.starting_at(prior).continuing_light(prior_light));
            if let Some(pulse) = DirectionalTilt::leaving(from, key, now) {
                self.departing_tilts.push(pulse.starting_at(departing).continuing_light(departing_light));
            }
        } else if !self.directional_tilt.as_ref().is_some_and(|p| p.tile == to && p.edge_key == Some(key)) {
            self.release_directional_tilt(tiles, now);
            self.returning_tilts.retain(|r| r.tile != to);
            self.directional_tilt = DirectionalTilt::at_edge(to, key, now).map(|p| p.starting_at(prior).continuing_light(prior_light));
        }
    }

    fn update_pointer_tilt(&mut self, tiles: &[Tile], hovered: Option<usize>, next: Option<(usize, [f32; 4])>, now: u32) -> bool {
        // A cursor takeover should start at the last rendered directional angle.
        if let Some(at) = hovered {
            self.release_directional_tilt(tiles, now);
            if let Some(index) = self.departing_tilts.iter().position(|p| p.tile == at) {
                let pulse = self.departing_tilts.remove(index);
                self.return_directional_pose(tiles, pulse, now);
            }
        }
        if let (Some(active), Some((at, rot))) = (self.pointer_tilt.as_mut(), next) {
            if active.tile == at {
                let changed = active.target != rot;
                active.target = rot;
                return changed; // motion within the tile must not restart the entrance
            }
        }
        let resumed = next.and_then(|(at, _)| {
            self.returning_tilts.iter().find(|r| r.tile == at).and_then(|r| r.at(now))
        });
        self.returning_tilts.retain(|r| Some(r.tile) != hovered && r.at(now).is_some());
        let previous = self.pointer_tilt.take();
        let changed = previous.is_some() || next.is_some();
        if let Some(old) = previous.filter(|old| Some(old.tile) != hovered) {
            let lift = tiles.get(old.tile).map(|tile| tile.motion.lift);
            if let Some(tilt) = old.at(lift.map_or(0.0, |s| s.at(now)), now) {
                self.returning_tilts.retain(|r| r.tile != old.tile);
                self.returning_tilts.push(TiltReturn::from_pointer(old.tile, tilt, lift, now));
            }
        }
        self.pointer_tilt = next.map(|(tile, target)| HoverTilt::new(tile, target, resumed, now));
        changed
    }

    fn release_directional_tilt(&mut self, tiles: &[Tile], now: u32) {
        if let Some(old) = self.directional_tilt.take() {
            self.return_directional_pose(tiles, old, now);
        }
    }

    fn return_directional_pose(&mut self, tiles: &[Tile], pulse: DirectionalTilt, now: u32) {
        if let Some(angle) = pulse.at(now) {
            let lift = tiles.get(pulse.tile).map(|tile| tile.motion.lift);
            self.returning_tilts.retain(|r| r.tile != pulse.tile);
            self.returning_tilts.push(TiltReturn::new(pulse.tile, angle, lift, pulse.light_blend(now), now));
        }
    }

    fn directional_light_at(&self, at: usize, now: u32) -> f32 {
        if let Some(pulse) = self.directional_tilt.iter().chain(self.departing_tilts.iter())
            .find(|pulse| pulse.tile == at && pulse.active(now))
        {
            return pulse.light_blend(now);
        }
        self.returning_tilts.iter().find(|r| r.tile == at)
            .map_or(0.0, |r| r.directional_light * r.amount(now))
    }

    fn tilt_at(&self, tiles: &[Tile], at: usize, now: u32) -> Option<[f32; 4]> {
        if let Some(hover) = self.pointer_tilt.as_ref().filter(|hover| hover.tile == at) {
            return hover.at(tiles.get(at).map_or(0.0, |tile| tile.motion.lift.at(now)), now);
        }
        self.directional_tilt.iter().chain(self.departing_tilts.iter())
            .find(|tilt| tilt.tile == at && tilt.active(now)).and_then(|tilt| tilt.at(now))
            .or_else(|| self.returning_tilts.iter().find(|r| r.tile == at).and_then(|r| r.at(now)))
    }

}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct ReorderPose {
    carry: f32,
    angle: f32,
    // Fractions of the tile's painted width and height, independent of its slot.
    drift: [f32; 2],
}

impl ReorderPose {
    fn mix(self, to: Self, amount: f32) -> Self {
        let blend = |a: f32, b: f32| a + (b - a) * amount;
        Self { carry: blend(self.carry, to.carry), angle: blend(self.angle, to.angle),
            drift: [blend(self.drift[0], to.drift[0]), blend(self.drift[1], to.drift[1])] }
    }

    fn offset(self, w: f32, h: f32) -> [f32; 2] {
        [self.drift[0] * w, self.drift[1] * h]
    }

    fn place(self, (x, y, w, h): (f32, f32, f32, f32)) -> (f32, f32) {
        let [dx, dy] = self.offset(w, h);
        (x + dx, y + dy)
    }
}

struct ReorderVisual {
    id: String,
    lifting: bool,
    since: u32,
    from: ReorderPose,
}

impl ReorderVisual {
    fn smooth(t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    fn wobble(elapsed: u32) -> ReorderPose {
        let TileWobble { angle, drift } = TileWobble::sample(elapsed);
        ReorderPose { carry: 1.0, angle, drift }
    }

    fn pose(&self, now: u32) -> ReorderPose {
        let elapsed = now.wrapping_sub(self.since);
        if !self.lifting {
            return self.from.mix(ReorderPose::default(), Self::smooth(elapsed as f32 / REORDER_OUT_MS as f32));
        }
        let t = Self::smooth(elapsed as f32 / REORDER_IN_MS as f32);
        self.from.mix(Self::wobble(elapsed), t)
    }

    fn active(&self, now: u32) -> bool {
        self.lifting || now.wrapping_sub(self.since) < REORDER_OUT_MS
    }
}

pub(crate) enum PanelScene {
    Controls { submenu: bool },
    Inputs,
}

struct MenuTileLight {
    bounds: [f32; 4],
    radius: f32,
    tilt: [f32; 4],
    turn: f32,
    clip_y: [f32; 2],
}

#[derive(Default)]
struct BackdropCapture {
    copied: Tex,
    softened: [Tex; 2],
}

impl BackdropCapture {
    fn sample(&mut self, d: &Draw, rect: [f32; 4]) -> Option<GlassScene> {
        let uv = d.gfx.capture_screen(&mut self.copied, rect)?;
        let scene = (self.copied, uv);
        Some(d.soften_panel_scene(scene, &mut self.softened).unwrap_or(scene))
    }

    fn clear(&mut self, d: &Draw) {
        d.gfx.free(&mut self.copied);
        for tex in &mut self.softened {
            d.gfx.free(tex);
        }
    }

    fn bytes(&self) -> usize {
        self.copied.bytes() + self.softened.iter().map(Tex::bytes).sum::<usize>()
    }
}

fn glass_crop([x, y, w, h]: [f32; 4], bending: f32, magnify: f32) -> [f32; 4] {
    // Leave room for the lens and filter, then bucket moving bounds to avoid
    // reallocating a capture texture for every pixel of an animation.
    let lens = 24.0 + bending.abs();
    let pad_x = lens + w * 0.5 * magnify.abs();
    let pad_y = lens + h * 0.5 * magnify.abs();
    let down = |value: f32| (value / 32.0).floor() * 32.0;
    let up = |value: f32| (value / 32.0).ceil() * 32.0;
    let (left, top) = (down(x - pad_x), down(y - pad_y));
    [left, top, up(x + w + pad_x) - left, up(y + h + pad_y) - top]
}

fn glass_crop_for(d: &Draw, rect: [f32; 4], bend: f32) -> [f32; 4] {
    glass_crop(rect, d.bend() * bend * d.look.side_bend.max(1.0) * crate::draw::GLASS_RIM_MAX_MULTIPLIER, d.magnify())
}

fn local_glass_crop(d: &Draw, glass: &Glass) -> [f32; 4] {
    glass_crop_for(d, [glass.x, glass.y, glass.w, glass.h], 1.0)
}

// A reorder changes the logical slots immediately. This layer retains each
// tile's last painted origin and lets it catch up to its new slot.
#[derive(Clone, Copy)]
struct OrderSlide {
    crosses_rows: bool,
    screen_space: bool,
    x: Anim,
    y: Anim,
    label: Anim,
    dot_y: Anim,
}

impl OrderSlide {
    fn to_slot(from: [f32; 4], slot: [f32; 4], crosses_rows: bool, ms: f32, now: u32) -> Self {
        let mut x = Anim::still(from[0] - slot[0]);
        let mut y = Anim::still(from[1] - slot[1]);
        let mut label = Anim::still(from[2]);
        let mut dot_y = Anim::still(from[3] - slot[3]);
        x.go(0.0, ms, &EASE_SCROLL, now);
        y.go(0.0, ms, &EASE_SCROLL, now);
        label.go(slot[2], ms, &EASE_SCROLL, now);
        dot_y.go(0.0, ms, &EASE_SCROLL, now);
        Self { crosses_rows, screen_space: false, x, y, label, dot_y }
    }

    fn through_viewport(from: [f32; 4], to: [f32; 4], ms: f32, now: u32) -> Self {
        let mut x = Anim::still(from[0]);
        let mut y = Anim::still(from[1]);
        let mut label = Anim::still(from[2]);
        let mut dot_y = Anim::still(from[3]);
        x.go(to[0], ms, &EASE_SCROLL, now);
        y.go(to[1], ms, &EASE_SCROLL, now);
        label.go(to[2], ms, &EASE_SCROLL, now);
        dot_y.go(to[3], ms, &EASE_SCROLL, now);
        Self { crosses_rows: true, screen_space: true, x, y, label, dot_y }
    }

    fn draw_at(&self, slot: [f32; 4], now: u32) -> [f32; 4] {
        let base = if self.screen_space { [0.0; 4] } else { slot };
        [base[0] + self.x.at(now), base[1] + self.y.at(now), self.label.at(now),
            base[3] + self.dot_y.at(now)]
    }

    fn active(&self, now: u32) -> bool {
        self.x.busy(now) || self.y.busy(now) || self.label.busy(now) || self.dot_y.busy(now)
    }
}

struct FolderEdit {
    id: String,
    original: Vec<String>,
    edge: i8,
}

pub struct Home {
    tiles: Vec<Tile>,
    icon_backgrounds: HashMap<String, (Option<[f32; 3]>, Option<VerticalGradient>)>,
    tile_tilts: TileTilts,
    folder_tilts: TileTilts,
    tile_hover: TileHover,
    pointer_areas: Vec<PointerArea>,
    cols: usize,
    bar_count: usize,
    focus: usize,
    engaged: bool,
    zone: Zone,
    top_index: usize,
    top_pointer_expanded: bool,
    top_active: [Anim; TOP_ITEMS.len()],
    top: [Spring; TOP_ITEMS.len()],
    top_reveal: Spring,
    notification_count: Option<u64>,
    button_press: ButtonPress<HomePointerTarget>,
    moving: Option<String>,
    reorder_visual: Option<ReorderVisual>,
    reorder_press: TileTap<u64>,
    reorder_drag: crate::pointer::ReorderDrag,
    order_slides: HashMap<String, OrderSlide>,
    menu: Menu,
    pub(crate) folder_targets: Vec<String>,
    tile_press: Option<TilePress>,
    launch_tile_return: Option<LaunchTilePose>,
    menu_backdrop: BackdropCapture,
    menu_dim: Anim,
    menu_light_source: Option<(bool, String)>,
    menu_tile_light: Option<MenuTileLight>,
    folder_backdrop: crate::draw::GridBackdrop,
    guide_backdrop: BackdropCapture,
    panel_backdrop: BackdropCapture,
    folder: Option<(String, Vec<Tile>)>,
    folder_index: usize,
    folder_page_slide: Anim,
    folder_edit: Option<FolderEdit>,
    folder_slides: HashMap<String, OrderSlide>,
    folder_motion: FolderMotion,
    sharp: Tex,
    idle_sharp: Tex,
    fading_from: FadingWallpaper,
    wallpaper_fade: Anim,
    pub night: bool,
    pub print: bool,
    pub print_idle: bool,
    glass: Tex,
    veil: Tex,
    settings_ambient: Tex,
    blurs_made_with: [i32; 6],
    bar_made_with: f32,
    bar_ends_painted: DockEnds,
    plates_made_with: [f32; 11],
    shift: Anim,
    sleep: Anim,
    idle_wallpaper: Anim,
    idle_print_scene: Tex,
    sleep_clock: (f32, f32),
    veil_fade: Anim,
    drop: Anim,
    rows_at: Vec<Anim>,
    row_pull: Spring,
    pulled_row: usize,
    shine_x: Anim,
    shine_alpha: Anim,
    status_alpha: Anim,
    clock: (String, String, String),
    pub weather: Option<Weather>,
    pub weather_line: bool,
    pub forecast: Forecast,
    pub twenty_four_hour: bool,
    pub caption: Option<(String, String)>,
    pub hide_names: bool,
    pub open_apps: Vec<String>,
    pub app_badges: crate::apps::AppBadges,
    // Separate from tile/focus reveal; these track live data while the UI stays put.
    open_dot_ink: InkFades<u64, ()>,
    app_badge_ink: InkFades<u64, ()>,
    notice_ink: InkFades<(), u64>,
    photo_caption_ink: InkFades<(), (String, String)>,
    reorder_hint_ink: InkFade<()>,
    live_readout_ink: InkFades<u64, LiveShown>,
    pub unix_now: u64,
    toast: Option<crate::message::Message>,
    settings_notice: Option<(u64, crate::message::Message)>,
    notice_backdrop: crate::draw::NoticeBackdrop,
    pub look_for_toast: crate::look::Look,
    focus_changed: bool,
    mv: Move,
    pub last_move: String,
    pub refresh_ms: f32,
    pub reduce_motion: bool,
    pub(crate) active_shortcut: Option<usize>,
    pub lab: Option<bool>,
    live: Vec<LiveTile>,
    live_at: usize,
    in_live: bool,
    live_slot: usize,
    pub preview_showing: Option<String>,
    pub preview_loading: Option<String>,
    live_offset: Anim,
    pub dock: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct DockEnds {
    left: f32,
    right: f32,
}

impl DockEnds {
    fn from_lifts(left: f32, right: f32) -> Self {
        // The recorded Dock edge leads the tile on entry and closes smoothly.
        fn ease(lift: f32) -> f32 {
            let remaining = 1.0 - lift.clamp(0.0, 1.0);
            1.0 - remaining * remaining * remaining
        }
        Self { left: ease(left), right: ease(right) }
    }

    fn edges(self) -> [f32; 2] {
        [BAR_END_TRAVEL * self.left, BAR_END_TRAVEL * self.right]
    }

    fn radii(self) -> [f32; 2] {
        [BAR_RADIUS - BAR_END_CORNER_DELTA * self.left, BAR_RADIUS - BAR_END_CORNER_DELTA * self.right]
    }

    fn bounds(self, y: f32) -> [f32; 4] {
        let [left, right] = self.edges();
        [BAR_X - left, y, BAR_W + left + right, BAR_H]
    }
}

pub fn place(index: usize, bar_count: usize, cols: usize) -> (usize, usize) {
    if index < bar_count {
        (0, index)
    } else {
        (1 + (index - bar_count) / cols, (index - bar_count) % cols)
    }
}

fn first_of(row: usize, bar_count: usize, cols: usize) -> usize {
    if row == 0 {
        0
    } else {
        bar_count + (row - 1) * cols
    }
}

fn row_len(row: usize, total: usize, bar_count: usize, cols: usize) -> usize {
    let first = first_of(row, bar_count, cols);
    let width = if row == 0 { bar_count } else { cols };
    total.saturating_sub(first).min(width)
}

pub fn moved(focus: usize, key: Key, total: usize, bar_count: usize, cols: usize) -> usize {
    if total == 0 {
        return 0;
    }
    let focus = focus.min(total - 1);
    let (row, col) = place(focus, bar_count, cols);
    let to = |row: usize, col: usize| first_of(row, bar_count, cols) + col.min(row_len(row, total, bar_count, cols) - 1);
    match key {
        Key::Left if col > 0 => focus - 1,
        Key::Right if col + 1 < row_len(row, total, bar_count, cols) => focus + 1,
        Key::Down if row_len(row + 1, total, bar_count, cols) > 0 => to(row + 1, col),
        Key::Up if row > 0 => to(row - 1, col),
        _ => focus,
    }
}

fn folder_slot(at: usize, page: f32) -> [f32; 4] {
    let local = at % FOLDER_PAGE_LEN;
    let width = FOLDER_COLUMNS as f32 * FOLDER_TILE_W + (FOLDER_COLUMNS - 1) as f32 * FOLDER_TILE_GAP;
    [
        (DESIGN_W - width) * 0.5 + (local % FOLDER_COLUMNS) as f32 * (FOLDER_TILE_W + FOLDER_TILE_GAP)
            + ((at / FOLDER_PAGE_LEN) as f32 - page) * FOLDER_PANEL_W,
        FOLDER_PANEL_TOP + FOLDER_HEADER_H + (local / FOLDER_COLUMNS) as f32 * FOLDER_ROW_STEP,
        FOLDER_TILE_W, FOLDER_TILE_H,
    ]
}

fn folder_drag_edge(x: f32) -> i8 {
    let left = (DESIGN_W - FOLDER_PANEL_W) * 0.5;
    let right = left + FOLDER_PANEL_W;
    if x <= left + 56.0 { -1 } else if x >= right - 56.0 { 1 } else { 0 }
}

fn folder_page_count(count: usize) -> usize {
    count.div_ceil(FOLDER_PAGE_LEN).max(1)
}

fn folder_move(focus: usize, key: Key, count: usize) -> usize {
    if count == 0 { return 0; }
    let focus = focus.min(count - 1);
    let page = focus / FOLDER_PAGE_LEN;
    let local = focus % FOLDER_PAGE_LEN;
    let (row, col) = (local / FOLDER_COLUMNS, local % FOLDER_COLUMNS);
    let base = page * FOLDER_PAGE_LEN;
    let remaining = (count - base).min(FOLDER_PAGE_LEN);
    match key {
        Key::Left if col == 0 && page > 0 =>
            (page - 1) * FOLDER_PAGE_LEN + (row + 1) * FOLDER_COLUMNS - 1,
        Key::Right if col + 1 == FOLDER_COLUMNS && page + 1 < folder_page_count(count) =>
            ((page + 1) * FOLDER_PAGE_LEN + row * FOLDER_COLUMNS).min(count - 1),
        _ => base + moved(local, key, remaining, FOLDER_COLUMNS, FOLDER_COLUMNS),
    }
}

pub fn live_offset(selected: usize, count: usize, slot: usize) -> f32 {
    selected.min(count.saturating_sub(2)).saturating_sub(slot) as f32 * (TILE_W + TILE_GAP)
}

pub fn row_top(row: usize) -> f32 {
    if row == 0 {
        BAR_TILES_TOP
    } else {
        FIRST_GRID_TOP + (row - 1) as f32 * GRID_ROW_STEP
    }
}

fn open_dot_row_y(row: usize) -> f32 {
    if row == 0 {
        (BAR_TOP + row_top(0)) / 2.0
    } else {
        row_top(row) - BAR_ABOVE_TILES / 2.0
    }
}

fn grid_shift_bounds(row: usize) -> (f32, f32) {
    if row == 0 {
        return (0.0, 0.0);
    }
    let top = row_top(row) - GRID_START_SHIFT + GRID_DROP;
    let bottom = top + GRID_LABEL_BELOW;
    let down = ((bottom + GRID_BOTTOM_ROOM - DESIGN_H) / GRID_ROW_STEP).ceil().max(0.0);
    let up_limit = ((top - GRID_TOP_ROOM) / GRID_ROW_STEP).floor().max(0.0);
    (GRID_START_SHIFT + down * GRID_ROW_STEP, GRID_START_SHIFT + up_limit * GRID_ROW_STEP)
}

fn reveal_grid_row(row: usize, shift: f32) -> f32 {
    let (min, max) = grid_shift_bounds(row);
    shift.clamp(min, max)
}

fn tile_left(col: usize) -> f32 {
    ROWS_EDGE + col as f32 * (TILE_W + TILE_GAP)
}

fn tile_centre(col: usize) -> f32 {
    tile_left(col) + TILE_W / 2.0
}

fn dock_shine_span(centre: f32, ends: DockEnds) -> Option<(f32, f32)> {
    let [extend_left, extend_right] = ends.edges();
    let [radius_left, radius_right] = ends.radii();
    let left = BAR_X - extend_left + radius_left;
    let right = BAR_X + BAR_W + extend_right - radius_right;
    // Use the straight top edge of the actual animated plate. Shorten the
    // sides evenly so the brightest point stays over the focused tile.
    let half = BAR_SHINE_HALF_WIDTH.min(centre - left).min(right - centre);
    (half > 0.0).then_some((centre - half, 2.0 * half))
}

fn centred_tile_box((cx, cy): (f32, f32), (w, h): (f32, f32)) -> (f32, f32, f32, f32) {
    (cx - w / 2.0, cy - h / 2.0, w, h)
}

fn ink_key(id: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut key = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut key);
    key.finish()
}

fn tile_key(id: &str) -> String {
    format!("tile:{id}")
}

fn resting_key(id: &str, shade: f32, face_only: bool) -> String {
    let key = if shade == 1.0 { tile_key(id) } else { format!("tile:{id}:{shade}") };
    if face_only { format!("{key}:face") } else { key }
}

fn shaded(shadow: [f32; 3], shade: f32) -> [f32; 3] {
    [shadow[0], shadow[1], shadow[2] * shade]
}

fn icon_key(id: &str) -> String {
    format!("icon:{id}")
}

fn live_in_view(at: usize, offset: f32) -> bool {
    let left = ROWS_EDGE + at as f32 * (TILE_W + TILE_GAP) - offset;
    left + TILE_W + 80.0 >= 0.0 && left - 80.0 <= DESIGN_W
}

pub fn pill_left(at: usize) -> f32 {
    PILLS_RIGHT - (TOP_ITEMS.len() - at) as f32 * (PILL + PILL_GAP) + PILL_GAP
}

fn dock_tint(base: f32) -> f32 {
    (base + DOCK_EXTRA_TINT).min(1.0)
}

fn shortcut_centre(at: usize) -> f32 {
    // Keep the existing Control Center / Inputs launch anchors.
    pill_left(at) + PILL / 2.0
}

fn shortcut_reveal_rect() -> [f32; 4] {
    let cy = PILL_TOP + PILL / 2.0;
    [shortcut_centre(SETTINGS_BUTTON) - SHORTCUT_BUTTON / 2.0, cy - SHORTCUT_BUTTON / 2.0,
        SHORTCUT_BUTTON, SHORTCUT_BUTTON]
}

fn shortcut_pose(at: usize, open: f32) -> (f32, f32) {
    let open = open.clamp(0.0, 1.0);
    let fade = open * open * (3.0 - 2.0 * open);
    let start = shortcut_centre(SETTINGS_BUTTON);
    let x = start + (shortcut_centre(at) - start) * open;
    // Preserve the original plate and caption reveal, independent of the icon ink.
    (x, if at == CONTROLS_BUTTON { 0.5 + 0.5 * fade } else { fade })
}

fn shortcut_label_alpha(focus: f32, open: f32, opacity: f32, panel_gate: f32) -> f32 {
    (focus * open * opacity) * panel_gate
}

fn shortcut_label_gate(at: usize, active: [f32; TOP_ITEMS.len()], controls_panel_alpha: f32) -> f32 {
    let occlusion = active.into_iter().enumerate().map(|(i, alpha)| {
        if at == CONTROLS_BUTTON && i == CONTROLS_BUTTON { controls_panel_alpha } else { alpha }
    }).fold(0.0, f32::max);
    1.0 - occlusion.clamp(0.0, 1.0)
}

fn shortcut_ink(at: usize, screen_alpha: f32, shown: f32, focus: f32, open: f32) -> [f32; 4] {
    if at == CONTROLS_BUTTON {
        // White ink fades from 50% at rest to fully opaque when expanded.
        // The independently drawn icon shadow keeps its original strength.
        [1.0, 1.0, 1.0, screen_alpha * shown]
    } else {
        [1.0, 1.0, 1.0, (0.90 + 0.10 * focus * open) * (screen_alpha * shown)]
    }
}

fn shortcut_rect(cx: f32, cy: f32, size: f32) -> [f32; 4] {
    [cx - size / 2.0, cy - size / 2.0, size, size]
}

fn shortcut_hover_bounds() -> [f32; 4] {
    let [_, top, _, h] = shortcut_reveal_rect();
    let right_gap = DESIGN_W - (shortcut_centre(SETTINGS_BUTTON) + h / 2.0);
    [shortcut_centre(NOTIFICATIONS_BUTTON) - h / 2.0 - right_gap,
        0.0, DESIGN_W, top + h + top]
}

fn shortcut_hover_lane(x: f32, y: f32) -> bool {
    let [left, top, right, bottom] = shortcut_hover_bounds();
    (left..=right).contains(&x) && (top..=bottom).contains(&y)
}

fn shortcut_plate_alpha(open: f32, at: usize, focus: [f32; TOP_ITEMS.len()], active: f32) -> f32 {
    // Treat the open panel as a fallback highlight. Use the same focus fade
    // that is already driving the other shortcut so there is no extra plate.
    let competing = focus.iter().enumerate().filter(|(i, _)| *i != at)
        .map(|(_, &f)| f).fold(0.0, f32::max);
    focus[at].max(active * (1.0 - competing)) * open
}

fn menu_items(from_folder: bool, folders: bool, can_uninstall: bool, folder_count: usize) -> Vec<MenuItem> {
    if from_folder {
        let mut items = vec![MenuItem::Edit, MenuItem::TakeOut, MenuItem::Remove];
        if can_uninstall { items.push(MenuItem::Uninstall); }
        return items;
    }
    if folders {
        return [MenuItem::NewFolder].into_iter().chain((0..folder_count).map(MenuItem::Into))
            .chain([MenuItem::Remove]).collect();
    }
    let mut items = vec![MenuItem::Edit, MenuItem::AddToFolder];
    if can_uninstall {
        items.push(MenuItem::Uninstall);
    }
    items
}

fn menu_row_pad(count: usize) -> f32 {
    if count > MENU_VISIBLE_ROWS { MENU_SCROLL_PAD } else { MENU_PAD }
}

fn menu_height(count: usize) -> f32 {
    (count.clamp(1, MENU_VISIBLE_ROWS) - 1) as f32 * MENU_ITEM_STEP + MENU_ITEM_H + 2.0 * menu_row_pad(count)
}

fn menu_place(anchor: Option<[f32; 4]>, gap: f32, height: f32, align_bottom: bool) -> (f32, f32) {
    let Some([x, y, w, h]) = anchor else { return ((DESIGN_W - MENU_W) / 2.0, 300.0) };
    // Keep the side chosen by the usual neighbour spacing. Tiles in the Home Dock
    // and tiles without enough room below open their menu upwards.
    let top = if align_bottom { y + h - height } else { y };
    let safe_right = DESIGN_W - MENU_EDGE_X - MENU_W;
    let right = x + w + gap;
    let left = if right <= safe_right { right } else { x - gap - MENU_W };
    (left.clamp(MENU_EDGE_X, safe_right),
        top.clamp(MENU_EDGE_Y, DESIGN_H - MENU_EDGE_Y - height))
}

// Apply the very same press-release spring to the panel and its opener.
// The adjoining edge moves with the tile, not independently along a slide.
fn menu_bounce_box(anchor: Option<[f32; 4]>, gap: f32, height: f32, scale: f32, align_bottom: bool) -> [f32; 4] {
    let (left, top) = menu_place(anchor, gap, height, align_bottom);
    let (w, h) = (MENU_W * scale, height * scale);
    let (x, y) = anchor.map_or((left + (MENU_W - w) * 0.5, top), |[x, _, tw, th]| {
        let change = scale - 1.0;
        let beside_right = left >= x + tw;
        let x = if beside_right { left + tw * 0.5 * change }
            else { left + MENU_W - w - tw * 0.5 * change };
        let y = if align_bottom { top + th * 0.5 * change - (h - height) }
            else { top - th * 0.5 * change };
        (x, y)
    });
    [x.clamp(MENU_EDGE_X, DESIGN_W - MENU_EDGE_X - w),
        y.clamp(MENU_EDGE_Y, DESIGN_H - MENU_EDGE_Y - h), w, h]
}

fn hour_text(t: &str, twenty_four_hour: bool) -> String {
    let hour: u32 = t.get(11..13).and_then(|h| h.parse().ok()).unwrap_or(0);
    if twenty_four_hour {
        format!("{hour:02}:00")
    } else {
        format!("{} {}", if hour % 12 == 0 { 12 } else { hour % 12 }, if hour < 12 { "AM" } else { "PM" })
    }
}

fn scaled_into(dst: &mut [u8], dst_w: usize, (x0, y0, w, h): (usize, usize, usize, usize),
    src: &Decoded, radius: f32, contain: bool)
{
    let (sw, sh) = (src.w as f32, src.h as f32);
    let (sx, sy) = (w as f32 / sw, h as f32 / sh);
    let scale = if contain { sx.min(sy) } else { sx.max(sy) };
    let (ox, oy) = ((sw * scale - w as f32) / 2.0, (sh * scale - h as f32) / 2.0);
    for y in 0..h {
        for x in 0..w {
            let dx = (x as f32 + 0.5 - w as f32 / 2.0).abs() - (w as f32 / 2.0 - radius);
            let dy = (y as f32 + 0.5 - h as f32 / 2.0).abs() - (h as f32 / 2.0 - radius);
            let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() - radius;
            let cover_a = (0.5 - outside).clamp(0.0, 1.0);
            if cover_a <= 0.0 {
                continue;
            }
            let (sx, sy) = ((x as f32 + ox + 0.5) / scale, (y as f32 + oy + 0.5) / scale);
            if contain && (sx < 0.0 || sy < 0.0 || sx >= sw || sy >= sh) { continue; }
            let (sx, sy) = ((sx as i32).clamp(0, src.w - 1) as usize, (sy as i32).clamp(0, src.h - 1) as usize);
            let s = &src.rgba[(sy * src.w as usize + sx) * 4..][..4];
            let d = &mut dst[((y0 + y) * dst_w + x0 + x) * 4..][..4];
            let a = s[3] as f32 / 255.0 * cover_a;
            let behind = d[3] as f32 / 255.0 * (1.0 - a);
            let merged = a + behind;
            if merged > 0.0 {
                for c in 0..3 {
                    d[c] = ((s[c] as f32 * a + d[c] as f32 * behind) / merged).round() as u8;
                }
                d[3] = (255.0 * merged).round() as u8;
            }
        }
    }
}

fn glyph_picture(path: &str) -> Decoded {
    let size = TILE_H as usize;
    let drawn = (TILE_H * 0.58) as usize;
    let coverage = crate::vector::stroke(path, 24.0, drawn as u32, 1.6);
    let mut rgba = vec![0u8; size * size * 4];
    let at = (size - drawn) / 2;
    for y in 0..drawn {
        for x in 0..drawn {
            let a = coverage[y * drawn + x];
            rgba[((y + at) * size + x + at) * 4..][..4].copy_from_slice(&[238, 238, 238, a]);
        }
    }
    Decoded { rgba, w: size as i32, h: size as i32 }
}

fn folder_picture(inside: &[Shown]) -> Decoded {
    let (w, h) = (TILE_W as usize, TILE_H as usize);
    let mut rgba = vec![0; w * h * 4];
    let (left, top, area_w, area_h) = (0.12 * TILE_W, 0.14 * TILE_H, 0.76 * TILE_W, 0.72 * TILE_H);
    let (mini_w, mini_h) = (0.29 * area_w, 0.29 * area_h);
    for (at, app) in inside.iter().take(FOLDER_PAGE_LEN).enumerate() {
        let x = left + (at % FOLDER_COLUMNS) as f32 * (area_w - mini_w) / (FOLDER_COLUMNS - 1) as f32;
        let y = top + (at / FOLDER_COLUMNS) as f32 * (area_h - mini_h) / (FOLDER_ROWS_IN_VIEW - 1) as f32;
        let mini = (x as usize, y as usize, mini_w as usize, mini_h as usize);
        let icon = app.icon_file.as_deref().and_then(decoded);
        let colour = icon.as_ref().and_then(|icon| background_of(&icon.rgba, icon.w as usize, icon.h as usize)).or(app.color);
        let gradient = icon.as_ref().and_then(|icon| vertical_icon_gradient(&icon.rgba, icon.w as usize, icon.h as usize));
        let paint = |y: usize| {
            let f = (y as f32 + 0.5) / mini.3 as f32;
            let colour = gradient.map(|[top, bottom]| std::array::from_fn(|i| top[i] + (bottom[i] - top[i]) * f)).or(colour);
            colour.map_or([255, 255, 255, 36], |[r, g, b]| {
                [(r * 255.0).round() as u8, (g * 255.0).round() as u8, (b * 255.0).round() as u8, 255]
            })
        };
        // The plate spans the mini card, but only fit the artwork. Cover on
        // the app PNG cut the top/bottom and made logos swell in the preview.
        let mut rgba_plate = Vec::with_capacity(mini.2 * mini.3 * 4);
        for y in 0..mini.3 {
            let row = paint(y);
            for _ in 0..mini.2 { rgba_plate.extend_from_slice(&row); }
        }
        let plate = Decoded { rgba: rgba_plate, w: mini.2 as i32, h: mini.3 as i32 };
        scaled_into(&mut rgba, w, mini, &plate, 6.0, false);
        if let Some(icon) = icon {
            scaled_into(&mut rgba, w, mini, &icon, 6.0, true);
        }
    }
    Decoded { rgba, w: w as i32, h: h as i32 }
}

impl Home {
    pub fn new() -> Home {
        Home {
            tiles: Vec::new(),
            icon_backgrounds: HashMap::new(),
            tile_tilts: TileTilts::default(),
            folder_tilts: TileTilts::default(),
            tile_hover: TileHover::Navigation,
            pointer_areas: Vec::new(),
            cols: COLS,
            bar_count: 0,
            focus: 0,
            engaged: false,
            zone: Zone::Rows,
            top_index: CONTROLS_BUTTON,
            top_pointer_expanded: false,
            top_active: [Anim::still(0.0); TOP_ITEMS.len()],
            top: [Spring::still(0.0); TOP_ITEMS.len()],
            top_reveal: Spring::still(0.0),
            notification_count: None,
            button_press: ButtonPress::default(),
            moving: None,
            reorder_visual: None,
            reorder_press: TileTap::new(),
            reorder_drag: Default::default(),
            order_slides: HashMap::new(),
            menu: Menu { pointer_app: None, from_folder: false, folders: false, confirm: false, index: 0, anchor: None, align_bottom: false, first: 0, scroll: Anim::still(0.0), opened_at: None, slide: None, lift: FocusSet::default() },
            folder_targets: Vec::new(),
            tile_press: None,
            launch_tile_return: None,
            menu_backdrop: BackdropCapture::default(),
            menu_dim: Anim::still(0.0),
            menu_light_source: None,
            menu_tile_light: None,
            folder_backdrop: crate::draw::GridBackdrop::default(),
            guide_backdrop: BackdropCapture::default(),
            panel_backdrop: BackdropCapture::default(),
            folder: None,
            folder_index: 0,
            folder_page_slide: Anim::still(0.0),
            folder_edit: None,
            folder_slides: HashMap::new(),
            folder_motion: FolderMotion::shut(),
            sharp: Tex::default(),
            idle_sharp: Tex::default(),
            fading_from: FadingWallpaper::default(),
            wallpaper_fade: Anim::still(1.0),
            night: false,
            print: false,
            print_idle: true,
            glass: Tex::default(),
            veil: Tex::default(),
            settings_ambient: Tex::default(),
            blurs_made_with: [0; 6],
            bar_made_with: 0.0,
            bar_ends_painted: DockEnds::default(),
            plates_made_with: [0.0; 11],
            shift: Anim::still(0.0),
            sleep: Anim::still(0.0),
            idle_wallpaper: Anim::still(0.0),
            idle_print_scene: Tex::default(),
            sleep_clock: (0.0, 0.0),
            veil_fade: Anim::still(0.0),
            drop: Anim::still(0.0),
            rows_at: Vec::new(),
            row_pull: Spring::still(0.0),
            pulled_row: 0,
            shine_x: Anim::still(tile_centre(0)),
            shine_alpha: Anim::still(0.0),
            status_alpha: Anim::still(1.0),
            clock: Default::default(),
            weather: None,
            weather_line: true,
            forecast: Forecast::Off,
            twenty_four_hour: true,
            caption: None,
            hide_names: false,
            open_apps: Vec::new(),
            app_badges: crate::apps::AppBadges::default(),
            open_dot_ink: InkFades::default(),
            app_badge_ink: InkFades::default(),
            notice_ink: InkFades::default(),
            photo_caption_ink: InkFades::default(),
            reorder_hint_ink: InkFade::steady(None),
            live_readout_ink: InkFades::default(),
            unix_now: 0,
            toast: None,
            settings_notice: None,
            notice_backdrop: crate::draw::NoticeBackdrop::default(),
            look_for_toast: crate::look::Look::defaults(),
            focus_changed: false,
            mv: Move::default(),
            last_move: String::new(),
            refresh_ms: 20.0,
            reduce_motion: false,
            lab: None,
            active_shortcut: None,
            live: Vec::new(),
            live_at: 0,
            in_live: false,
            live_slot: 0,
            preview_showing: None,
            preview_loading: None,
            live_offset: Anim::still(0.0),
            dock: false,
        }
    }

    fn ms(&self, ms: f32) -> f32 {
        if self.reduce_motion {
            1.0
        } else {
            ms
        }
    }

    fn place_of(&self, at: usize) -> (usize, usize) {
        place(at, self.bar_count, self.cols)
    }

    fn row_count(&self) -> usize {
        if self.tiles.len() <= self.bar_count {
            1
        } else {
            1 + (self.tiles.len() - self.bar_count).div_ceil(self.cols)
        }
    }

    fn blur_strengths(d: &Draw) -> [i32; 6] {
        let glass_reach = if d.liquid { d.look.liquid_blur } else { 1.0 };
        [d.look.glass_halvings as i32, d.look.glass_passes as i32, d.look.veil_halvings as i32, d.look.veil_passes as i32, (glass_reach * 1000.0) as i32, i32::from(d.liquid)]
    }

    fn ambient_sharp(sharp: Tex, idle: Tex) -> Tex {
        // Reuse the Home texture only when its grade matches the ambient grade.
        if idle.tex != 0 { idle } else { sharp }
    }

    fn keep_ambient_wallpaper(&mut self, d: &Draw, fade: f32) {
        let from = &mut self.fading_from;
        if from.sharp.tex != 0 && fade <= 0.0 {
            d.gfx.free(&mut self.idle_sharp);
            self.idle_sharp = Tex::default();
        } else if from.sharp.tex != 0 && fade < 1.0 && (from.idle_sharp.tex != 0 || self.idle_sharp.tex != 0) {
            // Freeze the ambient pair independently if wallpaper rotation retargets mid-fade.
            let previous = Self::ambient_sharp(from.sharp, from.idle_sharp);
            let current = Self::ambient_sharp(self.sharp, self.idle_sharp);
            let frozen = d.gfx.blank(DESIGN_W as i32, DESIGN_H as i32);
            d.gfx.stretched_over(&frozen);
            d.wallpaper_mix([current; 2], [previous; 2], fade, 0.0);
            d.gfx.free(&mut from.idle_sharp);
            d.gfx.free(&mut self.idle_sharp);
            from.idle_sharp = frozen;
            self.idle_sharp = Tex::default();
        } else {
            d.gfx.free(&mut from.idle_sharp);
            from.idle_sharp = std::mem::take(&mut self.idle_sharp);
        }
    }

    pub fn set_wallpaper(&mut self, d: &mut Draw, wallpaper: &Decoded, fade: bool, now: u32) {
        let mut raw = d.gfx.upload_rgba(&wallpaper.rgba, wallpaper.w, wallpaper.h);
        unsafe { glDisable(GL_BLEND) }
        if fade && self.sharp.tex != 0 && !self.reduce_motion {
            let visible = self.wallpaper_fade.at(now);
            self.keep_ambient_wallpaper(d, visible);
            // If a second picture arrives mid-fade, start from the visible mix,
            // not from either endpoint. This extra blending happens only on a retarget.
            d.keep_wallpaper_source(&mut self.fading_from.sharp, &mut self.sharp, visible);
            d.keep_wallpaper_source(&mut self.fading_from.glass, &mut self.glass, visible);
            d.keep_wallpaper_source(&mut self.fading_from.veil, &mut self.veil, visible);
            d.keep_wallpaper_source(&mut self.fading_from.settings_ambient, &mut self.settings_ambient, visible);
            self.wallpaper_fade = Anim::still(0.0);
            self.wallpaper_fade.go(1.0, WALLPAPER_FADE_MS, &EASE, now);
        } else {
            self.fading_from.clear(d);
            d.gfx.free(&mut self.sharp);
            d.gfx.free(&mut self.idle_sharp);
            self.idle_sharp = Tex::default();
            self.wallpaper_fade = Anim::still(1.0);
        }
        self.sharp = d.gfx.blank(d.gfx.screen_w, d.gfx.screen_h);
        d.gfx.stretched_over(&self.sharp);
        let crop = crate::wallpaper::home_crop(raw.w, raw.h);
        let light = crate::wallpaper::home_light(self.night);
        d.copy_printed(raw, crop, light, self.print);
        if self.print != self.print_idle {
            self.idle_sharp = d.gfx.blank(d.gfx.screen_w.min(DESIGN_W as i32), d.gfx.screen_h.min(DESIGN_H as i32));
            if self.idle_sharp.tex != 0 {
                d.gfx.stretched_over(&self.idle_sharp);
                d.copy_printed(raw, crop, light, self.print_idle);
            }
        }
        d.gfx.free(&mut raw);
        d.gfx.free(&mut self.settings_ambient);
        self.settings_ambient = d.bake_settings_ambient(self.sharp);
        self.blur_wallpaper(d);
    }

    fn blur_wallpaper(&mut self, d: &mut Draw) {
        if self.sharp.tex == 0 {
            return;
        }
        unsafe { glDisable(GL_BLEND) }
        let mut half = d.gfx.blank(d.gfx.screen_w / 2, d.gfx.screen_h / 2);
        d.gfx.stretched_over(&half);
        d.copy_whole(self.sharp, 1.0, 1.0, 0.0, 0.0);
        let strengths = Self::blur_strengths(d);
        d.gfx.free(&mut self.glass);
        d.gfx.free(&mut self.veil);
        let reach = strengths[4] as f32 / 1000.0;
        self.glass = if d.liquid {
            d.blurred_liquid(half, strengths[0], strengths[1], reach)
        } else {
            d.blurred(half, strengths[0], strengths[1], reach, 1.0)
        };
        self.veil = d.blurred(half, strengths[2], strengths[3], 1.0, 1.0 - VEIL_TINT);
        d.gfx.free(&mut half);
        d.gfx.into_screen();
        d.glass_backdrop = self.glass;
        d.veil_backdrop = self.veil;
        self.blurs_made_with = strengths;
    }

    fn panel_shows_app_grid(&self, now: u32) -> bool {
        !self.dock && self.lab.is_none() && (self.viewport_lower() || self.drop.at(now) > 0.0)
    }

    fn panel_scene_roles(&self, now: u32, panel: Option<PanelScene>) -> (bool, bool) {
        if self.dock || self.lab.is_some() {
            return (false, false);
        }
        match panel {
            Some(PanelScene::Controls { submenu }) => (self.panel_shows_app_grid(now), submenu),
            Some(PanelScene::Inputs) => (true, false),
            None => (false, false),
        }
    }

    pub(crate) fn panel_glass_scenes(&mut self, d: &Draw, now: u32, panel: Option<PanelScene>) -> (Option<GlassScene>, Option<GlassScene>) {
        let (parent, list) = self.panel_scene_roles(now, panel);
        if !parent && !list {
            self.panel_backdrop.clear(d);
            return (None, None);
        }
        // The right half covers both panels, their opening path and Control
        // Center's menu. Capture before either panel can draw over Home.
        let scene = self.panel_backdrop.sample(d, [DESIGN_W * 0.5, 0.0, DESIGN_W * 0.5, DESIGN_H]);
        (scene.filter(|_| parent), scene.filter(|_| list))
    }

    pub(crate) fn glass_home_veil_at(&self, now: u32) -> Option<(Tex, Tex, f32)> {
        let veiled = self.home_veil_at(now);
        if self.veil.tex == 0 || veiled <= 0.0 {
            return None;
        }
        let previous = if self.fading_from.veil.tex != 0 { self.fading_from.veil } else { self.veil };
        Some((self.veil, previous, veiled))
    }

    fn home_veil_at(&self, now: u32) -> f32 {
        self.veil_fade.at(now) * (1.0 - self.idle_wallpaper.at(now))
    }

    pub(crate) fn cover_wallpaper_fade_at(&self, now: u32) -> Option<(Tex, f32)> {
        let fade = self.wallpaper_fade.at(now);
        (self.fading_from.veil.tex != 0 && fade < 1.0).then_some((self.fading_from.veil, fade))
    }

    pub(crate) fn settings_ambient_at(&self, now: u32) -> (Tex, Option<(Tex, f32)>) {
        let fade = self.wallpaper_fade.at(now);
        let old = self.fading_from.settings_ambient;
        (self.settings_ambient, (old.tex != 0 && fade < 1.0).then_some((old, fade)))
    }

    pub(crate) fn glass_wallpaper_fade_at(&self, now: u32) -> Option<(Tex, f32)> {
        let fade = self.wallpaper_fade.at(now);
        (self.fading_from.glass.tex != 0 && fade < 1.0).then_some((self.fading_from.glass, fade))
    }

    pub fn backdrop_bytes(&self) -> usize {
        self.sharp.bytes() + self.idle_sharp.bytes() + self.glass.bytes() + self.veil.bytes() + self.settings_ambient.bytes() + self.fading_from.bytes()
            + self.menu_backdrop.bytes() + self.folder_backdrop.bytes() + self.guide_backdrop.bytes()
            + self.panel_backdrop.bytes() + self.notice_backdrop.bytes()
    }

    pub fn look_changed(&mut self, d: &mut Draw) {
        if Self::blur_strengths(d) != self.blurs_made_with {
            self.blur_wallpaper(d);
        }
        if Self::plate_look(d) != self.plates_made_with {
            d.let_go(|key| key.starts_with("bar:"));
        }
    }

    pub fn set_apps(&mut self, d: &mut Draw, apps: Vec<Shown>, first_row: usize, now: u32, animate_order: bool) {
        let cols = first_row.max(1);
        let bar_count = cols.min(apps.len());
        if apps.iter().eq(self.tiles.iter().map(|tile| &tile.app)) && self.bar_count == bar_count && self.cols == cols {
            return;
        }
        if animate_order && cols == self.cols && bar_count == self.bar_count && !self.dock {
            let (was_lower, was_shift) = (self.viewport_lower(), self.shift.target());
            let duration = if self.reduce_motion { 0.0 } else { d.look.scroll_ms };
            if self.reposition_tiles(&apps, duration, now) {
                self.animate_to_state(d, was_lower, was_shift, now);
                self.align_reorder_with_viewport(duration, now);
                return;
            }
        }
        if self.folder_edit.is_some() { self.cancel_reorder(); }
        let folder_item = self.folder.as_ref().and_then(|(_, tiles)| tiles.get(self.folder_index)).map(|t| t.app.id.clone());
        self.order_slides.clear();
        let focused_id = self.moving.clone().or_else(|| self.tiles.get(self.focus).map(|tile| tile.app.id.clone()));
        let old_place = if self.tiles.is_empty() { (0, 0) } else { self.place_of(self.focus) };
        d.let_go(|key| key.starts_with("tile:") || key.starts_with("icon:"));
        self.icon_backgrounds.clear();
        self.clear_pointer_tilt();
        self.pointer_areas.clear();
        self.cols = cols;
        self.bar_count = bar_count;
        self.tiles = apps.into_iter().map(|app| Tile { gradient: None, bg: app.color, app, focus: Anim::still(0.0), motion: TileMotion::still(0.0) }).collect();
        let kept = focused_id.and_then(|id| self.tiles.iter().position(|tile| tile.app.id == id));
        let near = || {
            let (row, col) = old_place;
            let row = row.min(self.row_count() - 1);
            first_of(row, self.bar_count, self.cols) + col.min(row_len(row, self.tiles.len(), self.bar_count, self.cols).max(1) - 1)
        };
        self.focus = kept.unwrap_or_else(near).min(self.tiles.len().saturating_sub(1));
        if self.menu_app().is_some_and(|id| !self.tiles.iter().any(|tile| tile.app.id == id)) {
            self.cancel_reorder();
        }
        if let Some((name, old)) = &self.folder {
            let name = name.clone();
            let motion: HashMap<_, _> = old.iter().map(|tile| (tile.app.id.clone(), tile.motion)).collect();
            self.folder = self.tiles.iter().find(|t| t.app.inside.is_some() && t.app.title == name).map(|t| (name, Self::folder_tiles(t)));
            self.folder_tilts.clear();
            match &mut self.folder {
                Some((_, inside)) => {
                    for tile in inside.iter_mut() {
                        if let Some(previous) = motion.get(&tile.app.id) { tile.motion = *previous; }
                    }
                    self.folder_index = folder_item.as_ref().and_then(|id| inside.iter().position(|t| &t.app.id == id))
                        .unwrap_or(self.folder_index).min(inside.len().saturating_sub(1));
                    self.folder_page_slide.set((self.folder_index / FOLDER_PAGE_LEN) as f32);
                }
                None if self.zone == Zone::Folder => self.zone = Zone::Rows,
                None => {}
            }
        }
        self.settle(now);
    }

    fn reposition_tiles(&mut self, ordered: &[Shown], duration: f32, now: u32) -> bool {
        let positions: HashMap<&str, usize> = ordered.iter().enumerate().map(|(i, app)| (app.id.as_str(), i)).collect();
        if ordered.len() != self.tiles.len() || positions.len() != self.tiles.len() ||
            self.tiles.iter().map(|tile| tile.app.id.as_str()).collect::<HashSet<_>>().len() != self.tiles.len() ||
            self.tiles.iter().any(|tile| positions.get(tile.app.id.as_str()).is_none_or(|&i| ordered[i] != tile.app))
        {
            return false;
        }
        let active = self.tiles.get(self.focus).and_then(|tile| positions.get(tile.app.id.as_str()).copied());
        let previous: HashMap<String, ([f32; 4], usize, bool)> = if duration > 0.0 {
            self.tiles.iter().enumerate().map(|(i, tile)| {
                let carried = self.order_slides.get(&tile.app.id).is_some_and(|slide| slide.screen_space && slide.active(now));
                (tile.app.id.clone(), (self.order_layout(i, now, true), self.place_of(i).0, carried))
            }).collect()
        } else { HashMap::new() };
        self.tiles.sort_by_key(|tile| positions[tile.app.id.as_str()]);
        self.focus = active.unwrap_or(0);
        self.order_slides.clear();
        self.pointer_areas.clear();
        self.clear_pointer_tilt();
        for (i, tile) in self.tiles.iter().enumerate() {
            let Some(&(from, old_row, carried)) = previous.get(&tile.app.id) else { continue };
            let to = self.order_layout(i, now, false);
            if from != to {
                self.order_slides.insert(tile.app.id.clone(),
                    OrderSlide::to_slot(from, to, carried || old_row != self.place_of(i).0, duration, now));
            }
        }
        true
    }

    fn order_layout(&self, at: usize, now: u32, drawn: bool) -> [f32; 4] {
        let (row, col) = self.place_of(at);
        let lift = self.row_offset(row, now);
        let (x, y) = (tile_left(col) + self.pull_x(row, now), row_top(row) + lift);
        let label = if row == 0 { 0.0 } else { 1.0 };
        let dot_y = open_dot_row_y(row) + lift;
        let slot = [x, y, label, dot_y];
        if let Some(slide) = drawn.then(|| self.order_slides.get(&self.tiles[at].app.id)).flatten() {
            slide.draw_at(slot, now)
        } else { slot }
    }

    fn align_reorder_with_viewport(&mut self, duration: f32, now: u32) {
        if self.order_slides.is_empty() { return; }
        let remaining = self.tiles.iter().enumerate().filter(|(_, tile)| {
            self.order_slides.get(&tile.app.id).is_some_and(|slide| slide.crosses_rows)
        }).filter_map(|(at, _)| self.rows_at.get(self.place_of(at).0))
            .chain([&self.shift, &self.drop]).map(|anim| anim.remaining_ms(now)).max().unwrap_or(0);
        if remaining == 0 { return; }
        let duration = remaining.max(duration.ceil() as u32);
        let settled_at = now.wrapping_add(duration);
        for at in 0..self.tiles.len() {
            let id = &self.tiles[at].app.id;
            if !self.order_slides.get(id).is_some_and(|slide| slide.crosses_rows) { continue; }
            // For crossing tiles only, interpolate between visible endpoints,
            // not toward a slot still off screen. Same-row neighbours stay
            // attached to the Dock/grid as they slide sideways.
            let from = self.order_layout(at, now, true);
            let to = self.order_layout(at, settled_at, false);
            self.order_slides.insert(id.clone(), OrderSlide::through_viewport(from, to, duration as f32, now));
        }
    }

    fn order_motion(&self, now: u32) -> bool {
        self.order_slides.values().any(|slide| slide.active(now))
    }

    fn folder_tiles(tile: &Tile) -> Vec<Tile> {
        tile.app.inside.clone().unwrap_or_default().into_iter().map(|app| Tile { gradient: None, bg: app.color, app, focus: Anim::still(0.0), motion: TileMotion::still(0.0) }).collect()
    }

    fn focused_tile(&self) -> bool {
        self.engaged && !self.in_live && matches!(self.zone, Zone::Rows | Zone::Menu) && !(self.zone == Zone::Menu && self.menu.from_folder)
    }

    fn shows_tile_focus(&self) -> bool {
        self.focused_tile() && (self.zone != Zone::Rows || self.tile_hover != TileHover::OutsideTile)
    }

    fn live_focused(&self) -> bool {
        self.engaged && self.in_live && self.zone == Zone::Rows
    }

    fn lower(&self) -> bool {
        // A folder and its child's context menu are layers over the same
        // grid location; neither changes the root viewport's scroll target.
        self.engaged && matches!(self.zone, Zone::Rows | Zone::Menu | Zone::Folder)
            && (self.place_of(self.focus).0 > 0 || self.in_live)
    }

    pub fn live_preview_box(&self) -> Option<(String, [f32; 4])> {
        if !self.live_focused() {
            return None;
        }
        let shown = &self.live.get(self.live_at)?.shown;
        if shown.id == GUIDE_TILE {
            return None;
        }
        let offset = self.live_offset.target();
        let left = ROWS_EDGE + self.live_at as f32 * (TILE_W + TILE_GAP) - offset;
        let top = self.live_top() - self.shift.target() + self.drop.target() * GRID_DROP;
        let (x, y, w, h) = Self::live_tile_box(left, top, 1.0);
        (y < DESIGN_H && y + h > 0.0).then(|| (shown.id.clone(), [x, y, w, h]))
    }

    fn row_target(&self) -> f32 {
        -self.shift.target() + self.drop.target() * GRID_DROP
    }

    fn place_rows(&mut self) {
        let target = self.row_target();
        self.rows_at = vec![Anim::still(target); self.row_count() + 1];
    }

    fn peel_rows(&mut self, ms: f32, delay: f32, catch_up: f32, curve: &crate::anim::Curve, now: u32) {
        let target = self.row_target();
        self.rows_at.resize(self.row_count() + 1, Anim::still(target));
        for (row, at) in self.rows_at.iter_mut().enumerate().skip(1) {
            let wait = delay * row as f32;
            at.go_after(wait, target, (ms - wait * catch_up).max(ms * 0.3), curve, now);
        }
    }

    fn row_offset(&self, row: usize, now: u32) -> f32 {
        let shift = self.shift.at(now);
        let slide = self.rows_slide(shift, now);
        if row == 0 {
            return slide - shift;
        }
        let grid = self.drop.at(now).clamp(0.0, 1.0);
        // Keep the Dock-to-first-row gap the same on wallpaper and in the
        // expanded grid. The animated grid already adds GRID_DROP when open;
        // make up that offset while it is closed. Leave the Dock itself and
        // the spacing between grid rows unchanged.
        let park = GRID_DROP * (1.0 - grid);
        slide + self.rows_at.get(row).map_or(-shift + self.drop.at(now) * GRID_DROP, |at| at.at(now)) + park
    }

    fn rows_slide(&self, shift: f32, now: u32) -> f32 {
        self.sleep.at(now) * SLEEP_DROP + self.idle_wallpaper.at(now) * (SLEEP_DROP + shift)
    }

    pub(crate) fn can_hide_idle_dock(&self) -> bool {
        !self.dock && self.resting_zone()
    }

    pub(crate) fn idle_wallpaper_active(&self) -> bool {
        self.idle_wallpaper.target() > 0.0
    }

    pub(crate) fn idle_wallpaper_in_view(&self, now: u32) -> bool {
        self.idle_wallpaper_active() || self.idle_wallpaper.at(now) > 0.0
    }

    pub(crate) fn show_idle_wallpaper(&mut self, show: bool, now: u32) -> bool {
        if self.idle_wallpaper_active() == show {
            return false;
        }
        self.clear_pointer_tilt();
        self.pointer_areas.clear();
        let to = if show { 1.0 } else { 0.0 };
        if self.reduce_motion {
            self.idle_wallpaper.set(to);
        } else {
            self.idle_wallpaper.go(to, self.ms(if show { SLEEP_MS } else { WAKE_MS }), &SLEEP_CURVE, now);
        }
        true
    }

    pub fn go_to_sleep(&mut self, clock_at: (f32, f32), now: u32) -> u32 {
        self.sleep_clock = clock_at;
        let ms = self.ms(SLEEP_MS);
        self.sleep.go(1.0, ms, &SLEEP_CURVE, now);
        ms as u32
    }

    pub fn wake(&mut self, now: u32) {
        if self.sleep.target() > 0.0 {
            self.sleep.go(0.0, self.ms(WAKE_MS), &SLEEP_CURVE, now);
        }
    }

    fn live_top(&self) -> f32 {
        row_top(self.row_count()) + LIVE_TITLE_H
    }

    fn live_shift(&self) -> f32 {
        GRID_START_SHIFT.max(self.live_top() - LIVE_BOTTOM + LIVE_BELOW)
    }

    fn shift_for(&self, row: usize, previous: f32) -> f32 {
        if self.in_live {
            return self.live_shift();
        }
        // Return from Live TV to a whole app row, not to its separate scroll position.
        let last = grid_shift_bounds(self.row_count() - 1).0;
        reveal_grid_row(row, previous.min(last))
    }

    fn settle(&mut self, _now: u32) {
        let lower = self.lower();
        let slid = if lower { 1.0 } else { 0.0 };
        let shown = self.shows_tile_focus();
        for (at, tile) in self.tiles.iter_mut().enumerate() {
            tile.motion = TileMotion::still(if shown && at == self.focus { 1.0 } else { 0.0 });
        }
        let (row, col) = self.place_of(self.focus);
        self.shift.set(if lower { self.shift_for(row, self.shift.to_value()) } else { 0.0 });
        let live_shown = self.live_focused();
        for (at, live) in self.live.iter_mut().enumerate() {
            live.tile.focus.set(if live_shown && at == self.live_at { 1.0 } else { 0.0 });
        }
        self.live_offset.set(live_offset(self.live_at, self.live.len(), self.live_slot));
        self.veil_fade.set(slid);
        self.drop.set(slid);
        self.place_rows();
        self.shine_x.set(tile_centre(col));
        self.shine_alpha.set(if shown && row == 0 { 1.0 } else { 0.0 });
        self.status_alpha.set(1.0 - slid);
        for (at, pill) in self.top.iter_mut().enumerate() {
            pill.set(if self.engaged && self.zone == Zone::Top && at == self.top_index { 1.0 } else { 0.0 });
        }
    }

    pub fn set_clock(&mut self, time: String, period: String, date: String) -> bool {
        let clock = (time, period, date);
        if clock == self.clock {
            return false;
        }
        self.clock = clock;
        true
    }

    pub fn toast(&mut self, text: &str, error: bool, now: u32) {
        match self.toast.as_mut() {
            Some(showing) => showing.replace(text, error, now),
            None => self.toast = Some(crate::message::Message::new(text, error, &self.look_for_toast, now)),
        }
    }

    pub(crate) fn viewport_lower(&self) -> bool {
        self.drop.target() > 0.0
    }

    fn update_tile_focus(&mut self, look: &crate::look::Look, now: u32) {
        let shown = self.shows_tile_focus();
        let reduce_motion = self.reduce_motion;
        for (at, tile) in self.tiles.iter_mut().enumerate() {
            let focus = if shown && at == self.focus { 1.0 } else { 0.0 };
            tile.motion.lift_to(focus, look, reduce_motion, now);
        }
    }

    fn animate_focus(&mut self, d: &Draw, now: u32) {
        let look = &d.look;
        let shown = self.shows_tile_focus();
        let focus_ms = self.ms(look.focus_ms);
        self.update_tile_focus(look, now);
        let chosen = self.visible_folder_focus();
        if let Some((_, tiles)) = self.folder.as_mut() {
            for (i, tile) in tiles.iter_mut().enumerate() {
                tile.motion.lift_to(f32::from(Some(i) == chosen), look, self.reduce_motion, now);
            }
        }
        self.update_top_focus(look, now);
        let live_shown = self.live_focused();
        for (at, live) in self.live.iter_mut().enumerate() {
            let focus = if live_shown && at == self.live_at { 1.0 } else { 0.0 };
            live.tile.focus.go(focus, focus_ms, &EASE_OUT, now);
        }
        let (row, col) = self.place_of(self.focus);
        let shine = if shown && row == 0 { 1.0 } else { 0.0 };
        if row == 0 {
            self.shine_x.go(tile_centre(col), self.ms(look.scroll_ms), &EASE_SCROLL, now);
        }
        self.shine_alpha.go(shine, self.ms(200.0), &EASE, now);
    }

    fn update_top_focus(&mut self, look: &crate::look::Look, now: u32) {
        // Shortcut buttons share their focus lift across input types.
        for (at, pill) in self.top.iter_mut().enumerate() {
            let want = if self.engaged && self.zone == Zone::Top && at == self.top_index { 1.0 } else { 0.0 };
            if self.reduce_motion {
                pill.set(want);
            } else {
                focus_row(pill, want, (look.row_lift_ms, look.row_lift_bounce), now);
            }
        }
    }

    fn animate_to_state(&mut self, d: &Draw, was_lower: bool, was_shift: f32, now: u32) {
        self.update_reorder_visual(now);
        self.animate_focus(d, now);
        // Menu navigation owns its focus; it must not scroll the Home grid
        // back to the row of the tile that opened it.
        if self.zone == Zone::Menu { return; }
        let look = &d.look;
        let offset = live_offset(self.live_at, self.live.len(), self.live_slot);
        self.live_offset.scroll_to(offset, self.ms(look.scroll_ms), now);
        let lower = self.lower();
        let row = self.place_of(self.focus).0;
        let shift = if lower { self.shift_for(row, was_shift) } else { 0.0 };
        self.animate_viewport(look, shift, was_lower, was_shift, now);
    }

    pub(crate) fn wheel(&mut self, rows: i32, look: &crate::look::Look, now: u32) -> bool {
        if rows == 0 || self.dock || self.reordering() {
            return false;
        }
        if self.zone == Zone::Menu && self.menu.folders && self.current_menu().len() > MENU_VISIBLE_ROWS {
            let before = self.menu.index;
            self.select_menu_index(self.menu.index.saturating_add_signed(rows as isize), now);
            return self.menu.index != before;
        }
        if self.zone == Zone::Folder {
            let count = self.folder.as_ref().map_or(0, |(_, apps)| apps.len());
            let current = self.folder_index / FOLDER_PAGE_LEN;
            let next = current.saturating_add_signed(rows.signum() as isize).min(folder_page_count(count) - 1);
            if next == current { return false; }
            let local = self.folder_index % FOLDER_PAGE_LEN;
            self.folder_index = (next * FOLDER_PAGE_LEN + local).min(count.saturating_sub(1));
            self.folder_tilts.clear();
            self.follow_folder_focus(self.ms(look.scroll_ms), now);
            return true;
        }
        if !self.resting_zone() {
            return false;
        }
        let mut stops: Vec<f32> = (0..self.row_count()).map(|row| grid_shift_bounds(row).0).collect();
        if !self.live.is_empty() {
            stops.push(self.live_shift());
        }
        stops.dedup();
        let before = self.shift.to_value();
        let step = rows.unsigned_abs() as usize;
        let next = if rows > 0 {
            let first = stops.partition_point(|&y| y <= before);
            stops[(first + step - 1).min(stops.len() - 1)]
        } else {
            let first = stops.partition_point(|&y| y < before);
            stops[first.saturating_sub(step)]
        };
        if before == next {
            return false;
        }
        // Wheel scroll does not move D-pad focus. Let any visible tilt
        // release instead of snapping while the viewport starts moving.
        self.update_pointer_tilt(None, None, now);
        self.animate_viewport(look, next, self.viewport_lower(), before, now);
        true
    }

    fn begin_folder_edit(&mut self, id: String) {
        let Some((_, tiles)) = self.folder.as_ref() else { return; };
        self.folder_edit = Some(FolderEdit { id, original: tiles.iter().map(|t| t.app.id.clone()).collect(), edge: 0 });
        self.folder_slides.clear();
        self.folder_tilts.clear();
        self.reorder_drag = Default::default();
        self.reorder_press.clear();
        self.tile_hover = TileHover::Navigation;
    }

    fn restore_folder_order(&mut self) {
        let Some(edit) = self.folder_edit.take() else { return; };
        if let Some((_, tiles)) = self.folder.as_mut() {
            let rank: HashMap<_, _> = edit.original.iter().enumerate().map(|(i, id)| (id.as_str(), i)).collect();
            tiles.sort_by_key(|tile| rank.get(tile.app.id.as_str()).copied().unwrap_or(usize::MAX));
            self.folder_index = tiles.iter().position(|tile| tile.app.id == edit.id)
                .unwrap_or(self.folder_index).min(tiles.len().saturating_sub(1));
        }
    }

    fn folder_order_move(&mut self, to: usize, now: u32) -> bool {
        let from = self.folder_index;
        let Some((_, tiles)) = self.folder.as_mut() else { return false; };
        if from == to || from >= tiles.len() || to >= tiles.len() { return false; }
        let first = from.min(to);
        let last = from.max(to);
        let mut origins = HashMap::new();
        for (i, tile) in tiles.iter().enumerate().take(last + 1).skip(first) {
            let [x, y, _, _] = folder_slot(i, 0.0);
            let slot = [x, y, 1.0, y];
            let old = self.folder_slides.get(&tile.app.id).map_or(slot, |slide| slide.draw_at(slot, now));
            origins.insert(tile.app.id.clone(), old);
        }
        let carried = tiles.remove(from);
        let id = carried.app.id.clone();
        tiles.insert(to, carried);
        if !self.reduce_motion {
            for (i, tile) in tiles.iter().enumerate().take(last + 1).skip(first) {
                let [x, y, _, _] = folder_slot(i, 0.0);
                let slot = [x, y, 1.0, y];
                if let Some(old) = origins.get(&tile.app.id).filter(|_| tile.app.id != id) {
                    self.folder_slides.insert(tile.app.id.clone(), OrderSlide::to_slot(*old, slot, false, 200.0, now));
                }
            }
        }
        self.folder_slides.remove(&id);
        self.folder_index = to;
        self.follow_folder_focus(self.ms(260.0), now);
        true
    }

    fn folder_carry_base(&self, now: u32) -> [f32; 2] {
        let [x, y, w, h] = folder_slot(self.folder_index, self.folder_page_slide.at(now));
        [x + w * 0.5, y + h * 0.5]
    }

    fn folder_edit_key(&mut self, key: Key, now: u32) -> Option<Action> {
        let id = self.folder_edit.as_ref()?.id.clone();
        let hash = ink_key(&id);
        if key.is_direction() || key == Key::Ok {
            let centre = self.folder_carry_base(now);
            let ms = if self.reduce_motion { 0.0 } else { REORDER_OUT_MS as f32 };
            self.reorder_drag.handoff(hash, centre, ms, now);
        }
        match key {
            Key::Ok => {
                let edit = self.folder_edit.take()?;
                if !self.reduce_motion { self.reorder_press.trigger(hash, now); }
                let (name, tiles) = self.folder.as_ref()?;
                let order: Vec<_> = tiles.iter().map(|tile| tile.app.id.clone()).collect();
                (order != edit.original).then(|| Action::FolderOrder(name.clone(), order))
            }
            Key::Back => {
                // Only one tile was moved in the draft; moving it back also
                // restores every displaced neighbour in its original order.
                if let Some(to) = self.folder_edit.as_ref().and_then(|edit| edit.original.iter().position(|a| a == &id)) {
                    self.folder_order_move(to, now);
                }
                self.restore_folder_order();
                let centre = self.folder_carry_base(now);
                let ms = if self.reduce_motion { 0.0 } else { REORDER_OUT_MS as f32 };
                self.reorder_drag.handoff(hash, centre, ms, now);
                self.reorder_press.clear();
                self.follow_folder_focus(self.ms(260.0), now);
                None
            }
            Key::Left | Key::Right | Key::Up | Key::Down => {
                if let Some(edit) = self.folder_edit.as_mut() { edit.edge = 0; }
                let count = self.folder.as_ref()?.1.len();
                let next = folder_move(self.folder_index, key, count);
                self.folder_order_move(next, now);
                None
            }
            _ => None,
        }
    }

    fn drag_folder_tile(&mut self, raw: [f32; 2], now: u32) -> bool {
        let Some(id) = self.folder_edit.as_ref().map(|edit| ink_key(&edit.id)) else { return false; };
        let base = self.folder_carry_base(now);
        let centre = self.reorder_drag.centre(id, base, true, now);
        let left = (DESIGN_W - FOLDER_PANEL_W) * 0.5;
        let right = left + FOLDER_PANEL_W;
        let bottom = FOLDER_PANEL_TOP + FOLDER_PANEL_H;
        let Some(point) = self.reorder_drag.sample(raw, centre, [left, FOLDER_PANEL_TOP, right, bottom]) else { return false; };
        let edge = folder_drag_edge(point[0]);
        let sliding = self.folder_page_slide.busy(now);
        // One flip per edge entry. Keep the floating face attached to the
        // pointer while the page and its other tiles travel underneath it.
        let flip = if let Some(edit) = self.folder_edit.as_mut() {
            if edge == 0 { edit.edge = 0; }
            let entered = edge != 0 && edge != edit.edge && !sliding;
            if entered { edit.edge = edge; }
            entered
        } else { false };
        let count = self.folder.as_ref().map_or(0, |(_, tiles)| tiles.len());
        let page = self.folder_index / FOLDER_PAGE_LEN;
        if flip && count > 0 {
            let next = page.saturating_add_signed(edge as isize).min(folder_page_count(count) - 1);
            if next != page {
                let row = ((point[1] - FOLDER_PANEL_TOP - FOLDER_HEADER_H) / FOLDER_ROW_STEP)
                    .floor().clamp(0.0, (FOLDER_ROWS_IN_VIEW - 1) as f32) as usize;
                let col = if edge > 0 { 0 } else { FOLDER_COLUMNS - 1 };
                self.folder_order_move((next * FOLDER_PAGE_LEN + row * FOLDER_COLUMNS + col).min(count - 1), now);
            }
            return true;
        }
        if sliding || edge != 0 { return true; }
        let first = page * FOLDER_PAGE_LEN;
        if let Some(target) = (first..(first + FOLDER_PAGE_LEN).min(count))
            .find(|&i| crate::pointer::reorder_slot(point, folder_slot(i, page as f32), [FOLDER_PANEL_TOP, bottom]))
        {
            self.folder_order_move(target, now);
        }
        true
    }

    fn follow_folder_focus(&mut self, ms: f32, now: u32) {
        let page = (self.folder_index / FOLDER_PAGE_LEN) as f32;
        if self.folder_page_slide.to_value() != page {
            self.folder_page_slide.go(page, ms, &EASE_SCROLL, now);
            self.pointer_areas.clear();
        }
    }

    fn animate_viewport(&mut self, look: &crate::look::Look, shift: f32, was_lower: bool, was_shift: f32, now: u32) {
        let lower = shift > 0.0;
        let slid = if lower { 1.0 } else { 0.0 };
        if lower != was_lower {
            self.shift.go(shift, self.ms(if lower { look.down_ms } else { look.up_ms }), &if lower { [look.down_x1, look.down_y1, look.down_x2, look.down_y2] } else { [look.up_x1, look.up_y1, look.up_x2, look.up_y2] }, now);
            self.veil_fade.go(slid, self.ms(if lower { look.veil_down_ms } else { look.veil_up_ms }), &EASE_VEIL, now);
            let dock_ms = self.ms(if lower { look.down_ms } else { look.up_ms });
            self.drop.go(slid, dock_ms, &if lower { [look.down_x1, look.down_y1, look.down_x2, look.down_y2] } else { [look.up_x1, look.up_y1, look.up_x2, look.up_y2] }, now);
            let delay = self.ms(if lower { look.peel_down_ms } else { look.peel_up_ms });
            let curve = if lower { [look.peel_down_x1, look.peel_down_y1, look.peel_down_x2, look.peel_down_y2] } else { [look.peel_up_x1, look.peel_up_y1, look.peel_up_x2, look.peel_up_y2] };
            self.peel_rows(dock_ms, delay, look.peel_catch, &curve, now);
            self.status_alpha.go_after(self.ms(if lower { look.hide_top_wait_ms } else { look.show_top_wait_ms }), 1.0 - slid, self.ms(look.fade_ms), &EASE, now);
        } else if shift != was_shift {
            let ms = self.ms(look.scroll_ms);
            self.shift.scroll_to(shift, ms, now);
            let target = self.row_target();
            self.rows_at.resize(self.row_count() + 1, Anim::still(target));
            for at in self.rows_at.iter_mut().skip(1) {
                at.scroll_to(target, ms, now);
            }
        }
    }

    fn start_move(&mut self, key: Key, now: u32) {
        if self.mv.active {
            return;
        }
        let name = match key {
            Key::Left => "Left",
            Key::Right => "Right",
            Key::Up => "Up",
            Key::Down => "Down",
            Key::Ok => "OK",
            Key::Back => "Back",
            Key::Digit(_) => "Digit",
        };
        self.mv = Move { active: true, name, started: now, last: now, ..Move::default() };
    }

    pub fn can_hold(&self) -> bool {
        self.tile_hover != TileHover::OutsideTile && (!self.engaged || self.hold_context_target().is_some())
    }

    pub(crate) fn hold_context_target(&self) -> Option<(bool, String)> {
        if !self.engaged || self.dock || self.tile_hover == TileHover::OutsideTile || self.reordering() {
            return None;
        }
        match self.zone {
            Zone::Folder => self.folder.as_ref().and_then(|(_, inside)| inside.get(self.folder_index))
                .map(|tile| (true, tile.app.id.clone())),
            Zone::Rows if self.moving.is_none() && !self.in_live => self.tiles.get(self.focus)
                .map(|tile| (false, tile.app.id.clone())),
            _ => None,
        }
    }

    pub(crate) fn focused_live_press_id(&self) -> Option<&str> {
        if !self.live_focused() { return None; }
        self.live.get(self.live_at).map(|tile| tile.shown.id.as_str())
    }

    pub(crate) fn pointer_live_press_id(&self, target: HomePointerTarget) -> Option<&str> {
        let PointerRegion::Live(at) = target.region else { return None; };
        (self.pointer_region(target.region) == Some(target)).then_some(())?;
        self.live.get(at).map(|tile| tile.shown.id.as_str())
    }

    pub(crate) fn press_tile(&mut self, id: &str, now: u32) -> bool {
        if self.reduce_motion {
            return false;
        }
        self.launch_tile_return = None;
        self.tile_press = Some(TilePress { id: id.to_owned(), began: now, pop: None, launching: false, painted: Cell::new(None) });
        true
    }

    pub(crate) fn clear_tile_press(&mut self) -> bool {
        if self.tile_press.as_ref().is_some_and(|press| press.pop.is_none() && !press.launching) {
            return self.reset_tile_press();
        }
        false
    }

    pub(crate) fn reset_tile_press(&mut self) -> bool {
        self.tile_press.take().is_some()
    }

    pub(crate) fn cancel_tile_launch(&mut self, id: &str) -> bool {
        if self.tile_press.as_ref().is_some_and(|press| press.id == id && press.launching) {
            return self.reset_tile_press();
        }
        false
    }

    pub(crate) fn release_tile_for_launch(&mut self, id: &str, now: u32) {
        if self.reduce_motion { return; }
        if let Some(press) = self.tile_press.as_mut().filter(|press| press.id == id && press.pop.is_none() && !press.launching) {
            press.pop = Some((now, press.scale(now)));
        } else {
            // A numeric shortcut can activate without a down/hold phase.
            self.tile_press = Some(TilePress { id: id.to_owned(), began: now,
                pop: Some((now, TILE_DIP)), launching: false, painted: Cell::new(None) });
        }
    }

    pub(crate) fn commit_tile_press(&mut self, id: &str) {
        if let Some(press) = self.tile_press.as_mut().filter(|press| press.id == id) {
            press.launching = true;
        }
    }

    pub(crate) fn leave_folder_for_launch(&mut self) {
        if self.zone == Zone::Folder {
            self.zone = Zone::Rows;
        }
    }

    pub fn hold(&mut self, d: &Draw, now: u32) {
        let (was_lower, was_shift) = (self.viewport_lower(), self.shift.to_value());
        if self.hold_focused(now) {
            self.clear_pointer_tilt();
            self.pointer_areas.clear();
            self.animate_to_state(d, was_lower, was_shift, now);
        }
    }

    fn hold_focused(&mut self, now: u32) -> bool {
        let Some((from_folder, id)) = self.hold_context_target() else { return false };
        self.open_menu_at(from_folder, now);
        if let Some(press) = self.tile_press.as_mut().filter(|press| press.id == id && press.pop.is_none()) {
            press.pop = Some((now, press.scale(now)));
        }
        true
    }

    #[cfg(test)]
    fn open_menu(&mut self, from_folder: bool) {
        self.open_menu_at(from_folder, 0);
    }

    fn open_menu_at(&mut self, from_folder: bool, now: u32) {
        let anchor = if from_folder {
            let region = PointerRegion::Folder(self.folder_index);
            self.pointer_areas.iter().rev().find(|area| area.region == region).map(|area| area.rect)
        } else {
            // The opening tile becomes flat before the menu is painted.
            // Anchor to that face, not the cursor tilt's displaced bounding box.
            let (x, y, w, h, _) = self.tile_box(self.focus, now);
            Some([x, y, w, h])
        };
        let pointer_app = (!from_folder).then(|| self.tiles.get(self.focus).map(|tile| tile.app.id.clone())).flatten();
        self.menu_light_source = if from_folder {
            self.folder.as_ref().and_then(|(_, tiles)| tiles.get(self.folder_index))
                .map(|tile| (true, tile.app.id.clone()))
        } else {
            pointer_app.as_ref().map(|id| (false, id.clone()))
        };
        let from_dock = !from_folder && self.place_of(self.focus).0 == 0;
        self.menu = Menu { pointer_app, from_folder, folders: false, confirm: false, index: 0, anchor, align_bottom: false, first: 0, scroll: Anim::still(0.0), opened_at: Some(now), slide: None, lift: FocusSet::default() };
        // Keep one adjoining edge across menu pages, chosen from the painted tile.
        // Dock slots can be at the top of the screen when the Home grid is open.
        let parent_height = menu_height(self.current_menu().len());
        self.menu.align_bottom = anchor.is_some_and(|[_, y, _, h]| {
            (from_dock && y + h * 0.5 >= DESIGN_H * 0.5)
                || y + parent_height > DESIGN_H - MENU_EDGE_Y
        });
        self.zone = Zone::Menu;
    }

    fn current_menu(&self) -> Vec<MenuItem> {
        if !self.menu.from_folder && self.menu_app().is_some_and(|id| self.tiles.iter()
            .any(|tile| tile.app.id == id && tile.app.inside.is_some()))
        {
            return vec![MenuItem::Edit, MenuItem::Rename];
        }
        let id = if self.menu.from_folder {
            self.folder.as_ref().and_then(|(_, tiles)| tiles.get(self.folder_index)).map(|tile| tile.app.id.as_str())
        } else { self.menu_app() };
        let can_uninstall = id.is_some_and(crate::root::can_uninstall);
        menu_items(self.menu.from_folder, self.menu.folders, can_uninstall, self.folder_targets.len())
    }

    fn menu_app(&self) -> Option<&str> {
        self.moving.as_deref().or(self.menu.pointer_app.as_deref())
    }

    pub(crate) fn reordering(&self) -> bool {
        self.moving.is_some() || self.folder_edit.is_some()
    }

    fn carried_id(&self) -> Option<&String> {
        self.moving.as_ref().or_else(|| self.folder_edit.as_ref().map(|edit| &edit.id))
    }

    pub(crate) fn visible_tile_ids(&self) -> impl Iterator<Item = &str> {
        self.tiles.iter().map(|tile| tile.app.id.as_str())
    }

    pub(crate) fn cancel_reorder(&mut self) {
        self.reset_tile_press();
        self.reorder_press.clear();
        let folder_was_editing = self.folder_edit.is_some();
        self.restore_folder_order();
        self.folder_slides.clear();
        let was_reordering = self.moving.take().is_some() || folder_was_editing;
        self.reorder_visual = None;
        self.reorder_drag = Default::default();
        self.order_slides.clear();
        let had_pointer_menu = self.menu.pointer_app.take().is_some();
        if self.zone == Zone::Menu && (was_reordering || had_pointer_menu) {
            self.zone = Zone::Rows;
        }
        if was_reordering || had_pointer_menu {
            self.pointer_areas.clear();
            self.clear_pointer_tilt();
        }
    }

    pub fn key(&mut self, d: &Draw, key: Key, now: u32) -> Option<Action> {
        self.key_from(d, key, KeySource::Dpad, now)
    }

    pub fn key_from(&mut self, d: &Draw, key: Key, source: KeySource, now: u32) -> Option<Action> {
        if self.reordering() && source != KeySource::Dpad {
            return None;
        }
        let (was_lower, was_shift) = (self.viewport_lower(), self.shift.to_value());
        let was_in_rows = self.in_rows().then_some(self.focus);
        let was_in_folder = (self.zone == Zone::Folder).then_some(self.folder_index);
        if source == KeySource::Dpad {
            self.top_pointer_expanded = false;
        }
        let was_in_menu = self.zone == Zone::Menu;
        let reveal_only = self.resume_tile_navigation(&key);
        let action = if reveal_only { None } else { self.react_at(key, now) };
        if source == KeySource::Dpad && key.is_direction() && self.zone == Zone::Folder {
            self.follow_folder_focus(self.ms(d.look.scroll_ms), now);
        }
        // The glass lab still demonstrates the old directional stretch.
        // Normal remote input lifts like hover.
        if let Some(from) = was_in_rows.filter(|_| key.is_direction() && !self.reduce_motion && source == KeySource::Animated) {
            self.tile_moved(from, key, &d.look, now);
        }
        if self.zone != Zone::Menu && (self.lower() != was_lower || self.shift.to_value() != was_shift || self.focus_changed) {
            self.start_move(key, now);
        }
        self.focus_changed = false;
        if was_in_menu && key == Key::Back && self.zone != Zone::Menu {
            self.animate_focus(d, now);
        } else {
            self.animate_to_state(d, was_lower, was_shift, now);
        }
        if key.is_direction() || matches!(key, Key::Back | Key::Ok | Key::Digit(_)) {
            self.update_pointer_tilt(None, None, now);
            // D-pad never picks up a tilt from a previous hover of the tile
            // that has just gained navigation focus.
            self.directional_tile_feedback(was_in_rows, key, source, &d.look, now);
            if self.zone == Zone::Folder && was_in_folder.is_some() && !self.reordering() {
                self.update_folder_pointer(None, None, now);
                if source == KeySource::Dpad && key.is_direction() && !self.reduce_motion {
                    if let (Some(from), Some((_, tiles))) = (was_in_folder, self.folder.as_mut()) {
                        self.folder_tilts.navigate(tiles, from, self.folder_index, key, &d.look, now);
                    }
                } else if key != Key::Ok {
                    self.folder_tilts.directional_tilt = None;
                }
            } else if was_in_folder.is_some() {
                self.folder_tilts.clear();
            }
        }
        action
    }

    fn directional_tile_feedback(&mut self, was_in_rows: Option<usize>, key: Key, source: KeySource, look: &crate::look::Look, now: u32) {
        let in_rows = self.in_rows();
        if source == KeySource::Dpad && key.is_direction() && !self.reduce_motion && self.lab.is_none() && in_rows {
            if let Some(from) = was_in_rows {
                self.tile_tilts.navigate(&mut self.tiles, from, self.focus, key, look, now);
            } else {
                self.tile_tilts.returning_tilts.retain(|r| r.tile != self.focus);
            }
        } else {
            let focused = self.shows_tile_focus().then_some(self.focus);
            self.tile_tilts.returning_tilts.retain(|r| Some(r.tile) != focused);
            if !in_rows || !key.is_direction() { self.tile_tilts.directional_tilt = None; }
        }
    }

    pub(crate) fn release_directional_key(&mut self, key: Key, now: u32) -> bool {
        let home = self.tile_tilts.release_edge(&self.tiles, key, now);
        let folder = self.folder.as_ref().is_some_and(|(_, tiles)| self.folder_tilts.release_edge(tiles, key, now));
        home || folder
    }

    pub(crate) fn pointer_left_tile(&self) -> bool {
        self.tile_hover == TileHover::OutsideTile
    }

    fn resume_tile_navigation(&mut self, key: &Key) -> bool {
        let reveal_only = self.tile_hover == TileHover::OutsideTile && *key == Key::Ok;
        self.tile_hover = TileHover::Navigation;
        reveal_only
    }

    fn in_rows(&self) -> bool {
        self.engaged && self.zone == Zone::Rows && !self.in_live && self.moving.is_none() && self.focus < self.tiles.len()
    }

    fn tile_moved(&mut self, from: usize, key: Key, look: &crate::look::Look, now: u32) {
        let (axis, toward) = match key {
            Key::Left => (Axis::Across, -1.0),
            Key::Right => (Axis::Across, 1.0),
            Key::Up => (Axis::Down, -1.0),
            Key::Down => (Axis::Down, 1.0),
            _ => return,
        };
        if self.in_rows() && self.focus != from {
            self.tiles[self.focus].motion.arrived(axis, toward, look, now);
        } else if self.in_rows() && axis == Axis::Across {
            self.pulled_row = self.place_of(from).0;
            self.row_pull.kick(toward * look.row_end_pull, 420.0, look.row_end_bounce, now);
            self.tiles[from].motion.hit_the_end(axis, toward, look, now);
        }
    }

    fn pull_x(&self, row: usize, now: u32) -> f32 {
        if row == self.pulled_row { self.row_pull.at(now) } else { 0.0 }
    }

    #[cfg(test)]
    fn react(&mut self, key: Key) -> Option<Action> { self.react_at(key, 0) }

    fn react_at(&mut self, key: Key, now: u32) -> Option<Action> {
        if let Key::Digit(n) = key {
            if self.moving.is_some() || !matches!(self.zone, Zone::Rows | Zone::Top) || n == 0 || n > 6 || n > self.bar_count {
                return None;
            }
            self.engaged = true;
            self.in_live = false;
            self.zone = Zone::Rows;
            self.set_focus(n - 1);
            return self.open_focused();
        }
        if !self.engaged {
            self.engaged = true;
            self.focus_changed = true;
            return None;
        }
        match self.zone {
            Zone::Top => {
                match key {
                    Key::Left => self.top_index = self.top_index.saturating_sub(1),
                    Key::Right => self.top_index = (self.top_index + 1).min(TOP_ITEMS.len() - 1),
                    Key::Down | Key::Back => self.zone = Zone::Rows,
                    Key::Ok => return Some(Action::Top(TOP_ITEMS[self.top_index].0)),
                    _ => {}
                }
                self.focus_changed = true;
                None
            }
            Zone::Menu => self.menu_key(key, now),
            Zone::Folder => {
                if self.folder_edit.is_some() { return self.folder_edit_key(key, now); }
                let count = self.folder.as_ref().map_or(0, |(_, inside)| inside.len());
                match key {
                    Key::Left | Key::Right | Key::Up | Key::Down => {
                        self.folder_index = folder_move(self.folder_index, key, count);
                    }
                    Key::Back => self.zone = Zone::Rows,
                    Key::Ok => {
                        let id = self.folder.as_ref().and_then(|(_, inside)| inside.get(self.folder_index)).map(|t| t.app.id.clone());
                        // Keep the folder visible so the selected tile can
                        // rebound before the application handoff.
                        return id.map(Action::Open);
                    }
                    _ => {}
                }
                None
            }
            Zone::Rows => self.rows_key(key, now),
        }
    }

    fn set_focus(&mut self, at: usize) {
        if at != self.focus {
            self.focus = at;
            self.focus_changed = true;
        }
    }

    fn open_focused(&mut self) -> Option<Action> {
        let tile = self.tiles.get(self.focus)?;
        if tile.app.inside.is_some() {
            self.folder = Some((tile.app.title.clone(), Self::folder_tiles(tile)));
            self.folder_index = 0;
            self.folder_edit = None;
            self.folder_slides.clear();
            self.folder_tilts.clear();
            self.tile_hover = TileHover::Navigation;
            self.folder_page_slide.set(0.0);
            self.folder_motion.open = false;
            self.zone = Zone::Folder;
            return None;
        }
        Some(Action::Open(tile.app.id.clone()))
    }

    fn rows_key(&mut self, key: Key, now: u32) -> Option<Action> {
        if self.tiles.is_empty() {
            if key == Key::Up {
                self.zone = Zone::Top;
            }
            return None;
        }
        if let Some(id) = self.moving.clone() {
            if key.is_direction() || matches!(key, Key::Ok | Key::Back) {
                if let Some(at) = self.tiles.iter().position(|tile| tile.app.id == id) {
                    let centre = self.reorder_tile_centre(at, now);
                    self.reorder_drag.handoff(ink_key(&id), centre,
                        if self.reduce_motion { 0.0 } else { REORDER_OUT_MS as f32 }, now);
                }
            }
            return match key {
                Key::Left | Key::Right => {
                    let at = self.tiles.iter().position(|tile| tile.app.id == id)?;
                    let next = moved(at, key, self.tiles.len(), self.bar_count, self.cols);
                    (next != at).then(|| Action::Move(id, next as isize - at as isize))
                }
                Key::Up => Some(Action::Move(id, -(self.cols as isize))),
                Key::Down => Some(Action::Move(id, self.cols as isize)),
                Key::Ok | Key::Back => {
                    if key == Key::Ok && !self.reduce_motion {
                        self.reorder_press.trigger(ink_key(&id), now);
                    } else {
                        self.reorder_press.clear();
                    }
                    self.moving = None;
                    self.focus_changed = true;
                    Some(Action::FinishMove(key == Key::Ok))
                }
                Key::Digit(_) => None,
            };
        }
        if self.in_live {
            return self.live_key(key);
        }
        let row = self.place_of(self.focus).0;
        match key {
            Key::Down if row + 1 == self.row_count() && !self.live.is_empty() => {
                self.in_live = true;
                self.live_at = self.place_of(self.focus).1.min(self.live.len() - 1);
                self.focus_changed = true;
            }
            Key::Ok => return self.open_focused(),
            Key::Up if row == 0 => {
                self.zone = Zone::Top;
                self.focus_changed = true;
            }
            Key::Back => {
                if row > 0 {
                    let col = self.place_of(self.focus).1;
                    self.set_focus(col.min(self.bar_count.saturating_sub(1)));
                }
            }
            _ => self.set_focus(moved(self.focus, key, self.tiles.len(), self.bar_count, self.cols)),
        }
        None
    }

    fn live_key(&mut self, key: Key) -> Option<Action> {
        let last_row = self.row_count() - 1;
        match key {
            Key::Left if self.live_at > 0 => self.live_at -= 1,
            Key::Right if self.live_at + 1 < self.live.len() => self.live_at += 1,
            Key::Up => {
                self.in_live = false;
                self.focus = first_of(last_row, self.bar_count, self.cols) + self.live_at.min(row_len(last_row, self.tiles.len(), self.bar_count, self.cols).max(1) - 1);
            }
            Key::Back => {
                self.in_live = false;
                self.focus = self.live_at.min(self.bar_count.saturating_sub(1));
            }
            Key::Ok => {
                let id = &self.live.get(self.live_at)?.shown.id;
                return Some(if id == GUIDE_TILE { Action::Guide } else { Action::Channel(id.clone()) });
            }
            _ => return None,
        }
        self.focus_changed = true;
        None
    }

    fn select_menu_index(&mut self, index: usize, now: u32) {
        let count = self.current_menu().len();
        self.menu.index = index.min(count.saturating_sub(1));
        self.menu.first = self.menu.first
            .clamp(self.menu.index.saturating_sub(MENU_VISIBLE_ROWS - 1), self.menu.index)
            .min(count.saturating_sub(MENU_VISIBLE_ROWS));
        self.menu.scroll.scroll_to(self.menu.first as f32, self.ms(195.0), now);
        self.menu.confirm = false;
    }

    fn move_menu_page(&mut self, to_sub: bool, now: u32) {
        let from_height = self.menu.slide.as_ref().map_or_else(
            || menu_height(self.current_menu().len()), |motion| motion.height(now));
        let from_sub = self.menu.folders;
        let from_first = self.menu.scroll.at(now);
        let mut from = self.menu.slide.as_ref().map_or_else(|| {
            let mut poses = [MenuPagePose::default(); 2];
            poses[usize::from(from_sub)].alpha = 1.0;
            poses
        }, |motion| motion.poses(now));
        let live = &mut from[usize::from(to_sub)];
        if live.alpha <= 0.01 && !self.menu.slide.as_ref().is_some_and(|motion| motion.active(now)) {
            live.dx = if to_sub { MENU_PAGE_X } else { -MENU_PAGE_X };
        }
        self.menu.folders = to_sub;
        self.menu.lift = FocusSet::default();
        self.menu.first = 0;
        self.menu.scroll.set(0.0);
        self.menu.index = if to_sub { 0 } else { 1 };
        self.menu.confirm = false;
        self.menu.slide = (!self.reduce_motion).then(|| MenuPageMotion {
            since: now, from, from_height, from_first, to_height: menu_height(self.current_menu().len()), to_sub,
        });
        self.pointer_areas.clear();
    }

    fn dismiss_context_menu(&mut self) {
        self.menu.pointer_app = None;
        self.tile_press = None;
        self.zone = if self.menu.from_folder { Zone::Folder } else { Zone::Rows };
        self.pointer_areas.clear();
    }

    pub(crate) fn context_backdrop_at(&self, x: f32, y: f32, now: u32) -> Option<u32> {
        if self.zone != Zone::Menu { return None; }
        let ([mx, my, w, h], scale) = self.context_menu_pose(now, self.current_menu().len());
        (!crate::pointer::within_rounded(x, y, [mx, my, w, h], 42.0 * scale))
            .then_some(self.menu.opened_at).flatten()
    }

    pub(crate) fn click_context_backdrop(&mut self, d: &Draw, opened_at: u32, now: u32) -> bool {
        if self.zone != Zone::Menu || self.menu.opened_at != Some(opened_at) { return false; }
        self.dismiss_context_menu();
        self.animate_focus(d, now);
        true
    }

    fn menu_key(&mut self, key: Key, now: u32) -> Option<Action> {
        let items = self.current_menu();
        match key {
            Key::Up => self.select_menu_index(self.menu.index.saturating_sub(1), now),
            Key::Down => self.select_menu_index(self.menu.index.saturating_add(1), now),
            Key::Left if self.menu.folders => {
                self.move_menu_page(false, now);
            }
            Key::Back => {
                if self.menu.folders {
                    self.move_menu_page(false, now);
                } else {
                    self.dismiss_context_menu();
                }
            }
            Key::Right if items.get(self.menu.index) == Some(&MenuItem::AddToFolder) => {
                self.move_menu_page(true, now);
            }
            Key::Ok => {
                let pick = *items.get(self.menu.index)?;
                if self.menu.from_folder {
                    let id = self.folder.as_ref()?.1.get(self.folder_index)?.app.id.clone();
                    if pick == MenuItem::Uninstall && !self.menu.confirm {
                        self.menu.confirm = true;
                        return None;
                    }
                    self.dismiss_context_menu();
                    return match pick {
                        MenuItem::Edit => { self.begin_folder_edit(id); None }
                        MenuItem::TakeOut => Some(Action::FolderOut(id)),
                        MenuItem::Remove => Some(Action::Remove(id)),
                        MenuItem::Uninstall => Some(Action::Uninstall(id)),
                        _ => None,
                    };
                }
                if pick == MenuItem::AddToFolder {
                    self.move_menu_page(true, now);
                    return None;
                }
                if pick == MenuItem::Uninstall && !self.menu.confirm {
                    self.menu.confirm = true;
                    return None;
                }
                if pick == MenuItem::Rename {
                    let name = self.menu.pointer_app.as_deref().and_then(|id| self.tiles.iter()
                        .find(|tile| tile.app.id == id)).map(|tile| tile.app.title.clone());
                    self.menu.pointer_app = None;
                    self.tile_press = None;
                    self.zone = Zone::Rows;
                    return name.map(Action::RenameFolder);
                }
                let id = self.moving.take().or_else(|| self.menu.pointer_app.take())?;
                self.zone = Zone::Rows;
                self.tile_press = None;
                if pick == MenuItem::Edit {
                    self.reorder_press.clear();
                    self.reorder_drag = Default::default();
                    self.moving = Some(id);
                    return None;
                }
                self.focus_changed = true;
                return Some(match pick {
                    MenuItem::Uninstall => Action::Uninstall(id),
                    MenuItem::Remove => Action::Remove(id),
                    MenuItem::NewFolder => Action::NewFolder(id),
                    MenuItem::Into(at) => Action::FolderAdd(id, self.folder_targets.get(at)?.clone()),
                    _ => return None,
                });
            }
            _ => {}
        }
        None
    }

    fn pointer_region(&self, region: PointerRegion) -> Option<HomePointerTarget> {
        let rows = self.resting_zone();
        let (parent, id) = match region {
            PointerRegion::Dock(at) if self.dock && rows && at < self.bar_count => ("", self.tiles.get(at)?.app.id.as_str()),
            PointerRegion::Tile(at) if !self.dock && rows => {
                if self.place_of(at).0 > 0 && !self.viewport_lower() {
                    return None;
                }
                ("", self.tiles.get(at)?.app.id.as_str())
            }
            PointerRegion::Lifted(at) if !self.dock && self.zone == Zone::Rows => {
                let id = self.tiles.get(at)?.app.id.as_str();
                if self.moving.as_deref() != Some(id) {
                    return None;
                }
                ("", id)
            }
            PointerRegion::Top(at) if !self.dock && rows && self.top_shortcuts_expanded()
                && at < TOP_ITEMS.len() => ("", TOP_ITEMS[at].0),
            PointerRegion::TopReveal if !self.dock && rows && !self.top_shortcuts_expanded() => ("", "top-reveal"),
            PointerRegion::Live(at) if !self.dock && rows && self.viewport_lower() => ("", self.live.get(at)?.shown.id.as_str()),
            PointerRegion::Folder(at) if !self.dock && self.zone == Zone::Folder
                && at / FOLDER_PAGE_LEN == self.folder_index / FOLDER_PAGE_LEN => {
                let (name, items) = self.folder.as_ref()?;
                (name.as_str(), items.get(at)?.app.id.as_str())
            }
            PointerRegion::Menu(at, item) if !self.dock && self.zone == Zone::Menu => {
                if self.current_menu().get(at) != Some(&item) {
                    return None;
                }
                if self.menu.from_folder {
                    let (name, items) = self.folder.as_ref()?;
                    (name.as_str(), items.get(self.folder_index)?.app.id.as_str())
                } else {
                    ("", self.menu_app()?)
                }
            }
            _ => return None,
        };
        let mut hasher = DefaultHasher::new();
        (parent, id).hash(&mut hasher);
        Some(HomePointerTarget { region, item: hasher.finish() })
    }

    fn painted_hit(&self, x: f32, y: f32) -> Option<PaintedHit> {
        if !(0.0..DESIGN_W).contains(&x) || !(0.0..DESIGN_H).contains(&y) {
            return None;
        }
        self.pointer_areas.iter().rev().find_map(|area| {
            let local = area.hit(x, y)?;
            self.pointer_region(area.region).map(|target| (target, area.rect, local))
        })
    }

    pub(crate) fn pointer_hit(&self, x: f32, y: f32, _now: u32) -> Option<HomePointerTarget> {
        self.painted_hit(x, y).map(|(target, _, _)| target)
    }

    #[cfg(test)]
    fn shortcut_at(&self, x: f32, y: f32) -> Option<&'static str> {
        let (target, _, _) = self.painted_hit(x, y)?;
        let PointerRegion::Top(index) = target.region else { return None };
        TOP_ITEMS.get(index).map(|item| item.0)
    }

    fn tilt_at_hit(&self, hit: Option<PaintedHit>) -> Option<(usize, [f32; 4])> {
        if self.reduce_motion || self.lab.is_some() {
            return None;
        }
        let (target, rect, [x, y]) = hit?;
        let at = match target.region {
            PointerRegion::Tile(at) | PointerRegion::Dock(at) | PointerRegion::Folder(at) => at,
            _ => return None,
        };
        // Use the same painted bounds that took focus, including the lift.
        // Normalizing against the smaller resting tile cancels tilt at its old edge.
        let [l, t, w, h] = rect;
        if w <= 0.0 || h <= 0.0 || x < l || x >= l + w || y < t || y >= t + h {
            return None;
        }
        let pitch = ((0.5 - (y - t) / h) * (2.0 * HOME_TILT_DEGREES)).to_radians();
        let yaw = (((x - l) / w - 0.5) * (2.0 * HOME_TILT_DEGREES)).to_radians();
        tilt_from_sines(pitch.sin(), yaw.sin()).map(|rot| (at, rot))
    }

    pub(crate) fn top_shortcuts_expanded(&self) -> bool {
        self.top_pointer_expanded || self.zone == Zone::Top || self.active_shortcut.is_some() || self.lab.is_some()
    }

    pub(crate) fn set_notification_count(&mut self, count: Option<u64>) -> bool {
        if self.notification_count == count { return false; }
        self.notification_count = count;
        true
    }

    fn exit_top_pointer(&mut self) -> bool {
        if !std::mem::take(&mut self.top_pointer_expanded) { return false; }
        if self.zone == Zone::Top {
            self.zone = Zone::Rows;
            self.tile_hover = TileHover::OutsideTile;
        }
        true
    }

    pub(crate) fn release_shortcut_hover(&mut self, d: &Draw, now: u32) -> bool {
        let collapsed = self.exit_top_pointer();
        if collapsed { self.animate_focus(d, now); }
        collapsed
    }

    fn point_top_shortcuts(&mut self, region: Option<PointerRegion>, x: f32, y: f32) -> (bool, bool) {
        if self.dock || !self.resting_zone() { return (self.exit_top_pointer(), false); }
        match region {
            Some(PointerRegion::Top(_)) => (!std::mem::replace(&mut self.top_pointer_expanded, true), false),
            Some(PointerRegion::TopReveal) | None if shortcut_hover_lane(x, y) => {
                let fresh = !std::mem::replace(&mut self.top_pointer_expanded, true);
                // Approaching the lane reveals the icons without taking a button focus.
                (self.focus_at_pointer(Some(PointerRegion::TopReveal)) || fresh, true)
            }
            _ => (self.exit_top_pointer(), false),
        }
    }

    pub(crate) fn shortcut_pointer_at(&self, x: f32, y: f32) -> Option<HomePointerTarget> {
        let (target, _, _) = self.painted_hit(x, y)?;
        matches!(target.region, PointerRegion::Top(_)).then_some(target)
    }

    pub(crate) fn point_shortcut_over_panel(&mut self, d: &Draw, x: f32, y: f32, now: u32) -> (bool, bool) {
        if self.dock || !self.resting_zone() || !shortcut_hover_lane(x, y) {
            return (self.release_shortcut_hover(d, now), false);
        }
        let region = self.shortcut_pointer_at(x, y).map(|target| target.region);
        let (changed, handled) = self.point_top_shortcuts(region, x, y);
        let changed_focus = !handled && self.focus_at_pointer(region);
        if changed || changed_focus { self.animate_focus(d, now); }
        (changed || changed_focus, true)
    }

    fn reorder_tile_centre(&self, at: usize, now: u32) -> [f32; 2] {
        let (x, y, w, h, _) = self.tile_box(at, now);
        [x + w * 0.5, y + h * 0.5]
    }

    fn reorder_slot_box(&self, at: usize, now: u32) -> [f32; 4] {
        let [x, y, _, _] = self.order_layout(at, now, false);
        [x, y, TILE_W, TILE_H]
    }

    pub(crate) fn drag_reorder(&mut self, point: [f32; 2], now: u32) -> (bool, Option<Action>) {
        if self.folder_edit.is_some() {
            return (self.drag_folder_tile(point, now), None);
        }
        let Some(id) = self.moving.as_deref() else { return (false, None); };
        let Some(at) = self.tiles.iter().position(|t| t.app.id == id) else { return (false, None); };
        let base = self.reorder_tile_centre(at, now);
        let centre = self.reorder_drag.centre(ink_key(id), base, true, now);
        let Some(point) = self.reorder_drag.sample(point, centre, [0.0, 0.0, DESIGN_W, DESIGN_H]) else {
            return (false, None);
        };
        let target = (0..self.tiles.len()).find(|&i| (self.place_of(i).0 == 0 || self.viewport_lower())
            && crate::pointer::reorder_slot(point, self.reorder_slot_box(i, now), [0.0, DESIGN_H]));
        (true, target.filter(|&to| to != at).map(|to| Action::Move(id.to_owned(), to as isize - at as isize)))
    }

    pub fn point(&mut self, d: &Draw, x: f32, y: f32, now: u32) -> bool {
        let hit = self.painted_hit(x, y);
        let region = hit.map(|(target, _, _)| target.region);
        let (shortcuts_changed, handled) = self.point_top_shortcuts(region, x, y);
        if handled && !shortcuts_changed { return false; }
        let focus_changed = !handled && self.focus_at_pointer(region);
        if focus_changed && self.tile_press.as_ref().is_some_and(|press| press.launching) {
            self.reset_tile_press();
        }
        if focus_changed || shortcuts_changed {
            // Focus alone must not move either the Home or the Live TV viewport.
            self.animate_focus(d, now);
        }
        let tilt = self.tilt_at_hit(hit);
        let tilted = if self.zone == Zone::Folder {
            let hovered = match region { Some(PointerRegion::Folder(at)) => Some(at), _ => None };
            self.update_folder_pointer(hovered, tilt, now)
        } else {
            let hovered = hit.and_then(|(target, _, _)| Self::app_pointer_index(target.region));
            self.update_pointer_tilt(hovered, tilt, now)
        };
        focus_changed || tilted || shortcuts_changed
    }

    pub(crate) fn pointer_left(&mut self, d: &Draw, now: u32) -> bool {
        let collapsed = self.exit_top_pointer();
        let changed = ((self.tile_hover != TileHover::Navigation || self.zone == Zone::Folder)
            && self.focus_at_pointer(None)) || collapsed;
        if changed {
            self.animate_focus(d, now);
        }
        let release = if self.zone == Zone::Folder { self.update_folder_pointer(None, None, now) }
            else { self.update_pointer_tilt(None, None, now) };
        changed || release
    }

    fn update_folder_pointer(&mut self, hovered: Option<usize>, next: Option<(usize, [f32; 4])>, now: u32) -> bool {
        if self.reduce_motion { return self.folder_tilts.clear(); }
        self.folder.as_ref().is_some_and(|(_, tiles)| self.folder_tilts.update_pointer_tilt(tiles, hovered, next, now))
    }

    fn app_pointer_index(region: PointerRegion) -> Option<usize> {
        match region {
            PointerRegion::Tile(at) | PointerRegion::Dock(at) => Some(at),
            _ => None,
        }
    }

    fn update_pointer_tilt(&mut self, hovered: Option<usize>, next: Option<(usize, [f32; 4])>, now: u32) -> bool {
        if self.reduce_motion || self.lab.is_some() {
            return self.clear_pointer_tilt();
        }
        self.tile_tilts.update_pointer_tilt(&self.tiles, hovered, next, now)
    }

    fn directional_light_at(&self, at: usize, now: u32) -> f32 {
        if self.reduce_motion || self.lab.is_some() { 0.0 }
        else { self.tile_tilts.directional_light_at(at, now) }
    }

    fn tile_tilt_uniform(&self, at: usize, now: u32) -> Option<[f32; 4]> {
        if self.reduce_motion { None } else { self.tile_tilts.tilt_at(&self.tiles, at, now) }
    }

    pub(crate) fn focused_button_target(&self) -> Option<HomePointerTarget> {
        if !self.engaged || self.dock || self.lab.is_some() {
            return None;
        }
        let region = match self.zone {
            Zone::Top => PointerRegion::Top(self.top_index),
            Zone::Menu => PointerRegion::Menu(self.menu.index, *self.current_menu().get(self.menu.index)?),
            _ => return None,
        };
        self.pointer_region(region)
    }

    pub(crate) fn begin_reorder_confirmation(&mut self, now: u32) -> bool {
        if self.reduce_motion || self.dock || !matches!(self.zone, Zone::Rows | Zone::Folder) { return false; }
        let Some(key) = self.carried_id().map(|id| ink_key(id)) else { return false; };
        self.reorder_press.begin(key, now);
        true
    }

    pub(crate) fn begin_button_press(&mut self, target: HomePointerTarget, now: u32) {
        if self.reduce_motion || self.pointer_region(target.region) != Some(target) { return; }
        match target.region {
            PointerRegion::Top(_) | PointerRegion::Menu(..) => self.button_press.begin(target, now),
            PointerRegion::Lifted(_) => { self.begin_reorder_confirmation(now); }
            _ => {}
        }
    }

    pub(crate) fn holding_button(&self, target: HomePointerTarget) -> bool {
        self.button_press.held(target)
    }

    pub(crate) fn release_button_press(&mut self, now: u32) -> bool {
        self.button_press.release(now) | self.reorder_press.release(now)
    }

    pub(crate) fn start_button_press(&mut self, target: HomePointerTarget, now: u32) -> bool {
        if self.reduce_motion || !matches!(target.region, PointerRegion::Top(_) | PointerRegion::Menu(..))
            || self.pointer_region(target.region) != Some(target)
        {
            return false;
        }
        self.button_press.trigger(target, now);
        true
    }

    pub(crate) fn pointer_button_ok(&mut self, d: &Draw, target: HomePointerTarget, now: u32) -> Option<Action> {
        if self.pointer_region(target.region) != Some(target) {
            return None;
        }
        self.activate_pointer_region(d, target.region, now)
    }

    pub(crate) fn pointer_ok(&mut self, d: &Draw, x: f32, y: f32, now: u32) -> Option<Action> {
        let target = self.pointer_hit(x, y, now)?.region;
        self.activate_pointer_region(d, target, now)
    }

    fn activate_pointer_region(&mut self, d: &Draw, target: PointerRegion, now: u32) -> Option<Action> {
        if matches!(target, PointerRegion::Dock(_)) {
            return None;
        }
        if target == PointerRegion::TopReveal {
            self.top_pointer_expanded = true;
            self.focus_at_pointer(Some(target));
            self.animate_focus(d, now);
            return None;
        }
        self.focus_at_pointer(Some(target));
        let zone = self.zone;
        let action = self.react_at(Key::Ok, now);
        self.update_reorder_visual(now);
        if self.zone != zone {
            self.pointer_areas.clear();
            self.clear_pointer_tilt();
        }
        self.focus_changed = false;
        self.animate_focus(d, now);
        action
    }

    pub(crate) fn pointer_hold_id(&self, target: HomePointerTarget) -> Option<&str> {
        if self.pointer_region(target.region) != Some(target) {
            return None;
        }
        match target.region {
            PointerRegion::Tile(at) => self.tiles.get(at).map(|tile| tile.app.id.as_str()),
            PointerRegion::Folder(at) => self.folder.as_ref()?.1.get(at).map(|tile| tile.app.id.as_str()),
            _ => None,
        }
    }

    fn hold_pointer_target(&mut self, target: HomePointerTarget, now: u32) -> bool {
        if self.pointer_hold_id(target).is_none() {
            return false;
        }
        self.focus_at_pointer(Some(target.region));
        self.hold_focused(now)
    }

    pub(crate) fn pointer_hold(&mut self, d: &Draw, target: HomePointerTarget, now: u32) -> bool {
        if !self.hold_pointer_target(target, now) {
            return false;
        }
        self.pointer_areas.clear();
        self.clear_pointer_tilt();
        self.animate_focus(d, now);
        true
    }

    pub(crate) fn pointer_context(&mut self, d: &Draw, x: f32, y: f32, now: u32) -> bool {
        let Some(target) = self.pointer_hit(x, y, now) else { return false };
        self.pointer_hold(d, target, now)
    }

    pub fn clear_pointer_tilt(&mut self) -> bool {
        self.tile_tilts.clear() | self.folder_tilts.clear()
    }

    fn focus_at_pointer(&mut self, target: Option<PointerRegion>) -> bool {
        let before = (self.engaged, self.zone, self.focus, self.top_index, self.in_live,
            self.live_at, self.folder_index, self.menu.index, self.tile_hover);
        self.tile_hover = match target {
            Some(region) if Self::app_pointer_index(region).is_some() || matches!(region, PointerRegion::Folder(_)) => TileHover::OverTile,
            Some(_) => TileHover::Navigation,
            // A real pointer sample outside a tile takes over from D-pad
            // focus too, including the first sample after a Home/Dock return.
            None if self.zone == Zone::Folder || (self.resting_zone() && self.focused_tile()) => TileHover::OutsideTile,
            None => self.tile_hover,
        };
        if target.is_some() {
            self.engaged = true;
        }
        match target {
            Some(PointerRegion::TopReveal) => {
                self.zone = Zone::Rows;
                self.tile_hover = TileHover::OutsideTile;
                self.in_live = false;
            }
            Some(PointerRegion::Top(at)) => {
                self.zone = Zone::Top;
                self.top_index = at;
                self.in_live = false;
            }
            Some(PointerRegion::Tile(at) | PointerRegion::Dock(at)) => {
                self.zone = Zone::Rows;
                self.in_live = false;
                self.focus = at;
            }
            Some(PointerRegion::Live(at)) => {
                self.zone = Zone::Rows;
                self.in_live = true;
                self.live_at = at;
            }
            Some(PointerRegion::Lifted(_)) => {} // Only a press on the already-lifted tile is meaningful.
            Some(PointerRegion::Folder(at)) => self.folder_index = at,
            Some(PointerRegion::Menu(at, _)) => {
                if self.menu.index != at {
                    self.menu.confirm = false;
                }
                self.menu.index = at;
            }
            None if !self.dock && self.resting_zone() && !self.viewport_lower() && !self.focused_tile() => {
                self.engaged = false;
                self.zone = Zone::Rows;
            }
            None => {}
        }
        before != (self.engaged, self.zone, self.focus, self.top_index, self.in_live,
            self.live_at, self.folder_index, self.menu.index, self.tile_hover)
    }

    fn resting_zone(&self) -> bool {
        matches!(self.zone, Zone::Rows | Zone::Top) && self.moving.is_none()
    }

    pub fn go_to_bar(&mut self, d: &Draw, now: u32) {
        if self.folder_edit.is_some() { self.cancel_reorder(); }
        self.tile_hover = TileHover::Navigation;
        let (was_lower, was_shift) = (self.viewport_lower(), self.shift.to_value());
        self.engaged = true;
        self.zone = Zone::Rows;
        self.in_live = false;
        let col = self.place_of(self.focus).1;
        self.focus = col.min(self.bar_count.saturating_sub(1));
        self.animate_to_state(d, was_lower, was_shift, now);
    }

    pub fn go_to_grid(&mut self, d: &Draw, now: u32) {
        if self.folder_edit.is_some() { self.cancel_reorder(); }
        self.top_pointer_expanded = false;
        self.tile_hover = TileHover::Navigation;
        if self.tiles.len() <= self.bar_count {
            return;
        }
        let (was_lower, was_shift) = (self.viewport_lower(), self.shift.to_value());
        self.engaged = true;
        self.zone = Zone::Rows;
        self.moving = None;
        self.reorder_drag = Default::default();
        self.in_live = false;
        self.focus = self.bar_count;
        self.animate_to_state(d, was_lower, was_shift, now);
    }

    pub fn go_home(&mut self, d: &Draw, now: u32) {
        if self.folder_edit.is_some() { self.cancel_reorder(); }
        self.reorder_press.clear();
        self.top_pointer_expanded = false;
        self.tile_hover = TileHover::Navigation;
        let (was_lower, was_shift) = (self.viewport_lower(), self.shift.to_value());
        self.zone = Zone::Rows;
        self.moving = None;
        self.reorder_drag = Default::default();
        self.folder = None;
        self.engaged = false;
        self.in_live = false;
        self.focus = 0;
        self.animate_to_state(d, was_lower, was_shift, now);
    }

    pub fn open_as_dock(&mut self, d: &mut Draw, tint: Tex, app: Option<&str>, now: u32) {
        self.tile_hover = TileHover::Navigation;
        self.dock = true;
        self.reorder_visual = None;
        self.reorder_press.clear();
        self.glass = tint;
        self.veil = tint;
        d.glass_backdrop = tint;
        d.veil_backdrop = tint;
        self.zone = Zone::Rows;
        self.moving = None;
        self.reorder_drag = Default::default();
        self.folder = None;
        self.in_live = false;
        self.engaged = true;
        self.focus = dock_start(&self.tiles.iter().take(self.bar_count).map(|t| &t.app).collect::<Vec<_>>(), app);
        self.settle(now);
        self.sleep = Anim::still(1.0);
        self.sleep.go(0.0, self.ms(WAKE_MS), &SLEEP_CURVE, now);
    }

    pub fn drop_dock(&mut self, now: u32) {
        self.sleep.go(1.0, self.ms(DOCK_DROP_MS), &SLEEP_CURVE, now);
    }

    pub fn dock_focus(&self) -> Option<(usize, &Shown)> {
        let tile = self.tiles.get(self.focus).filter(|_| self.focus < self.bar_count)?;
        Some((self.focus, &tile.app))
    }

    pub fn dock_select(&mut self, d: &Draw, at: usize, now: u32) -> bool {
        self.tile_hover = TileHover::Navigation;
        if at >= self.bar_count {
            return false;
        }
        let (was_lower, was_shift) = (self.viewport_lower(), self.shift.to_value());
        self.focus = at;
        self.animate_to_state(d, was_lower, was_shift, now);
        true
    }

    pub fn from_dock(&mut self, d: &Draw, col: usize, exit: DockExit, now: u32) -> Option<Action> {
        self.tile_hover = TileHover::Navigation;
        self.zone = Zone::Rows;
        self.moving = None;
        self.reorder_drag = Default::default();
        self.folder = None;
        self.in_live = false;
        self.engaged = true;
        self.focus = col.min(self.bar_count.saturating_sub(1));
        self.settle(now);
        match exit {
            DockExit::Bar => None,
            DockExit::Down => self.key(d, Key::Down, now),
            DockExit::Up => self.key(d, Key::Up, now),
            DockExit::Open => self.key(d, Key::Ok, now),
        }
    }

    pub fn bar_focus(&self) -> Option<(usize, usize)> {
        (self.zone == Zone::Rows && !self.engaged && self.place_of(self.focus).0 == 0).then_some((self.focus, self.bar_count))
    }

    pub fn moving(&self, now: u32) -> bool {
        let anims = [&self.wallpaper_fade, &self.shift, &self.sleep, &self.idle_wallpaper, &self.veil_fade, &self.drop, &self.shine_x, &self.shine_alpha, &self.status_alpha];
        anims.iter().any(|a| a.busy(now))
            || self.open_dot_ink.busy(now) || self.app_badge_ink.busy(now)
            || self.notice_ink.busy(now) || self.photo_caption_ink.busy(now)
            || self.reorder_hint_ink.busy(now) || self.live_readout_ink.busy(now)
            || self.folder_page_slide.busy(now)
            || self.folder_slides.values().any(|slide| slide.active(now))
            || self.rows_at.iter().any(|a| a.busy(now))
            || self.tiles.iter().any(|t| t.motion.busy(now))
            || self.tile_tilts.moving(now) || self.folder_tilts.moving(now)
            || self.row_pull.busy(now)
            || self.live.iter().any(|l| l.tile.focus.busy(now))
            || self.live_offset.busy(now)
            || self.preview_loading.is_some()
            || self.top_reveal.busy(now) || self.top_active.iter().any(|a| a.busy(now))
            || self.top.iter().any(|b| b.busy(now))
            || (!self.reduce_motion && (self.button_press.active(now) || self.reorder_press.active(now) || self.menu_dim.busy(now)))
            || self.tile_press.as_ref().is_some_and(|press| press.active(now))
            || (self.zone == Zone::Menu && (self.menu.scroll.busy(now) || self.menu.lift.busy(now) || self.menu.slide.as_ref().is_some_and(|m| m.active(now))
                || (!self.reduce_motion && self.menu.opened_at.is_some_and(|at| now.wrapping_sub(at) < MENU_OPEN_MS))))
            || self.folder_motion.busy(now)
            || self.folder.as_ref().is_some_and(|(_, tiles)| tiles.iter().any(|tile| tile.motion.busy(now)))
            || self.order_motion(now) || self.reorder_drag.busy(now)
            || (!self.reduce_motion && self.reorder_visual.as_ref().is_some_and(|v| v.active(now)))
            || self.toast.is_some()
    }

    pub fn where_now(&self) -> Value {
        let mut focused = Vec::new();
        if self.engaged {
            match self.zone {
                Zone::Top => focused.push(json!({"part": "pill", "label": TOP_ITEMS[self.top_index].1, "index": self.top_index, "in": "top"})),
                Zone::Rows if self.in_live => {
                    if let Some(live) = self.live.get(self.live_at) {
                        focused.push(json!({"part": "tile", "label": live.tile.app.title, "id": live.shown.id, "index": self.live_at, "in": "Live TV"}));
                    }
                }
                Zone::Rows | Zone::Menu => {
                    if let Some(tile) = self.tiles.get(self.focus) {
                        let (row, col) = self.place_of(self.focus);
                        let part = if tile.app.inside.is_some() { "folder" } else { "tile" };
                        focused.push(json!({"part": part, "label": tile.app.title, "id": tile.app.id, "index": col, "in": if row == 0 { "bar".to_string() } else { format!("row {row}") }, "moving": self.moving.is_some()}));
                    }
                }
                Zone::Folder => {}
            }
            if self.zone == Zone::Folder || (self.zone == Zone::Menu && self.menu.from_folder) {
                if let Some((name, inside)) = &self.folder {
                    if let Some(tile) = inside.get(self.folder_index) {
                        focused.push(json!({"part": "tile", "label": tile.app.title, "id": tile.app.id, "index": self.folder_index, "in": format!("folder {name}")}));
                    }
                }
            }
            if self.zone == Zone::Menu {
                let items = self.current_menu();
                if let Some(item) = items.get(self.menu.index) {
                    focused.push(json!({"part": "menu", "label": self.menu_label(*item), "index": self.menu.index}));
                }
            }
        }
        json!({"screen": "home", "controls": false, "resting": !self.engaged, "focused": focused})
    }

    fn menu_label(&self, item: MenuItem) -> &str {
        match item {
            MenuItem::Uninstall if self.menu.confirm => "Press OK again to uninstall",
            MenuItem::Uninstall => "Delete App",
            MenuItem::Edit => "Edit Home Screen",
            MenuItem::Rename => "Rename Folder",
            MenuItem::Remove => "Remove from Home Screen",
            MenuItem::AddToFolder => "Move to…",
            MenuItem::NewFolder => "New Folder",
            MenuItem::Into(at) => self.folder_targets.get(at).map_or("", String::as_str),
            MenuItem::TakeOut => "Take out of folder",
        }
    }

    pub(crate) fn launch_tile_return_pending(&self) -> bool {
        self.launch_tile_return.is_some()
    }

    pub(crate) fn return_pointer_owned(&self) -> bool {
        self.tile_hover != TileHover::Navigation
    }

    pub(crate) fn has_painted_pointer_map(&self) -> bool {
        !self.pointer_areas.is_empty()
    }

    pub(crate) fn finish_launch_tile_return(&mut self, home_visible: bool, now: u32) {
        let Some(pose) = self.launch_tile_return.take() else { return };
        if !home_visible || self.reduce_motion { return; }
        match pose.surface {
            LaunchTile::Home => {
                let shown = self.shows_tile_focus();
                if let Some((at, tile)) = self.tiles.iter_mut().enumerate().find(|(_, t)| t.app.id == pose.id) {
                    let target = f32::from(shown && at == self.focus);
                    tile.motion = TileMotion::still(pose.lift);
                    // No spring overshoot: this must head straight to the resolved focus size.
                    tile.motion.lift.to(target, HOME_RETURN_MS, 0.0, now);
                }
            }
            LaunchTile::Folder => {
                if !matches!(self.zone, Zone::Folder) { return; }
                let chosen = self.visible_folder_focus();
                if let Some((_, inside)) = self.folder.as_mut() {
                    if let Some((at, tile)) = inside.iter_mut().enumerate().find(|(_, t)| t.app.id == pose.id) {
                        tile.motion = TileMotion::still(pose.lift);
                        tile.motion.lift.to(f32::from(Some(at) == chosen), HOME_RETURN_MS, 0.0, now);
                    }
                }
            }
            LaunchTile::Live => {
                let shown = self.live_focused();
                if let Some((at, live)) = self.live.iter_mut().enumerate().find(|(_, t)| t.shown.id == pose.id) {
                    live.tile.focus = Anim::still(pose.lift);
                    live.tile.focus.go(f32::from(shown && at == self.live_at), HOME_RETURN_MS, &EASE_OUT, now);
                }
            }
        }
    }

    pub fn hidden(&mut self, d: &mut Draw) {
        self.exit_top_pointer();
        self.button_press.clear();
        self.reorder_press.clear();
        if let Some(pose) = self.tile_press.take().and_then(TilePress::handoff) {
            self.launch_tile_return = Some(pose);
        }
        if !self.launch_tile_return_pending() {
            self.tile_hover = TileHover::Navigation;
        }
        self.idle_wallpaper.set(0.0);
        d.gfx.free(&mut self.idle_print_scene);
        self.menu_backdrop.clear(d);
        self.menu_dim.set(0.0);
        self.folder_backdrop.clear(d);
        self.guide_backdrop.clear(d);
        self.panel_backdrop.clear(d);
        self.notice_backdrop.clear(d);
        d.let_go(|key| !key.starts_with("icon:"));
    }

    fn monogram(d: &Draw, title: &str) -> Decoded {
        let size = TILE_H as usize;
        let mut rgba = vec![0u8; size * size * 4];
        let letter: String = title.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
        if let Some(line) = d.fonts.line(&letter, MONOGRAM_PX, "600", 0.0, "") {
            let (left, top) = ((size as i32 - line.advance) / 2 - line.left, (size as i32 + MONOGRAM_PX * 7 / 10) / 2 - line.baseline);
            for y in 0..line.h {
                for x in 0..line.w {
                    let (to_x, to_y) = (x + left, y + top);
                    if to_x < 0 || to_y < 0 || to_x >= size as i32 || to_y >= size as i32 {
                        continue;
                    }
                    let cover = line.rgba[((y * line.w + x) * 4 + 3) as usize];
                    rgba[(to_y as usize * size + to_x as usize) * 4..][..4].copy_from_slice(&[238, 238, 238, cover]);
                }
            }
        }
        Decoded { rgba, w: size as i32, h: size as i32 }
    }

    fn icon_of(d: &mut Draw, tile: &mut Tile, backgrounds: &mut HashMap<String, (Option<[f32; 3]>, Option<VerticalGradient>)>) -> Tex {
        let key = icon_key(&tile.app.id);
        if let Some(icon) = d.pictures.find(&key) {
            // A reopened folder makes fresh Tiles while reusing its textures.
            if let Some(&(bg, gradient)) = backgrounds.get(&tile.app.id) {
                tile.bg = bg;
                tile.gradient = gradient;
            }
            return icon;
        }
        let icon = if let Some(inside) = &tile.app.inside {
            folder_picture(inside)
        } else if let Some(glyph) = tile.app.glyph {
            glyph_picture(glyph)
        } else {
            let from_file = tile.app.icon_file.as_deref().and_then(decoded);
            tile.bg = from_file.as_ref().and_then(|icon| background_of(&icon.rgba, icon.w as usize, icon.h as usize)).or(tile.app.color);
            tile.gradient = from_file.as_ref().and_then(|icon| vertical_icon_gradient(&icon.rgba, icon.w as usize, icon.h as usize));
            backgrounds.insert(tile.app.id.clone(), (tile.bg, tile.gradient));
            from_file.unwrap_or_else(|| Self::monogram(d, &tile.app.title))
        };
        let picture = d.gfx.upload_rgba(&icon.rgba, icon.w, icon.h);
        d.keep(&key, picture);
        picture
    }

    fn tile_uniforms(d: &Draw, tile: &Tile, icon: Tex, (x, y, w, h): (f32, f32, f32, f32), radius: f32, shadow: [f32; 3], focus: f32) {
        let p = &d.p.tile;
        p.bind(0, c"u_icon", icon.tex);
        p.set1(c"u_tile_opacity", 1.0);
        p.set1(c"u_cache_face", 0.0);
        p.set2(c"u_icon_fit", 0.0, 0.0);
        p.set4(c"u_box", x, y, w, h);
        p.set1(c"u_radius", radius);
        let [r, g, b, a] = tile_backdrop(tile.bg, focus);
        p.set4(c"u_bg", r, g, b, a);
        if let Some([top, bottom]) = tile.gradient {
            p.set4(c"u_gradient_top", top[0], top[1], top[2], 1.0);
            p.set3(c"u_gradient_bottom", bottom);
        } else {
            p.set4(c"u_gradient_top", 0.0, 0.0, 0.0, 0.0);
        }
        p.set3(c"u_shadow", shadow);
        p.set1(c"u_focus", focus);
        p.set1(c"u_wide", if tile.app.inside.is_some() { 2.0 } else if tile.app.id.starts_with(CHANNEL_PREFIX) { 1.0 } else { 0.0 });
        p.set4(c"u_tilt", 0.0, 0.0, 0.0, 0.0);
        // Shared by the Home grid, Dock, folder tiles and Live TV tiles.
        p.set1(c"u_reflect", 1.0);
        p.set1(c"u_pointer_light", 0.0);
        p.set1(c"u_directional_light", 0.0);
    }

    fn resting_tile(d: &mut Draw, tile: &mut Tile, icon: Tex, shade: f32, face_only: bool) -> Tex {
        let key = resting_key(&tile.app.id, shade, face_only);
        if let Some(resting) = d.pictures.find(&key) {
            return resting;
        }
        let (w, h) = (TILE_W + 2.0 * TILE_MARGIN, TILE_H + 2.0 * TILE_MARGIN);
        let resting = d.gfx.blank(w as i32, h as i32);
        unsafe { glDisable(GL_BLEND) }
        d.gfx.at_design_scale_into(&resting);
        Self::tile_uniforms(d, tile, icon, (TILE_MARGIN, TILE_MARGIN, TILE_W, TILE_H), TILE_RADIUS, shaded(SHADOW_REST, shade), 0.0);
        d.p.tile.set1(c"u_cache_face", f32::from(face_only));
        d.p.tile.set1(c"u_turn", 0.0);
        d.gfx.quad(&d.p.tile, 0.0, 0.0, w, h);
        d.keep(&key, resting);
        resting
    }

    fn plate_look(d: &Draw) -> [f32; 11] {
        let l = &d.look;
        [l.bezel, l.edge_shape, l.specular, l.light_angle, l.rim_light, l.sheen, l.glow, l.side_width, l.side_bend, l.dock_glow, l.dock_glow_reach]
    }

    fn dock_ends(&self, now: u32) -> DockEnds {
        let lift = |at: usize| {
            if at >= self.bar_count {
                return 0.0;
            }
            let Some(tile) = self.tiles.get(at) else { return 0.0; };
            let spring = &tile.motion.lift;
            if self.lab.is_none() && !spring.busy(now) {
                spring.target()
            } else {
                self.tile_focus(at, now)
            }
        };
        // During a drop/reflow, let the extended glass follow physically
        // arriving tiles instead of jumping as soon as their indices change.
        if self.order_motion(now) {
            let weight_at = |end: usize| (0..self.tiles.len()).map(|at| {
                let [x, _, grid, _] = self.order_layout(at, now, true);
                let dx = (x - tile_left(end)).abs() / (TILE_W + TILE_GAP);
                self.tile_focus(at, now).clamp(0.0, 1.0) * (1.0 - grid) * (1.0 - dx).max(0.0)
            }).fold(0.0_f32, f32::max);
            return DockEnds::from_lifts(weight_at(0), if self.bar_count == COLS { weight_at(COLS - 1) } else { 0.0 });
        }
        // A partially populated row does not touch the physical right end.
        DockEnds::from_lifts(lift(0), lift(COLS - 1))
    }

    fn bar_plates(&mut self, d: &mut Draw, ends: DockEnds) -> (Tex, Tex) {
        let (w, h) = (BAR_W + 2.0 * PLATE_MARGIN, BAR_H + 2.0 * PLATE_MARGIN);
        let cached = d.pictures.find("bar:lens").zip(d.pictures.find("bar:gloss"));
        if let Some(plates) = cached {
            if self.bar_ends_painted == ends {
                return plates;
            }
        }
        let left_dirty = self.bar_ends_painted.left != ends.left;
        let right_dirty = self.bar_ends_painted.right != ends.right;
        let (lens, gloss) = cached.unwrap_or_else(|| (d.gfx.blank(w as i32, h as i32), d.gfx.blank(w as i32, h as i32)));
        let [left, right] = ends.edges();
        let [left_radius, right_radius] = ends.radii();
        unsafe { glDisable(GL_BLEND) }
        for (plate, program) in [(&lens, &d.p.lens), (&gloss, &d.p.gloss)] {
            d.gfx.at_design_scale_into(plate);
            program.activate();
            program.set4(c"u_bar", PLATE_MARGIN - left, PLATE_MARGIN, BAR_W + left + right, BAR_H);
            program.set2(c"u_radii", left_radius, right_radius);
            program.set1(c"u_bezel", d.look.bezel);
            program.set1(c"u_edge_shape", d.look.edge_shape);
            program.set2(c"u_side", d.look.side_width, d.look.side_bend);
            let [lx, ly] = d.light();
            let (glow, reach) = if self.dock { (d.look.dock_glow, d.look.dock_glow_reach) } else { (d.look.glow, 14.0) };
            program.set3(c"u_light", [lx, ly, d.look.specular]);
            program.set3(c"u_finish", [d.look.rim_light, d.look.sheen, glow]);
            program.set1(c"u_glow_reach", reach);
            // Reuse the full-size plates. Repaint just the changing ends in
            // place, so the material never has to stretch or be reallocated.
            if cached.is_none() {
                d.gfx.quad(program, 0.0, 0.0, w, h);
            } else {
                if left_dirty {
                    d.gfx.quad(program, 0.0, 0.0, BAR_REPAINT_END, h);
                }
                if right_dirty {
                    d.gfx.quad(program, w - BAR_REPAINT_END, 0.0, BAR_REPAINT_END, h);
                }
            }
        }
        self.bar_made_with = d.look.bezel * d.look.side_width.max(1.0);
        self.plates_made_with = Self::plate_look(d);
        self.bar_ends_painted = ends;
        if cached.is_none() {
            d.keep("bar:lens", lens);
            d.keep("bar:gloss", gloss);
        }
        (lens, gloss)
    }

    fn update_reorder_visual(&mut self, now: u32) {
        let moving = self.moving.as_ref().or_else(|| self.folder_edit.as_ref().map(|edit| &edit.id));
        match (moving, self.reorder_visual.as_mut()) {
            (Some(id), Some(visual)) if visual.id == *id && visual.lifting => {}
            (Some(id), visual) => {
                let from = visual.filter(|v| v.id == *id).map_or_else(ReorderPose::default, |v| v.pose(now));
                self.reorder_visual = Some(ReorderVisual { id: id.clone(), lifting: true, since: now, from });
            }
            (None, Some(visual)) if visual.lifting => {
                visual.from = visual.pose(now);
                visual.since = now;
                visual.lifting = false;
            }
            (None, Some(visual)) if !visual.active(now) => self.reorder_visual = None,
            _ => {}
        }
    }

    fn reorder_pose(&self, id: &str, now: u32) -> ReorderPose {
        if self.reduce_motion {
            return ReorderPose { carry: f32::from(self.carried_id().is_some_and(|moving| moving == id)), ..ReorderPose::default() };
        }
        self.reorder_visual.as_ref().filter(|v| v.id == id).map_or_else(ReorderPose::default, |v| v.pose(now))
    }

    fn reorder_press_scale(&self, id: &str, now: u32) -> f32 {
        if self.reduce_motion || !(self.reorder_press.active(now) || self.reorder_press.held_target().is_some()) { 1.0 }
        else { self.reorder_press.scale_for(ink_key(id), now) }
    }

    fn tile_focus(&self, at: usize, now: u32) -> f32 {
        match self.lab {
            Some(focused) => if focused && at == self.focus { 1.0 } else { 0.0 },
            None => self.tiles[at].motion.lift.at(now),
        }
    }

    fn live_tile_box(left: f32, top: f32, lift: f32) -> (f32, f32, f32, f32) {
        let scale = 1.0 + (LIFT_SECONDARY - 1.0) * lift;
        centred_tile_box((left + TILE_W / 2.0, top + TILE_H / 2.0), (TILE_W * scale, TILE_H * scale))
    }

    fn folder_tile_box((x, y): (f32, f32), (sx, sy): (f32, f32), scale: f32, map: impl Fn(f32, f32) -> (f32, f32)) -> (f32, f32, f32, f32) {
        let centre = map(x + FOLDER_TILE_W / 2.0, y + FOLDER_TILE_H / 2.0);
        centred_tile_box(centre, (FOLDER_TILE_W * scale * sx, FOLDER_TILE_H * scale * sy))
    }

    fn tile_box(&self, at: usize, now: u32) -> (f32, f32, f32, f32, f32) {
        let f = self.tile_focus(at, now);
        let [left, top, _, _] = self.order_layout(at, now, true);
        let scale = 1.0 + (LIFT_APP - 1.0) * f;
        let frame = centred_tile_box((left + TILE_W / 2.0, top + TILE_H / 2.0), (TILE_W * scale, TILE_H * scale));
        let (x, y, w, h) = self.tiles[at].motion.shape(frame, now);
        (x, y, w, h, f.clamp(0.0, 1.0))
    }

    fn record_tile_pointer(&mut self, at: usize, row: usize, rect: [f32; 4], tilt: Option<[f32; 4]>, turn: f32) {
        if row > 0 && !self.viewport_lower() {
            return;
        }
        let region = if self.resting_zone() {
            if self.dock { PointerRegion::Dock(at) } else { PointerRegion::Tile(at) }
        } else if !self.dock && self.zone == Zone::Rows && self.moving.as_deref() == Some(self.tiles[at].app.id.as_str()) {
            PointerRegion::Lifted(at)
        } else {
            return;
        };
        self.pointer_areas.push(PointerArea { region, rect, radius: TILE_RADIUS * rect[2] / TILE_W, tilt, turn });
    }

    fn draw_tile(&mut self, d: &Draw, at: usize, resting: Tex, icon: Tex, now: u32) {
        let row = self.place_of(at).0;
        let (x, y, w, h, f) = self.tile_box(at, now);
        let id = &self.tiles[at].app.id;
        let picked = self.moving.as_ref() == Some(id);
        let [cx, cy] = self.reorder_drag.centre(ink_key(id), [x + w * 0.5, y + h * 0.5], picked, now);
        let (x, y) = (cx - w * 0.5, cy - h * 0.5);
        let pose = self.reorder_pose(id, now);
        let (carry, angle) = (pose.carry, pose.angle);
        let tilt = if carry < 1.0 && matches!(self.zone, Zone::Rows | Zone::Top) {
            self.tile_tilt_uniform(at, now).map(|tilt| {
                if carry == 0.0 { return tilt; }
                let [_, _, sx, sy] = tilt;
                let (sx, sy) = (sx * (1.0 - carry), sy * (1.0 - carry));
                [(1.0 - sx * sx).sqrt(), (1.0 - sy * sy).sqrt(), sx, sy]
            })
        } else { None };
        let in_flight = self.tile_tilts.travel(at, now);
        let (dx, dy) = tilt.map_or((0.0, 0.0), |pose| {
            if in_flight { tile_travel_arc(pose) } else { tile_hover_orbit(pose, w, h) }
        });
        let (x, y) = pose.place((x + dx, y + dy, w, h));
        // Store the pose actually painted, not one recomputed from the next event.
        self.record_tile_pointer(at, row, [x, y, w, h], tilt, angle);
        let tile = &self.tiles[at];
        let scale = self.tile_press.as_ref().filter(|press| press.id == tile.app.id && !self.reduce_motion)
            .map_or(1.0, |press| press.painted_scale(LaunchTile::Home, self.shows_tile_focus() && at == self.focus, f, now));
        let scale = scale * self.reorder_press_scale(&tile.app.id, now);
        let (x, y, w, h) = centred_tile_box((x + w / 2.0, y + h / 2.0), (w * scale, h * scale));
        if self.is_menu_light_source(false, &tile.app.id) {
            self.menu_tile_light = Some(MenuTileLight { bounds: [x, y, w, h],
                radius: TILE_RADIUS * w / TILE_W, tilt: tilt.unwrap_or([0.0; 4]), turn: angle, clip_y: [0.0, DESIGN_H] });
        }
        // During a rapid handoff the angle can pass through flat while the
        // light is still in motion. Keep the shader active for that blend.
        let directional_light = if matches!(self.zone, Zone::Rows | Zone::Top) {
            self.directional_light_at(at, now) * (1.0 - carry)
        } else { 0.0 };
        // The cached resting quad has fixed dimensions. Paint live while
        // the lift spring undershoots so its smaller bounds stay centred.
        if scale == 1.0 && f <= 0.0 && tile.motion.lift.at(now) >= 0.0
            && carry == 0.0 && angle == 0.0 && pose.drift == [0.0; 2] && tilt.is_none()
            && directional_light <= 0.0 && tile.motion.resting(now)
        {
            if self.dock {
                let (rw, rh) = (TILE_W + 2.0 * TILE_MARGIN, TILE_H + 2.0 * TILE_MARGIN);
                return d.picture(resting, x - TILE_MARGIN, y - TILE_MARGIN, rw, rh, 1.0);
            }
            let [r, g, b, _] = tile_backdrop(tile.bg, 0.0);
            let shadow = shaded(SHADOW_REST, if row > 0 { d.look.grid_shadow } else { 1.0 });
            return d.cached_tile(resting, [x, y, w, h], TILE_RADIUS, TILE_MARGIN, [r, g, b], shadow, 1.0);
        }
        let lifted = if row > 0 { SHADOW_GRID } else { SHADOW_BAR };
        let shadow = shaded([0, 1, 2].map(|i| SHADOW_REST[i] + (lifted[i] - SHADOW_REST[i]) * f.max(carry)), if row > 0 { d.look.grid_shadow } else { 1.0 });
        let margin = shadow[0] + shadow[1] + 4.0;
        Self::tile_uniforms(d, tile, icon, (x, y, w, h), TILE_RADIUS * w / TILE_W, shadow, f);
        let hover_light = self.tile_tilts.hover_light(at, now);
        d.p.tile.set1(c"u_pointer_light", if hover_light { f.clamp(0.0, 1.0) } else { 0.0 });
        d.p.tile.set1(c"u_directional_light", if hover_light { 0.0 } else { directional_light });
        if let Some([cx, cy, sx, sy]) = tilt {
            d.p.tile.set4(c"u_tilt", cx, cy, sx, sy);
        }
        d.p.tile.set1(c"u_turn", angle);
        d.gfx.quad(&d.p.tile, x - margin - 8.0, y - margin - 8.0, w + 2.0 * margin + 16.0, h + 2.0 * margin + 16.0);
        d.p.tile.set1(c"u_turn", 0.0);
    }

    fn bar_uniforms(&self, d: &Draw, program: &crate::gfx::Program, gloss: Tex, plate: (f32, f32, f32, f32), veiled: f32, fade: f32) {
        // Home Dock remains sharp at rest. Follow Home's existing veil
        // only as the app grid appears, for both wallpapers in a crossfade.
        program.bind(0, c"u_glass", self.sharp.tex);
        program.bind(1, c"u_veil", self.veil.tex);
        program.bind(2, c"u_gloss", gloss.tex);
        let old = &self.fading_from;
        let sharp = if old.sharp.tex != 0 { old.sharp } else { self.sharp };
        let veil = if old.veil.tex != 0 { old.veil } else { self.veil };
        program.bind(4, c"u_prev_glass", sharp.tex);
        program.bind(5, c"u_prev_veil", veil.tex);
        program.set1(c"u_wall_fade", fade);
        program.set1(c"u_t", veiled);
        program.set4(c"u_plate", plate.0, plate.1, plate.2, plate.3);
        program.set3(c"u_tone", [d.look.saturate, d.look.brighten, dock_tint(d.look.tint)]);
        program.set1(c"u_clear", if self.dock { 1.0 } else { 0.0 });
        program.set3(c"u_mag", [BAR_X + BAR_W / 2.0, plate.1 + plate.3 / 2.0, d.magnify()]);
    }

    fn draw_bar(&self, d: &Draw, lens: Tex, gloss: Tex, bar_y: f32, veiled: f32, fade: f32, now: u32) {
        let (px, py) = (BAR_X - PLATE_MARGIN, bar_y - PLATE_MARGIN);
        let (pw, ph) = (BAR_W + 2.0 * PLATE_MARGIN, BAR_H + 2.0 * PLATE_MARGIN);
        let inset = self.bar_made_with.max(22.0) + 1.0;
        let ends = self.bar_ends_painted;
        let [x, _, width, _] = ends.bounds(bar_y);
        let (ix, iy, iw, ih) = (x + inset, bar_y + inset, width - 2.0 * inset, BAR_H - 2.0 * inset);

        unsafe {
            if self.dock {
                glEnable(GL_BLEND);
            } else {
                glDisable(GL_BLEND);
            }
        }
        self.bar_uniforms(d, &d.p.bar_middle, gloss, (px, py, pw, ph), veiled, fade);
        d.gfx.quad(&d.p.bar_middle, ix, iy, iw, ih);

        unsafe { glEnable(GL_BLEND) }
        let rim = &d.p.bar_rim;
        self.bar_uniforms(d, rim, gloss, (px, py, pw, ph), veiled, fade);
        rim.bind(3, c"u_lens", lens.tex);
        rim.set1(c"u_bend", d.bend());
        let [left, right] = ends.edges();
        let [left_radius, right_radius] = ends.radii();
        rim.set4(c"u_dock_ends", left, right, left_radius, right_radius);
        rim.set1(c"u_plate_margin", PLATE_MARGIN);
        d.gfx.quad(rim, px, py, pw, iy - py);
        d.gfx.quad(rim, px, iy + ih, pw, py + ph - iy - ih);
        d.gfx.quad(rim, px, iy, ix - px, ih);
        d.gfx.quad(rim, ix + iw, iy, px + pw - ix - iw, ih);

        let glow = match self.lab {
            Some(focused) => if focused { 1.0 } else { 0.0 },
            None => self.shine_alpha.at(now),
        };
        if glow > 0.0 {
            if let Some((x, width)) = dock_shine_span(self.shine_x.at(now), ends) {
                d.p.shine.activate();
                d.p.shine.set4(c"u_box", x, bar_y, width, 28.0);
                d.p.shine.set1(c"u_alpha", glow);
                d.gfx.quad(&d.p.shine, x, bar_y, width, 28.0);
            }
        }
    }

    fn draw_open_dots(&mut self, d: &Draw, row: usize, now: u32) {
        let (bar_count, cols) = (self.bar_count, self.cols);
        for at in (0..self.tiles.len()).filter(|&at| place(at, bar_count, cols).0 == row) {
            let app = &self.tiles[at].app;
            let open = |id: &String| self.open_apps.contains(id);
            let open = open(&app.id) || app.inside.as_ref().is_some_and(|inside| inside.iter().any(|a| open(&a.id)));
            let shown = self.open_dot_ink.opacity(ink_key(&app.id), open,
                if self.reduce_motion { 0.0 } else { INK_FADE_MS }, now) * (1.0 - self.tile_focus(at, now));
            if shown <= 0.0 {
                continue;
            }
            let [x, _, _, cy] = self.order_layout(at, now, true);
            let cx = x + TILE_W / 2.0;
            Self::draw_open_dot(d, (cx, cy), shown);
        }
    }

    fn draw_open_dot(d: &Draw, (cx, cy): (f32, f32), shown: f32) {
        if shown <= 0.0 { return; }
        d.fill(cx - OPEN_DOT / 2.0 - 3.0, cy - OPEN_DOT / 2.0 - 3.0, OPEN_DOT + 6.0, OPEN_DOT + 6.0, OPEN_DOT / 2.0 + 3.0, [0.0, 0.0, 0.0, 0.2 * shown]);
        d.fill(cx - OPEN_DOT / 2.0, cy - OPEN_DOT / 2.0, OPEN_DOT, OPEN_DOT, OPEN_DOT / 2.0, [1.0, 1.0, 1.0, 0.92 * shown]);
    }

    fn app_label(d: &mut Draw, title: &str, style: &Style, (cx, baseline): (f32, f32), scale: f32, alpha: f32, badge: f32) {
        let Some(text) = d.text(title, style) else { return };
        let extra = 15.0 * scale * badge;
        let x = cx - (text.advance * scale + extra) / 2.0;
        if badge > 0.0 {
            let dot = 7.0 * scale;
            let y = baseline - style.px as f32 * 0.34 * scale - dot / 2.0;
            d.fill(x, y, dot, dot, dot / 2.0, [0.21, 0.62, 1.0, alpha * badge]);
        }
        text.draw_scaled(d, x + extra, baseline, scale, alpha);
    }

    fn draw_grid_labels(&mut self, d: &mut Draw, row: usize, now: u32) {
        if self.hide_names || (row == 0 && !self.order_motion(now)) {
            return;
        }
        for at in 0..self.tiles.len() {
            if self.place_of(at).0 != row {
                continue;
            }
            let f = self.tile_focus(at, now).clamp(0.0, 1.0);
            if f <= 0.0 {
                continue;
            }
            let [left, top, label, _] = self.order_layout(at, now, true);
            if label <= 0.0 { continue; }
            let app = &self.tiles[at].app;
            let [cx, cy] = self.reorder_drag.centre(ink_key(&app.id), [left + TILE_W * 0.5, top + TILE_H * 0.5],
                self.moving.as_ref() == Some(&app.id), now);
            let baseline = cy - TILE_H * 0.5 + GRID_LABEL_BELOW - GRID_LABEL_RISE * f;
            let badge = self.app_badge_ink.opacity(ink_key(&app.id), self.app_badges.contains(&app.id),
                    if self.reduce_motion { 0.0 } else { INK_FADE_MS }, now);
                Self::app_label(d, &app.title, &TILE_LABEL, (cx, baseline), 1.0, f * label, badge);
        }
    }

    fn draw_travelling_clock(&mut self, d: &mut Draw, alpha: f32, asleep: f32, target: (f32, f32)) {
        d.photo_readout(|d| {
            let (time, period, _) = self.clock.clone();
            let time_style = if d.fonts.is_sf("600-clock") { crate::saver::TIME } else { crate::saver::TIME_TNUM };
            let mix = |a: f32, b: f32| a + (b - a) * asleep;
            let scale = mix(TIME.px as f32 / time_style.px as f32, 1.0);
            let (x, baseline) = (mix(TIME_LEFT, target.0), mix(TIME_BASELINE, target.1));
            let Some(time) = d.text(&time, &time_style) else { return };
            time.draw_scaled(d, x, baseline, scale, alpha);
            if let Some(p) = d.text(&period, &crate::saver::PERIOD) {
                let period_scale = mix(PERIOD.px as f32 / crate::saver::PERIOD.px as f32, 1.0);
                p.draw_scaled(d, x + time.advance * scale + mix(PERIOD_GAP, crate::saver::PERIOD_GAP), baseline - mix(9.0, crate::saver::PERIOD_RISE), period_scale, alpha);
            }
        });
    }

    fn draw_idle_status(&mut self, d: &mut Draw, clock_alpha: f32, idle: f32) {
        let target = crate::saver::clock_spot(d, None, Forecast::Off, self.unix_now, self.twenty_four_hour);
        self.draw_travelling_clock(d, clock_alpha + (1.0 - clock_alpha) * idle, idle, target);
        let weather = self.weather.as_ref().filter(|_| self.weather_line);
        crate::saver::draw_idle_right(d, &self.clock.2, weather, idle);
    }

    fn draw_status(&mut self, d: &mut Draw, alpha: f32, clock_alpha: f32, asleep: f32, idle: f32) {
        if asleep > 0.0 {
            self.draw_travelling_clock(d, clock_alpha, asleep, self.sleep_clock);
        } else if idle > 0.0 {
            self.draw_idle_status(d, clock_alpha, idle);
        }
        let alpha = alpha * (1.0 - idle);
        if alpha <= 0.0 {
            return;
        }
        self.draw_home_status(d, alpha, asleep <= 0.0 && idle <= 0.0);
    }

    fn draw_home_status(&mut self, d: &mut Draw, alpha: f32, with_clock: bool) {
        d.photo_readout(|d| {
            let (time, period, date) = self.clock.clone();
            let weather = self.weather.clone().filter(|_| self.weather_line);
            let time_style = if d.fonts.is_sf("600-clock") { TIME } else { TIME_TNUM };
            if let Some(time) = d.text(&time, &time_style).filter(|_| with_clock) {
                time.draw(d, TIME_LEFT, TIME_BASELINE, alpha);
                if let Some(period) = d.text(&period, &PERIOD) {
                    period.draw(d, TIME_LEFT + time.advance + PERIOD_GAP, TIME_BASELINE - 9.0, alpha);
                }
            }
            if let Some(date) = d.text(&date, &DATE) {
                date.draw(d, ROWS_EDGE, DATE_BASELINE, alpha);
            }
            if let Some(w) = weather.filter(|_| self.forecast != Forecast::Large) {
                let icon = d.glyph(weather::icon(w.kind, w.day), 32, 1.8);
                let x = ROWS_EDGE - 2.0;
                d.inked_picture(icon, x, WEATHER_ICON_TOP + 1.0, 32.0, 32.0, [0.0, 0.0, 0.0, 0.35 * alpha]);
                d.inked_picture(icon, x, WEATHER_ICON_TOP, 32.0, 32.0, [INK_ON_PHOTO[0], INK_ON_PHOTO[1], INK_ON_PHOTO[2], alpha]);
                let mut x = x + 32.0 + 10.0;
                if let Some(temp) = d.text(&format!("{}°", w.temp), &WEATHER_LINE) {
                    temp.draw(d, x, WEATHER_BASELINE, alpha);
                    x += temp.advance + 12.0;
                }
                if let Some(cond) = d.text(&w.label, &WEATHER_LINE) {
                    cond.draw(d, x, WEATHER_BASELINE, alpha);
                }
            }
        });
    }

    fn draw_forecast(&mut self, d: &mut Draw, alpha: f32) {
        d.photo_readout(|d| {
            let Some(w) = self.weather.clone().filter(|_| self.forecast != Forecast::Off) else { return };
            if alpha <= 0.0 {
                return;
            }
            if self.forecast == Forecast::Large {
                let hours = weather::hours_ahead(&w, self.unix_now, crate::saver::LARGE_HOURS);
                if hours.is_empty() {
                    return;
                }
                let large = crate::saver::Large::lay_out(d, &w, &hours, self.twenty_four_hour);
                return large.draw(d, &w, &hours, self.twenty_four_hour, ROWS_EDGE + large.width, CAST_BOTTOM, alpha);
            }
            let hours = weather::hours_ahead(&w, self.unix_now, CAST_HOURS);
            if hours.is_empty() {
                return;
            }
            let width = hours.len() as f32 * (CAST_COL + CAST_GAP) - CAST_GAP;
            let top = CAST_BOTTOM - 103.8;
            for (i, hour) in hours.iter().enumerate() {
                let centre = ROWS_EDGE + i as f32 * (CAST_COL + CAST_GAP) + CAST_COL / 2.0;
                let icon = d.glyph(weather::icon(hour.kind, hour.day), CAST_ICON as i32, 1.8);
                d.inked_picture(icon, centre - CAST_ICON / 2.0, top + 1.0, CAST_ICON, CAST_ICON, [0.0, 0.0, 0.0, 0.35 * alpha]);
                d.inked_picture(icon, centre - CAST_ICON / 2.0, top, CAST_ICON, CAST_ICON, [1.0, 1.0, 1.0, alpha]);
                if let Some(temp) = d.text(&format!("{}°", hour.temp), &CAST_TEMP) {
                    temp.draw(d, centre - temp.advance / 2.0, top + 57.4, alpha);
                }
                if let Some(time) = d.text(&hour_text(&hour.t, self.twenty_four_hour), &CAST_TIME) {
                    time.draw(d, centre - time.advance / 2.0, top + 85.8, alpha * 0.6);
                }
                let pill_y = CAST_BOTTOM - 5.0;
                let fill = if hour.rain >= RAIN_LIKELY { [0.486, 0.769, 1.0, 1.0] } else { [0.486, 0.769, 1.0, 0.6] };
                self.round_bar(d, centre - 22.0, pill_y, 44.0, [1.0, 1.0, 1.0, 0.24 * alpha]);
                if hour.rain > 0 {
                    self.round_bar(d, centre - 22.0, pill_y, 44.0 * hour.rain.min(100) as f32 / 100.0, [fill[0], fill[1], fill[2], fill[3] * alpha]);
                }
            }
        });
    }

    fn round_bar(&self, d: &mut Draw, x: f32, y: f32, w: f32, ink: [f32; 4]) {
        let key = "shape:bar5";
        let picture = d.pictures.find(key).unwrap_or_else(|| {
            let (pw, ph) = (64usize, 5usize);
            let mut rgba = vec![0u8; pw * ph * 4];
            for py in 0..ph {
                for px in 0..pw {
                    let dx = (px as f32 + 0.5 - pw as f32 / 2.0).abs() - (pw as f32 / 2.0 - 2.5);
                    let dy = (py as f32 + 0.5 - 2.5).abs();
                    let dist = (dx.max(0.0).powi(2) + dy.powi(2)).sqrt() - 2.5;
                    let a = ((0.5 - dist).clamp(0.0, 1.0) * 255.0) as u8;
                    rgba[(py * pw + px) * 4..][..4].copy_from_slice(&[a, a, a, a]);
                }
            }
            let picture = d.gfx.upload_rgba(&rgba, pw as i32, ph as i32);
            d.keep(key, picture);
            picture
        });
        let w = w.max(5.0);
        let ends = 2.5;
        let piece = |d: &Draw, from_u: f32, to_u: f32, at: f32, width: f32| {
            let uv_width = width / (to_u - from_u);
            d.inked_picture_region(picture, [at - from_u * uv_width, y, uv_width, 5.0], [at, y, width, 5.0], ink);
        };
        piece(d, 0.0, ends / 64.0, x, ends);
        piece(d, ends / 64.0, 1.0 - ends / 64.0, x + ends, w - 2.0 * ends);
        piece(d, 1.0 - ends / 64.0, 1.0, x + w - ends, ends);
    }

    fn draw_caption(&mut self, d: &mut Draw, alpha: f32, now: u32) {
        let (caption, ink) = self.photo_caption_ink.get((), self.caption.as_ref(), if self.reduce_motion { 0.0 } else { 240.0 }, now);
        let alpha = alpha * ink;
        d.photo_readout(|d| {
            let Some((title, credit)) = caption else { return };
            if alpha <= 0.0 {
                return;
            }
            if let Some(t) = d.text(title, &CAPTION_TITLE) {
                t.draw(d, CAPTION_RIGHT - t.advance, CAPTION_TITLE_BASELINE, alpha);
            }
            if let Some(c) = d.text(credit, &CAPTION_CREDIT) {
                c.draw(d, CAPTION_RIGHT - c.advance, CAPTION_CREDIT_BASELINE, alpha);
            }
        });
    }

    fn pill_focus(&self, at: usize, now: u32) -> f32 {
        match self.lab {
            Some(focused) => if focused && at == CONTROLS_BUTTON { 1.0 } else { 0.0 },
            None => self.top[at].at(now),
        }
    }

    fn advance_shortcut_reveal(&mut self, expanded: bool, now: u32) -> f32 {
        let goal = f32::from(expanded);
        if self.reduce_motion || self.lab.is_some() {
            self.top_reveal.set(goal);
        } else if self.top_reveal.target() != goal {
            self.top_reveal.to(goal, SHORTCUT_SPRING_PERIOD_MS, 0.0, now);
        } else if !self.top_reveal.busy(now) {
            self.top_reveal.set(goal);
        }
        self.top_reveal.at(now).clamp(0.0, 1.0)
    }

    fn draw_top(&mut self, d: &mut Draw, alpha: f32, now: u32, controls_panel_alpha: f32) {
        if alpha <= 0.0 { return; }
        let expanded = self.top_shortcuts_expanded();
        let open = self.advance_shortcut_reveal(expanded, now);
        let rect @ [_, y, _, h] = shortcut_reveal_rect();
        let cy = y + h / 2.0;
        for (at, active) in self.top_active.iter_mut().enumerate() {
            let goal = f32::from(self.active_shortcut == Some(at));
            if self.reduce_motion {
                active.set(goal);
            } else {
                active.go(goal, 170.0, &EASE, now);
            }
        }
        let focus_lifts = std::array::from_fn(|at| self.pill_focus(at, now).clamp(0.0, 1.0));
        let active: [f32; TOP_ITEMS.len()] = std::array::from_fn(|at| self.top_active[at].at(now).clamp(0.0, 1.0));
        let (notice_count, notice_alpha) = self.notice_ink.get((), self.notification_count.as_ref().filter(|&&count| count > 0),
            if self.reduce_motion { 0.0 } else { INK_FADE_MS }, now);
        let notice_count = notice_count.copied();
        let hit_enabled = alpha > 0.5 && !self.dock && self.resting_zone();
        if hit_enabled && !expanded {
            self.pointer_areas.push(PointerArea { region: PointerRegion::TopReveal,
                rect, radius: h / 2.0, tilt: None, turn: 0.0 });
        }
        // Paint the bell and badge above Control Center while they separate.
        for at in [SETTINGS_BUTTON, CONTROLS_BUTTON, NOTIFICATIONS_BUTTON] {
            let (_, _, glyph) = TOP_ITEMS[at];
            let (cx, shown) = shortcut_pose(at, open);
            let opacity = alpha * shown;
            if opacity <= 0.004 { continue; }
            let focus = focus_lifts[at];
            let (focus_x, _) = PressShape::Circle.focus_axes(SHORTCUT_BUTTON, SHORTCUT_BUTTON, focus);
            let press = self.pointer_region(PointerRegion::Top(at)).filter(|_| !self.reduce_motion)
                .map_or(1.0, |target| PressShape::Circle.axes(self.button_press.sample_for(target, now) * d.look.row_press_depth).0);
            let plate = shortcut_plate_alpha(open, at, focus_lifts, active[at]) * opacity;
            if plate > 0.004 {
                let r = SHORTCUT_BUTTON / 2.0 * focus_x * press;
                let shape = Shape { cx, cy, hw: r, hh: r, radius: r, alpha: plate, ..Shape::default() };
                // Render individual plates, not a merged background for the row.
                d.home_shortcut_plate(shape, self.glass_wallpaper_fade_at(now));
            }
            let g = (if at == SETTINGS_BUTTON { 34.0 } else { 32.0 + 2.0 * open }) * focus_x;
            let rect = shortcut_rect(cx, cy, g);
            // The centre icon and its shadow stay visible throughout the
            // reveal. The other shortcuts follow their own reveal opacity.
            let shadow_alpha = if at == CONTROLS_BUTTON { alpha } else { opacity };
            d.shortcut_glyph_shadow(glyph, rect, shadow_alpha);
            let icon = d.glyph(glyph, 34, 1.8);
            let ink = shortcut_ink(at, alpha, shown, focus, open);
            d.photo_readout(|d| {
                d.inked_picture(icon, rect[0], rect[1], rect[2], rect[3], ink);
            });
            if hit_enabled && expanded && open >= 0.94 {
                // An icon-only shortcut owns its full circular button area.
                let size = SHORTCUT_BUTTON * focus_x;
                self.pointer_areas.push(PointerArea { region: PointerRegion::Top(at),
                    rect: shortcut_rect(cx, cy, size), radius: size / 2.0, tilt: None, turn: 0.0 });
            }
            if at == NOTIFICATIONS_BUTTON {
                if let Some(count) = notice_count.filter(|_| notice_alpha > 0.0) {
                    let opacity = opacity * notice_alpha;
                    if let Some(badge) = d.text(&count.to_string(), &NOTIFICATION_BADGE) {
                        let centre = cx + 14.0;
                        let wide = (badge.advance + 9.0).max(20.0);
                        d.photo_readout(|d| {
                            d.fill(centre - wide / 2.0, cy - 22.0, wide, 20.0, 10.0, [0.82, 0.25, 0.19, opacity]);
                            badge.draw(d, centre - badge.advance / 2.0, cy - 7.0, opacity);
                        });
                    }
                }
            }
        }
        // Names use the very same focus and reveal values as their buttons.
        // The Control Center name waits for the actual panel fade in both
        // directions. Leave shortcut plates and other captions unchanged.
        for (at, focus) in focus_lifts.into_iter().enumerate() {
            let (cx, shown) = shortcut_pose(at, open);
            let gate = if self.lab.is_some() { 0.0 } else { shortcut_label_gate(at, active, controls_panel_alpha) };
            let opacity = shortcut_label_alpha(focus, open, alpha * shown, gate);
            if opacity > 0.004 {
                if let Some(text) = d.text(TOP_ITEMS[at].1, &PILL_LABEL) {
                    let left = (cx - text.advance / 2.0).min(PILLS_RIGHT - text.advance);
                    text.draw(d, left, PILL_LABEL_BASELINE, opacity);
                }
            }
        }
    }

    fn context_menu_pose(&self, now: u32, count: usize) -> ([f32; 4], f32) {
        let height = self.menu.slide.as_ref().filter(|m| m.active(now))
            .map_or_else(|| menu_height(count), |m| m.height(now));
        let scale = self.tile_press.as_ref().filter(|_| !self.reduce_motion)
            .filter(|p| p.pop.is_some_and(|(at, _)| self.menu.opened_at == Some(at)))
            .map_or(1.0, |p| {
                let focus = if self.menu.from_folder {
                    self.folder.as_ref().and_then(|(_, inside)| inside.get(self.folder_index))
                        .map_or(1.0, |tile| tile.motion.lift.at(now).clamp(0.0, 1.0))
                } else { self.tile_focus(self.focus, now) };
                p.at_focus(focus, now)
            });
        let gap = if self.menu.from_folder { MENU_GAP_FOLDER } else { MENU_GAP_HOME };
        (menu_bounce_box(self.menu.anchor, gap, height, scale, self.menu.align_bottom), scale)
    }

    fn update_menu_dim(&mut self, open: bool, now: u32) -> f32 {
        let target = if open { MENU_DIM_ALPHA } else { 0.0 };
        if self.reduce_motion {
            self.menu_dim.set(target);
        } else if self.menu_dim.to_value() != target {
            self.menu_dim.go(target, MENU_OPEN_MS as f32, &EASE_OUT, now);
        }
        self.menu_dim.at(now)
    }

    fn draw_menu(&mut self, d: &mut Draw, now: u32) {
        let items = if self.zone == Zone::Menu { self.current_menu() } else { Vec::new() };
        let dim = self.update_menu_dim(!items.is_empty(), now);
        if items.is_empty() {
            self.menu_backdrop.clear(d);
            if dim > 0.0 { self.dim_menu_backdrop(d, dim); }
            else { self.menu_light_source = None; }
            return;
        }
        self.menu.lift.select(Some(self.menu.index), &d.look, self.reduce_motion, now);
        let motion = self.menu.slide.as_ref().filter(|m| m.active(now));
        let elapsed = self.menu.opened_at.map_or(200, |at| now.wrapping_sub(at));
        let t = if self.reduce_motion { 1.0 } else { (elapsed as f32 / MENU_OPEN_MS as f32).clamp(0.0, 1.0) };
        let alpha = 1.0 - (1.0 - t).powi(3);
        let ([x, y, w, h], scale) = self.context_menu_pose(now, items.len());
        let panel = Glass { x, y, w, h, radius: 42.0 * scale, blur: 1.0, sheen: 1.0, rim: 1.0, alpha };
        // Keep the glass sampling its original scene; the dim layer only
        // darkens the view behind the panel and never its text or material.
        let scene = self.menu_backdrop.sample(d, local_glass_crop(d, &panel));
        if dim > 0.0 { self.dim_menu_backdrop(d, dim); }
        self.draw_local_glass(d, &panel, scene, now);
        if let Some(motion) = motion {
            let poses = motion.poses(now);
            let old = usize::from(!self.menu.folders);
            let live = usize::from(self.menu.folders);
            let inset = 10.0 * scale;
            let can_uninstall = self.menu_app().is_some_and(crate::root::can_uninstall);
            let outgoing = menu_items(false, old == 1, can_uninstall, self.folder_targets.len());
            let mask = |d: &Draw, count| {
                let (above, below) = if count > MENU_VISIBLE_ROWS {
                    (MENU_SCROLL_PAD - 4.0, MENU_SCROLL_PAD - 4.0)
                } else { (10.0, 10.0) };
                let clip = (x + inset, y + above * scale, w - 2.0 * inset,
                    (h - (above + below) * scale).max(0.0));
                d.clip_scroll_faded(clip, MENU_FADE * scale, [count > MENU_VISIBLE_ROWS; 2]);
            };
            if poses[old].alpha > 0.01 {
                mask(d, outgoing.len());
                self.draw_menu_rows(d, &outgoing, motion.from_first, x + poses[old].dx * scale, y, scale,
                    alpha * poses[old].alpha, None, false, now);
            }
            if poses[live].alpha > 0.01 {
                let first = self.menu.scroll.at(now);
                mask(d, items.len());
                self.draw_menu_rows(d, &items, first, x + poses[live].dx * scale, y, scale,
                    alpha * poses[live].alpha, Some(self.menu.index), false, now);
            }
            d.clip(None);
        } else {
            self.draw_menu_rows(d, &items, self.menu.scroll.at(now), x, y, scale, alpha, Some(self.menu.index), true, now);
        }
    }

    fn draw_menu_rows(&mut self, d: &mut Draw, items: &[MenuItem], first: f32, left: f32, top: f32, panel_scale: f32,
        alpha: f32, selected: Option<usize>, interactive: bool, now: u32)
    {
        let overflow = items.len() > MENU_VISIBLE_ROWS;
        let clip_rows = interactive && overflow;
        let inset = if overflow { MENU_SCROLL_PAD - 4.0 } else { 6.0 };
        let clip_top = top + inset * panel_scale;
        let clip_bottom = top + (menu_height(items.len()) - inset) * panel_scale;
        if clip_rows {
            d.clip_scroll_faded((left - 8.0 * panel_scale, clip_top, (MENU_W + 16.0) * panel_scale,
                clip_bottom - clip_top), MENU_FADE * panel_scale, [true; 2]);
        }
        let pad_rows = usize::from(overflow);
        let visible = (first.floor() as usize).saturating_sub(pad_rows)
            ..items.len().min(first.ceil() as usize + MENU_VISIBLE_ROWS + pad_rows);
        let order = visible.clone().filter(|i| Some(*i) != selected).chain(visible.filter(|i| Some(*i) == selected));
        for i in order {
            let row = i as f32 - first;
            let item = &items[i];
            let f = selected.map_or(0.0, |_| self.menu.lift.at(i, now));
            let focus = f.clamp(0.0, 1.0);
            let (fx, fy) = PressShape::Bar.focus_axes(MENU_W - 2.0 * MENU_PAD, MENU_ITEM_H, f);
            let (px, py) = if interactive {
                self.pointer_region(PointerRegion::Menu(i, *item)).filter(|_| !self.reduce_motion)
                    .map_or((1.0, 1.0), |target| PressShape::Bar.axes(self.button_press.sample_for(target, now) * d.look.row_press_depth))
            } else { (1.0, 1.0) };
            let content_scale = panel_scale * PressShape::focus_ink_scale(fx, fy);
            let (hit_w, hit_h) = ((MENU_W - 2.0 * MENU_PAD) * panel_scale, MENU_ITEM_H * panel_scale);
            let (w, h) = (hit_w * fx * px, hit_h * fy * py);
            let (cx, cy) = (left + MENU_W / 2.0 * panel_scale,
                top + (menu_row_pad(items.len()) + row * MENU_ITEM_STEP + MENU_ITEM_H / 2.0) * panel_scale);
            let (x, y) = (cx - w / 2.0, cy - h / 2.0);
            if overflow && (y >= clip_bottom || y + h <= clip_top) { continue; }
            if interactive && alpha > 0.05 {
                let y = (cy - hit_h / 2.0).max(clip_top);
                let h = (cy + hit_h / 2.0).min(clip_bottom) - y;
                if h > 0.0 {
                    self.pointer_areas.push(PointerArea { region: PointerRegion::Menu(i, *item),
                        rect: [cx - hit_w / 2.0, y, hit_w, h], radius: h / 2.0, tilt: None, turn: 0.0 });
                }
            }
            if focus > 0.0 {
                d.fill(x, y, w, h, h / 2.0, [FOCUS_FACE_GRAY, FOCUS_FACE_GRAY, FOCUS_FACE_GRAY, alpha * focus]);
            }
            let destructive = *item == MenuItem::Uninstall;
            let style = match (focus >= 0.5, destructive) {
                (true, true) => &MENU_WARN_FOCUSED,
                (true, false) => &MENU_FOCUSED,
                (false, true) => &MENU_WARN,
                (false, false) => &MENU_NAME,
            };
            let scale = content_scale;
            let glyph = match item {
                MenuItem::Edit => Some(EDIT_HOME),
                MenuItem::Uninstall | MenuItem::Remove => Some(MINUS),
                MenuItem::AddToFolder => None,
                _ => Some(FOLDER),
            };
            let ink = [style.ink[0], style.ink[1], style.ink[2], alpha];
            let ink_width = hit_w * fx;
            let ink_left = cx - ink_width / 2.0;
            let content = ink_left + 15.0 * scale;
            if let Some(path) = glyph {
                let icon = d.glyph(path, 32, 1.8);
                d.inked_picture(icon, content, cy - 16.0 * scale, 32.0 * scale, 32.0 * scale, ink);
            }
            if *item == MenuItem::AddToFolder {
                let icon = d.glyph(MENU_NEXT, 24, 1.8);
                d.inked_picture(icon, ink_left + ink_width - 31.0 * scale, cy - 12.0 * scale, 24.0 * scale, 24.0 * scale, ink);
            }
            let label = self.menu_label(*item);
            if let Some(text) = d.text(label, style) {
                let ink_scale = scale.min((ink_width - 92.0 * scale) / text.advance.max(1.0));
                text.draw_scaled(d, content + 46.0 * scale, cy + 8.0 * ink_scale, ink_scale, alpha);
            }
        }
        if clip_rows {
            d.clip(None);
        }
    }

    fn folder_tile_centre(&self, name: &str, now: u32) -> (f32, f32) {
        let at = self.tiles.iter().position(|t| t.app.inside.is_some() && t.app.title == name).unwrap_or(self.focus);
        let (row, col) = self.place_of(at);
        (tile_centre(col), row_top(row) + self.row_offset(row, now) + TILE_H / 2.0)
    }

    fn visible_folder_focus(&self) -> Option<usize> {
        ((self.zone == Zone::Folder && self.tile_hover != TileHover::OutsideTile)
            || (self.zone == Zone::Menu && self.menu.from_folder)).then_some(self.folder_index)
    }

    fn draw_folder(&mut self, d: &mut Draw, now: u32) {
        let open = self.zone == Zone::Folder || (self.zone == Zone::Menu && self.menu.from_folder);
        let Some((name, mut inside)) = self.folder.take() else {
            self.folder_motion = FolderMotion::shut();
            self.folder_backdrop.clear(d);
            return;
        };
        if open != self.folder_motion.open {
            let from = self.folder_tile_centre(&name, now);
            if open {
                self.folder_motion.open(from, inside.len().min(FOLDER_PAGE_LEN), &d.look, self.reduce_motion, now);
            } else {
                self.folder_motion.close(from, &d.look, self.reduce_motion, now);
            }
        }
        let m = &self.folder_motion;
        let shown = m.shown(now);
        if shown <= 0.002 {
            self.folder_backdrop.clear(d);
            self.folder = Some((name, inside));
            return;
        }
        let alpha = (shown * 4.0).clamp(0.0, 1.0);
        self.dim(d, 0.38 * shown.clamp(0.0, 1.0));
        let pages = folder_page_count(inside.len());
        // Reserve all three rows even when the folder has fewer apps.
        let panel = Box2 { cx: DESIGN_W / 2.0, cy: FOLDER_PANEL_TOP + FOLDER_PANEL_H / 2.0,
            w: FOLDER_PANEL_W, h: FOLDER_PANEL_H };
        let tile = Box2 { cx: m.from.0, cy: m.from.1, w: TILE_W, h: TILE_H };
        let now_box = m.place(panel, tile, now);
        let (sx, sy) = (now_box.w / panel.w, now_box.h / panel.h);
        let map = |x: f32, y: f32| (now_box.cx + (x - panel.cx) * sx, now_box.cy + (y - panel.cy) * sy);
        let radius = (34.0 + 10.0 * shown.clamp(0.0, 1.0)).min(now_box.h / 2.0);
        let glass = Glass { x: now_box.cx - now_box.w / 2.0, y: now_box.cy - now_box.h / 2.0, w: now_box.w, h: now_box.h, radius, blur: 1.0, sheen: 1.0, rim: 1.0, alpha };
        // Soften the entire composed Home scene first. The glass refracts that
        // same image, instead of applying an extra local blur inside the box.
        let scene = self.folder_backdrop.paint(d, shown.clamp(0.0, 1.0));
        self.draw_local_glass(d, &glass, scene, now);
        let ink = m.ink(now);
        let ink_scale = (sx + sy) / 2.0;
        if let Some(title) = d.text_fit(&name, &FOLDER_TITLE, FOLDER_PANEL_W - 160.0) {
            let (tx, ty) = map(panel.cx, FOLDER_TITLE_CY);
            let (w, h) = ((title.advance + 88.0).max(150.0) * ink_scale, FOLDER_TITLE_H * ink_scale);
            d.fill(tx - w * 0.5, ty - h * 0.5, w, h, h * 0.5, [1.0, 1.0, 1.0, 0.76 * alpha * ink]);
            let baseline = ty - (title.ink_y[0] + title.ink_y[1]) * 0.5 * ink_scale;
            title.draw_scaled(d, tx - title.advance * 0.5 * ink_scale, baseline, ink_scale, alpha * ink);
        }
        let scroll = self.folder_page_slide.at(now).clamp(0.0, (pages - 1) as f32);
        let live_page = self.folder_index / FOLDER_PAGE_LEN;
        let sliding = self.folder_page_slide.busy(now);
        self.folder_slides.retain(|_, slide| slide.active(now));
        let mut masked = sliding || !self.folder_slides.is_empty();
        // Only contain moving pages and changing slots, never use a fade.
        if masked {
            d.clip(Some((glass.x, 0.0, glass.w, DESIGN_H)));
        }
        let selected = self.visible_folder_focus();
        for (i, tile) in inside.iter_mut().enumerate() {
            tile.motion.lift_to(f32::from(Some(i) == selected), &d.look, self.reduce_motion, now);
        }
        let arrivals: [f32; FOLDER_PAGE_LEN] = std::array::from_fn(|i| self.folder_motion.app(i, now));
        let last = self.folder_edit.as_ref().map(|_| self.folder_index).or(selected).filter(|i| *i < inside.len());
        // Paint the focused face on top of the other tiles, including their shadows.
        for i in (0..inside.len()).filter(|i| Some(*i) != last).chain(last) {
            let lift = inside[i].motion.lift.at(now);
            let f = lift.clamp(0.0, 1.0);
            let page = i / FOLDER_PAGE_LEN;
            let local = i % FOLDER_PAGE_LEN;
            let offset = page as f32 - scroll;
            let id = &inside[i].app.id;
            let picked = self.folder_edit.as_ref().is_some_and(|edit| &edit.id == id);
            let slot_motion = self.folder_slides.get(id);
            if !picked && slot_motion.is_none() && ((!sliding && page != live_page) || offset.abs() >= 1.0) { continue; }
            if picked && masked {
                d.clip(None);
                masked = false;
            }
            let v = arrivals[local];
            let seen = (v * 1.4).clamp(0.0, 1.0) * alpha;
            if seen <= 0.0 || v <= 0.01 {
                continue;
            }
            let arrive = v.max(0.0);
            let [world_x, world_y, _, _] = folder_slot(i, 0.0);
            let slot = [world_x, world_y, 1.0, world_y];
            let [x, y, _, _] = slot_motion.map_or(slot, |slide| slide.draw_at(slot, now));
            let (x, y) = (x - scroll * FOLDER_PANEL_W, y + (1.0 - v) * 40.0);
            let scale = (1.0 + (LIFT_APP - 1.0) * lift) * arrive;
            let (bx, by, w, h) = Self::folder_tile_box((x, y), (sx, sy), scale, map);
            let active = self.zone == Zone::Folder && !self.reduce_motion && self.folder_edit.is_none();
            let tilt = if active { self.folder_tilts.tilt_at(&inside, i, now) } else { None };
            let (dx, dy) = tilt.map_or((0.0, 0.0), |pose| {
                if self.folder_tilts.travel(i, now) { tile_travel_arc(pose) } else { tile_hover_orbit(pose, w, h) }
            });
            let [cx, cy] = self.reorder_drag.centre(ink_key(id), [bx + dx + w * 0.5, by + dy + h * 0.5], picked, now);
            let pose = self.reorder_pose(id, now);
            let (bx, by) = pose.place((cx - w * 0.5, cy - h * 0.5, w, h));
            let tile = &mut inside[i];
            if self.zone == Zone::Folder && page == live_page && !sliding && self.folder_edit.is_none() {
                self.pointer_areas.push(PointerArea { region: PointerRegion::Folder(i),
                    rect: [bx, by, w, h], radius: TILE_RADIUS * w / TILE_W, tilt, turn: 0.0 });
            }
            let press = self.tile_press.as_ref().filter(|press| press.id == tile.app.id && !self.reduce_motion)
                .map_or(1.0, |press| press.painted_scale(LaunchTile::Folder, open && Some(i) == selected, f, now))
                * self.reorder_press_scale(&tile.app.id, now);
            let (bx, by, w, h) = centred_tile_box((bx + w / 2.0, by + h / 2.0), (w * press, h * press));
            let radius = TILE_RADIUS * w / TILE_W;
            if self.is_menu_light_source(true, &tile.app.id) {
                self.menu_tile_light = Some(MenuTileLight { bounds: [bx, by, w, h],
                    radius, tilt: tilt.unwrap_or([0.0; 4]), turn: 0.0,
                    clip_y: [0.0, DESIGN_H] });
            }
            let icon = Self::icon_of(d, tile, &mut self.icon_backgrounds);
            let shadow = shaded([0, 1, 2].map(|k| SHADOW_REST[k] + (SHADOW_GRID[k] - SHADOW_REST[k]) * f), d.look.grid_shadow);
            let margin = shadow[0] + shadow[1] + 12.0;
            Self::tile_uniforms(d, tile, icon, (bx, by, w, h), radius, shadow, f);
            let hover_light = active && self.folder_tilts.hover_light(i, now);
            d.p.tile.set1(c"u_pointer_light", if hover_light { f } else { 0.0 });
            let directional = if active && !hover_light { self.folder_tilts.directional_light_at(i, now) } else { 0.0 };
            d.p.tile.set1(c"u_directional_light", directional);
            if let Some([cx, cy, sx, sy]) = tilt { d.p.tile.set4(c"u_tilt", cx, cy, sx, sy); }
            if !open {
                // Fade the whole painted tile, not only its label. At the
                // end of the close, only the real mini preview remains visible.
                d.p.tile.set1(c"u_tile_opacity", v.clamp(0.0, 1.0) * alpha);
            }
            d.p.tile.set1(c"u_turn", pose.angle);
            d.gfx.quad(&d.p.tile, bx - margin, by - margin, w + 2.0 * margin, h + 2.0 * margin);
            d.p.tile.set1(c"u_turn", 0.0);
            let open_dot = self.open_dot_ink.opacity(ink_key(&tile.app.id), self.open_apps.contains(&tile.app.id),
                if self.reduce_motion { 0.0 } else { INK_FADE_MS }, now);
            Self::draw_open_dot(d, map(x + FOLDER_TILE_W / 2.0, y - BAR_ABOVE_TILES / 2.0), (1.0 - f) * open_dot * seen);
            if !self.hide_names && f > 0.004 {
                let (_, baseline) = map(x + FOLDER_TILE_W / 2.0, y + GRID_LABEL_BELOW - GRID_LABEL_RISE * f);
                let (_, tile_top) = map(x, y);
                let centre = (cx, cy - FOLDER_TILE_H * sy / 2.0 + baseline - tile_top);
                let badge = self.app_badge_ink.opacity(ink_key(&tile.app.id), self.app_badges.contains(&tile.app.id),
                    if self.reduce_motion { 0.0 } else { INK_FADE_MS }, now);
                Self::app_label(d, &tile.app.title, &TILE_LABEL, centre, ink_scale, seen * f, badge);
            }
        }
        if masked { d.clip(None); }
        if pages > 1 {
            let pitch = 20.0f32.min((FOLDER_PANEL_W - 96.0) / pages as f32);
            let radius = 4.5f32.min(pitch * 0.30) * ink_scale;
            for page in 0..pages {
                let x = panel.cx + (page as f32 - (pages - 1) as f32 / 2.0) * pitch;
                let (dx, dy) = map(x, FOLDER_PANEL_TOP + FOLDER_PANEL_H - 33.0);
                let active = (1.0 - (scroll - page as f32).abs()).clamp(0.0, 1.0);
                d.fill(dx - radius, dy - radius, 2.0 * radius, 2.0 * radius, radius,
                    [1.0, 1.0, 1.0, (0.34 + 0.66 * active) * alpha * ink]);
            }
        }
        self.folder = Some((name, inside));
    }

    fn draw_local_glass(&self, d: &mut Draw, glass: &Glass, scene: Option<GlassScene>, now: u32) {
        let (fade, veil) = (self.glass_wallpaper_fade_at(now), self.glass_home_veil_at(now));
        d.with_home_glass(fade, veil, scene, |d| d.glass(glass));
    }

    fn is_menu_light_source(&self, in_folder: bool, id: &str) -> bool {
        self.menu_light_source.as_ref().is_some_and(|(folder, key)| *folder == in_folder && key.as_str() == id)
    }

    fn dim_menu_backdrop(&self, d: &Draw, alpha: f32) {
        let Some(tile) = &self.menu_tile_light else { return self.dim(d, alpha); };
        let p = &d.p.menu_dim;
        p.activate();
        p.set1(c"u_alpha", alpha);
        let [x, y, w, h] = tile.bounds;
        p.set4(c"u_box", x, y, w, h);
        p.set1(c"u_radius", tile.radius);
        let [cx, cy, sx, sy] = tile.tilt;
        p.set4(c"u_tilt", cx, cy, sx, sy);
        p.set1(c"u_turn", tile.turn);
        p.set2(c"u_keep_y", tile.clip_y[0], tile.clip_y[1]);
        d.gfx.quad(p, 0.0, 0.0, DESIGN_W, DESIGN_H);
    }

    fn dim(&self, d: &Draw, alpha: f32) {
        d.p.dim.activate();
        d.p.dim.set1(c"u_alpha", alpha);
        d.gfx.quad(&d.p.dim, 0.0, 0.0, DESIGN_W, DESIGN_H);
    }

    pub fn toast_showing(&self) -> bool {
        self.toast.is_some()
    }

    pub(crate) fn settings_notice_showing(&self) -> bool {
        self.settings_notice.is_some()
    }

    pub(crate) fn settings_notice_moving(&self) -> bool {
        self.settings_notice.as_ref().is_some_and(|(_, message)| message.moving())
    }

    pub(crate) fn settings_job_wait(&mut self, epoch: u64, text: &str, now: u32) {
        self.toast = None;
        self.settings_notice = Some((epoch, crate::message::Message::waiting(text, &self.look_for_toast, now)));
    }

    pub(crate) fn settings_job_result(&mut self, epoch: u64, text: &str, error: bool, now: u32) {
        match self.settings_notice.as_mut() {
            Some((current, message)) if *current == epoch => message.finish_wait(text, error),
            None => self.toast(text, error, now),
            _ => {} // A newer job already owns the visible notice.
        }
    }

    pub fn toast_over(&mut self, d: &mut Draw, now: u32, overlay: bool) {
        self.look_for_toast = d.look.clone();
        let is_job = self.settings_notice.is_some();
        let message = if let Some((_, message)) = self.settings_notice.as_mut() { Some(message) }
            else { self.toast.as_mut() };
        let Some(message) = message else {
            self.notice_backdrop.clear(d);
            return;
        };
        let style = if message.error { &TOAST_ERROR } else { &TOAST };
        let Some(t) = d.text(&message.text, style) else { return };
        let Some((frame, alpha)) = message.frame((t.advance + 56.0) / 2.0, &d.look, self.reduce_motion, now) else {
            if is_job { self.settings_notice = None; } else { self.toast = None; }
            self.notice_backdrop.clear(d);
            return;
        };
        let alpha_from = if overlay { GL_ONE } else { GL_ZERO };
        let alpha_kept = if overlay { GL_ONE_MINUS_SRC_ALPHA } else { GL_ONE };
        d.blend_over(alpha_from, alpha_kept);
        d.liquid_notice(&frame.shapes(alpha), &mut self.notice_backdrop, overlay);
        if frame.ink > 0.003 {
            t.draw(d, crate::message::CX - t.advance / 2.0, crate::message::CY + 9.0, frame.ink);
        }
    }

    pub fn draw(&mut self, d: &mut Draw, now: u32, toast_in_idle: bool, controls_panel_alpha: f32) -> bool {
        let idle = self.idle_wallpaper.at(now).clamp(0.0, 1.0);
        if idle == 0.0 {
            d.gfx.free(&mut self.idle_print_scene);
            self.draw_home_scene(d, now, false, controls_panel_alpha);
            return false;
        }
        if self.idle_print_scene.tex == 0 {
            self.idle_print_scene = d.gfx.blank(DESIGN_W as i32, DESIGN_H as i32);
        }
        if self.idle_print_scene.tex == 0 {
            self.draw_home_scene(d, now, false, controls_panel_alpha);
            return false;
        }

        // Render the familiar scene (so glass still samples its background),
        // but track how much RGB belongs to the foreground in the alpha channel.
        d.gfx.screen_is(Some(self.idle_print_scene));
        d.with_ambient_print(idle, |d| self.draw_home_scene(d, now, true, controls_panel_alpha));
        // Like the clock and weather, notices shown on plain Idle are part of
        // its Print Look; cover and panel notices instead use the final frame.
        if toast_in_idle {
            self.toast_over(d, now, false);
        }
        d.gfx.screen_is(None);
        unsafe { glDisable(GL_BLEND); }
        let from = &self.fading_from;
        let has_previous = from.sharp.tex != 0;
        let old = if has_previous { [from.sharp, from.veil] } else { [self.sharp, self.veil] };
        let ambient = Self::ambient_sharp(self.sharp, self.idle_sharp);
        let previous = if has_previous { Self::ambient_sharp(from.sharp, from.idle_sharp) } else { ambient };
        let fade = if has_previous { self.wallpaper_fade.at(now) } else { 1.0 };
        d.print_ambient_layer(self.idle_print_scene, [self.sharp, self.veil], old,
            [ambient, previous], [fade, self.home_veil_at(now), idle]);
        d.blend_over(GL_ZERO, GL_ONE);
        toast_in_idle
    }

    fn draw_home_scene(&mut self, d: &mut Draw, now: u32, track_foreground: bool, controls_panel_alpha: f32) {
        self.pointer_areas.clear();
        self.menu_tile_light = None;
        d.pictures.next_frame();
        let idle = self.idle_wallpaper.at(now);
        let veiled = self.home_veil_at(now);
        let asleep = self.sleep.at(now);
        let clock_alpha = self.status_alpha.at(now);
        let home_alpha = clock_alpha * (1.0 - (asleep * 2.0).min(1.0));

        self.order_slides.retain(|_, slide| slide.active(now));
        let transferring = !self.order_slides.is_empty() || self.reorder_drag.active();
        let mut pictures: Vec<Option<(Tex, Tex)>> = Vec::with_capacity(self.tiles.len());
        for at in 0..self.tiles.len() {
            let row = self.place_of(at).0;
            let top = self.order_layout(at, now, true)[1];
            // The next row's shadow must not peek in if its tile is outside the grid view.
            let dragged = self.reorder_drag.active() && self.moving.as_ref() == Some(&self.tiles[at].app.id);
            let seen = idle < 1.0 && (dragged || (top < DESIGN_H && top + TILE_H + 80.0 >= 0.0));
            pictures.push(if seen {
                let tile = &mut self.tiles[at];
                let icon = Self::icon_of(d, tile, &mut self.icon_backgrounds);
                let shade = if row > 0 { d.look.grid_shadow } else { 1.0 };
                Some((Self::resting_tile(d, tile, icon, shade, !self.dock), icon))
            } else {
                None
            });
        }
        if idle < 1.0 && self.live_top() + self.row_offset(self.row_count(), now) - LIVE_TITLE_H <= DESIGN_H {
            let offset = self.live_offset.at(now);
            for (_, live) in self.live.iter_mut().enumerate().filter(|(at, l)| l.shown.id != GUIDE_TILE && live_in_view(*at, offset)) {
                let icon = Self::channel_icon(d, &live.tile);
                let shade = d.look.grid_shadow;
                Self::resting_tile(d, &mut live.tile, icon, shade, true);
            }
        }
        let ends = self.dock_ends(now);
        let bar = (idle < 1.0).then(|| self.bar_plates(d, ends));

        d.gfx.into_screen();
        unsafe {
            glClearColor(0.0, 0.0, 0.0, 1.0);
            glClear(GL_COLOR_BUFFER_BIT);
            glDisable(GL_BLEND);
        }
        if track_foreground {
            unsafe {
                // Draw the wallpaper RGB normally with zero foreground coverage.
                glEnable(GL_BLEND);
                glBlendFuncSeparate(GL_ONE, GL_ZERO, GL_ZERO, GL_ZERO);
            }
        }
        let faded_in = self.wallpaper_fade.at(now);
        if faded_in >= 1.0 {
            self.fading_from.clear(d);
        }
        if self.sharp.tex == 0 {
        } else if self.fading_from.sharp.tex != 0 {
            d.wallpaper_mix([self.sharp, self.veil], [self.fading_from.sharp, self.fading_from.veil], faded_in, veiled);
        } else if veiled <= 0.0 {
            d.copy_whole(self.sharp, 1.0, 1.0, 0.0, 0.0);
        } else if veiled >= 1.0 {
            d.copy_whole(self.veil, 1.0, 1.0, 0.0, 0.0);
        } else {
            d.wallpaper_mix([self.sharp, self.veil], [self.sharp, self.veil], 1.0, veiled);
        }

        d.blend_over(GL_ZERO, GL_ONE);
        if idle >= 1.0 {
            self.guide_backdrop.clear(d);
            self.draw_status(d, home_alpha, clock_alpha, asleep, idle);
            return;
        }
        let chrome_alpha = home_alpha * (1.0 - idle);
        let in_lab = self.lab.is_some();
        if !in_lab {
            self.draw_forecast(d, chrome_alpha);
            self.draw_caption(d, chrome_alpha, now);
        }
        let focus_row = self.place_of(self.focus).0;
        let lifted = self.moving.as_ref().and_then(|id| self.tiles.iter().position(|t| &t.app.id == id));
        self.draw_live(d, now);
        let rows = self.row_count();
        for row in (0..rows).rev() {
            if !transferring && row > 0 && row_top(row) + self.row_offset(row, now) >= DESIGN_H {
                continue;
            }
            if row == 0 && self.sharp.tex != 0 {
                if let Some((lens, gloss)) = bar {
                    self.draw_bar(d, lens, gloss, BAR_TOP + self.row_offset(0, now), veiled, faded_in, now);
                    unsafe { glEnable(GL_BLEND) }
                }
            }
            let (bar_count, cols) = (self.bar_count, self.cols);
            let in_row = |at: &usize| place(*at, bar_count, cols).0 == row;
            let last = if lifted.is_some_and(|at| self.place_of(at).0 == row) { lifted } else { (row == focus_row).then_some(self.focus) };
            for at in (0..self.tiles.len()).filter(in_row).filter(|&at| Some(at) != last).chain(last) {
                if transferring && lifted == Some(at) { continue; }
                if let Some(Some((resting, icon))) = pictures.get(at) {
                    self.draw_tile(d, at, *resting, *icon, now);
                }
            }
            if !in_lab {
                self.draw_open_dots(d, row, now);
                self.draw_grid_labels(d, row, now);
            }
        }

        if let Some(at) = lifted.filter(|_| transferring) {
            if let Some(Some((resting, icon))) = pictures.get(at) {
                // The carried tile crosses above its neighbours even when
                // its destination belongs to a different row.
                self.draw_tile(d, at, *resting, *icon, now);
            }
        }
        if !in_lab {
            self.draw_status(d, home_alpha, clock_alpha + (1.0 - clock_alpha) * asleep, asleep, idle);
        }
        self.draw_top(d, chrome_alpha, now, controls_panel_alpha);
        if in_lab {
            return;
        }
        let hint_on = self.moving.is_some() && self.zone == Zone::Rows;
        self.reorder_hint_ink.update(hint_on.then_some(&()), if self.reduce_motion { 0.0 } else { INK_FADE_MS }, now);
        let (hint_ink, hint_alpha) = self.reorder_hint_ink.seen(now);
        if hint_ink.is_some() && hint_alpha > 0.0 {
            let hint = Style { px: 26, weight: "500", spacing_em: 0.0, feature: "", ink: INK_ON_PHOTO, shadows: &TEXT_SHADOW };
            if let Some(text) = d.text("Move with the remote or arrows · OK to drop", &hint) {
                text.draw(d, DESIGN_W / 2.0 - text.advance / 2.0, 120.0 + 26.0, hint_alpha * chrome_alpha);
            }
        }
        self.draw_folder(d, now);
        self.draw_menu(d, now);
    }

    fn dock_bar_y(&self, now: u32) -> f32 {
        BAR_TOP + self.sleep.at(now) * SLEEP_DROP
    }

    pub(crate) fn dock_backdrop_at(&self, x: f32, y: f32, now: u32) -> bool {
        let ends = self.dock_ends(now);
        let bounds = ends.bounds(self.dock_bar_y(now));
        let side = usize::from(x >= bounds[0] + bounds[2] / 2.0);
        !crate::pointer::within_rounded(x, y, bounds, ends.radii()[side])
    }

    pub fn draw_dock(&mut self, d: &mut Draw, now: u32) {
        self.pointer_areas.clear();
        d.pictures.next_frame();
        let mut pictures = Vec::with_capacity(self.bar_count);
        for tile in self.tiles.iter_mut().take(self.bar_count) {
            let icon = Self::icon_of(d, tile, &mut self.icon_backgrounds);
            pictures.push((Self::resting_tile(d, tile, icon, 1.0, false), icon));
        }
        let ends = self.dock_ends(now);
        let (lens, gloss) = self.bar_plates(d, ends);
        d.gfx.into_screen();
        unsafe {
            glClearColor(0.0, 0.0, 0.0, 0.0);
            glClear(GL_COLOR_BUFFER_BIT);
            glBlendFuncSeparate(GL_ONE, GL_ONE_MINUS_SRC_ALPHA, GL_ONE, GL_ONE_MINUS_SRC_ALPHA);
        }
        self.draw_bar(d, lens, gloss, self.dock_bar_y(now), 0.0, 1.0, now);
        unsafe { glEnable(GL_BLEND) }
        let last = (self.focus < self.bar_count).then_some(self.focus);
        for at in (0..self.bar_count).filter(|&at| Some(at) != last).chain(last) {
            let (resting, icon) = pictures[at];
            self.draw_tile(d, at, resting, icon, now);
        }
        self.draw_open_dots(d, 0, now);
    }

    pub fn set_live(&mut self, d: &mut Draw, shown: Vec<LiveShown>, now: u32) {
        let slot = livetv::live_slot(self.cols, TILE_W, TILE_GAP);
        if shown.iter().eq(self.live.iter().map(|l| &l.shown)) && slot == self.live_slot {
            return;
        }
        self.pointer_areas.clear();
        let mut old: Vec<LiveTile> = std::mem::take(&mut self.live);
        for s in shown {
            let id = if s.id == GUIDE_TILE { GUIDE_TILE.to_string() } else { format!("{CHANNEL_PREFIX}{}", s.id) };
            let kept = old.iter().position(|l| l.tile.app.id == id && l.shown.name == s.name && l.shown.logo == s.logo).map(|at| old.remove(at));
            let tile = match kept {
                Some(l) => l.tile,
                None => {
                    d.let_go(|key| key == icon_key(&id) || key == tile_key(&id) || key.starts_with(&format!("{}:", tile_key(&id))));
                    let color = (id != GUIDE_TILE).then(|| crate::card::colour_of(&s.name));
                    let title = if id == GUIDE_TILE { "Guide".to_string() } else { s.name.clone() };
                    Tile { gradient: None, bg: Some(color.unwrap_or(TILE_WITHOUT_COLOUR)), app: Shown { id, title, icon_file: s.logo.clone(), glyph: None, color, inside: None }, focus: Anim::still(0.0), motion: TileMotion::still(0.0) }
                }
            };
            self.live.push(LiveTile { shown: s, tile });
        }
        self.live_slot = slot;
        if self.live.is_empty() && self.in_live {
            self.in_live = false;
            self.focus = first_of(self.row_count() - 1, self.bar_count, self.cols);
        }
        self.live_at = self.live_at.min(self.live.len().saturating_sub(1));
        self.settle(now);
    }

    fn channel_icon(d: &mut Draw, tile: &Tile) -> Tex {
        let key = icon_key(&tile.app.id);
        if let Some(icon) = d.pictures.find(&key) {
            return icon;
        }
        let face = crate::card::channel_card(&d.fonts, &tile.app.title, tile.app.icon_file.as_deref(), &crate::card::TILE_CARD);
        let picture = d.gfx.upload_rgba(&face.rgba, face.w, face.h);
        d.keep(&key, picture);
        picture
    }

    fn draw_live(&mut self, d: &mut Draw, now: u32) {
        let top = self.live_top() + self.row_offset(self.row_count(), now);
        if self.live.is_empty() || top - LIVE_TITLE_H > DESIGN_H {
            self.guide_backdrop.clear(d);
            return;
        }
        let mut guide_drawn = false;
        let lit = self.live_focused() || !self.engaged;
        if let Some(title) = d.text("Live TV", &ROW_TITLE) {
            title.draw(d, ROWS_EDGE, top - LIVE_TITLE_ABOVE, if lit { 1.0 } else { 0.72 });
        }
        let offset = self.live_offset.at(now);
        let step = TILE_W + TILE_GAP;
        let order: Vec<usize> = (0..self.live.len()).filter(|&at| at != self.live_at).chain(std::iter::once(self.live_at)).collect();
        for at in order {
            let left = ROWS_EDGE + at as f32 * step - offset;
            if !live_in_view(at, offset) {
                continue;
            }
            let f = self.live[at].tile.focus.at(now);
            let (base_x, base_y, base_w, base_h) = Self::live_tile_box(left, top, f);
            let press = self.tile_press.as_ref().filter(|p| !self.reduce_motion && p.id == self.live[at].shown.id)
                .map_or(1.0, |p| p.painted_scale(LaunchTile::Live, self.live_focused() && at == self.live_at, f, now));
            let (w, h) = (base_w * press, base_h * press);
            let (x, y) = (base_x + (base_w - w) / 2.0, base_y + (base_h - h) / 2.0);
            let scale = w / TILE_W;
            if self.resting_zone() && self.viewport_lower() {
                self.pointer_areas.push(PointerArea { region: PointerRegion::Live(at),
                    rect: [base_x, base_y, base_w, base_h], radius: TILE_RADIUS * base_w / TILE_W, tilt: None, turn: 0.0 });
            }
            if self.live[at].shown.id == GUIDE_TILE {
                let glass = Glass { x, y, w, h, radius: TILE_RADIUS * scale, blur: f, sheen: 1.0 + 1.6 * f, rim: 1.0 + 0.6 * f, alpha: 1.0 };
                guide_drawn = y < DESIGN_H && y + h > 0.0;
                let scene = if guide_drawn {
                    self.guide_backdrop.sample(d, glass_crop_for(d, [x, y, w, h], 1.0))
                } else {
                    None
                };
                self.draw_local_glass(d, &glass, scene, now);
                let g = TILE_H * 0.58 * base_w / TILE_W;
                let icon = d.glyph(GUIDE_GLYPH, (TILE_H * 0.58) as i32, 1.6);
                d.inked_picture(icon, x + w / 2.0 - g / 2.0, y + h / 2.0 - g / 2.0, g, g, [INK_ON_PHOTO[0], INK_ON_PHOTO[1], INK_ON_PHOTO[2], 1.0]);
                if f > 0.0 && !self.hide_names {
                    if let Some(text) = d.text("Guide", &TILE_LABEL) {
                        text.draw(d, left + TILE_W / 2.0 - text.advance / 2.0, top + GRID_LABEL_BELOW - GRID_LABEL_RISE * f, f);
                    }
                }
                continue;
            }
            let icon = Self::channel_icon(d, &self.live[at].tile);
            let resting = if f <= 0.0 && press == 1.0 { d.pictures.find(&resting_key(&self.live[at].tile.app.id, d.look.grid_shadow, true)) } else { None };
            if let Some(resting) = resting {
                let [r, g, b, _] = tile_backdrop(self.live[at].tile.bg, 0.0);
                d.cached_tile(resting, [left, top, TILE_W, TILE_H], TILE_RADIUS, TILE_MARGIN,
                    [r, g, b], shaded(SHADOW_REST, d.look.grid_shadow), 1.0);
            } else {
                let shadow = shaded([0, 1, 2].map(|i| SHADOW_REST[i] + (SHADOW_GRID[i] - SHADOW_REST[i]) * f), d.look.grid_shadow);
                let margin = shadow[0] + shadow[1] + 4.0;
                Self::tile_uniforms(d, &self.live[at].tile, icon, (x, y, w, h), TILE_RADIUS * scale, shadow, f);
                d.p.tile.set1(c"u_turn", 0.0);
                d.gfx.quad(&d.p.tile, x - margin, y - margin, w + 2.0 * margin, h + 2.0 * margin);
            }
            if self.preview_showing.as_deref() == Some(self.live[at].shown.id.as_str()) {
                d.hole(x, y, w, h, TILE_RADIUS * scale);
            }
            if self.preview_loading.as_deref() == Some(self.live[at].shown.id.as_str()) {
                d.spinner(x + 20.0 * scale, y + 20.0 * scale, 18.0 * scale, 2.5 * scale, now);
            }
            let shown = self.live[at].shown.clone();
            let done = shown.now.as_ref().map_or(0.0, |p| livetv::progress(p, self.unix_now));
            let (bx, by, bw) = (x + 22.0 * scale, y + h - (16.0 + 6.0) * scale, w - 44.0 * scale);
            d.plate(&BAR_PLATE, bx, by, bw, 6.0 * scale, 1.0);
            if done > 0.0 {
                d.plate(&BAR_FILL, bx, by, (bw * done).max(6.0 * scale), 6.0 * scale, 1.0);
            }
            if f > 0.0 {
                let (reading, ink) = self.live_readout_ink.get(ink_key(&shown.id), Some(&shown),
                    if self.reduce_motion { 0.0 } else { INK_FADE_MS }, now);
                if let Some(reading) = reading.filter(|_| ink > 0.0) {
                    Self::draw_live_info(d, reading, left, top + TILE_H + LIVE_INFO_GAP, f * ink,
                        self.twenty_four_hour, self.unix_now);
                }
            }
        }
        if !guide_drawn {
            self.guide_backdrop.clear(d);
        }
    }

    fn draw_live_info(d: &mut Draw, shown: &LiveShown, left: f32, top: f32, alpha: f32, twenty_four_hour: bool, unix_now: u64) {
        let clock = |t: u64| crate::clock::clock_text(t, twenty_four_hour);
        if let Some(line) = d.text_fit(&format!("{} · {}", shown.number, shown.name), &INFO_LINE, LIVE_INFO_W) {
            line.draw(d, left, top + 21.0, 0.78 * alpha);
        }
        let title = match (&shown.now, &shown.next) {
            (Some(now), _) => now.title.clone(),
            (None, Some(_)) => "Off air".to_string(),
            (None, None) if shown.loading => "Loading…".to_string(),
            (None, None) => "No guide data".to_string(),
        };
        if let Some(text) = d.text_fit(&title, &INFO_TITLE, LIVE_INFO_W) {
            text.draw(d, left, top + 61.0, alpha);
        }
        let times_baseline = top + 97.7;
        match (&shown.now, &shown.next) {
            (Some(now), next) => {
                let mut x = left;
                if let Some(span) = d.text(&format!("{} – {}", clock(now.start), clock(now.end)), &INFO_LINE) {
                    span.draw(d, x, times_baseline, 0.9 * alpha);
                    x += span.advance + 16.0;
                }
                let meter_y = times_baseline - 7.7 - 2.5;
                d.plate(&METER, x, meter_y, 160.0, 5.0, 0.9 * alpha);
                d.plate(&METER_FILL, x, meter_y, (160.0 * livetv::progress(now, unix_now)).max(5.0), 5.0, 0.9 * alpha);
                x += 160.0 + 16.0;
                if let Some(left_text) = d.text(&livetv::time_left(now, unix_now), &INFO_LINE) {
                    left_text.draw(d, x, times_baseline, 0.9 * alpha);
                }
                if let Some(next) = next {
                    if let Some(text) = d.text_fit(&format!("Next {} · {}", clock(next.start), next.title), &INFO_LINE, LIVE_INFO_W) {
                        text.draw(d, left, top + 134.0, 0.7 * alpha);
                    }
                }
            }
            (None, Some(next)) => {
                if let Some(text) = d.text(&format!("Starts at {}", clock(next.start)), &INFO_LINE) {
                    text.draw(d, left, times_baseline, 0.9 * alpha);
                }
            }
            (None, None) => {}
        }
    }

    pub fn frame_shown(&mut self, after: u32, draw_ms: f64) {
        if !self.mv.active {
            return;
        }
        let gap = after.wrapping_sub(self.mv.last);
        if self.mv.frames > 0 {
            self.mv.gaps.push(gap);
        }
        self.mv.frames += 1;
        self.mv.slowest = self.mv.slowest.max(gap);
        self.mv.draw_ms += draw_ms;
        self.mv.draw_worst = self.mv.draw_worst.max(draw_ms);
        self.mv.last = after;
    }

    pub fn move_ended(&mut self, now: u32) -> bool {
        if !self.mv.active {
            return false;
        }
        let mut m = std::mem::take(&mut self.mv);
        if m.frames == 0 {
            return false;
        }
        if let Some(usual) = usual_gap(&mut m.gaps) {
            self.refresh_ms = usual;
        }
        let late = m.gaps.iter().filter(|&&gap| gap as f32 > self.refresh_ms * 1.5).count();
        self.last_move = format!(
            "{}: {} frames of {}, {} late, slowest {} ms, draw {:.1} ms (worst {:.1})",
            m.name,
            m.frames,
            (now.wrapping_sub(m.started) as f32 / self.refresh_ms + 0.5) as i32,
            late,
            m.slowest,
            m.draw_ms / m.frames as f64,
            m.draw_worst
        );
        crate::note!("move {}", self.last_move);
        true
    }
}

pub fn dock_start(bar: &[&Shown], app: Option<&str>) -> usize {
    let Some(app) = app else { return 0 };
    bar.iter().position(|shown| shown.id == app || shown.inside.as_ref().is_some_and(|inside| inside.iter().any(|a| a.id == app))).unwrap_or(0)
}

pub fn usual_gap(gaps: &mut [u32]) -> Option<f32> {
    if gaps.len() < 5 {
        return None;
    }
    gaps.sort_unstable();
    let middle = gaps[gaps.len() / 2] as f32;
    (middle > 5.0 && middle < 50.0).then_some(middle)
}

pub fn moved_in_order(ids: &[String], id: &str, by: isize) -> Option<Vec<String>> {
    let from = ids.iter().position(|x| x == id)?;
    let to = (from as isize + by).clamp(0, ids.len() as isize - 1) as usize;
    if to == from {
        return None;
    }
    let mut out = ids.to_vec();
    let moving = out.remove(from);
    out.insert(to, moving);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str) -> Shown {
        Shown { id: id.into(), title: id.into(), icon_file: None, glyph: None, color: None, inside: None }
    }

    #[test]
    fn control_center_glass_uses_the_home_wallpaper_texture_and_frame_progress() {
        let mut home = Home::new();
        let old_blur = Tex { tex: 13, w: 320, h: 180 };
        let start = 10_000;
        let half = start + (WALLPAPER_FADE_MS / 2.0) as u32;
        home.wallpaper_fade = Anim::still(0.0);
        home.wallpaper_fade.go(1.0, WALLPAPER_FADE_MS, &EASE, start);
        assert_eq!(home.glass_wallpaper_fade_at(half), None);
        home.fading_from.glass = old_blur;
        assert_eq!(home.glass_wallpaper_fade_at(start), Some((old_blur, 0.0)));
        assert_eq!(home.glass_wallpaper_fade_at(half), Some((old_blur, home.wallpaper_fade.at(half))));
        assert_eq!(home.glass_wallpaper_fade_at(start + WALLPAPER_FADE_MS as u32), None);
    }

    #[test]
    fn settings_wallpaper_fades_independently_of_the_home_veil() {
        let mut home = Home::new();
        let previous = Tex { tex: 12, w: 60, h: 33 };
        let current = Tex { tex: 15, ..previous };
        home.settings_ambient = current;
        home.fading_from.settings_ambient = previous;
        let start = 10_000;
        home.wallpaper_fade = Anim::still(0.0);
        home.wallpaper_fade.go(1.0, WALLPAPER_FADE_MS, &EASE, start);
        let middle = start + (WALLPAPER_FADE_MS / 2.0) as u32;
        assert_eq!(home.cover_wallpaper_fade_at(middle), None);
        assert_eq!(home.settings_ambient_at(start), (current, Some((previous, 0.0))));
        assert_eq!(home.settings_ambient_at(middle), (current, Some((previous, home.wallpaper_fade.at(middle)))));
        assert_eq!(home.settings_ambient_at(start + WALLPAPER_FADE_MS as u32), (current, None));
    }

    #[test]
    fn folder_and_home_share_the_focus_spring_light_and_held_edge() {
        let look = crate::look::Look::defaults();
        let make = || ["a", "b"].into_iter().enumerate().map(|(i, id)| Tile {
            app: app(id), bg: None, gradient: None, focus: Anim::still(0.0),
            motion: TileMotion::still(f32::from(i == 0)),
        }).collect::<Vec<_>>();
        let mut h = Home::new();
        h.tiles = make();
        h.folder = Some(("Tools".into(), make()));
        h.zone = Zone::Folder;
        h.folder_index = 1;
        let (_, folder) = h.folder.as_mut().unwrap();
        h.tiles[1].motion.lift_to(1.0, &look, false, 100);
        folder[1].motion.lift_to(1.0, &look, false, 100);
        h.tile_tilts.navigate(&mut h.tiles, 0, 1, Key::Right, &look, 100);
        h.folder_tilts.navigate(folder, 0, 1, Key::Right, &look, 100);
        for t in [100, 142, 185, 250, 400] {
            for i in 0..2 {
                assert_eq!(h.tiles[i].motion.lift.at(t), folder[i].motion.lift.at(t));
                assert_eq!(h.tile_tilts.tilt_at(&h.tiles, i, t), h.folder_tilts.tilt_at(folder, i, t));
                assert_eq!(h.tile_tilts.directional_light_at(i, t), h.folder_tilts.directional_light_at(i, t));
            }
        }
        h.folder_tilts.navigate(folder, 1, 1, Key::Right, &look, 500);
        assert_eq!(h.folder_tilts.directional_light_at(1, 1000), 1.0);
        assert!(h.folder_tilts.release_edge(folder, Key::Right, 1000));
        assert_eq!(h.folder_tilts.directional_light_at(1, 1200), 0.0);
        assert_eq!(LaunchTile::Folder.lifted_scale(), LaunchTile::Home.lifted_scale());
    }

    #[test]
    fn folder_icon_composites_only_mini_tiles_over_a_transparent_canvas() {
        let folder = folder_picture(&[app("missing-icon")]);
        let px = |x: usize, y: usize| &folder.rgba[(y * folder.w as usize + x) * 4..][..4];
        assert_eq!(px(5, 5), &[0, 0, 0, 0]);
        assert_eq!(px(120, 120), &[0, 0, 0, 0]);
        assert_eq!(px(55, 35), &[255, 255, 255, 36]);
        assert_eq!(tile_backdrop(None, 0.0)[3], 0.10, "same tint as a transparent app tile");
    }

    #[test]
    fn closed_folder_preview_draws_nine_mini_tiles_and_no_tenth() {
        let apps: Vec<_> = (0..10).map(|i| {
            let mut a = app(&i.to_string());
            a.color = Some(if i == 9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] });
            a
        }).collect();
        let folder = folder_picture(&apps);
        for y in [34, 72, 109] {
            for x in [55, 120, 184] {
                let at = (y * folder.w as usize + x) * 4;
                assert_eq!(&folder.rgba[at..at + 4], &[0, 255, 0, 255]);
            }
        }
        assert!(!folder.rgba.chunks_exact(4).any(|p| p == [255, 0, 0, 255]));
    }

    #[test]
    fn cursor_can_leave_a_folder_tile_without_losing_the_dpad_position() {
        let mut h = Home::new();
        h.zone = Zone::Folder;
        h.folder_index = 1;
        assert_eq!(h.visible_folder_focus(), Some(1));
        assert!(h.focus_at_pointer(None));
        assert_eq!(h.visible_folder_focus(), None);
        assert_eq!(h.folder_index, 1);
        assert!(!h.resume_tile_navigation(&Key::Down));
        assert_eq!(h.visible_folder_focus(), Some(1));
        assert!(h.focus_at_pointer(Some(PointerRegion::Folder(2))));
        assert_eq!(h.visible_folder_focus(), Some(2));
    }

    #[test]
    fn folder_and_child_menu_do_not_change_the_grid_target_for_either_input() {
        for pointer in [false, true] {
            let mut home = Home::new();
            let mut folder = app("folder:Tools");
            folder.title = "Tools".into();
            folder.inside = Some(vec![app("a")]);
            home.tiles = [app("dock"), app("grid"), folder].into_iter().map(|app| Tile {
                app, bg: None, gradient: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0)
            }).collect();
            home.bar_count = 1;
            home.cols = 1;
            home.engaged = true;
            home.focus = 2;
            home.settle(0);
            let shift = home.shift.target();
            assert!(home.lower());
            if pointer { home.focus_at_pointer(Some(PointerRegion::Tile(2))); }
            assert_eq!(home.react(Key::Ok), None);
            assert_eq!(home.zone, Zone::Folder);
            assert!(home.lower());
            assert!(home.hold_focused(300));
            assert!(home.menu.from_folder);
            assert!(home.lower());
            home.react(Key::Back);
            assert_eq!(home.zone, Zone::Folder);
            assert!(home.lower());
            home.react(Key::Back);
            assert_eq!(home.zone, Zone::Rows);
            assert!(home.lower());
            assert_eq!(home.shift.target(), shift);
            assert_eq!(home.focus, 2);
            assert!(home.hold_focused(600));
            assert_eq!(home.current_menu(), [MenuItem::Edit, MenuItem::Rename]);
            home.react(Key::Down);
            assert_eq!(home.react(Key::Ok), Some(Action::RenameFolder("Tools".into())));
            assert!(home.hold_focused(900));
            assert_eq!(home.react(Key::Ok), None);
            assert_eq!(home.moving.as_deref(), Some("folder:Tools"));
            assert_eq!(home.react(Key::Up), Some(Action::Move("folder:Tools".into(), -1)));
        }
    }

    #[test]
    fn the_dock_starts_on_the_app_in_front_or_the_folder_holding_it_else_the_first() {
        let mut folder = app("folder:Games");
        folder.inside = Some(vec![app("stadia")]);
        let (plex, youtube) = (app("plex"), app("youtube"));
        let bar = [&plex, &folder, &youtube];
        assert_eq!(dock_start(&bar, Some("youtube")), 2);
        assert_eq!(dock_start(&bar, Some("stadia")), 1);
        assert_eq!(dock_start(&bar, Some("com.webos.app.livetv")), 0);
        assert_eq!(dock_start(&bar, None), 0);
    }

    #[test]
    fn the_bar_holds_the_first_apps_and_the_rest_fill_rows_as_wide() {
        assert_eq!(place(0, 6, 6), (0, 0));
        assert_eq!(place(5, 6, 6), (0, 5));
        assert_eq!(place(6, 6, 6), (1, 0));
        assert_eq!(place(13, 6, 6), (2, 1));
        assert_eq!(place(5, 5, 5), (1, 0));
    }

    #[test]
    fn left_and_right_stop_at_the_ends_of_a_row() {
        assert_eq!(moved(0, Key::Left, 14, 6, 6), 0);
        assert_eq!(moved(5, Key::Right, 14, 6, 6), 5);
        assert_eq!(moved(13, Key::Right, 14, 6, 6), 13);
        assert_eq!(moved(6, Key::Left, 14, 6, 6), 6);
        assert_eq!(moved(7, Key::Right, 14, 6, 6), 8);
    }

    #[test]
    fn down_into_a_short_row_lands_on_its_last_tile_and_up_comes_back_above_it() {
        assert_eq!(moved(4, Key::Down, 14, 6, 6), 10);
        assert_eq!(moved(10, Key::Down, 14, 6, 6), 13);
        assert_eq!(moved(13, Key::Up, 14, 6, 6), 7);
        assert_eq!(moved(13, Key::Down, 14, 6, 6), 13);
        assert_eq!(moved(2, Key::Up, 14, 6, 6), 2);
    }

    #[test]
    fn down_reaches_every_row_however_many_there_are() {
        assert_eq!(moved(12, Key::Down, 30, 6, 6), 18);
        assert_eq!(moved(24, Key::Down, 30, 6, 6), 24);
        assert_eq!(moved(3, Key::Down, 6, 6, 6), 3);
        assert_eq!(moved(0, Key::Down, 0, 0, 6), 0);
    }

    #[test]
    fn dpad_keeps_the_grid_still_when_the_target_row_is_already_fully_visible() {
        let dock = 0.0;
        let grid = GRID_START_SHIFT;
        let next = GRID_START_SHIFT + GRID_ROW_STEP;
        assert_eq!(reveal_grid_row(0, grid), dock);
        assert_eq!(reveal_grid_row(1, dock), grid);
        assert_eq!(reveal_grid_row(2, grid), grid);
        assert_eq!(reveal_grid_row(3, grid), grid); // Fourth row when the Dock is counted.
        assert_eq!(reveal_grid_row(4, grid), next);
        for row in 1..=4 {
            assert_eq!(reveal_grid_row(row, next), next);
        }
        assert_eq!(reveal_grid_row(2, next + GRID_ROW_STEP), next + GRID_ROW_STEP);
        assert_eq!(reveal_grid_row(1, next + GRID_ROW_STEP), next);
    }

    #[test]
    fn the_grid_stops_keep_the_following_app_row_below_the_screen() {
        for row in 3..=12 {
            let shift = grid_shift_bounds(row).0;
            let visible_top = row_top(row) - shift + GRID_DROP;
            let following_top = row_top(row + 1) - shift + GRID_DROP;
            assert!(visible_top + GRID_LABEL_BELOW < DESIGN_H);
            assert!(following_top >= DESIGN_H);
        }
    }

    #[test]
    fn the_screens_beat_is_the_usual_gap_between_frames_of_a_move_long_enough_to_tell() {
        assert_eq!(usual_gap(&mut [20, 21, 19, 20, 41, 20, 20]), Some(20.0));
        assert_eq!(usual_gap(&mut [16, 17, 17]), None);
        assert_eq!(usual_gap(&mut [200, 210, 190, 220, 205]), None);
    }

    #[test]
    fn order_changes_move_tiles_by_identity_without_jumping_or_losing_focus() {
        let mut home = Home::new();
        home.tiles = ["a", "b", "c", "d", "e", "f"].into_iter().map(|id| Tile {
            app: app(id), bg: None, gradient: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0),
        }).collect();
        home.cols = 3;
        home.bar_count = 3;
        home.focus = 0;
        home.engaged = true;
        home.settle(0);
        let [ax, ay, _, _] = home.order_layout(0, 100, true);
        let [dx, dy, _, _] = home.order_layout(3, 100, true);
        let [cx, cy, _, _] = home.order_layout(2, 100, true);
        let reordered = ["b", "c", "d", "a", "e", "f"].map(app);
        assert!(home.reposition_tiles(&reordered, 260.0, 100));
        assert_eq!(home.focus, 3);
        assert_eq!(home.tile_focus(3, 100), 1.0);
        assert_eq!(home.order_layout(3, 100, true)[..2], [ax, ay]);
        assert_eq!(home.order_layout(2, 100, true)[..2], [dx, dy]);
        let [x, y, label, _] = home.order_layout(3, 170, true);
        assert_eq!(x, ax, "same column, so the picked-up tile moves straight down");
        assert!(ay < y && y < dy && label > 0.0 && label < 1.0);
        let [x, y, _, _] = home.order_layout(2, 170, true);
        assert!(dx < x && x < cx && cy < y && y < dy, "a neighbour crossing rows moves continuously on both axes");
        let on_screen = home.order_layout(3, 170, true);
        let original = ["a", "b", "c", "d", "e", "f"].map(app);
        assert!(home.reposition_tiles(&original, 260.0, 170));
        assert_eq!(home.order_layout(0, 170, true), on_screen, "cancel/repeat must start from the current frame");
        let [back_x, back_y, _, _] = home.order_layout(3, 220, true);
        assert!(dx < back_x && back_x < x && y < back_y && back_y < dy,
            "the displaced neighbour itself slides down to make room when the order shifts back");
        assert_eq!(home.order_layout(0, 430, true)[..2], [ax, ay]);
        assert!(!home.order_motion(430));
    }

    #[test]
    fn home_remote_reorders_on_crossing_then_dpad_takes_over() {
        let mut home = Home::new();
        home.tiles = ["a", "b", "c", "d"].into_iter().map(|id| Tile {
            app: app(id), bg: None, gradient: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0),
        }).collect();
        home.cols = 4;
        home.bar_count = 4;
        home.focus = 1;
        home.engaged = true;
        home.settle(0);
        home.moving = Some("b".into());
        let [x, y] = home.reorder_tile_centre(1, 100);
        let step = TILE_W + TILE_GAP;
        assert_eq!(home.drag_reorder([x, y], 100), (false, None));
        assert_eq!(home.drag_reorder([x + step * 0.5, y], 105), (true, None));
        assert_eq!(home.drag_reorder([x + step + 20.0, y], 115), (true, Some(Action::Move("b".into(), 1))));
        assert!(home.reposition_tiles(&["a", "c", "b", "d"].map(app), 260.0, 115));
        assert_eq!(home.rows_key(Key::Right, 120), Some(Action::Move("b".into(), 1)));
        assert!(!home.reorder_drag.active());
        assert_eq!(home.drag_reorder([1660.0, y], 140), (false, None));
        assert_eq!(home.drag_reorder([1666.0, y], 150), (false, None));
        assert_eq!(home.rows_key(Key::Back, 160), Some(Action::FinishMove(false)));
    }

    #[test]
    fn scrollable_popups_leave_room_for_the_outer_focused_items() {
        let count = MENU_VISIBLE_ROWS + 1;
        let pad = menu_row_pad(count);
        let (_, lift) = PressShape::Bar.focus_axes(MENU_W, MENU_ITEM_H, 1.10);
        let (_, press) = PressShape::Bar.axes(-0.015);
        let growth = MENU_ITEM_H * (lift * press - 1.0) / 2.0;
        assert!(pad - (MENU_SCROLL_PAD - 4.0) > growth + 1.0);
        assert!(menu_height(count) - (MENU_SCROLL_PAD - 4.0)
            > pad + (MENU_VISIBLE_ROWS - 1) as f32 * MENU_ITEM_STEP + MENU_ITEM_H + growth + 1.0);

        let last_label_bottom = (FOLDER_ROWS_IN_VIEW - 1) as f32 * FOLDER_ROW_STEP + FOLDER_TILE_H + 12.0 + 27.0;
        let core_bottom = FOLDER_PANEL_H - FOLDER_HEADER_H - 33.0;
        assert!(last_label_bottom + 1.0 < core_bottom);
    }

    #[test]
    fn order_motion_between_dock_and_grid_keeps_the_picked_tile_in_view() {
        let mut home = Home::new();
        home.tiles = ["a", "b", "c", "d", "e", "f"].into_iter().map(|id| Tile {
            app: app(id), bg: None, gradient: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0),
        }).collect();
        home.cols = 3;
        home.bar_count = 3;
        home.focus = 0;
        home.engaged = true;
        home.settle(0);
        let from = home.order_layout(0, 100, true);
        let reordered = ["b", "c", "d", "a", "e", "f"].map(app);
        assert!(home.reposition_tiles(&reordered, 260.0, 100));
        let shift = home.shift_for(1, 0.0);
        home.animate_viewport(&crate::look::Look::defaults(), shift, false, 0.0, 100);
        home.align_reorder_with_viewport(260.0, 100);
        assert!(home.order_slides["a"].screen_space);
        assert!(!home.order_slides["b"].screen_space, "same-row moves stay on their scrolling row");
        assert_eq!(home.order_layout(3, 100, true), from);
        for t in (100..1500).step_by(20) {
            let [x, y, _, _] = home.order_layout(3, t, true);
            assert_eq!(x, from[0]);
            assert!((0.0..=DESIGN_H - TILE_H).contains(&y), "tile jumped offscreen at {t}: y={y}");
        }
        assert_eq!(home.order_layout(3, 1500, true), home.order_layout(3, 1500, false));
    }

    #[test]
    fn reduced_motion_reorders_without_position_offsets() {
        let mut home = Home::new();
        home.tiles = ["a", "b"].into_iter().map(|id| Tile {
            app: app(id), bg: None, gradient: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0),
        }).collect();
        home.bar_count = 2;
        assert!(home.reposition_tiles(&["b", "a"].map(app), 0.0, 100));
        assert_eq!(home.focus, 1);
        assert!(home.order_slides.is_empty());
    }

    #[test]
    fn a_moved_app_changes_places_and_stops_at_either_end() {
        let ids: Vec<String> = ["a", "b", "c", "d"].iter().map(|s| s.to_string()).collect();
        assert_eq!(moved_in_order(&ids, "b", 1).unwrap(), ["a", "c", "b", "d"]);
        assert_eq!(moved_in_order(&ids, "b", -6).unwrap(), ["b", "a", "c", "d"]);
        assert_eq!(moved_in_order(&ids, "d", 1), None);
        assert_eq!(moved_in_order(&ids, "x", 1), None);
    }

    #[test]
    fn menu_and_tile_share_the_hold_spring_and_keep_the_neighbour_gap() {
        let tile = [400.0, 300.0, 288.0, 172.8];
        let gap = 22.0;
        assert!((MENU_GAP_HOME - gap).abs() < 0.001);
        assert!((MENU_GAP_FOLDER - 10.0).abs() < 0.001);
        let press = TilePress { id: "a".into(), began: 0, pop: Some((300, TILE_DIP)), launching: false, painted: Cell::new(None) };
        let h = menu_height(3);
        for now in [300, 340, 400, 475, 600, 650] {
            let f = press.scale(now);
            let [x, y, w, height] = menu_bounce_box(Some(tile), gap, h, f, false);
            assert!((x - (tile[0] + tile[2] * (1.0 + f) / 2.0) - gap).abs() < 0.001);
            assert!((y - (tile[1] + tile[3] * (1.0 - f) / 2.0)).abs() < 0.001);
            assert!((w / MENU_W - f).abs() < 0.001 && (height / h - f).abs() < 0.001);
        }
        let rightmost_tile = [1550.0, 340.0, 288.0, 172.8];
        let [x, _, w, _] = menu_bounce_box(Some(rightmost_tile), gap, h, 1.0, false);
        assert!((rightmost_tile[0] - x - w - gap).abs() < 0.001);
    }

    #[test]
    fn move_menu_slides_each_page_in_its_own_direction_with_no_readable_overlap() {
        let mut home = Home::new();
        home.tiles = vec![Tile { gradient: None, app: app("a"), bg: None, focus: Anim::still(1.0), motion: TileMotion::still(1.0) }];
        home.engaged = true;
        home.open_menu_at(false, 30);
        assert_eq!(home.react_at(Key::Down, 310), None);
        assert_eq!(home.react_at(Key::Right, 320), None);
        let push = home.menu.slide.as_ref().unwrap();
        let first = push.poses(320);
        let mid = push.poses(425);
        assert!(first[1].dx > 0.0 && mid[0].dx < 0.0);
        assert_eq!(mid[1].alpha, 0.0);
        for now in 320..740 {
            let pose = push.poses(now);
            assert!(pose[0].alpha <= 0.101 || pose[1].alpha <= 0.101);
        }
        let height = push.height(425);
        assert_eq!(home.react_at(Key::Left, 425), None);
        let pop = home.menu.slide.as_ref().unwrap();
        let reversed = pop.poses(425);
        assert_eq!([mid[0].dx, mid[1].dx], [reversed[0].dx, reversed[1].dx]);
        assert_eq!(height, pop.height(425));
        assert_eq!(home.menu.index, 1);
        assert!(!home.menu.folders);
        assert!(pop.poses(550)[1].dx > 0.0);
        assert_eq!(pop.poses(845)[0].alpha, 1.0);
    }

    #[test]
    fn move_to_offers_new_folder_first_and_scrolls_existing_folders_without_a_cap() {
        let mut home = Home::new();
        home.tiles = vec![Tile { gradient: None, app: app("a"), bg: None, focus: Anim::still(1.0), motion: TileMotion::still(1.0) }];
        home.engaged = true;
        home.open_menu_at(false, 0);
        home.react_at(Key::Down, 10);
        home.react_at(Key::Right, 20);
        assert_eq!(home.current_menu(), [MenuItem::NewFolder, MenuItem::Remove]);
        assert_eq!(home.react_at(Key::Ok, 450), Some(Action::NewFolder("a".into())));
        home.folder_targets = (0..12).map(|i| format!("Folder {i}")).collect();
        home.open_menu_at(false, 1000);
        home.react_at(Key::Down, 1010);
        home.react_at(Key::Right, 1020);
        for _ in 0..12 { home.react_at(Key::Down, 1500); }
        assert_eq!(home.current_menu()[home.menu.index], MenuItem::Into(11));
        assert!(home.menu.first > 0 && home.menu.index < home.menu.first + MENU_VISIBLE_ROWS);
        assert_eq!(home.react_at(Key::Ok, 1500), Some(Action::FolderAdd("a".into(), "Folder 11".into())));
    }

    #[test]
    fn closed_folder_mini_tiles_fit_square_artwork_without_cropping_it() {
        let mut pixels = Decoded { rgba: vec![0; 40 * 40 * 4], w: 40, h: 40 };
        // Mark the last few source rows, which a cover crop of a wide
        // thumbnail would remove. The empty side remains the tile's plate.
        for colour in pixels.rgba.chunks_exact_mut(4).skip(35 * 40) {
            colour.copy_from_slice(&[255, 60, 30, 255]);
        }
        let mut dst = vec![0; 80 * 40 * 4];
        scaled_into(&mut dst, 80, (0, 0, 80, 40), &pixels, 4.0, true);
        let pix = |x: usize, y: usize| &dst[(y * 80 + x) * 4..][..4];
        assert_eq!(pix(40, 37), &[255, 60, 30, 255]);
        assert_eq!(pix(5, 37), &[0, 0, 0, 0]);
    }

    #[test]
    fn a_dock_menu_keeps_its_bottom_level_with_the_tile_across_pages_and_spring_motion() {
        let tile = [710.0, 830.0, 288.0, 172.8];
        for rows in [2, 3, 8, 12] {
            for scale in [0.95, 1.0, 1.045] {
                let [x, y, w, h] = menu_bounce_box(Some(tile), MENU_GAP_HOME, menu_height(rows), scale, true);
                let tile_bottom = tile[1] + tile[3] * (1.0 + scale) / 2.0;
                assert!((y + h - tile_bottom).abs() < 0.001);
                assert!((x - (tile[0] + tile[2] * (1.0 + scale) / 2.0) - MENU_GAP_HOME).abs() < 0.001);
                assert!(y >= MENU_EDGE_Y && y + h <= DESIGN_H - MENU_EDGE_Y);
                assert!(x + w <= DESIGN_W - MENU_EDGE_X);
            }
        }
    }

    #[test]
    fn dock_and_low_tiles_align_bottom_but_open_space_aligns_top() {
        let mut home = Home::new();
        home.tiles = ["dock", "grid"].into_iter().map(|id| Tile {
            app: app(id), bg: None, gradient: None, focus: Anim::still(1.0), motion: TileMotion::still(1.0),
        }).collect();
        home.bar_count = 1;
        home.open_menu_at(false, 20);
        assert!(home.menu.align_bottom);
        home.shift.set(GRID_START_SHIFT);
        home.drop.set(1.0);
        home.open_menu_at(false, 21);
        assert!(!home.menu.align_bottom, "a Dock tile painted at the top uses its top edge");
        let anchor = home.menu.anchor.unwrap();
        home.folder_targets = (0..12).map(|i| i.to_string()).collect();
        home.move_menu_page(true, 22);
        assert!(!home.menu.align_bottom);
        assert_eq!(home.shift.to_value(), GRID_START_SHIFT);
        assert!((home.context_menu_pose(500, home.current_menu().len()).0[1] - anchor[1].max(MENU_EDGE_Y)).abs() < 0.001);
        home.menu_key(Key::Back, 501);
        assert_eq!(home.shift.to_value(), GRID_START_SHIFT);
        assert!(!home.menu.align_bottom);
        home.folder_targets.clear();
        home.focus = 1;
        home.drop.set(1.0);
        for (top, expected_bottom) in [(650.0, false), (835.0, true)] {
            // Put the same focused grid tile at two different painted positions.
            home.rows_at = vec![Anim::still(0.0), Anim::still(0.0)];
            let (_, original_y, _, _, _) = home.tile_box(1, 30);
            home.rows_at[1].set(top - original_y);
            home.open_menu_at(false, 30);
            let anchor = home.menu.anchor.unwrap();
            assert!((anchor[1] - top).abs() < 0.001);
            assert_eq!(home.menu.align_bottom, expected_bottom);

            home.move_menu_page(true, 40);
            let sub_height = menu_height(home.current_menu().len());
            assert!(anchor[1] + sub_height < DESIGN_H - MENU_EDGE_Y);
            assert_eq!(home.menu.align_bottom, expected_bottom);
            let (_, y) = menu_place(Some(anchor), MENU_GAP_HOME, sub_height, home.menu.align_bottom);
            let expected_y = if expected_bottom { anchor[1] + anchor[3] - sub_height } else { anchor[1] };
            assert!((y - expected_y).abs() < 0.001);
            home.move_menu_page(false, 500);
            assert_eq!(home.menu.align_bottom, expected_bottom);
        }
    }

    #[test]
    fn a_tile_inside_a_folder_uses_its_painted_position_to_choose_the_edge() {
        let mut home = Home::new();
        for (top, expected_bottom) in [(650.0, false), (949.0, true)] {
            home.pointer_areas = vec![PointerArea {
                region: PointerRegion::Folder(0), rect: [500.0, top, 100.0, 60.0],
                radius: 10.0, tilt: None, turn: 0.0,
            }];
            home.open_menu_at(true, 20);
            assert_eq!(home.menu.align_bottom, expected_bottom);
        }
    }

    #[test]
    fn menu_is_beside_the_tile_and_uses_the_tallest_page_to_fit() {
        assert_eq!(menu_place(Some([400.0, 300.0, 288.0, 172.8]), 24.0, menu_height(4), false), (712.0, 300.0));
        assert_eq!(menu_place(Some([1550.0, 990.0, 288.0, 172.8]), 24.0, menu_height(4), false),
            (1126.0, DESIGN_H - MENU_EDGE_Y - menu_height(4)));
        assert_eq!(menu_place(Some([125.0, 10.0, 288.0, 172.8]), 24.0, menu_height(4), false).1, MENU_EDGE_Y);
    }

    #[test]
    fn the_menu_matches_apple_order_but_does_not_offer_uninstall_for_system_apps() {
        assert_eq!(menu_items(false, false, true, 0), [MenuItem::Edit, MenuItem::AddToFolder, MenuItem::Uninstall]);
        assert_eq!(menu_items(false, false, false, 0), [MenuItem::Edit, MenuItem::AddToFolder]);
        assert_eq!(menu_items(true, false, true, 0), [MenuItem::Edit, MenuItem::TakeOut, MenuItem::Remove, MenuItem::Uninstall]);
        assert_eq!(menu_items(true, false, false, 0), [MenuItem::Edit, MenuItem::TakeOut, MenuItem::Remove]);
        assert_eq!(menu_items(false, true, true, 0), [MenuItem::NewFolder, MenuItem::Remove]);
        let moves = menu_items(false, true, true, 4);
        assert_eq!(&moves[..5], [MenuItem::NewFolder, MenuItem::Into(0), MenuItem::Into(1), MenuItem::Into(2), MenuItem::Into(3)]);
        assert_eq!(moves.last(), Some(&MenuItem::Remove));
    }

    #[test]
    fn the_first_key_only_wakes_the_focus_and_up_from_the_bar_reaches_the_top_buttons() {
        let mut home = Home::new();
        home.tiles = ["a", "b", "c"].iter().map(|id| Tile { gradient: None, app: app(id), bg: Some([0.0; 3]), focus: Anim::still(0.0), motion: TileMotion::still(0.0) }).collect();
        home.bar_count = 3;
        assert_eq!(home.react(Key::Ok), None);
        assert!(home.engaged);
        assert_eq!(home.react(Key::Right), None);
        assert_eq!(home.focus, 1);
        assert_eq!(home.react(Key::Up), None);
        assert_eq!(home.zone, Zone::Top);
        assert_eq!(home.react(Key::Ok), Some(Action::Top("controls")));
        home.react(Key::Down);
        assert_eq!(home.react(Key::Ok), Some(Action::Open("b".into())));
    }

    #[test]
    fn opening_an_app_keeps_the_tile_at_its_current_focus_size() {
        for pointer in [false, true] {
            let mut home = Home::new();
            home.tiles = vec![Tile { gradient: None, app: app("a"), bg: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0) }];
            home.bar_count = 1;
            home.engaged = true;
            if pointer {
                home.focus_at_pointer(Some(PointerRegion::Tile(0)));
            }
            home.settle(0);

            let before = home.tile_box(0, 50);
            assert_eq!(home.react(Key::Ok), Some(Action::Open("a".into())));
            assert_eq!(home.tile_box(0, 120), before);
            assert!(home.tiles[0].motion.resting(120));
        }
    }

    #[test]
    fn hold_ok_lifts_an_app_and_the_arrows_ask_to_move_it() {
        let mut home = Home::new();
        home.tiles = ["a", "b", "c"].iter().map(|id| Tile { gradient: None, app: app(id), bg: Some([0.0; 3]), focus: Anim::still(0.0), motion: TileMotion::still(0.0) }).collect();
        home.bar_count = 3;
        home.engaged = true;
        home.moving = Some("b".into());
        assert_eq!(home.react(Key::Right), Some(Action::Move("b".into(), 1)));
        assert_eq!(home.react(Key::Down), Some(Action::Move("b".into(), 6)));
        assert_eq!(home.react(Key::Ok), Some(Action::FinishMove(true)));
        assert!(!home.reordering());
        home.moving = Some("b".into());
        assert_eq!(home.react(Key::Back), Some(Action::FinishMove(false)));
        assert!(!home.reordering());
    }

    #[test]
    fn remote_hold_opens_once_and_only_edit_lifts_the_tile() {
        let mut home = Home::new();
        let tile = |id: &str| Tile { gradient: None, app: app(id), bg: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0) };
        home.tiles = vec![tile("a"), tile("b")];
        home.bar_count = 2;
        home.engaged = true;
        home.focus = 1;
        assert_eq!(home.hold_context_target(), Some((false, "b".into())));
        assert!(home.press_tile("b", 1));
        assert!(home.hold_focused(301));
        assert_eq!(home.zone, Zone::Menu);
        assert_eq!(home.menu_app(), Some("b"));
        assert!(!home.reordering());
        assert!(!home.hold_focused(500));
        assert_eq!(home.react(Key::Ok), None);
        assert_eq!(home.moving.as_deref(), Some("b"));
        assert_eq!(home.react(Key::Back), Some(Action::FinishMove(false)));
        home.folder = Some(("Media".into(), vec![tile("a"), tile("b")]));
        home.zone = Zone::Folder;
        assert_eq!(home.hold_context_target(), Some((true, "a".into())));
        home.folder_index = 1;
        assert_eq!(home.hold_context_target(), Some((true, "b".into())));
    }

    #[test]
    fn edit_only_starts_sway_and_confirm_bounces_the_tile() {
        let mut home = hover_home(false, 6);
        let id = home.tiles[6].app.id.clone();
        let other = home.tiles[5].app.id.clone();
        assert!(home.hold_focused(100));
        assert_eq!(home.react_at(Key::Ok, 220), None);
        home.update_reorder_visual(220);
        assert_eq!(home.moving.as_deref(), Some(id.as_str()));
        assert_eq!(home.reorder_press_scale(&id, 282), 1.0);
        assert_eq!(home.reorder_press_scale(&other, 282), 1.0);
        assert_ne!(home.reorder_pose(&id, 282).angle, 0.0);

        assert!(home.begin_reorder_confirmation(550));
        assert!(home.reorder_press_scale(&id, 680) < 1.0);
        let pose = home.reorder_pose(&id, 680);
        assert_eq!(home.react_at(Key::Ok, 680), Some(Action::FinishMove(true)));
        home.update_reorder_visual(680);
        assert_eq!(home.reorder_pose(&id, 680), pose);
        assert!(home.reorder_press_scale(&id, 680) < 1.0);
        assert!(home.reorder_press_scale(&id, 855) > 1.0);
        assert_eq!(home.reorder_press_scale(&id, 1030), 1.0);
    }

    #[test]
    fn pointer_press_targets_only_the_carried_app_in_edit_mode() {
        let mut home = hover_home(false, 6);
        let id = home.tiles[6].app.id.clone();
        home.moving = Some(id.clone());
        assert!(home.pointer_region(PointerRegion::Lifted(5)).is_none());
        let target = home.pointer_region(PointerRegion::Lifted(6)).unwrap();
        home.begin_button_press(target, 100);
        assert!(home.reorder_press_scale(&id, 180) < 1.0);
        assert!(home.release_button_press(180));
        assert!(home.reorder_press_scale(&id, 355) > 1.0);
    }

    #[test]
    fn reduced_motion_and_back_do_not_add_a_reorder_press() {
        let mut home = hover_home(false, 6);
        let id = home.tiles[6].app.id.clone();
        home.reduce_motion = true;
        assert!(home.hold_focused(100));
        home.react_at(Key::Ok, 220);
        assert!(!home.begin_reorder_confirmation(250));
        assert_eq!(home.reorder_press_scale(&id, 282), 1.0);
        assert_eq!(home.react_at(Key::Back, 300), Some(Action::FinishMove(false)));
        assert!(!home.reorder_press.active(350));
    }

    #[test]
    fn opening_a_tile_releases_from_its_pressed_size_and_finishes_before_launch() {
        let mut home = Home::new();
        let at = 125;
        assert!(home.press_tile("a", 0));
        let before = home.tile_press.as_ref().unwrap().scale(at);
        home.release_tile_for_launch("a", at);
        let press = home.tile_press.as_ref().unwrap();
        assert!(!press.launching);
        assert_eq!(press.scale(at), before);
        assert!(press.scale(at + TILE_RELEASE_MS / 2) > 1.0);
        assert_eq!(press.painted_scale(LaunchTile::Home, true, 1.0, at + TILE_RELEASE_MS), 1.0);
        home.commit_tile_press("a");
        assert!((home.tile_press.take().and_then(TilePress::handoff).unwrap().lift - 1.0).abs() < 0.001);

        home.reduce_motion = true;
        home.release_tile_for_launch("a", 500);
        assert!(home.tile_press.is_none());
    }

    #[test]
    fn held_press_is_smaller_than_focus_and_keeps_its_existing_release_curve() {
        let mut home = Home::new();
        assert!(home.press_tile("a", 0));
        let pressed = home.tile_press.as_ref().unwrap().scale(125);
        assert!(pressed < 1.0 && LIFT_APP * pressed > 1.0);
        assert!(LIFT_SECONDARY * pressed > 1.0);
        home.commit_tile_press("a");
        assert!(!home.clear_tile_press(), "the foreground handoff keeps the pressed face");
        assert!(home.tile_press.as_ref().unwrap().pop.is_none(), "a press does not rebound until it is released");
        assert!(home.tile_press.as_ref().unwrap().scale(550) < 1.0);
        assert!(!home.cancel_tile_launch("b"));
        assert!(home.cancel_tile_launch("a"));
        assert!(home.tile_press.is_none());
        let pressed = TilePress { id: "a".into(), began: 0, pop: Some((300, TILE_DIP)), launching: false, painted: Cell::new(None) };
        assert!(pressed.scale(475) > 1.009, "hold overshoots regular focus size");
        assert_eq!(pressed.scale(650), 1.0);
    }

    #[test]
    fn launch_tap_resumes_at_the_painted_size_and_goes_directly_to_resolved_focus() {
        for target in [0.0, 1.0] {
            let mut home = Home::new();
            home.tiles = ["a", "b"].into_iter().map(|id| Tile {
                app: app(id), bg: None, gradient: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0),
            }).collect();
            home.engaged = true;
            home.settle(0);
            home.press_tile("a", 10);
            let painted = home.tile_press.as_ref().unwrap().painted_scale(LaunchTile::Home, true, 1.0, 58);
            home.commit_tile_press("a");
            home.launch_tile_return = home.tile_press.take().and_then(TilePress::handoff);

            if target == 0.0 {
                assert!(home.focus_at_pointer(None), "pointer focus is resolved before the first frame");
            }
            let back = 10_000;
            home.finish_launch_tile_return(true, back);
            assert!(!home.launch_tile_return_pending());
            let start = home.tile_focus(0, back);
            assert!((1.0 + (LIFT_APP - 1.0) * start - LIFT_APP * painted).abs() < 0.001);
            assert_eq!(home.tiles[0].motion.lift.target(), target);
            assert_eq!(home.tile_focus(1, back), 0.0, "do not animate any other tile");
            let mut previous = start;
            for elapsed in [16, 33, 66, 100, 180, 400] {
                let lift = home.tile_focus(0, back + elapsed);
                assert!((lift - target).abs() <= (previous - target).abs());
                assert!(lift >= start.min(target) && lift <= start.max(target), "no intermediate full-focus flash");
                previous = lift;
            }
            assert!((previous - target).abs() < 0.001);
        }
    }

    #[test]
    fn only_a_painted_launch_is_saved_across_backgrounding() {
        let mut home = Home::new();
        home.press_tile("unpainted", 0);
        home.commit_tile_press("unpainted");
        assert!(home.tile_press.take().and_then(TilePress::handoff).is_none());
        home.press_tile("not-launched", 0);
        home.tile_press.as_ref().unwrap().painted_scale(LaunchTile::Folder, true, 1.0, 50);
        assert!(home.tile_press.take().and_then(TilePress::handoff).is_none());

        home.press_tile("folder-item", 0);
        let pressed = home.tile_press.as_ref().unwrap().painted_scale(LaunchTile::Folder, true, 1.0, 50);
        home.commit_tile_press("folder-item");
        let pose = home.tile_press.take().and_then(TilePress::handoff).unwrap();
        assert_eq!(pose.surface, LaunchTile::Folder);
        assert!((1.0 + (LIFT_APP - 1.0) * pose.lift - LIFT_APP * pressed).abs() < 0.001);
        home.launch_tile_return = Some(pose);
        home.finish_launch_tile_return(false, 10_000);
        assert!(!home.launch_tile_return_pending(), "another view must not replay an old launch");
    }

    #[test]
    fn uninstall_takes_a_second_ok() {
        let mut home = Home::new();
        home.tiles = vec![Tile { gradient: None, app: app("bbc.iplayer.3.0"), bg: Some([0.0; 3]), focus: Anim::still(0.0), motion: TileMotion::still(0.0) }];
        home.bar_count = 1;
        home.engaged = true;
        home.moving = Some("bbc.iplayer.3.0".into());
        home.open_menu(false);
        home.menu.index = home.current_menu().iter().position(|i| *i == MenuItem::Uninstall).unwrap();
        assert_eq!(home.react(Key::Ok), None);
        assert_eq!(home.react(Key::Ok), Some(Action::Uninstall("bbc.iplayer.3.0".into())));
    }

    fn paint_pointer_tile(home: &mut Home, at: usize, now: u32) {
        let (x, y, w, h, _) = home.tile_box(at, now);
        home.record_tile_pointer(at, home.place_of(at).0, [x, y, w, h], None, 0.0);
    }

    fn pointing_at(home: &Home, x: f32, y: f32, now: u32) -> Option<PointerRegion> {
        home.pointer_hit(x, y, now).map(|hit| hit.region)
    }

    #[test]
    fn one_cursor_hold_opens_the_tiles_menu_without_lifting_or_launching_it() {
        let mut home = Home::new();
        home.tiles = ["a", "b"].into_iter().map(|id| Tile { gradient: None, app: app(id), bg: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0) }).collect();
        home.bar_count = 2;
        for at in [0, 1] { paint_pointer_tile(&mut home, at, 0); }
        let target = home.pointer_hit(tile_centre(0), BAR_TILES_TOP + TILE_H / 2.0, 0).unwrap();
        assert_eq!(home.pointer_hold_id(target), Some("a"));
        assert!(home.hold_pointer_target(target, 300));
        assert_eq!(home.zone, Zone::Menu);
        assert_eq!(home.menu_app(), Some("a"));
        assert!(!home.reordering());
        assert!(!home.hold_pointer_target(target, 300));
        assert!(home.menu.anchor.is_some());
        assert_eq!(home.react(Key::Down), None);
        assert_eq!(home.react(Key::Right), None);
        assert!(home.menu.folders);
        assert_eq!(home.react(Key::Left), None);
        assert_eq!(home.current_menu()[home.menu.index], MenuItem::AddToFolder);
        assert_eq!(home.react(Key::Back), None);
        assert_eq!(home.zone, Zone::Rows);
    }

    #[test]
    fn the_pointer_finds_only_painted_tiles_and_never_scrolls_the_home_view() {
        let mut home = Home::new();
        home.tiles = ["a", "b", "c", "d", "e", "f", "g"].iter().map(|id| Tile { gradient: None, app: app(id), bg: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0) }).collect();
        home.bar_count = 6;
        for at in [0, 1, 6] {
            paint_pointer_tile(&mut home, at, 0);
        }
        assert_eq!(pointing_at(&home, tile_centre(1), BAR_TILES_TOP + 70.0, 0), Some(PointerRegion::Tile(1)));
        assert_eq!(pointing_at(&home, tile_left(1) - 5.0, BAR_TILES_TOP + 70.0, 0), None);
        assert_eq!(pointing_at(&home, tile_centre(0), FIRST_GRID_TOP + 5.0, 0), None, "the clipped row cannot take pointer focus");
        home.engaged = true;
        home.focus = 6;
        home.settle(0);
        home.pointer_areas.clear();
        for at in [0, 6] {
            paint_pointer_tile(&mut home, at, 0);
        }
        assert_eq!(pointing_at(&home, tile_centre(0), FIRST_GRID_TOP + home.row_offset(1, 0) + 70.0, 0), Some(PointerRegion::Tile(6)));
        let offset = home.shift.target();
        let target = pointing_at(&home, tile_centre(0), BAR_TILES_TOP + home.row_offset(0, 0) + 70.0, 0);
        assert!(home.focus_at_pointer(target));
        assert_eq!(home.focus, 0);
        assert_eq!(home.shift.target(), offset, "hovering the Dock does not pull the viewport back up");
        assert!(home.viewport_lower());
    }

    fn hover_home(dock: bool, at: usize) -> Home {
        let mut home = Home::new();
        home.tiles = (0..12).map(|id| Tile { gradient: None, app: app(&id.to_string()), bg: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0) }).collect();
        home.bar_count = 6;
        home.dock = dock;
        home.engaged = true;
        home.focus = at;
        home.settle(0);
        home
    }

    #[test]
    fn dock_open_indicator_is_centred_in_the_gap_above_the_resting_tile() {
        let dot = open_dot_row_y(0);
        assert!(((dot - BAR_TOP) - (row_top(0) - dot)).abs() < 0.001);
        assert_eq!(open_dot_row_y(1), row_top(1) - BAR_ABOVE_TILES / 2.0);
    }

    #[test]
    fn opening_and_closing_a_submenu_never_switches_the_parent_glass_source() {
        let mut home = hover_home(false, 0);
        let controls = |submenu| Some(PanelScene::Controls { submenu });
        assert_eq!(home.panel_scene_roles(0, controls(false)), (false, false));
        assert_eq!(home.panel_scene_roles(0, controls(true)), (false, true));
        assert_eq!(home.panel_scene_roles(0, controls(false)), (false, false));
        assert_eq!(home.panel_scene_roles(0, None), (false, false));
        home.drop.set(1.0);
        assert_eq!(home.panel_scene_roles(0, controls(false)), (true, false));
        assert_eq!(home.panel_scene_roles(0, controls(true)), (true, true));
        assert_eq!(home.panel_scene_roles(0, controls(false)), (true, false));
        home.dock = true;
        assert_eq!(home.panel_scene_roles(0, controls(true)), (false, false));
    }

    #[test]
    fn inputs_always_sample_the_visible_home_but_never_the_standalone_dock() {
        let mut home = hover_home(false, 0);
        assert_eq!(home.panel_scene_roles(0, Some(PanelScene::Inputs)), (true, false));
        home.drop.set(1.0);
        assert_eq!(home.panel_scene_roles(0, Some(PanelScene::Inputs)), (true, false));
        home.dock = true;
        assert_eq!(home.panel_scene_roles(0, Some(PanelScene::Inputs)), (false, false));
    }

    #[test]
    fn local_glass_crop_includes_the_lens_margins_on_both_axes() {
        let (x, y, w, h) = (1200.0, 810.0, 400.0, 72.0);
        let [left, top, width, height] = glass_crop([x, y, w, h], 50.0, 0.1);
        assert!(left <= x - 94.0 && left + width >= x + w + 94.0);
        assert!(top <= y - 77.6 && top + height >= y + h + 77.6);
    }

    #[test]
    fn dock_gutter_matches_at_rest_and_tiles_keep_their_centres_through_zoom() {
        let close = |a: f32, b: f32| assert!((a - b).abs() < 0.001, "{a} != {b}");
        for overlay in [false, true] {
            let mut home = hover_home(overlay, 0);
            let top = home.dock_bar_y(0);
            close(top, 806.0);
            close(top + BAR_H / 2.0, 918.0);
            for col in [0, COLS - 1] {
                for focus in [0.0, 0.25, 0.5, 0.75, 1.0] {
                    home.tiles[col].motion.lift.set(focus);
                    let (x, y, w, h, _) = home.tile_box(col, 0);
                    close(x + w / 2.0, tile_centre(col));
                    close(y + h / 2.0, 918.0);
                    close(w, TILE_W * (1.0 + 0.20 * focus));
                    close(h, TILE_H * (1.0 + 0.20 * focus));
                    let side = if col == 0 { x - BAR_X } else { BAR_X + BAR_W - (x + w) };
                    let vertical = y - top;
                    close(side, 40.0 - (w - TILE_W) / 2.0);
                    close(vertical, 40.0 - (h - TILE_H) / 2.0);
                    if focus == 0.0 {
                        close(side, vertical);
                        close(BAR_RADIUS - TILE_RADIUS, side);
                    }
                }
            }
        }
    }

    #[test]
    fn dock_end_extension_leads_focus_and_preserves_the_other_edge() {
        let close = |a: f32, b: f32| assert!((a - b).abs() < 0.001, "{a} != {b}");
        let base = [BAR_X, BAR_TOP, BAR_W, BAR_H];
        assert_eq!(DockEnds::from_lifts(0.0, -0.2).bounds(BAR_TOP), base);
        let left = DockEnds::from_lifts(1.2, 0.0);
        let [x, y, w, h] = left.bounds(BAR_TOP);
        close(x, 75.4);
        close(x + w, base[0] + base[2]);
        assert_eq!((y, h), (BAR_TOP, BAR_H));
        let [l, r] = left.radii();
        close(l, 66.4);
        close(r, BAR_RADIUS);
        let right = DockEnds::from_lifts(0.0, 1.0);
        let [x, _, w, _] = right.bounds(BAR_TOP);
        close(x, BAR_X);
        close(x + w, BAR_X + BAR_W + 9.6);
        close(right.radii()[1], 66.4);
        assert!(DockEnds::from_lifts(0.25, 0.0).edges()[0] > 0.5 * BAR_END_TRAVEL);

        let vertical_gap = (BAR_H - TILE_H * LIFT_APP) / 2.0;
        let side_gap = tile_left(0) - (TILE_W * (LIFT_APP - 1.0)) / 2.0 - left.bounds(BAR_TOP)[0];
        close(side_gap, vertical_gap);
        close(l - TILE_RADIUS * LIFT_APP, vertical_gap);
    }

    #[test]
    fn dock_ends_follow_the_end_slots_and_expand_the_overlay_hit_area() {
        let mut home = hover_home(true, 0);
        home.bar_count = COLS;
        for tile in &mut home.tiles {
            tile.motion.lift.set(0.0);
        }
        let y = home.dock_bar_y(0) + BAR_H / 2.0;
        let x = BAR_X - 5.0;
        assert!(home.dock_backdrop_at(x, y, 0));
        home.tiles[1].motion.lift.set(1.0);
        assert_eq!(home.dock_ends(0), DockEnds::default());
        home.tiles[0].motion.lift.set(1.0);
        assert!(!home.dock_backdrop_at(x, y, 0));
        assert!(home.dock_backdrop_at(BAR_X + BAR_W + 5.0, y, 0));
        home.tiles[0].motion.lift.set(0.0);
        home.tiles[COLS - 1].motion.lift.set(1.0);
        assert!(home.dock_backdrop_at(x, y, 0));
        assert!(!home.dock_backdrop_at(BAR_X + BAR_W + 5.0, y, 0));
        home.bar_count = COLS - 1;
        assert_eq!(home.dock_ends(0), DockEnds::default());
    }

    #[test]
    fn home_grid_zoom_keeps_its_centre_but_a_carried_app_still_rises() {
        let mut grid = hover_home(false, 6);
        let (row, col) = grid.place_of(6);
        let base_y = row_top(row) + grid.row_offset(row, 0) + TILE_H / 2.0;
        for focus in [0.0, 0.5, 1.0] {
            grid.tiles[6].motion.lift.set(focus);
            let (x, y, w, h, _) = grid.tile_box(6, 0);
            assert!((x + w / 2.0 - tile_centre(col)).abs() < 0.001);
            assert!((y + h / 2.0 - base_y).abs() < 0.001);
            assert!((w - TILE_W * (1.0 + 0.20 * focus)).abs() < 0.001);
            assert!((h - TILE_H * (1.0 + 0.20 * focus)).abs() < 0.001);
        }
        grid.moving = Some(grid.tiles[6].app.id.clone());
        grid.update_reorder_visual(20);
        let start = grid.tile_box(6, 20);
        assert!((start.3 - TILE_H * LIFT_APP).abs() < 0.001);
        let halfway = grid.tile_box(6, 20 + REORDER_IN_MS / 2);
        assert_eq!(halfway, start);
        let dropped_at = 20 + WOBBLE_PERIOD_MS / 4;
        let (x, y, w, h, _) = grid.tile_box(6, dropped_at);
        assert!((x + w / 2.0 - tile_centre(col)).abs() < 0.001);
        assert!((y + h / 2.0 - base_y).abs() < 0.001);
        assert_eq!((x, y, w, h, 1.0), start);
        let pose = grid.reorder_pose(&grid.tiles[6].app.id, dropped_at);
        assert!(pose.angle > 0.0);
        assert_ne!(pose.drift, [0.0; 2]);
        assert_eq!(grid.rows_key(Key::Ok, dropped_at), Some(Action::FinishMove(true)));
        grid.update_reorder_visual(dropped_at);
        assert_eq!(grid.tile_box(6, dropped_at), (x, y, w, h, 1.0));
        assert_eq!(grid.reorder_pose(&grid.tiles[6].app.id, dropped_at), pose);
        assert_eq!(grid.tile_box(6, dropped_at + REORDER_OUT_MS / 2), start);
        assert_eq!(grid.tile_box(6, dropped_at + REORDER_OUT_MS), start);
        assert_eq!(grid.reorder_pose(&grid.tiles[6].app.id, dropped_at + REORDER_OUT_MS), ReorderPose::default());
    }

    #[test]
    fn reorder_sway_ramps_immediately_and_loops_without_restarting() {
        let visual = ReorderVisual { id: "app".into(), lifting: true, since: u32::MAX - 30, from: ReorderPose::default() };
        let pose_at = |elapsed| visual.pose(visual.since.wrapping_add(elapsed));
        assert_eq!(pose_at(0), ReorderPose::default());
        assert!(pose_at(30).angle > 0.0 && pose_at(30).drift != [0.0; 2]);
        let elapsed = WOBBLE_PERIOD_MS + WOBBLE_PERIOD_MS / 4;
        assert!((pose_at(elapsed).angle.to_degrees() - 1.58).abs() < 0.001);
        assert_eq!(pose_at(elapsed), pose_at(elapsed + WOBBLE_PERIOD_MS));
        let boundary = WOBBLE_PERIOD_MS;
        for [a, b, c] in [
            [pose_at(boundary - 1).angle, pose_at(boundary).angle, pose_at(boundary + 1).angle],
            [pose_at(boundary - 1).drift[0], pose_at(boundary).drift[0], pose_at(boundary + 1).drift[0]],
            [pose_at(boundary - 1).drift[1], pose_at(boundary).drift[1], pose_at(boundary + 1).drift[1]],
        ] {
            assert!((a - 2.0 * b + c).abs() < 0.0001, "no discontinuity at the seam");
        }
        let flat = pose_at(WOBBLE_PERIOD_MS);
        assert!(flat.angle.abs() < 0.1_f32.to_radians());
        assert!(flat.offset(TILE_W * LIFT_APP, TILE_H * LIFT_APP)[1] < -1.0,
            "the face can pass through flat while its centre is still displaced");
    }

    #[test]
    fn carried_tile_pointer_uses_the_same_drift_and_rotation() {
        let mut grid = hover_home(false, 6);
        grid.moving = Some(grid.tiles[6].app.id.clone());
        grid.update_reorder_visual(20);
        let now = 20 + 3 * WOBBLE_PERIOD_MS / 4;
        let (x, y, w, h, _) = grid.tile_box(6, now);
        let pose = grid.reorder_pose(&grid.tiles[6].app.id, now);
        let (l, t) = pose.place((x, y, w, h));
        assert_ne!((l, t), (x, y));
        grid.record_tile_pointer(6, grid.place_of(6).0, [l, t, w, h], None, pose.angle);
        let area = grid.pointer_areas.last().unwrap();
        assert_eq!(area.region, PointerRegion::Lifted(6));
        let (sin, cos) = pose.angle.sin_cos();
        let (cx, cy) = (l + w * 0.5, t + h * 0.5);
        let edge = |dx: f32| (cx + dx * cos, cy + dx * sin);
        let (px, py) = edge(w * 0.5 - 0.25);
        assert!(area.hit(px, py).is_some());
        let (px, py) = edge(w * 0.5 + 0.25);
        assert!(area.hit(px, py).is_none());
    }

    #[test]
    fn live_tiles_zoom_around_their_centres_including_the_guide_tile() {
        let (left, top) = (ROWS_EDGE + TILE_W + TILE_GAP, 600.0);
        for focus in [0.0, 0.5, 1.0] {
            let (x, y, w, h) = Home::live_tile_box(left, top, focus);
            assert!((x + w / 2.0 - (left + TILE_W / 2.0)).abs() < 0.001);
            assert!((y + h / 2.0 - (top + TILE_H / 2.0)).abs() < 0.001);
            assert!((h - TILE_H * (1.0 + (LIFT_SECONDARY - 1.0) * focus)).abs() < 0.001);
        }
    }

    #[test]
    fn folder_focus_zoom_keeps_the_centre_even_during_the_reveal_and_scroll_transforms() {
        let (sx, sy) = (0.75, 0.9);
        let map = |x, y| (25.0 + x * sx, 30.0 + y * sy);
        for (row, page_offset, arrival) in [(0.0, 0.0, 0.65), (2.0, 0.5, 1.0)] {
            let origin = (580.0 + page_offset * FOLDER_PANEL_W,
                FOLDER_PANEL_TOP + FOLDER_HEADER_H + row * FOLDER_ROW_STEP + (1.0 - arrival) * 40.0);
            let centre = map(origin.0 + FOLDER_TILE_W / 2.0, origin.1 + FOLDER_TILE_H / 2.0);
            for focus in [0.0, 0.5, 1.0] {
                let scale = arrival * (1.0 + (LIFT_APP - 1.0) * focus);
                let (x, y, w, h) = Home::folder_tile_box(origin, (sx, sy), scale, map);
                assert!((x + w / 2.0 - centre.0).abs() < 0.001);
                assert!((y + h / 2.0 - centre.1).abs() < 0.001);
            }
        }
    }

    #[test]
    fn wallpaper_matches_the_open_grid_dock_gap_and_hides_the_first_app_row() {
        let mut home = hover_home(false, 0);
        let dock_gap = |home: &Home, now| row_top(1) + home.row_offset(1, now) - row_top(0) - home.row_offset(0, now);
        let closed_gap = dock_gap(&home, 0);
        assert!((closed_gap - (FIRST_GRID_TOP - row_top(0) + GRID_DROP)).abs() < 0.001);
        assert_eq!(home.row_offset(0, 0), 0.0);
        assert!(row_top(1) + home.row_offset(1, 0) >= DESIGN_H);
        assert_eq!(home.row_offset(1, 0), home.row_offset(2, 0));

        // This additional offset follows the existing view transition.
        home.drop.go(1.0, 300.0, &EASE, 0);
        assert!((0.0..GRID_DROP).contains(&home.row_offset(1, 150)));
        home.focus = 6;
        home.settle(300);
        assert!(row_top(1) + home.row_offset(1, 300) < DESIGN_H);
        assert!((dock_gap(&home, 300) - closed_gap).abs() < 0.001);
        assert_eq!(home.row_offset(1, 300), home.row_offset(2, 300));
        assert_eq!(home.row_offset(1, 300), home.row_target());
    }

    #[test]
    fn first_pointer_move_into_empty_space_releases_resumed_navigation_focus() {
        for (dock, at) in [(false, 0), (false, 6), (true, 0)] {
            let mut home = hover_home(dock, at);
            assert_eq!(home.tile_hover, TileHover::Navigation);
            assert!(home.focus_at_pointer(None));
            assert!(!home.shows_tile_focus());
            assert_eq!(home.focus, at);
            assert!(!home.focus_at_pointer(None));
            assert!(home.resume_tile_navigation(&Key::Ok));
            assert!(home.shows_tile_focus());
        }
    }

    #[test]
    fn hover_exit_shrinks_dock_and_grid_without_forgetting_the_navigation_cell() {
        let look = crate::look::Look::defaults();
        let angle = crate::pointer::tile_tilt(210.0, 15.0, [0.0, 0.0, TILE_W, TILE_H]);
        for (dock, at) in [(false, 0), (false, 6), (true, 0)] {
            let mut home = hover_home(dock, at);
            let shift = home.shift.target();
            let region = if dock { PointerRegion::Dock(at) } else { PointerRegion::Tile(at) };
            assert!(home.focus_at_pointer(Some(region)));
            home.update_pointer_tilt(Some(at), Some((at, angle)), 0);
            assert!(home.focus_at_pointer(None));
            home.update_tile_focus(&look, 100);
            assert!(home.update_pointer_tilt(None, None, 100));
            assert!(home.pointer_left_tile());
            assert_eq!(home.tile_tilt_uniform(at, 100), Some(angle));
            assert!(!home.can_hold());
            assert_eq!(home.tiles[at].motion.lift.target(), 0.0);
            assert_eq!(home.focus, at);
            assert_eq!(home.shift.target(), shift);
            assert!(!home.focus_at_pointer(None), "another empty hit must not restart the release");

            // The original dock/lower viewport is preserved; an arrow starts
            // from the actual tile the cursor last occupied.
            assert!(!home.resume_tile_navigation(&Key::Right));
            assert_eq!(home.react(Key::Right), None);
            assert_eq!(home.focus, at + 1);
            assert!(home.shows_tile_focus());
            assert_eq!(home.shift.target(), shift);
        }
    }

    #[test]
    fn cursor_uses_the_painted_edges_and_rounded_corners_on_dock_and_grid() {
        for (dock, at) in [(false, 0), (false, 6), (true, 0)] {
            let mut home = hover_home(dock, at);
            let (cx, cy, w, h) = (350.0, 180.0, 240.0, 144.0);
            let rect = [cx - w / 2.0, cy - h / 2.0, w, h];
            let [cos_x, cos_y, sin_x, sin_y] = tilt_from_sines(0.12, -0.17).unwrap();
            let project = |x: f32, y: f32| {
                let perspective = 1.0 - (-cos_x * sin_y * x + sin_x * y) / 900.0;
                (cx + cos_y * x / perspective, cy + (sin_x * sin_y * x + cos_x * y) / perspective)
            };
            home.record_tile_pointer(at, home.place_of(at).0, rect,
                Some([cos_x, cos_y, sin_x, sin_y]), 0.0);
            for (x, y, expected) in [
                (-119.75, 0.0, true), (-120.25, 0.0, false),
                (119.75, 0.0, true), (120.25, 0.0, false),
                (0.0, -71.75, true), (0.0, -72.25, false),
                (0.0, 71.75, true), (0.0, 72.25, false),
                (-119.0, -71.0, false), (-110.0, -62.0, true),
            ] {
                let (px, py) = project(x, y);
                assert_eq!(home.painted_hit(px, py).is_some(), expected, "{x}, {y}");
            }
        }
    }

    #[test]
    fn tilt_starts_only_inside_painted_dock_and_grid_tiles() {
        for (dock, at) in [(false, 0), (false, 6), (true, 0)] {
            let mut home = hover_home(dock, at);
            home.pointer_areas.push(PointerArea {
                region: if dock { PointerRegion::Dock(at) } else { PointerRegion::Tile(at) },
                rect: [100.0, 100.0, 240.0, 144.0], radius: 16.0, tilt: None, turn: 0.0,
            });
            for (x, y) in [(99.9, 172.0), (340.1, 172.0), (220.0, 99.9), (220.0, 244.1), (101.0, 101.0)] {
                let hit = home.painted_hit(x, y);
                assert!(hit.is_none());
                assert!(!home.update_pointer_tilt(None, home.tilt_at_hit(hit), 0));
                assert!(home.tile_tilt_uniform(at, 0).is_none());
            }
            let hit = home.painted_hit(100.5, 172.0);
            let tilt = home.tilt_at_hit(hit).expect("tilt after crossing the actual tile edge");
            assert_eq!(tilt.0, at);
            assert!(home.update_pointer_tilt(Some(at), Some(tilt), 1));
            assert!(home.tile_tilts.pointer_tilt.is_some());
        }
    }

    #[test]
    fn pointer_exit_returns_during_the_final_shrink_tail_without_overshoot() {
        let look = crate::look::Look::defaults();
        let angle = crate::pointer::tile_tilt(220.0, 15.0, [0.0, 0.0, TILE_W, TILE_H]);
        let mut home = hover_home(false, 0);
        home.focus_at_pointer(Some(PointerRegion::Tile(0)));
        home.update_pointer_tilt(Some(0), Some((0, angle)), 0);
        home.focus_at_pointer(None);
        home.update_tile_focus(&look, 100);
        home.update_pointer_tilt(None, None, 100);
        let lift = home.tiles[0].motion.lift;
        let settled = (101..2_100).find(|&now| !lift.busy(now)).unwrap();
        let threshold = lift.at(100) * POINTER_RETURN_SHRINK_LEFT;
        let handoff = (101..settled).find(|&now| lift.at(now) <= threshold).unwrap();
        for now in 100..=handoff {
            assert_eq!(home.tile_tilt_uniform(0, now), Some(angle));
        }
        let mut last = angle[3];
        for now in handoff + 1..handoff + DEPARTING_TILT_SETTLE_MS {
            let y = home.tile_tilt_uniform(0, now).map_or(0.0, |t| t[3]);
            assert!(y >= 0.0 && y <= last + 1e-6);
            if now == handoff + DEPARTING_TILT_SETTLE_MS / 2 {
                assert!(y > 0.0 && y < angle[3]);
            }
            last = y;
        }
        assert!(home.tile_tilt_uniform(0, handoff + DEPARTING_TILT_SETTLE_MS).is_none());
    }

    #[test]
    fn entering_another_tile_grows_before_tilting_without_cutting_the_old_return() {
        let look = crate::look::Look::defaults();
        let a = crate::pointer::tile_tilt(220.0, 15.0, [0.0, 0.0, TILE_W, TILE_H]);
        let b = crate::pointer::tile_tilt(15.0, 100.0, [0.0, 0.0, TILE_W, TILE_H]);
        let mut home = hover_home(false, 6);
        home.focus_at_pointer(Some(PointerRegion::Tile(6)));
        home.update_pointer_tilt(Some(6), Some((6, a)), 0);
        home.focus_at_pointer(Some(PointerRegion::Tile(7)));
        home.update_tile_focus(&look, 100);
        assert!(home.update_pointer_tilt(Some(7), Some((7, b)), 100));
        assert_eq!(home.tile_tilt_uniform(6, 100), Some(a));
        assert!(home.tile_tilt_uniform(7, 100).is_none());
        let mut saw_flat_growth = false;
        let mut saw_gradual_tilt = false;
        for now in 101..400 {
            let lift = home.tiles[7].motion.lift.at(now);
            let t = home.tile_tilt_uniform(7, now);
            if lift > 0.05 && lift <= 0.5 {
                saw_flat_growth = true;
                assert!(t.is_none());
            }
            if let Some(tilt) = t {
                saw_gradual_tilt |= tilt[3].abs() < b[3].abs();
            }
        }
        assert!(saw_flat_growth && saw_gradual_tilt);
        assert_eq!(home.tile_tilt_uniform(7, 400), Some(b));
        assert!(home.tile_tilt_uniform(6, 400).is_none());
        home.focus_at_pointer(None);
        let last = home.focus;
        assert!(home.resume_tile_navigation(&Key::Ok), "first OK only brings the remembered tile back");
        assert_eq!(home.focus, last);
    }

    #[test]
    fn directional_tilt_enters_from_the_near_edge_and_settles_flat() {
        for (key, axis, degrees) in [
            (Key::Left, 3, 10.0_f32),
            (Key::Right, 3, -10.0_f32),
            (Key::Up, 2, -10.0_f32),
            (Key::Down, 2, 10.0_f32),
        ] {
            let pulse = DirectionalTilt::new(6, key, 10).unwrap();
            assert!(pulse.at(10).is_none());
            let peak = pulse.at(10 + KEY_TILT_ATTACK_MS).unwrap();
            assert!((peak[axis].asin().to_degrees() - degrees).abs() < 0.01);
            let mut previous = peak[axis].abs();
            for elapsed in 1..KEY_TILT_REBOUND_MS {
                let angle = pulse.at(10 + KEY_TILT_ATTACK_MS + elapsed).map_or(0.0, |t| t[axis]);
                assert!(angle * peak[axis] >= 0.0 && angle.abs() <= previous + 1e-6);
                previous = angle.abs();
            }
            assert!(pulse.at(10 + KEY_TILT_ATTACK_MS + KEY_TILT_REBOUND_MS).is_none());
            assert!(!pulse.active(500));
        }
    }

    #[test]
    fn dpad_focus_handoff_animates_both_tiles_with_opposite_angles() {
        for (dock, from, to, key, axis) in [
            (false, 0, 1, Key::Right, 3), (false, 1, 0, Key::Left, 3),
            (false, 0, 6, Key::Down, 2), (false, 6, 0, Key::Up, 2),
            (true, 0, 1, Key::Right, 3), (true, 1, 0, Key::Left, 3),
        ] {
            let mut home = hover_home(dock, from);
            assert_eq!(home.react(key), None);
            assert_eq!(home.focus, to);
            let look = crate::look::Look::defaults();
            home.update_tile_focus(&look, 100);
            let incoming_before = home.tiles[to].motion.lift;
            home.directional_tile_feedback(Some(from), key, KeySource::Dpad, &look, 100);
            let angle = |at, elapsed| home.tile_tilt_uniform(at, 100 + elapsed)
                .map_or(0.0, |pose| pose[axis].asin().to_degrees());
            assert!((angle(to, KEY_TILT_ATTACK_MS).abs() - 10.0).abs() < 0.001);
            assert!((angle(from, KEY_TILT_REBOUND_MS).abs() - 10.0).abs() < 0.001);
            for ms in 0..=KEY_FOCUS_HANDOFF_MS {
                let mirrored = KEY_FOCUS_HANDOFF_MS - ms;
                assert!((angle(from, ms) + angle(to, mirrored)).abs() < 0.001);
            }
            for ms in 0..=800 {
                let now = 100 + ms;
                let old = home.tile_focus(from, now);
                let new = home.tile_focus(to, now);
                assert_eq!(new, incoming_before.at(now), "receiving focus must not change");
                assert!((old + new - 1.0).abs() < 1e-5, "opposite spring trajectories at {ms} ms");
                assert_eq!(home.tiles[from].motion.lift.busy(now), home.tiles[to].motion.lift.busy(now));
            }
            for at in [from, to] {
                assert!(home.tile_tilt_uniform(at, 100 + KEY_FOCUS_HANDOFF_MS).is_none());
            }
            let spring_peak = 100 + (look.row_lift_ms / (2.0 * (1.0_f32 - (1.0 - look.row_lift_bounce).powi(2)).sqrt())).round() as u32;
            let small = home.tile_box(from, spring_peak);
            let rested = home.tile_box(from, 900);
            assert!(small.2 < rested.2 * 0.99);
            assert!((small.0 + small.2 / 2.0 - (rested.0 + rested.2 / 2.0)).abs() < 0.001);

        }
    }

    #[test]
    fn dpad_handoff_blends_static_light_into_both_tilts_and_back() {
        for (dock, from, to, key) in [
            (false, 0, 1, Key::Right), (false, 1, 0, Key::Left),
            (false, 0, 6, Key::Down), (false, 6, 0, Key::Up),
            (true, 0, 1, Key::Right), (true, 1, 0, Key::Left),
        ] {
            let mut home = hover_home(dock, from);
            let start = 1000;
            assert_eq!(home.react(key), None);
            home.directional_tile_feedback(Some(from), key, KeySource::Dpad, &crate::look::Look::defaults(), start);
            let incoming = |elapsed| home.directional_light_at(to, start + elapsed);
            let outgoing = |elapsed| home.directional_light_at(from, start + elapsed);
            assert_eq!(incoming(0), 0.0);
            assert_eq!(incoming(KEY_TILT_ATTACK_MS), 1.0);
            assert!(incoming(KEY_TILT_ATTACK_MS / 4) > 0.0);
            assert_eq!(outgoing(0), 0.0);
            assert_eq!(outgoing(KEY_TILT_REBOUND_MS), 1.0);
            for ms in 0..=KEY_FOCUS_HANDOFF_MS {
                assert!((outgoing(ms) - incoming(KEY_FOCUS_HANDOFF_MS - ms)).abs() < 1e-5);
            }
            home.reduce_motion = true;
            assert_eq!(home.directional_light_at(from, start + 200), 0.0);
        }
        let edge = DirectionalTilt::at_edge(0, Key::Left, 1000).unwrap();
        assert_eq!(edge.light_blend(1000), 0.0);
        assert!(edge.light_blend(1000 + KEY_TILT_ATTACK_MS / 4) > 0.0);
        assert_eq!(edge.light_blend(1250), 1.0);
    }

    #[test]
    fn rapid_dpad_reversal_continues_from_each_tiles_current_angle() {
        let mut home = hover_home(false, 0);
        assert_eq!(home.react(Key::Right), None);
        home.update_tile_focus(&crate::look::Look::defaults(), 100);
        home.directional_tile_feedback(Some(0), Key::Right, KeySource::Dpad, &crate::look::Look::defaults(), 100);
        let before = [0, 1].map(|at| home.tile_tilt_uniform(at, 140).unwrap()[3]);
        let before_light = [0, 1].map(|at| home.directional_light_at(at, 140));
        let before_lift = [0, 1].map(|at| home.tile_focus(at, 140));
        assert_eq!(home.react(Key::Left), None);
        home.update_tile_focus(&crate::look::Look::defaults(), 140);
        home.directional_tile_feedback(Some(1), Key::Left, KeySource::Dpad, &crate::look::Look::defaults(), 140);
        assert_eq!([0, 1].map(|at| home.directional_light_at(at, 140)), before_light);
        assert_eq!([0, 1].map(|at| home.tile_focus(at, 140)), before_lift);
        for (at, expected) in before.into_iter().enumerate() {
            assert!((home.tile_tilt_uniform(at, 140).unwrap()[3] - expected).abs() < 0.0001);
        }
        assert_eq!(home.tile_tilts.departing_tilts.len(), 1);
    }

    #[test]
    fn panel_uses_the_grid_during_both_viewport_transitions() {
        let mut home = hover_home(false, 0);
        assert!(!home.panel_shows_app_grid(0));
        home.drop.go(1.0, 200.0, &EASE, 100);
        assert!(home.panel_shows_app_grid(100));
        assert!(home.panel_shows_app_grid(300));
        home.drop.go(0.0, 200.0, &EASE, 300);
        assert!(home.panel_shows_app_grid(400));
        assert!(!home.panel_shows_app_grid(500));
        home.dock = true;
        home.drop.set(1.0);
        assert!(!home.panel_shows_app_grid(500));
    }

    #[test]
    fn home_tile_centre_moves_on_a_separate_three_pixel_arc() {
        assert_eq!(HOME_TILT_ORBIT_RADIUS, 3.0);
        for n in [-1.0_f32, -0.5, 0.5, 1.0] {
            let sine = (n * HOME_TILT_DEGREES).to_radians().sin();
            let (x, y) = tile_travel_arc(tilt_from_sines(0.0, sine).unwrap());
            assert!((x.hypot(y - HOME_TILT_ORBIT_RADIUS) - HOME_TILT_ORBIT_RADIUS).abs() < 0.001);
            assert_eq!(x.signum(), -n.signum());
            let (x, y) = tile_travel_arc(tilt_from_sines(sine, 0.0).unwrap());
            assert!(((x - HOME_TILT_ORBIT_RADIUS).hypot(y) - HOME_TILT_ORBIT_RADIUS).abs() < 0.001);
            assert_eq!(y.signum(), n.signum());
        }
    }

    #[test]
    fn held_edge_tilt_does_not_restart_and_only_the_matching_release_unpins_it() {
        let mut home = hover_home(false, 0);
        assert_eq!(home.react(Key::Left), None);
        home.directional_tile_feedback(Some(0), Key::Left, KeySource::Dpad, &crate::look::Look::defaults(), 100);
        home.directional_tile_feedback(Some(0), Key::Left, KeySource::Dpad, &crate::look::Look::defaults(), 130);
        assert!(home.tile_tilts.directional_tilt.as_ref().unwrap().animating(140));
        let peak = home.tile_tilt_uniform(0, 190).unwrap();
        assert!((peak[3].asin().to_degrees() + 10.0).abs() < 0.001);
        assert_eq!(home.tile_tilt_uniform(0, 1_100), Some(peak));
        assert!(!home.tile_tilts.directional_tilt.as_ref().unwrap().animating(1_100));
        assert!(!home.release_directional_key(Key::Right, 1_100));
        assert!(home.release_directional_key(Key::Left, 1_100));
        assert_eq!(home.tile_tilt_uniform(0, 1_100), Some(peak));
        assert_eq!(home.directional_light_at(0, 1_100), 1.0);
        assert!(home.directional_light_at(0, 1_110) > 0.0);
        assert!(home.directional_light_at(0, 1_110) < 1.0);
        assert_eq!(home.directional_light_at(0, 1_300), 0.0);
        assert!(home.tile_tilt_uniform(0, 1_110).unwrap()[3] > peak[3]);
        assert!(home.tile_tilt_uniform(0, 1_300).is_none());
    }

    #[test]
    fn held_dpad_edges_match_pointer_cardinals_without_cross_axis_drift() {
        let home = hover_home(false, 0);
        let rect = [0.0, 0.0, 240.0, 144.0];
        let target = home.pointer_region(PointerRegion::Tile(0)).unwrap();
        for (key, (x, y), horizontal, sign) in [
            (Key::Left, (0.01, 72.0), true, -1.0_f32),
            (Key::Right, (239.99, 72.0), true, 1.0),
            (Key::Up, (120.0, 0.01), false, 1.0),
            (Key::Down, (120.0, 143.99), false, -1.0),
        ] {
            let cursor = home.tilt_at_hit(Some((target, rect, [x, y]))).unwrap().1;
            let held = DirectionalTilt::at_edge(0, key, 0).unwrap().at(KEY_TILT_ATTACK_MS).unwrap();
            let (axis, cross) = if horizontal { (3, 2) } else { (2, 3) };
            assert_eq!(cursor[axis].signum(), sign);
            assert_eq!(held[axis].signum(), sign);
            assert_eq!(cursor[cross], 0.0);
            assert_eq!(held[cross], 0.0);
            for pose in [cursor, held] {
                let (dx, dy) = tile_hover_orbit(pose, 240.0, 144.0);
                assert_eq!(if horizontal { dy } else { dx }, 0.0);
            }
        }
    }

    #[test]
    fn hover_centre_stays_on_one_circle_opposite_the_pointer_at_every_edge_angle() {
        let (w, h) = (240.0_f32, 144.0_f32);
        for spoke in 0..24 {
            let t = spoke as f32 * std::f32::consts::TAU / 24.0;
            let (sin, cos) = t.sin_cos();
            let extent = (cos / w).abs().max((sin / h).abs());
            let (x, y) = (cos / (extent * w), sin / (extent * h));
            let pose = |scale: f32| {
                let tilt = HOME_TILT_DEGREES.to_radians() * scale;
                [1.0, 1.0, (-y * tilt).sin(), (x * tilt).sin()]
            };
            let (dx, dy) = tile_hover_orbit(pose(1.0), w, h);
            assert!((dx.hypot(dy) - 3.0).abs() < 0.0001, "spoke {spoke}");
            assert!((dx + 3.0 * cos).abs() < 0.0001 && (dy + 3.0 * sin).abs() < 0.0001);
            let (dx, dy) = tile_hover_orbit(pose(0.25), w, h);
            assert!(dx.hypot(dy) < 3.0 && dx.hypot(dy) > 0.0);
        }
        assert_eq!(tile_hover_orbit([1.0, 1.0, 0.0, 0.0], w, h), (0.0, 0.0));
    }

    #[test]
    fn hover_on_an_already_lifted_tile_eases_and_reentry_preserves_the_current_angle() {
        let goal = [0.98, 0.98, 0.12, -0.14];
        let hover = HoverTilt::new(0, goal, None, 50);
        assert!(hover.at(1.0, 50).is_none());
        let midway = hover.at(1.0, 90).unwrap();
        assert!(midway[2] > 0.0 && midway[2] < goal[2]);
        let reenter = HoverTilt::new(0, goal, Some(midway), 90);
        assert_eq!(reenter.at(0.7, 90), Some(midway));
        assert_eq!(reenter.at(1.0, 200), Some(goal));
    }

    #[test]
    fn tilt_stays_continuous_past_the_resting_edge_of_a_lifted_tile() {
        for (dock, at) in [(false, 0), (false, 6), (true, 0)] {
            let mut home = Home::new();
            home.tiles = ["a", "b", "c", "d", "e", "f", "g"].iter().map(|id| Tile { gradient: None, app: app(id), bg: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0) }).collect();
            home.bar_count = 6;
            home.dock = dock;
            home.engaged = true;
            home.focus = at;
            home.settle(0);
            let (_row, col) = home.place_of(at);
            let old_edge = tile_left(col) + TILE_W;
            let (x, y, w, h, _) = home.tile_box(at, 0);
            let painted_edge = x + w;
            assert!(painted_edge > old_edge + 1.0);
            let cy = y + h / 2.0;
            paint_pointer_tile(&mut home, at, 0);
            let tilt = |x| home.tilt_at_hit(home.painted_hit(x, cy));
            let before = tilt(old_edge - 0.5).unwrap();
            let after = tilt(old_edge + 0.5).unwrap();
            assert_eq!((before.0, after.0), (at, at));
            assert!(after.1[3] > before.1[3] && before.1[3] > 0.0);
            assert!((after.1[3] - before.1[3]).abs() < 0.002);
            assert!(tilt(painted_edge - 0.5).is_some(), "the lifted edge still tilts");
            assert!(tilt(painted_edge + 1.0).is_none(), "outside the tile stops sampling cursor tilt");
        }
    }

    #[test]
    fn dock_shine_stays_centered_on_every_tile_without_spilling_into_the_corners() {
        for col in 0..COLS {
            let centre = tile_centre(col);
            let (x, width) = dock_shine_span(centre, DockEnds::default()).unwrap();
            assert_eq!(x + width / 2.0, centre);
            assert!(x >= BAR_X + BAR_RADIUS);
            assert!(x + width <= BAR_X + BAR_W - BAR_RADIUS);
            if col == 0 || col + 1 == COLS {
                assert_eq!(width, 172.0);
            } else {
                assert_eq!(width, 260.0);
            }
        }
        assert_eq!(dock_shine_span(BAR_X, DockEnds::default()), None);
    }

    #[test]
    fn dock_shine_grows_with_each_live_end_without_moving_its_centre() {
        for (outer, other) in [(0, COLS - 1), (COLS - 1, 0)] {
            let centre = tile_centre(outer);
            let mut previous_width = 0.0;
            for lift in [0.0, 0.25, 0.5, 0.75, 1.0] {
                let ends = if outer == 0 { DockEnds::from_lifts(lift, 0.0) } else { DockEnds::from_lifts(0.0, lift) };
                let (x, width) = dock_shine_span(centre, ends).unwrap();
                let [left, _, w, _] = ends.bounds(BAR_TOP);
                let [r_left, r_right] = ends.radii();
                assert!((x + width / 2.0 - centre).abs() < 0.001);
                assert!(x >= left + r_left - 0.001 && x + width <= left + w - r_right + 0.001);
                assert!(width > previous_width);
                previous_width = width;
                assert_eq!(dock_shine_span(tile_centre(other), ends).unwrap().1, 172.0);
                assert_eq!(dock_shine_span(tile_centre(2), ends).unwrap().1, 260.0);
            }
            assert!((previous_width - 206.4).abs() < 0.001);
        }
    }

    #[test]
    fn the_dock_backdrop_excludes_empty_areas_of_the_glass_bar() {
        let home = Home::new();
        let centre = BAR_X + BAR_W / 2.0;
        let bar_y = home.dock_bar_y(0);
        assert!(!home.dock_backdrop_at(centre, bar_y + 10.0, 0));
        assert!(home.dock_backdrop_at(centre, bar_y - 1.0, 0));
        assert!(home.dock_backdrop_at(BAR_X + 1.0, bar_y + 1.0, 0));
    }

    #[test]
    fn the_pointer_hits_only_the_visible_dock_tiles_and_tracks_app_identity() {
        let mut home = Home::new();
        home.tiles = ["a", "b"].iter().map(|id| Tile { gradient: None, app: app(id), bg: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0) }).collect();
        home.bar_count = 2;
        home.dock = true;
        paint_pointer_tile(&mut home, 0, 0);
        assert_eq!(pointing_at(&home, tile_centre(0), BAR_TILES_TOP + 70.0, 0), Some(PointerRegion::Dock(0)));
        assert_eq!(pointing_at(&home, tile_centre(1), BAR_TILES_TOP + 70.0, 0), None);
        let pressed = home.pointer_hit(tile_centre(0), BAR_TILES_TOP + 70.0, 0);
        home.tiles[0].app.id = "replacement".into();
        assert_ne!(pressed, home.pointer_hit(tile_centre(0), BAR_TILES_TOP + 70.0, 0));
    }

    #[test]
    fn folder_and_context_pointer_hits_do_not_fall_through_to_the_home_focus() {
        let mut home = Home::new();
        let make_tile = |id: &str| Tile { gradient: None, app: app(id), bg: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0) };
        home.tiles = vec![make_tile("old")];
        home.bar_count = 1;
        paint_pointer_tile(&mut home, 0, 0);
        home.folder = Some(("Media".into(), vec![make_tile("a"), make_tile("b")]));
        home.zone = Zone::Folder;
        home.pointer_areas.push(PointerArea { region: PointerRegion::Folder(1), rect: [400.0, 400.0, 200.0, 100.0], radius: 20.0, tilt: None, turn: 0.0 });
        assert_eq!(pointing_at(&home, tile_centre(0), BAR_TILES_TOP + 70.0, 0), None);
        assert_eq!(pointing_at(&home, 401.0, 401.0, 0), None);
        let target = pointing_at(&home, 450.0, 450.0, 0);
        assert_eq!(target, Some(PointerRegion::Folder(1)));
        home.focus_at_pointer(target);
        home.open_menu(true);
        assert_eq!(pointing_at(&home, 450.0, 450.0, 0), None);
        home.pointer_areas.push(PointerArea { region: PointerRegion::Menu(1, MenuItem::TakeOut), rect: [400.0, 520.0, 200.0, 70.0], radius: 35.0, tilt: None, turn: 0.0 });
        assert_eq!(pointing_at(&home, 450.0, 550.0, 0), Some(PointerRegion::Menu(1, MenuItem::TakeOut)));
        home.select_menu_index(1, 0);
        assert_eq!(home.react(Key::Ok), Some(Action::FolderOut("b".into())));
        assert_eq!(pointing_at(&home, 450.0, 550.0, 0), None);
    }

    #[test]
    fn context_menu_only_keeps_the_source_tile_bright() {
        let mut home = hover_home(false, 6);
        home.open_menu_at(false, 20);
        assert!(home.is_menu_light_source(false, "6"));
        assert!(!home.is_menu_light_source(false, "7"));
        assert!(!home.is_menu_light_source(true, "6"));
        home.move_menu_page(true, 40);
        assert!(home.is_menu_light_source(false, "6"));
        home.dismiss_context_menu();
        assert!(home.is_menu_light_source(false, "6"), "keep the tile through the closing fade");

        home.folder = Some(("Media".into(), Vec::new()));
        home.folder.as_mut().unwrap().1.push(Tile { app: app("movie"), bg: None,
            gradient: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0) });
        home.zone = Zone::Folder;
        home.open_menu_at(true, 60);
        assert!(home.is_menu_light_source(true, "movie"));
        assert!(!home.is_menu_light_source(false, "6"));
    }

    #[test]
    fn context_menu_dim_fades_and_does_not_restart_in_a_submenu() {
        let mut home = hover_home(false, 0);
        home.open_menu_at(false, 20);
        assert_eq!(home.update_menu_dim(true, 20), 0.0);
        let fading = home.update_menu_dim(true, 80);
        assert!(fading > 0.0 && fading < MENU_DIM_ALPHA);
        home.move_menu_page(true, 80);
        assert_eq!(home.update_menu_dim(true, 80), fading);
        assert_eq!(home.update_menu_dim(true, 200), MENU_DIM_ALPHA);
        home.dismiss_context_menu();
        assert_eq!(home.update_menu_dim(false, 220), MENU_DIM_ALPHA);
        let fading = home.update_menu_dim(false, 300);
        assert!(fading > 0.0 && fading < MENU_DIM_ALPHA);
        assert_eq!(home.update_menu_dim(false, 400), 0.0);
        home.reduce_motion = true;
        assert_eq!(home.update_menu_dim(true, 410), MENU_DIM_ALPHA);
        assert_eq!(home.update_menu_dim(false, 411), 0.0);
    }

    #[test]
    fn outside_of_a_context_menu_is_a_backdrop_even_in_a_submenu_and_keeps_the_folder_open() {
        let mut home = Home::new();
        let make = |id| Tile { app: app(id), bg: None, gradient: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0) };
        home.tiles = vec![make("ordinary")];
        home.bar_count = 1;
        home.open_menu_at(false, 20);
        home.move_menu_page(true, 60);
        for now in [61, 160, 600] {
            let ([x, y, w, h], _) = home.context_menu_pose(now, home.current_menu().len());
            assert_eq!(home.context_backdrop_at(x + w / 2.0, y + h - 2.0, now), None, "blank area inside does not dismiss");
            assert_eq!(home.context_backdrop_at(x + w + 2.0, y + h / 2.0, now), Some(20));
        }
        home.dismiss_context_menu();
        assert_eq!(home.zone, Zone::Rows);
        assert_eq!(home.context_backdrop_at(25.0, 25.0, 601), None);

        home.folder = Some(("Media".into(), vec![make("movie")]));
        home.zone = Zone::Folder;
        home.open_menu_at(true, 620);
        assert_eq!(home.context_backdrop_at(25.0, 25.0, 621), Some(620));
        home.dismiss_context_menu();
        assert_eq!(home.zone, Zone::Folder);
        assert!(home.folder.is_some());
    }

    #[test]
    fn home_pointer_cannot_retarget_a_dpad_move_and_menu_hits_expire_on_submenu_change() {
        let mut home = Home::new();
        home.tiles = vec![Tile { gradient: None, app: app("a"), bg: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0) }];
        home.bar_count = 1;
        home.engaged = true;
        paint_pointer_tile(&mut home, 0, 0);
        home.moving = Some("a".into());
        assert_eq!(pointing_at(&home, tile_centre(0), BAR_TILES_TOP + 70.0, 0), None);
        home.open_menu(false);
        let index = home.current_menu().iter().position(|item| *item == MenuItem::AddToFolder).unwrap();
        home.pointer_areas.push(PointerArea { region: PointerRegion::Menu(index, MenuItem::AddToFolder), rect: [400.0, 520.0, 200.0, 70.0], radius: 35.0, tilt: None, turn: 0.0 });
        let target = pointing_at(&home, 450.0, 550.0, 0);
        home.focus_at_pointer(target);
        assert_eq!(home.react(Key::Ok), None);
        assert!(home.menu.folders);
        assert!(home.reordering());
        assert_eq!(pointing_at(&home, 450.0, 550.0, 0), None);
        home.cancel_reorder();
        assert!(!home.reordering());
        assert_eq!(home.zone, Zone::Rows);
    }

    #[test]
    fn idle_wallpaper_hides_even_a_scrolled_dock_and_keeps_the_home_focus_for_return() {
        let mut home = Home::new();
        home.zone = Zone::Rows;
        home.engaged = true;
        home.focus = 12;
        home.shift.set(1400.0);
        home.place_rows();
        let before = home.row_offset(0, 100);
        assert!(home.can_hide_idle_dock());
        assert!(home.show_idle_wallpaper(true, 100));
        assert!(home.idle_wallpaper_in_view(100));
        assert!(!home.show_idle_wallpaper(true, 150));
        assert!(row_top(0) + home.row_offset(0, 1_000) > DESIGN_H);
        assert!(row_top(1) + home.row_offset(1, 1_000) > DESIGN_H);
        assert_eq!(home.sleep.at(1_000), 0.0);
        assert!(home.show_idle_wallpaper(false, 1_000));
        assert!(home.idle_wallpaper_in_view(1_005));
        assert!(!home.idle_wallpaper_in_view(2_000));
        assert_eq!(home.row_offset(0, 2_000), before);
        assert_eq!(home.focus, 12);
        home.zone = Zone::Folder;
        assert!(!home.can_hide_idle_dock());
        home.zone = Zone::Rows;
        home.moving = Some("test-app".into());
        assert!(!home.can_hide_idle_dock());
    }

    #[test]
    fn dock_darkens_its_own_tint_without_changing_the_shared_setting() {
        let look = crate::look::Look::defaults();
        assert!((look.tint - 0.30).abs() < 0.001);
        assert!((dock_tint(look.tint) - 0.42).abs() < 0.001);
        assert_eq!(dock_tint(0.98), 1.0);
    }

    #[test]
    fn the_whole_row_is_a_reveal_lane_even_over_the_hidden_slots() {
        let cy = PILL_TOP + PILL / 2.0;
        for at in 0..TOP_ITEMS.len() {
            let mut home = Home::new();
            let x = shortcut_centre(at);
            assert!(!home.top_shortcuts_expanded());
            assert_eq!(home.point_top_shortcuts(None, x, cy), (true, true));
            assert!(home.top_shortcuts_expanded());
            assert_eq!(home.zone, Zone::Rows);
        }
        let (x, y) = (shortcut_centre(NOTIFICATIONS_BUTTON) - 50.0, cy + 56.0);
        assert!(shortcut_hover_lane(x, y));
        let [left, top, right, bottom] = shortcut_hover_bounds();
        assert_eq!((left, top, right, bottom), (1432.0, 0.0, DESIGN_W, 186.0));
        for (x, y) in [(left, top), (right, top), (right, bottom), (left, bottom)] {
            assert!(shortcut_hover_lane(x, y));
        }
        for (x, y) in [(left - 1.0, cy), (right + 1.0, cy), (x, bottom + 1.0), (x, -1.0)] {
            assert!(!shortcut_hover_lane(x, y));
        }
        let mut home = Home::new();
        assert_eq!(home.point_top_shortcuts(None, DESIGN_W - 1.0, 0.0), (true, true));
        assert_eq!(home.zone, Zone::Rows);
        assert!(home.top_shortcuts_expanded());
    }

    #[test]
    fn home_shortcut_capsule_expands_on_hover_and_stays_open_across_the_gaps() {
        let mut home = Home::new();
        home.engaged = true;
        assert!(!home.top_shortcuts_expanded());
        assert!(home.pointer_region(PointerRegion::TopReveal).is_some());
        assert!(home.pointer_region(PointerRegion::Top(0)).is_none());

        let [x, y, w, h] = shortcut_reveal_rect();
        assert_eq!(x + w / 2.0, shortcut_centre(SETTINGS_BUTTON));
        assert_eq!(h, SHORTCUT_BUTTON);
        assert!(h > PILL);
        let approach = (x + w + 40.0, y - 28.0);
        assert_eq!(home.point_top_shortcuts(None, approach.0, approach.1), (true, true));
        assert_eq!(home.point_top_shortcuts(Some(PointerRegion::TopReveal), x + w / 2.0, y + h / 2.0), (false, true));
        assert!(home.top_shortcuts_expanded());
        assert!(home.pointer_region(PointerRegion::TopReveal).is_none());
        assert!(home.pointer_region(PointerRegion::Top(CONTROLS_BUTTON)).is_some());
        home.top_reveal.set(1.0);
        let look = crate::look::Look::defaults();
        home.reduce_motion = true;
        home.update_top_focus(&look, 200);
        assert_eq!(home.zone, Zone::Rows, "expanding does not select a button");
        assert!(home.top.iter().all(|lift| lift.at(200) == 0.0));

        let controls_x = pill_left(CONTROLS_BUTTON) + PILL / 2.0;
        assert_eq!(home.point_top_shortcuts(Some(PointerRegion::Top(CONTROLS_BUTTON)), controls_x, y + h / 2.0), (false, false));
        assert!(home.focus_at_pointer(Some(PointerRegion::Top(CONTROLS_BUTTON))));
        home.update_top_focus(&look, 201);
        assert_eq!(home.pill_focus(CONTROLS_BUTTON, 201), 1.0);

        let gap = pill_left(0) + PILL + PILL_GAP / 2.0;
        assert_eq!(home.point_top_shortcuts(None, gap, y + h / 2.0), (true, true));
        home.update_top_focus(&look, 202);
        assert!(home.top.iter().all(|lift| lift.at(202) == 0.0));
        assert!(home.top_shortcuts_expanded());
        assert_eq!(home.point_top_shortcuts(None, gap, shortcut_hover_bounds()[3] + 1.0), (true, false));
        assert!(!home.top_shortcuts_expanded());
        assert_eq!(home.zone, Zone::Rows);
    }

    #[test]
    fn the_shortcut_slides_left_and_reveals_settings_at_its_original_right_anchor() {
        let start = shortcut_centre(SETTINGS_BUTTON);
        assert_eq!(shortcut_pose(CONTROLS_BUTTON, 0.0).0, start);
        let middle = shortcut_pose(CONTROLS_BUTTON, 0.5).0;
        assert!(middle < start && middle > shortcut_centre(CONTROLS_BUTTON));
        assert_eq!(shortcut_pose(SETTINGS_BUTTON, 0.43).0, start);
        assert!(shortcut_pose(SETTINGS_BUTTON, 0.5).1 > 0.0);
        assert!(shortcut_pose(SETTINGS_BUTTON, 0.7).1 > shortcut_pose(SETTINGS_BUTTON, 0.5).1);
        assert_eq!(shortcut_pose(SETTINGS_BUTTON, 1.0).0, start);
        assert_eq!(TOP_ITEMS.map(|t| t.0), ["notifications", "controls", "settings"]);
        for at in 0..TOP_ITEMS.len() {
            assert_eq!(shortcut_pose(at, 0.0).1, if at == CONTROLS_BUTTON { 0.5 } else { 0.0 });
            assert_eq!(shortcut_pose(at, 1.0), (pill_left(at) + PILL / 2.0, 1.0));
        }
        let mut home = Home::new();
        home.engaged = true;
        home.react(Key::Up);
        home.react(Key::Right);
        assert_eq!(home.react(Key::Ok), Some(Action::Top("settings")));
        for action in ["controls", "notifications"] {
            home.react(Key::Left);
            assert_eq!(home.react(Key::Ok), Some(Action::Top(action)));
        }
        home.react(Key::Left);
        assert_eq!(home.react(Key::Ok), Some(Action::Top("notifications")));
    }

    #[test]
    fn home_shortcut_labels_follow_the_same_values_as_the_focused_plates() {
        for (open, focus) in [(1.0, [0.3, 0.7, 0.0]), (0.8, [0.0, 0.5, 0.5]), (1.0, [0.0; 3])] {
            for at in 0..TOP_ITEMS.len() {
                let (_, shown) = shortcut_pose(at, open);
                let opacity = 0.8 * shown;
                let plate = shortcut_plate_alpha(open, at, focus, 0.0) * opacity;
                let name = shortcut_label_alpha(focus[at], open, opacity, 1.0);
                assert_eq!(name.to_bits(), plate.to_bits());
            }
        }
        assert_eq!(shortcut_label_alpha(1.0, 1.0, 1.0, 0.5), 0.5);
        assert_eq!(shortcut_label_alpha(1.0, 1.0, 1.0, 0.0), 0.0);
    }

    #[test]
    fn home_controls_name_crossfades_with_actual_panel_opacity() {
        use crate::control_center::{ControlCenter, Kind};
        let look = crate::look::Look::defaults();
        let mut panel = ControlCenter::new(Kind::Controls, "auto", &look, 80.0, 1750.0, 1000);
        let name = |at, plate, pane: &ControlCenter, now| {
            let gate = shortcut_label_gate(at, plate, pane.opened(now));
            shortcut_label_alpha(1.0, 1.0, 1.0, gate)
        };
        let mut active = [0.0; TOP_ITEMS.len()];
        active[CONTROLS_BUTTON] = 1.0;
        assert_eq!(name(CONTROLS_BUTTON, active, &panel, 1050), 1.0, "the name stays during the opening wait");
        let opening = name(CONTROLS_BUTTON, active, &panel, 1150);
        assert!(opening > 0.0 && opening < 1.0);
        assert_eq!(name(CONTROLS_BUTTON, active, &panel, 1900), 0.0);
        assert_eq!(name(SETTINGS_BUTTON, active, &panel, 1050), 0.0, "other labels keep the previous gating");
        panel.close(2000, &look);
        let released = [0.0; TOP_ITEMS.len()];
        let fade_start = 2000 + (look.cc_close_ms * 0.55) as u32;
        assert_eq!(name(CONTROLS_BUTTON, released, &panel, fade_start), 0.0, "panel is still opaque while shrinking");
        let closing = name(CONTROLS_BUTTON, released, &panel, fade_start + 60);
        assert!(closing > 0.0 && closing < 1.0);
        assert_eq!(name(CONTROLS_BUTTON, released, &panel, fade_start + 1000), 1.0);
        assert_eq!(shortcut_label_alpha(0.0, 1.0, 1.0, 1.0), 0.0, "no label without focus");
    }

    #[test]
    fn control_center_icon_fades_white_ink_from_half_to_full_alpha() {
        for open in [0.0, 0.3, 0.6, 1.0] {
            let (_, shown) = shortcut_pose(CONTROLS_BUTTON, open);
            assert_eq!(shortcut_ink(CONTROLS_BUTTON, 1.0, shown, 0.0, open), [1.0, 1.0, 1.0, shown]);
            assert_eq!(shortcut_ink(CONTROLS_BUTTON, 0.4, shown, 0.0, open)[3], 0.4 * shown);
        }
        assert_eq!(shortcut_ink(CONTROLS_BUTTON, 1.0, shortcut_pose(CONTROLS_BUTTON, 0.0).1, 0.0, 0.0), [1.0, 1.0, 1.0, 0.5]);
        assert_eq!(shortcut_ink(CONTROLS_BUTTON, 1.0, shortcut_pose(CONTROLS_BUTTON, 1.0).1, 0.0, 1.0), [1.0; 4]);
        assert_eq!(shortcut_ink(NOTIFICATIONS_BUTTON, 1.0, 0.0, 0.0, 0.0)[3], 0.0);
    }

    #[test]
    fn notifications_and_control_center_split_from_the_same_origin() {
        let gap = shortcut_centre(CONTROLS_BUTTON) - shortcut_centre(NOTIFICATIONS_BUTTON);
        for frame in (0..=100).chain((0..=100).rev()) {
            let p = frame as f32 / 100.0;
            let (cc, cc_alpha) = shortcut_pose(CONTROLS_BUTTON, p);
            let (bell, alpha) = shortcut_pose(NOTIFICATIONS_BUTTON, p);
            assert!((cc - bell - gap * p).abs() < 0.001);
            assert!((cc_alpha - (0.5 + alpha * 0.5)).abs() < 0.001);
            if p == 0.0 { assert_eq!(alpha, 0.0); }
            else { assert!(alpha > 0.0); }
        }
    }

    #[test]
    fn the_open_control_center_plate_yields_to_hover_and_returns_when_it_leaves() {
        let plate = |at, focus| shortcut_plate_alpha(1.0, at, focus, f32::from(at == CONTROLS_BUTTON));
        let no_hover = [0.0; TOP_ITEMS.len()];
        assert_eq!(plate(CONTROLS_BUTTON, no_hover), 1.0);
        assert_eq!(plate(SETTINGS_BUTTON, no_hover), 0.0);
        for at in [NOTIFICATIONS_BUTTON, SETTINGS_BUTTON] {
            for strength in [0.25, 0.5, 1.0, 0.5, 0.25, 0.0] {
                let mut focus = no_hover;
                focus[at] = strength;
                assert_eq!(plate(at, focus), strength);
                assert_eq!(plate(CONTROLS_BUTTON, focus), 1.0 - strength);
            }
        }
        assert_eq!(shortcut_plate_alpha(0.5, SETTINGS_BUTTON, [0.0, 0.0, 1.0], 0.0), 0.5);
        assert_eq!(shortcut_plate_alpha(1.0, SETTINGS_BUTTON, no_hover, 0.0), 0.0);
    }

    #[test]
    fn expanded_shortcuts_hit_the_button_circle_but_not_the_gap_or_corners() {
        let mut home = Home::new();
        home.top_pointer_expanded = true;
        let cy = PILL_TOP + PILL / 2.0;
        for at in 0..TOP_ITEMS.len() {
            let cx = shortcut_centre(at);
            home.pointer_areas.push(PointerArea { region: PointerRegion::Top(at),
                rect: shortcut_rect(cx, cy, SHORTCUT_BUTTON), radius: SHORTCUT_BUTTON / 2.0, tilt: None, turn: 0.0 });
        }
        let cx = shortcut_centre(CONTROLS_BUTTON);
        assert_eq!(home.shortcut_at(cx, cy), Some("controls"));
        assert_eq!(home.shortcut_at(cx + 28.0, cy), Some("controls"));
        assert_eq!(home.shortcut_at(cx - 28.0, cy), Some("controls"));
        assert_eq!(home.shortcut_at(cx, cy + 28.0), Some("controls"));
        assert_eq!(home.shortcut_at(cx + 28.0, cy + 28.0), None);
        assert_eq!(home.shortcut_at((cx + shortcut_centre(SETTINGS_BUTTON)) / 2.0, cy), None);
        assert_eq!(home.shortcut_at(shortcut_centre(SETTINGS_BUTTON), cy), Some("settings"));
    }

    #[test]
    fn shortcut_capsule_retargets_with_momentum_and_respects_reduce_motion() {
        let mut home = Home::new();
        assert_eq!(home.advance_shortcut_reveal(true, 10), 0.0);
        let open = home.advance_shortcut_reveal(true, 80);
        let speed = home.top_reveal.speed(80);
        assert!(open > 0.0 && open < 0.48 && speed > 0.0);
        assert!(shortcut_pose(NOTIFICATIONS_BUTTON, open).1 > 0.0);
        assert_eq!(home.advance_shortcut_reveal(false, 80), open);
        assert!((home.top_reveal.speed(80) - speed).abs() < 0.0001);
        assert!(home.advance_shortcut_reveal(false, 81) > open);
        assert_eq!(home.advance_shortcut_reveal(false, 800), 0.0);
        home.advance_shortcut_reveal(true, 810);
        assert!(home.advance_shortcut_reveal(true, 1_100) >= 0.94);
        assert_eq!(home.advance_shortcut_reveal(true, 1_600), 1.0);
        home.reduce_motion = true;
        assert_eq!(home.advance_shortcut_reveal(false, 1_601), 0.0);
        assert_eq!(home.advance_shortcut_reveal(true, 1_602), 1.0);
    }

    #[test]
    fn home_shortcut_capsule_keeps_the_existing_dpad_and_panel_anchors() {
        let mut home = Home::new();
        home.engaged = true;
        assert_eq!(home.react(Key::Up), None);
        assert!(home.top_shortcuts_expanded());
        assert_eq!(home.react(Key::Ok), Some(Action::Top("controls")));
        home.react(Key::Right);
        assert_eq!(home.react(Key::Ok), Some(Action::Top("settings")));
        home.react(Key::Left);
        home.react(Key::Left);
        assert_eq!(home.react(Key::Ok), Some(Action::Top("notifications")));
        home.react(Key::Down);
        assert!(!home.top_shortcuts_expanded());

        home.active_shortcut = Some(CONTROLS_BUTTON);
        assert!(home.top_shortcuts_expanded());
        assert!(home.pointer_region(PointerRegion::Top(0)).is_some());
        home.active_shortcut = None;
        assert!(!home.top_shortcuts_expanded());
    }

    #[test]
    fn only_home_buttons_not_tiles_can_arm_press_feedback() {
        let mut home = Home::new();
        home.tiles.push(Tile { gradient: None, app: app("a"), bg: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0) });
        home.bar_count = 1;
        home.engaged = true;
        let tile = home.pointer_region(PointerRegion::Tile(0)).unwrap();
        assert!(home.focused_button_target().is_none());
        assert!(!home.start_button_press(tile, 0));
        home.zone = Zone::Top;
        for at in 0..TOP_ITEMS.len() {
            home.top_index = at;
            let button = home.focused_button_target().unwrap();
            assert_eq!(button.region, PointerRegion::Top(at));
            assert!(home.start_button_press(button, 100));
            assert!(home.button_press.scale_for(button, 148) < 1.0);
            assert_eq!(home.button_press.scale_for(tile, 148), 1.0);
        }
        home.reduce_motion = true;
        assert!(!home.start_button_press(home.focused_button_target().unwrap(), 300));
    }

    #[test]
    fn home_shortcuts_lift_the_same_way_on_dpad_and_hover_without_an_ok_animation() {
        fn focused_home() -> Home {
            let mut home = Home::new();
            home.engaged = true;
            home.zone = Zone::Top;
            home.settle(0);
            home
        }

        let look = crate::look::Look::defaults();
        let mut dpad = focused_home();
        let mut hover = focused_home();
        assert_eq!(dpad.react(Key::Right), None);
        assert!(hover.focus_at_pointer(Some(PointerRegion::Top(SETTINGS_BUTTON))));
        dpad.update_top_focus(&look, 20);
        hover.update_top_focus(&look, 20);

        for now in [20, 80, 160, 1_000] {
            for at in 0..TOP_ITEMS.len() {
                let f = dpad.pill_focus(at, now);
                assert_eq!(f, hover.pill_focus(at, now));
            }
        }
        let mid = dpad.pill_focus(SETTINGS_BUTTON, 80);
        assert!(mid > 0.0 && mid < 1.0);
        assert!(dpad.pill_focus(CONTROLS_BUTTON, 1_000).abs() < 0.001);
        assert!((dpad.pill_focus(SETTINGS_BUTTON, 1_000) - 1.0).abs() < 0.001);
        assert_eq!(dpad.react(Key::Ok), Some(Action::Top("settings")));
        dpad.update_top_focus(&look, 1_000);
        assert!(!dpad.top.iter().any(|s| s.busy(1_000)));
        assert_eq!(dpad.pill_focus(SETTINGS_BUTTON, 1_020), hover.pill_focus(SETTINGS_BUTTON, 1_020));
    }

    #[test]
    fn dpad_focus_lifts_like_cursor_but_never_reuses_its_tilt() {
        fn app_home() -> Home {
            let mut home = Home::new();
            home.tiles = ["a", "b"].iter().map(|id| Tile { gradient: None, app: app(id), bg: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0) }).collect();
            home.bar_count = 2;
            home.engaged = true;
            home.settle(0);
            home
        }
        let mut dpad = app_home();
        let mut hover = app_home();
        dpad.tile_tilts.pointer_tilt = Some(HoverTilt::new(0, [1.0, 1.0, 0.1, 0.1], None, 0));
        assert!(dpad.clear_pointer_tilt());
        assert!(dpad.tile_tilts.pointer_tilt.is_none());
        assert_eq!(dpad.react(Key::Right), None);
        assert!(hover.focus_at_pointer(Some(PointerRegion::Tile(1))));
        let look = crate::look::Look::defaults();
        dpad.update_tile_focus(&look, 20);
        hover.update_tile_focus(&look, 20);
        for now in [20, 85, 160, 1_000] {
            assert_eq!(dpad.tile_box(1, now), hover.tile_box(1, now));
        }
        assert!(dpad.tile_box(1, 85).2 > TILE_W);
    }

    #[test]
    fn wheel_scrolls_home_rows_without_moving_or_animating_focus() {
        let mut home = Home::new();
        home.tiles = (0..30).map(|id| Tile { gradient: None, app: app(&id.to_string()), bg: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0) }).collect();
        home.bar_count = 6;
        home.cols = 6;
        home.engaged = true;
        home.settle(0);
        let look = crate::look::Look::defaults();
        assert!(home.wheel(1, &look, 20));
        assert_eq!(home.shift.to_value(), GRID_START_SHIFT);
        assert!(home.wheel(1, &look, 21));
        assert_eq!(home.shift.to_value(), GRID_START_SHIFT + GRID_ROW_STEP);
        assert_eq!((home.focus, home.zone, home.in_live), (0, Zone::Rows, false));
        assert!(home.tiles[0].motion.resting(21));
        assert!(home.wheel(-2, &look, 22));
        assert_eq!(home.shift.to_value(), 0.0);
        home.zone = Zone::Menu;
        assert!(!home.wheel(1, &look, 23));
        assert_eq!(home.shift.to_value(), 0.0);
    }

    #[test]
    fn home_surface_transition_stays_bezier_but_scrolling_the_open_grid_uses_the_shared_spring() {
        let mut home = Home::new();
        home.tiles = (0..30).map(|id| Tile { gradient: None, app: app(&id.to_string()), bg: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0) }).collect();
        home.bar_count = 6;
        home.cols = 6;
        home.engaged = true;
        home.settle(0);
        let look = crate::look::Look::defaults();
        assert!(home.wheel(1, &look, 10));
        let mut entrance = Anim::still(0.0);
        entrance.go(GRID_START_SHIFT, look.down_ms, &[look.down_x1, look.down_y1, look.down_x2, look.down_y2], 10);
        for t in [10, 50, 100, 220, 1_500] {
            assert_eq!(home.shift.at(t), entrance.at(t));
        }
        let start = home.row_offset(1, 1_500);
        assert!(home.wheel(1, &look, 1_500));
        let mut spring = Anim::still(GRID_START_SHIFT);
        spring.scroll_to(GRID_START_SHIFT + GRID_ROW_STEP, look.scroll_ms, 1_500);
        assert_eq!(home.row_offset(1, 1_500), start);
        for t in [1_516, 1_640, 1_800, 2_500] {
            assert!((home.shift.at(t) - spring.at(t)).abs() < 0.001);
            assert!((home.row_offset(1, t) - start + spring.at(t) - GRID_START_SHIFT).abs() < 0.001);
        }
    }

    #[test]
    fn folder_focus_and_home_reordering_do_not_wrap_at_a_row_edge() {
        let mut home = Home::new();
        let tiles = || (0..5).map(|i| Tile { gradient: None, app: app(&i.to_string()), bg: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0) }).collect();
        home.folder = Some(("Tools".into(), tiles()));
        home.zone = Zone::Folder;
        home.engaged = true;
        home.folder_index = 2;
        home.react(Key::Right);
        assert_eq!(home.folder_index, 2);
        home.react(Key::Down);
        assert_eq!(home.folder_index, 4);
        home.folder_index = 3;
        home.react(Key::Left);
        assert_eq!(home.folder_index, 3);
        home.react(Key::Up);
        assert_eq!(home.folder_index, 0);

        home.zone = Zone::Rows;
        home.tiles = tiles();
        home.bar_count = 3;
        home.moving = Some("2".into());
        assert_eq!(home.react(Key::Right), None);
        home.moving = Some("3".into());
        assert_eq!(home.react(Key::Left), None);
        assert_eq!(home.react(Key::Right), Some(Action::Move("3".into(), 1)));
    }

    #[test]
    fn folder_pages_cross_horizontally_but_not_vertically() {
        assert_eq!(folder_page_count(9), 1);
        assert_eq!(folder_page_count(10), 2);
        assert_eq!(folder_move(2, Key::Right, 12), 9);
        assert_eq!(folder_move(9, Key::Left, 12), 2);
        assert_eq!(folder_move(5, Key::Right, 16), 12);
        assert_eq!(folder_move(12, Key::Left, 16), 5);
        assert_eq!(folder_move(8, Key::Right, 10), 9);
        assert_eq!(folder_move(8, Key::Down, 10), 8);
        assert_eq!(folder_move(9, Key::Up, 10), 9);
        assert_eq!(folder_move(9, Key::Right, 10), 9);
    }

    fn editing_folder(count: usize, focus: usize) -> Home {
        let mut h = Home::new();
        let tiles = (0..count).map(|i| Tile { app: app(&i.to_string()), bg: None, gradient: None,
            focus: Anim::still(0.0), motion: TileMotion::still(0.0) }).collect();
        h.folder = Some(("Tools".into(), tiles));
        h.zone = Zone::Folder;
        h.engaged = true;
        h.folder_index = focus;
        h.folder_page_slide.set((focus / FOLDER_PAGE_LEN) as f32);
        h.begin_folder_edit(focus.to_string());
        h
    }

    #[test]
    fn folder_edit_moves_across_pages_and_back_restores_the_unsaved_order() {
        let mut h = editing_folder(12, 8);
        assert!(h.reordering());
        assert_eq!(h.folder_edit_key(Key::Right, 10), None);
        assert_eq!(h.folder_index, 11);
        assert_eq!(h.folder_page_slide.to_value(), 1.0);
        assert_eq!(h.folder.as_ref().unwrap().1[11].app.id, "8");
        assert_eq!(h.folder_edit_key(Key::Back, 300), None);
        assert!(!h.reordering());
        assert_eq!(h.folder_index, 8);
        assert_eq!(h.folder_page_slide.to_value(), 0.0);
        assert!(h.folder.as_ref().unwrap().1.iter().enumerate().all(|(i, t)| t.app.id == i.to_string()));
    }

    #[test]
    fn folder_pointer_carries_the_same_tile_across_a_page_edge() {
        let mut h = editing_folder(25, 2);
        let start = h.folder_carry_base(0);
        assert!(!h.drag_folder_tile(start, 0));
        assert!(h.drag_folder_tile([1600.0, start[1]], 20));
        assert_eq!(h.folder_page_slide.to_value(), 1.0);
        assert!(h.reorder_drag.active());
        assert_eq!(h.folder.as_ref().unwrap().1[h.folder_index].app.id, "2");
        assert!(h.drag_folder_tile([1630.0, start[1]], 350));
        assert_eq!(h.folder_page_slide.to_value(), 1.0, "must re-enter the edge before another flip");
        let action = h.folder_edit_key(Key::Ok, 400);
        assert!(matches!(action, Some(Action::FolderOrder(ref name, ref order)) if name == "Tools" && order[h.folder_index] == "2"));
        assert!(!h.reordering());
    }

    #[test]
    fn the_wheel_flips_folder_pages_and_keeps_the_same_slot_when_available() {
        let mut home = Home::new();
        let tiles = (0..30).map(|id| Tile { gradient: None, app: app(&id.to_string()), bg: None, focus: Anim::still(0.0), motion: TileMotion::still(0.0) }).collect();
        home.folder = Some(("Tools".into(), tiles));
        home.zone = Zone::Folder;
        home.folder_index = 2;
        let look = crate::look::Look::defaults();
        assert!(home.wheel(1, &look, 1));
        assert_eq!(home.folder_page_slide.to_value(), 1.0);
        assert_eq!(home.folder_index, 11);
        assert_eq!(home.shift.to_value(), 0.0);
        assert!(home.wheel(-1, &look, 2));
        assert_eq!(home.folder_page_slide.to_value(), 0.0);
        assert_eq!(home.folder_index, 2);
        home.folder.as_mut().unwrap().1.truncate(FOLDER_COLUMNS);
        assert!(!home.wheel(1, &look, 3));
    }

    #[test]
    fn the_live_tv_row_keeps_its_focus_in_place_then_scrolls_and_stops_with_the_last_two_in_view() {
        let step = TILE_W + TILE_GAP;
        assert_eq!(live_offset(3, 12, 3), 0.0);
        assert_eq!(live_offset(5, 12, 3), 2.0 * step);
        assert_eq!(live_offset(11, 12, 3), 7.0 * step);
        assert_eq!(live_offset(1, 2, 0), 0.0);
    }

    #[test]
    fn only_the_live_tv_tiles_on_screen_are_drawn_however_many_channels_there_are() {
        let in_view: Vec<usize> = (0..209).filter(|&at| live_in_view(at, 0.0)).collect();
        assert_eq!(in_view, (0..7).collect::<Vec<_>>());
        let far = live_offset(200, 209, 3);
        assert!((0..209).filter(|&at| live_in_view(at, far)).all(|at| at > 195));
    }

    #[test]
    fn down_from_the_last_row_reaches_live_tv_where_ok_opens_the_guide_or_a_channel() {
        let mut home = Home::new();
        home.tiles = ["a", "b", "c"].iter().map(|id| Tile { gradient: None, app: app(id), bg: Some([0.0; 3]), focus: Anim::still(0.0), motion: TileMotion::still(0.0) }).collect();
        home.bar_count = 3;
        let shown = |id: &str| LiveShown { id: id.into(), number: String::new(), name: id.into(), logo: None, now: None, next: None, loading: false };
        home.live = [GUIDE_TILE, "1_41_1"].iter().map(|id| LiveTile { shown: shown(id), tile: Tile { gradient: None, app: app(id), bg: Some([0.0; 3]), focus: Anim::still(0.0), motion: TileMotion::still(0.0) } }).collect();
        home.engaged = true;
        home.react(Key::Right);
        home.react(Key::Down);
        assert_eq!(home.react(Key::Ok), Some(Action::Channel("1_41_1".into())));
        home.react(Key::Left);
        assert_eq!(home.react(Key::Ok), Some(Action::Guide));
        home.react(Key::Up);
        assert_eq!(home.react(Key::Ok), Some(Action::Open("a".into())));
        home.drop.set(1.0);
        home.pointer_areas.push(PointerArea { region: PointerRegion::Live(1), rect: [400.0, 520.0, 200.0, 140.0], radius: 34.0, tilt: None, turn: 0.0 });
        let target = pointing_at(&home, 450.0, 550.0, 0);
        assert_eq!(target, Some(PointerRegion::Live(1)));
        assert!(home.focus_at_pointer(target));
        assert_eq!(home.react(Key::Ok), Some(Action::Channel("1_41_1".into())));
    }

    #[test]
    fn hours_read_as_the_clock_does() {
        assert_eq!(hour_text("2026-11-24T15:00", true), "15:00");
        assert_eq!(hour_text("2026-11-24T15:00", false), "3 PM");
        assert_eq!(hour_text("2026-11-24T00:00", false), "12 AM");
    }
}
