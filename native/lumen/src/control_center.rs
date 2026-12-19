use crate::anim::{Anim, Spring, EASE};
use crate::liquid::{focus_row, Bead, PressShape};
use crate::look::Look;
use crate::draw::{decoded, Draw, Glass, GlassScene, Shape, Style};
use crate::gfx::{Tex, DESIGN_H, DESIGN_W};
use crate::home::{pill_left, Key, CONTROLS_BUTTON, INPUTS as INPUT_GLYPH};
use crate::inputs::{self, Input};
use crate::root::{self, PictureChoices, PictureSignal, SoundOutputChoices, PICTURE_MODES};
use crate::text::Shadow;
use crate::tvcontrols::{self, Controls};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, PartialEq, Debug)]
pub enum Kind {
    Controls,
    Inputs(Vec<String>),
}

#[derive(Clone, PartialEq, Debug)]
pub enum Outcome {
    Stay,
    Close,
    CloseDown,
    ShowInputs,
    Open(String),
    Action(&'static str),
    Setting(&'static str, Value),
    Toast(String, bool),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Cell {
    Sound,
    Picture,
    Clock,
    Sleep,
    Art,
    ScreenOff,
    Settings,
    Backlight,
    Input,
    Restart,
}

type Grid = &'static [&'static [(Cell, usize)]];

const SMALL_ROW: &[(Cell, usize)] = &[(Cell::Art, 1), (Cell::Settings, 1), (Cell::ScreenOff, 1), (Cell::Restart, 1)];
const GRID: Grid = &[
    &[(Cell::Sound, 2), (Cell::Picture, 2)],
    &[(Cell::Clock, 2), (Cell::Sleep, 2)],
    SMALL_ROW,
    &[(Cell::Backlight, 3), (Cell::Input, 1)],
];
const QUICK_GRID: Grid = &[
    &[(Cell::Sound, 2), (Cell::Picture, 2)],
    &[(Cell::Backlight, 3), (Cell::Input, 1)],
    SMALL_ROW,
];
const COLUMNS: usize = 4;
const SLEEP_CHOICES: [&str; 7] = ["off", "10", "30", "60", "90", "120", "180"];

const UNIT: f32 = 90.0;
const GAP: f32 = 18.0;
const RIGHT_EDGE: f32 = 125.0;
const PANEL_TOP: f32 = 150.0;
const QUICK_RIGHT_EDGE: f32 = 64.0;
const QUICK_TOP: f32 = 64.0;
const CONTROLS_W: f32 = 4.0 * UNIT + 3.0 * GAP;
const INPUTS_W: f32 = 3.0 * UNIT + 2.0 * GAP;
const CAPTION_H: f32 = 30.0;
const CONTROL_READ_WAIT_MS: u32 = 450;
const SOUND_OUTPUT_CHECK_MS: u32 = 2_000;
const OPT_H: f32 = 72.0;
const OPT_GAP: f32 = 12.0;
// Focus budgets before aspect-ratio compensation (not raw row scales).
const FOCUS_LIFT: f32 = 1.1;
const OPTION_LIFT: f32 = 1.25;
const BUTTON: f32 = 58.0;
const DOUBLE_DOWN_MS: u32 = 1000;
const BACKLIGHT_STEP: i32 = 5;
const BACKLIGHT_DELAY_MS: u64 = 300;
const MAX_ROWS: usize = 10;
const FILL_STOPS: [(f32, f32); 3] = [(0.0, 0.36), (0.45, 0.16), (1.0, 0.26)];
const FILL_UNFOCUSED: f32 = 0.6;
const ROW_LEFT_INSET: f32 = 20.0;
const ROW_MARK_GAP: f32 = 14.0;
const TILE_LABEL_RIGHT_INSET: f32 = 12.0;
const SIGNAL_TAG_GAP: f32 = 3.0;
const FILL_RIM_LIGHT: f32 = 0.6;
const FILL_RIM_DARK_SIDE: f32 = 0.3;
const FILL_GLOW: (f32, f32) = (16.0, 0.1);
const FILL_SHADOW: (f32, f32, f32) = (4.0, 14.0, 0.18);

const WHITE: [f32; 3] = [1.0, 1.0, 1.0];
const GLYPH_INK: [f32; 3] = [1.0, 1.0, 1.0];
const GLYPH_ALPHA: f32 = 0.9;
const ACCENT_ON: [f32; 3] = [64.0 / 255.0, 196.0 / 255.0, 1.0];
const GLASS_INK_SHADOW: [Shadow; 1] = [Shadow { drop: 1, blur: 8, strength: 0.35 }];
const CAPTION_SHADOW: [Shadow; 1] = [Shadow { drop: 2, blur: 10, strength: 0.6 }];
const NAME: Style = Style { px: 22, weight: "600", spacing_em: 0.0, feature: "", ink: WHITE, shadows: &GLASS_INK_SHADOW };
const SUB: Style = Style { weight: "400", ..NAME };
const SIGNAL_TAG: Style = Style { px: 14, weight: "600", ..NAME };
const NUMBER: Style = Style { weight: "500", ..NAME };
const CAPTION: Style = Style { shadows: &CAPTION_SHADOW, ..NAME };

const SPEAKER: &str = "M4 9.5h3.5L12 6v12l-4.5-3.5H4zM15.5 9a4 4 0 0 1 0 6M18 6.5a8 8 0 0 1 0 11";
const PICTURE: &str = "M3.5 5.5h17v11h-17zM8 20h8M12 16.5V20";
const MOON: &str = "M20 14.5A8.5 8.5 0 1 1 9.5 4a6.8 6.8 0 0 0 10.5 10.5z";
const TIMER: &str = "M12 8v4.5l3 1.8M12 4.5a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM9.5 2.5h5";
const GEAR: &str = "M19.14 12.94c.04-.3.06-.61.06-.94 0-.32-.02-.64-.07-.94l2.03-1.58c.18-.14.23-.41.12-.61l-1.92-3.32c-.12-.22-.37-.29-.59-.22l-2.39.96c-.5-.38-1.03-.7-1.62-.94l-.36-2.54c-.04-.24-.24-.41-.48-.41h-3.84c-.24 0-.43.17-.47.41l-.36 2.54c-.59.24-1.13.57-1.62.94l-2.39-.96c-.22-.08-.47 0-.59.22L2.74 8.87c-.12.21-.08.47.12.61l2.03 1.58c-.05.3-.09.63-.09.94s.02.64.07.94l-2.03 1.58c-.18.14-.23.41-.12.61l1.92 3.32c.12.22.37.29.59.22l2.39-.96c.5.38 1.03.7 1.62.94l.36 2.54c.05.24.24.41.48.41h3.84c.24 0 .44-.17.47-.41l.36-2.54c.59-.24 1.13-.56 1.62-.94l2.39.96c.22.08.47 0 .59-.22l1.92-3.32c.12-.22.07-.47-.12-.61l-2.01-1.58zM12 15.6c-1.98 0-3.6-1.62-3.6-3.6s1.62-3.6 3.6-3.6 3.6 1.62 3.6 3.6-1.62 3.6-3.6 3.6z";
const IMAGE: &str = "M3.5 5h17v14h-17zM3.5 15.5l5-5 4 4 3-3 5 5M15.5 9.3a.8.8 0 1 0 0-.1";
const POWER: &str = "M12 3.5v8M7 6.5a7.5 7.5 0 1 0 10 0";
const RESTART: &str = "M19 12a7 7 0 1 1-2.2-5.1M19 4.5V8h-3.5";
const SUN: &str = "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4";
const INPUT_GLYPH_SIZE: i32 = 54;
const STAND_IN_ICON: &str = "hdmigeneric.png";

static BACKLIGHT_WAITING: Mutex<Option<(u64, i32, tvcontrols::PictureEdit)>> = Mutex::new(None);
static BACKLIGHT_TURN: AtomicU64 = AtomicU64::new(0);

fn toast_later(text: &'static str) {
    crate::post(move |app| {
        app.home.toast(text, true, crate::ticks());
        app.redraw = true;
    });
}

fn backlight_soon(level: i32) {
    let Some(edit) = tvcontrols::edit_backlight(level) else { return };
    let turn = BACKLIGHT_TURN.fetch_add(1, Ordering::SeqCst) + 1;
    if let Ok(mut waiting) = BACKLIGHT_WAITING.lock() {
        *waiting = Some((turn, level, edit));
    }
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(BACKLIGHT_DELAY_MS));
        send_waiting_backlight(Some(turn));
    });
}

fn send_waiting_backlight(only: Option<u64>) {
    let level = BACKLIGHT_WAITING.lock().ok().and_then(|mut waiting| {
        let taken = match *waiting {
            Some((turn, level, edit)) if only.is_none_or(|o| o == turn) => Some((level, edit)),
            _ => None,
        };
        if taken.is_some() {
            *waiting = None;
        }
        taken
    });
    if let Some((level, edit)) = level {
        tvcontrols::set_backlight(edit, level, |done| {
            if done.is_err() {
                toast_later("Couldn't change the backlight");
            }
        });
    }
}

fn cell_at(grid: Grid, row: usize, x: usize) -> (Cell, usize) {
    let mut start = 0;
    for &(cell, span) in grid[row] {
        if x < start + span {
            return (cell, start);
        }
        start += span;
    }
    let (last, span) = grid[row][grid[row].len() - 1];
    (last, COLUMNS - span)
}

fn start_of(grid: Grid, row: usize, i: usize) -> usize {
    grid[row][..i].iter().map(|c| c.1).sum()
}

fn cell_box(grid: Grid, cell: Cell) -> (f32, f32, f32, f32) {
    for (row, cells) in grid.iter().enumerate() {
        if let Some(i) = cells.iter().position(|c| c.0 == cell) {
            let span = cells[i].1 as f32;
            return (start_of(grid, row, i) as f32 * (UNIT + GAP), row as f32 * (UNIT + GAP), span * UNIT + (span - 1.0) * GAP, UNIT);
        }
    }
    (0.0, 0.0, UNIT, UNIT)
}

fn cell_index(grid: Grid, cell: Cell) -> usize {
    grid.iter().flat_map(|cells| cells.iter()).position(|c| c.0 == cell).unwrap_or(0)
}

// Focus scales the whole silhouette uniformly. Keep the existing horizontal
// growth budget for bars, rather than letting wide controls dominate the motion.
fn focused_extent(w: f32, h: f32, lift: f32, shape: PressShape) -> (f32, f32) {
    let scale = match shape {
        PressShape::Bar if w > 0.0 && h > 0.0 => 1.0 + (lift - 1.0) * h.min(w) / h.max(w),
        PressShape::Bar => 1.0,
        PressShape::Circle => lift,
    };
    (w * scale, h * scale)
}

// Keep the circle and two-column control budgets; limit the extra
// pixel growth for the wider Backlight control.
fn control_focus_lift(w: f32, h: f32, focus: f32) -> f32 {
    if w <= h || h <= 0.0 {
        return 1.0 + (FOCUS_LIFT - 1.0) * focus;
    }
    let t = ((w / h - 2.2) / 1.2).clamp(0.0, 1.0);
    let budget = 4.0 / 3.0 + (1.0 / 3.0) * t * t * (3.0 - 2.0 * t);
    1.0 + (FOCUS_LIFT - 1.0) * focus * budget
}

// Use the same focus factor and centre for the glass and all its contents.
fn focused_content_scale(base: f32, plate_width: f32, focused_width: f32) -> f32 {
    base * if plate_width > 0.0 { focused_width / plate_width } else { 1.0 }
}

fn stacked_label_baselines(cy: f32, scale: f32, upper: [f32; 2], lower: [f32; 2]) -> [f32; 2] {
    let [name, value] = [-5.2, 21.2];
    // Actual ink bounds centre the block; the baseline distance and its
    // visible gap both scale in lockstep with the icon.
    let centre = (name + upper[0] + value + lower[1]) * 0.5;
    [cy + (name - centre) * scale, cy + (value - centre) * scale]
}

fn cell_label(cell: Cell) -> &'static str {
    match cell {
        Cell::Sound => "Sound",
        Cell::Picture => "Picture",
        Cell::Clock => "Clock",
        Cell::Sleep => "Sleep",
        Cell::Art => "Screensaver",
        Cell::ScreenOff => "Screen off",
        Cell::Settings => "Quick Settings",
        Cell::Backlight => "Backlight",
        Cell::Input => "Inputs",
        Cell::Restart => "Restart",
    }
}

fn circle_glyph(cell: Cell) -> &'static str {
    match cell {
        Cell::Settings => GEAR,
        Cell::Art => IMAGE,
        Cell::ScreenOff => POWER,
        Cell::Restart => RESTART,
        _ => INPUT_GLYPH,
    }
}

fn list_glyph(cell: Cell) -> &'static str {
    match cell {
        Cell::Sound => SPEAKER,
        Cell::Picture => PICTURE,
        Cell::Sleep => MOON,
        _ => TIMER,
    }
}

fn clock_label(format: &str) -> &'static str {
    match format {
        "12h" => "12-hour",
        "24h" => "24-hour",
        _ => "Auto",
    }
}

fn options(cell: Cell) -> Vec<(String, String)> {
    match cell {
        Cell::Sound => ["tv_speaker", "external_arc", "external_optical", "bt_soundbar"].iter()
            .map(|output| (output.to_string(), tvcontrols::sound_output_label(output).into())).collect(),
        Cell::Picture => PICTURE_MODES.iter().map(|m| (m.to_string(), tvcontrols::picture_label(m).to_string())).collect(),
        Cell::Sleep => SLEEP_CHOICES.iter().map(|m| (m.to_string(), tvcontrols::sleep_label(m))).collect(),
        _ => ["auto", "12h", "24h"].iter().map(|f| (f.to_string(), clock_label(f).to_string())).collect(),
    }
}

// Only the tile separates the video format from the mode; options keep the
// canonical name and value from the TV. HDR Effect has no format prefix.
fn picture_tile_parts(mode: &str) -> (&str, Option<&'static str>) {
    let full = tvcontrols::picture_label(mode);
    if let Some(name) = full.strip_prefix("Dolby Vision ") {
        (name, Some("DV"))
    } else if let Some(name) = full.strip_prefix("HDR ").filter(|_| mode != "hdrEffect") {
        (name, Some("HDR"))
    } else {
        (full, None)
    }
}

fn tile_label_candidate(label: &str, fits: impl FnOnce(&str) -> bool) -> &str {
    let short = match label {
        "Game Optimizer" => "Game",
        "Expert (bright room)" => "Expert 1",
        "Expert (dark room)" => "Expert 2",
        "Personalized" => "Personal",
        "FILMMAKER" => "Filmmaker",
        "HDR Effect" => "HDR FX",
        _ => return label,
    };
    if fits(label) { label } else { short }
}

fn tile_mark_positions(mark_box: f32, signal_tag: bool) -> (f32, f32) {
    if !signal_tag { return (0.0, 0.0) }
    let tag_height = SIGNAL_TAG.px as f32;
    // Center the icon and tag as one vertical stack, not the icon alone.
    let icon_centre = -(SIGNAL_TAG_GAP + tag_height) / 2.0;
    let tag_baseline = icon_centre + mark_box / 2.0 + SIGNAL_TAG_GAP + tag_height * 0.8;
    (icon_centre, tag_baseline)
}

fn tile_label_budget(row_width: f32, mark_box: f32) -> f32 {
    row_width - ROW_LEFT_INSET - mark_box - ROW_MARK_GAP - TILE_LABEL_RIGHT_INSET
}

fn option_y(at: usize, scale: f32) -> f32 {
    (at as f32 * (OPT_H + OPT_GAP) + OPT_H / 2.0) * scale
}

type PictureRequest = Arc<Mutex<Option<Result<PictureChoices, String>>>>;
type SoundRequest = Arc<Mutex<Option<Result<SoundOutputChoices, String>>>>;

enum Mark {
    Glyph(&'static str, i32),
    Picture(Tex),
}

struct Row<'a> {
    width: f32,
    mark: Mark,
    mark_box: f32,
    name: &'a str,
    sub: Option<String>,
    signal_tag: Option<&'static str>,
    ink: [f32; 3],
}

struct Menu {
    cell: Cell,
    options: Vec<(String, String)>,
    picture_signal: Option<PictureSignal>,
    option_scale: f32,
    width: f32,
    input_icons: Vec<String>,
    index: usize,
    chosen: usize,
    beads: Vec<Bead>,
    arrive: Vec<Spring>,
    tile: [Spring; 4],
    home: [f32; 4],
    ink: Spring,
    tile_ink: Spring,
    recede: Vec<Spring>,
    return_focus: Option<Anim>,
    landing: Option<MenuLanding>,
    ends_at: Option<u32>,
}

struct MenuLanding {
    start: u32,
    size: [Spring; 2],
}

impl MenuLanding {
    fn started(&self, now: u32) -> bool { now.wrapping_sub(self.start) as i32 >= 0 }

    fn at(&self, now: u32) -> Option<[f32; 2]> {
        self.started(now).then(|| self.size.map(|s| {
            if s.busy(now) { s.at(now) } else { s.target() }
        }))
    }
}

impl Menu {
    fn lift_and_focus(&self, index: usize, now: u32) -> (f32, f32) {
        let f = self.beads[index].lift.at(now);
        if index != self.chosen {
            return (1.0 + (OPTION_LIFT - 1.0) * f, f);
        }
        let tile = self.tile_ink.at(now).clamp(0.0, 1.0);
        let focus = if self.landing.as_ref().is_some_and(|landing| landing.started(now)) {
            self.return_focus.as_ref().map_or(f, |focus| focus.at(now))
        } else { f };
        let lift = OPTION_LIFT + (FOCUS_LIFT - OPTION_LIFT) * tile;
        (1.0 + (lift - 1.0) * focus, focus)
    }

    fn row_extent(&self, index: usize, hw: f32, hh: f32, place: &Place, lift: f32, now: u32) -> (f32, f32) {
        if index == self.chosen {
            if let Some([w, h]) = self.landing.as_ref().and_then(|landing| landing.at(now)) {
                return (w * place.sx, h * place.sy);
            }
        }
        focused_extent(2.0 * hw * place.sx, 2.0 * hh * place.sy, lift, PressShape::Bar)
    }
}

#[derive(Clone, Copy)]
struct Place {
    ox: f32,
    oy: f32,
    sx: f32,
    sy: f32,
}

impl Place {
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (self.ox + (x - self.ox) * self.sx, self.oy + (y - self.oy) * self.sy)
    }

    fn ink(&self) -> f32 {
        (self.sx * self.sy).sqrt()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PointerTarget {
    Cell(usize, usize),
    Menu(usize),
    Input(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum HandoffTarget {
    Screensaver,
    QuickSettings,
    ScreenOff,
    Restart,
    ShowInputs,
    Input { index: usize, app_id: String },
}

type Caption = (Cell, &'static str);

struct CaptionFade {
    current: Option<Caption>,
    opacity: Anim,
}

impl CaptionFade {
    fn new() -> Self {
        Self { current: None, opacity: Anim::still(0.0) }
    }

    fn sample(&mut self, target: Option<Caption>, ms: f32, now: u32) -> Option<(&'static str, f32)> {
        if self.current.map(|(cell, _)| cell) == target.map(|(cell, _)| cell) {
            self.current = target;
            // Restore opacity if focus returns before the outgoing caption is gone.
            if target.is_some() {
                self.opacity.go(1.0, ms * 0.7, &EASE, now);
            }
        } else if self.opacity.at(now) <= 0.0 {
            self.current = target;
            if target.is_some() {
                self.opacity.go(1.0, ms * 0.7, &EASE, now);
            }
        } else {
            // Captions share one baseline. Fade out before drawing a different word.
            self.opacity.go(0.0, ms * 0.5, &EASE, now);
        }
        self.visible(now)
    }

    fn visible(&self, now: u32) -> Option<(&'static str, f32)> {
        self.current.map(|(_, text)| (text, self.opacity.at(now).clamp(0.0, 1.0)))
    }
}

#[derive(Default)]
struct QuickBackdrop {
    opening_alpha: f32,
    fade_out: Option<Anim>,
    drew_clear: bool,
}

impl QuickBackdrop {
    fn reveal(&mut self, growth: f32) -> f32 {
        // Let the glass spring settle without pulsing the dark backdrop.
        self.opening_alpha = self.opening_alpha.max(growth);
        self.opening_alpha
    }

    fn close(&mut self, growth: f32, panel_close_ms: f32, now: u32) {
        // Start at the same gated opacity as an opening frame at this instant,
        // then keep the existing close fade independent of the pinch spring.
        let mut fade = Anim::still(self.reveal(growth));
        let ms = (panel_close_ms * 0.55 + 120.0).min(crate::side_apps::CLOSE_AFTER_MS as f32 - 32.0);
        fade.go(0.0, ms, &EASE, now);
        self.fade_out = Some(fade);
        self.drew_clear = false;
    }

    fn sample_for_frame(&mut self, growth: f32, now: u32) -> f32 {
        if let Some(fade) = self.fade_out {
            let alpha = fade.at(now).clamp(0.0, 1.0);
            self.drew_clear = alpha == 0.0;
            alpha
        } else {
            self.reveal(growth)
        }
    }
}

pub struct ControlCenter {
    focus_caption: CaptionFade,
    quick_backdrop: Option<QuickBackdrop>,
    pointer_hits: crate::pointer::Hits<PointerTarget>,
    pointer_outside: bool,
    pointer_seen: bool,
    pointer_bounds: crate::pointer::Bounds,
    sound_output_check_at: Option<u32>,
    controls_generation: Option<u64>,
    open_pending: Option<(u32, f32)>,
    picture_request: Option<PictureRequest>,
    sound_request: Option<SoundRequest>,
    kind: Kind,
    grid: Grid,
    corner: (f32, f32),
    restart_asked: bool,
    clock_format: String,
    row: usize,
    x: usize,
    menu: Option<Menu>,
    beads: Vec<Bead>,
    reduce_button_motion: bool,
    physical_press: crate::anim::ButtonPress<(u8, usize)>,
    origin: (f32, f32),
    open_x: Spring,
    open_y: Spring,
    shown: Spring,
    input_ink: Spring,
    rows_in: Vec<Spring>,
    look: Look,
    bottom_down: Option<u32>,
    inputs: Arc<Mutex<Option<Vec<Input>>>>,
    input_request: bool,
    input_index: usize,
    input_beads: Vec<Bead>,
    drawn_at_rest: bool,
    closing: bool,
    closing_content: Option<f32>,
}

impl Drop for ControlCenter {
    fn drop(&mut self) {
        if let Some(generation) = self.controls_generation {
            tvcontrols::stop_watching_picture(generation);
        }
        send_waiting_backlight(None);
    }
}

impl ControlCenter {
    pub(crate) fn submenu_uses_current_home(&self) -> bool {
        // Keep using the same glass while the selected row morphs back into
        // its tile. Pending reads can open a menu from inside draw().
        self.menu.is_some() || self.picture_request.is_some() || self.sound_request.is_some() || self.input_request
    }

    pub(crate) fn is_controls(&self) -> bool {
        matches!(self.kind, Kind::Controls)
    }

    pub fn new(kind: Kind, clock_format: &str, look: &Look, wait: f32, origin_x: f32, now: u32) -> ControlCenter {
        let mut panel = ControlCenter::fresh(kind, clock_format, look);
        panel.origin = (origin_x, crate::home::CC_LANDING_Y);
        match &panel.kind {
            Kind::Controls if cfg!(feature = "webos") => {
                panel.controls_generation = tvcontrols::open();
                panel.open_pending = Some((now.wrapping_add(CONTROL_READ_WAIT_MS), wait));
                panel.shown.set(0.0);
            }
            Kind::Controls => panel.pour(wait, now),
            Kind::Inputs(ids) => {
                let (ids, shown) = (ids.clone(), panel.inputs.clone());
                panel.pour(wait, now);
                Self::read_inputs(ids, shown);
            }
        }
        panel
    }

    fn fresh(kind: Kind, clock_format: &str, look: &Look) -> ControlCenter {
        let cells = GRID.iter().map(|r| r.len()).sum::<usize>().max(QUICK_GRID.iter().map(|r| r.len()).sum());
        let mut beads = vec![Bead::still(0.0); cells];
        beads[0] = Bead::still(1.0);
        let shown = match &kind {
            Kind::Inputs(ids) => inputs::last_read().map(|all| inputs::chosen(&all, ids)),
            Kind::Controls => None,
        };
        ControlCenter {
            focus_caption: CaptionFade::new(),
            quick_backdrop: None,
            pointer_hits: crate::pointer::Hits::new(),
            pointer_outside: false,
            pointer_seen: false,
            pointer_bounds: crate::pointer::Bounds::default(),
            sound_output_check_at: None,
            controls_generation: None,
            open_pending: None,
            picture_request: None,
            sound_request: None,
            kind,
            grid: GRID,
            corner: (RIGHT_EDGE, PANEL_TOP),
            restart_asked: false,
            clock_format: clock_format.to_string(),
            row: 0,
            x: 0,
            menu: None,
            beads,
            reduce_button_motion: false,
            physical_press: Default::default(),
            origin: (pill_left(CONTROLS_BUTTON) + BUTTON / 2.0, crate::home::CC_LANDING_Y),
            open_x: Spring::still(1.0),
            open_y: Spring::still(1.0),
            shown: Spring::still(1.0),
            input_ink: Spring::still(1.0),
            rows_in: vec![Spring::still(1.0); MAX_ROWS],
            look: look.clone(),
            bottom_down: None,
            inputs: Arc::new(Mutex::new(shown)),
            input_request: false,
            input_index: 0,
            input_beads: Vec::new(),
            drawn_at_rest: false,
            closing: false,
            closing_content: None,
        }
    }

    fn read_inputs(ids: Vec<String>, shown: Arc<Mutex<Option<Vec<Input>>>>) {
        inputs::read(move |read| {
            match read {
                Ok(all) => {
                    if let Ok(mut current) = shown.lock() {
                        *current = Some(inputs::chosen(&all, &ids));
                    }
                }
                Err(_) => {
                    if let Ok(mut current) = shown.lock() {
                        current.get_or_insert_with(Vec::new);
                    }
                    toast_later("Could not read the inputs");
                }
            }
            crate::wake();
        });
    }

    pub(crate) fn showing_inputs(&self) -> bool {
        matches!(self.kind, Kind::Inputs(_))
    }

    pub(crate) fn show_input_submenu(&mut self, ids: Vec<String>, now: u32) {
        self.input_request = true;
        self.bottom_down = None;
        self.pointer_outside = false;
        self.pointer_seen = false;
        self.pointer_hits.clear();
        self.physical_press.clear();
        self.focus_caption = CaptionFade::new();
        self.drawn_at_rest = false;
        // Let the same fresh TV inventory drive the entire morph, rather than
        // resizing the animated list when a more recent inventory arrives.
        self.inputs = Arc::new(Mutex::new(None));
        let shown = self.inputs.clone();
        inputs::read(move |result| {
            let all = result.unwrap_or_else(|_| {
                toast_later("Could not read the inputs");
                inputs::last_read().unwrap_or_default()
            });
            if let Ok(mut current) = shown.lock() {
                *current = Some(inputs::chosen(&all, &ids));
            }
            crate::wake();
        });
        self.reveal_input_menu(now);
    }

    fn reveal_input_menu(&mut self, now: u32) {
        if !self.input_request || self.closing { return; }
        let Some(inputs) = self.inputs.lock().ok().and_then(|l| l.clone()) else { return; };
        self.input_request = false;
        let mut list: Vec<_> = inputs.iter().map(|input| (input.app_id.clone(), input.label.clone())).collect();
        if list.is_empty() {
            list.push((String::new(), "No inputs selected · Settings > Sources".into()));
        }
        self.show_menu(Cell::Input, list, "", None, now);
        if let Some(menu) = self.menu.as_mut() {
            menu.input_icons = inputs.into_iter().map(|input| input.icon).collect();
        }
    }

    // A hardware Input press already read the list to decide whether to
    // launch directly. Use that exact snapshot; don't start a second read.
    pub(crate) fn inputs_ready(look: &Look, list: Vec<Input>, quick: bool, now: u32) -> Self {
        let mut panel = Self::fresh(Kind::Inputs(Vec::new()), "auto", look);
        panel.inputs = Arc::new(Mutex::new(Some(list)));
        if quick {
            panel.corner = (QUICK_RIGHT_EDGE, QUICK_TOP);
            panel.origin = (DESIGN_W - QUICK_RIGHT_EDGE - BUTTON / 2.0, QUICK_TOP);
            panel.quick_backdrop = Some(QuickBackdrop::default());
        }
        panel.pour(0.0, now);
        panel
    }

    pub fn quick(look: &Look, now: u32) -> ControlCenter {
        let mut panel = ControlCenter::new(Kind::Controls, "auto", look, 0.0, DESIGN_W - QUICK_RIGHT_EDGE - BUTTON / 2.0, now);
        panel.grid = QUICK_GRID;
        if panel.open_pending.is_none() {
            panel.quick_backdrop = Some(QuickBackdrop::default());
        }
        panel.corner = (QUICK_RIGHT_EDGE, QUICK_TOP);
        panel.origin = (DESIGN_W - QUICK_RIGHT_EDGE - BUTTON / 2.0, QUICK_TOP);
        panel
    }

    pub(crate) fn open_wait_ms(&mut self, now: u32) -> Option<u32> {
        let (deadline, wait) = self.open_pending?;
        let left = deadline.wrapping_sub(now) as i32;
        let quick = self.grid == QUICK_GRID;
        let values = tvcontrols::values();
        if left > 0 && !values.ready(!quick) {
            return Some(left as u32);
        }
        self.initial_control_focus(&values);
        self.open_pending = None;
        self.drawn_at_rest = false;
        self.pour(wait, now);
        if quick {
            self.quick_backdrop = Some(QuickBackdrop::default());
        }
        self.sound_output_check_at = Some(now.wrapping_add(SOUND_OUTPUT_CHECK_MS));
        if let Some(generation) = self.controls_generation {
            tvcontrols::watch_picture(generation);
        }
        None
    }

    fn pour(&mut self, wait: f32, now: u32) {
        let l = &self.look;
        for s in [&mut self.open_x, &mut self.open_y, &mut self.shown] {
            s.set(0.0);
        }
        self.open_x.to_after(wait, 1.0, l.cc_open_ms, l.cc_open_bounce, now);
        self.open_y.to_after(wait + l.cc_squash_ms, 1.0, l.cc_open_ms, l.cc_open_bounce, now);
        self.shown.to_after(wait, 1.0, 140.0, 0.0, now);
        if self.showing_inputs() {
            self.input_ink.set(0.0);
            self.input_ink.to_after(wait + l.cc_ink_wait_ms, 1.0, 220.0, 0.0, now);
        }
        for (r, s) in self.rows_in.iter_mut().enumerate() {
            s.set(0.0);
            s.to_after(wait + r as f32 * l.cc_row_stagger_ms, 1.0, l.cc_open_ms, l.cc_open_bounce, now);
        }
    }

    pub(crate) fn sound_output_wait_ms(&mut self, now: u32) -> Option<u32> {
        if self.closing {
            return None;
        }
        let due = self.sound_output_check_at?;
        let left = due.wrapping_sub(now) as i32;
        if left > 0 {
            return Some(left as u32);
        }
        tvcontrols::read_sound_output();
        // Keep an in-panel fallback for firmware that does not send a
        // picture notification when the incoming HDR signal changes.
        tvcontrols::refresh_visible_picture();
        self.sound_output_check_at = Some(now.wrapping_add(SOUND_OUTPUT_CHECK_MS));
        Some(SOUND_OUTPUT_CHECK_MS)
    }

    fn cell_enabled(cell: Cell, values: &Controls) -> bool {
        cell != Cell::Sound || values.sound_output.is_some()
    }

    fn value_ready(cell: Cell, values: &Controls) -> bool {
        match cell {
            Cell::Picture => values.picture.is_some(),
            Cell::Sound => values.sound_output.is_some(),
            Cell::Backlight => values.backlight.is_some(),
            Cell::Sleep => values.sleep.is_some(),
            _ => true, // Clock is local; the remaining buttons are actions.
        }
    }

    pub(crate) fn allows_home_shortcuts_at(&self, x: f32, y: f32) -> bool {
        // The visible panel owns its full footprint, including gaps and
        // temporarily disabled rows. Uncovered Home icons remain usable.
        self.is_controls() && !self.closing && !self.pointer_bounds.contains(x, y)
    }

    pub(crate) fn backdrop_at(&self, x: f32, y: f32) -> bool {
        !self.closing && self.pointer_bounds.is_outside(x, y)
    }

    pub(crate) fn pointer_hit(&self, x: f32, y: f32) -> Option<PointerTarget> {
        if self.closing {
            return None;
        }
        let at = self.pointer_hits.at(x, y)?;
        match at {
            PointerTarget::Cell(row, col) if !self.input_request && self.menu.is_none() && Self::cell_enabled(cell_at(self.grid, row, col).0, &tvcontrols::values()) => Some(at),
            PointerTarget::Menu(_) if self.menu.as_ref().is_some_and(|m| m.ends_at.is_none() && Self::cell_enabled(m.cell, &tvcontrols::values())) => Some(at),
            PointerTarget::Input(_) => Some(at),
            _ => None,
        }
    }

    pub fn point(&mut self, x: f32, y: f32, now: u32) -> bool {
        if self.closing {
            return false;
        }
        let before = self.focused_bead();
        let was_outside = self.pointer_outside;
        self.pointer_seen = true;
        let Some(target) = self.pointer_hit(x, y) else { return self.pointer_outside(now) };
        self.pointer_outside = false;
        match target {
            PointerTarget::Cell(row, col) => {
                if self.row != row || cell_at(self.grid, row, self.x).1 != col {
                    self.go_to(row, col);
                }
            }
            PointerTarget::Menu(index) => {
                if let Some(menu) = self.menu.as_mut().filter(|m| m.ends_at.is_none()) {
                    menu.index = index;
                }
            }
            PointerTarget::Input(index) => {
                if self.input_index != index {
                    self.input_index = index;
                    self.bottom_down = None;
                }
            }
        }
        let moved = self.focused_bead() != before;
        if moved {
            self.picture_request = None;
            self.sound_request = None;
        }
        if moved || was_outside {
            self.lift_focused(before, now);
        }
        moved || was_outside
    }

    pub(crate) fn pointer_left(&mut self, now: u32) -> bool {
        self.pointer_seen && self.pointer_outside(now)
    }

    fn pointer_outside(&mut self, now: u32) -> bool {
        if self.closing || self.pointer_outside {
            return false;
        }
        self.pointer_outside = true;
        self.lift_focused(self.focused_bead(), now);
        true
    }

    pub fn key(&mut self, d: &Draw, key: Key, now: u32) -> Outcome {
        self.pointer_hits.clear();
        if self.look != d.look {
            self.look = d.look.clone();
        }
        self.react(key, now)
    }

    fn react(&mut self, key: Key, now: u32) -> Outcome {
        if self.open_pending.is_some() {
            return if key == Key::Back { Outcome::Close } else { Outcome::Stay };
        }
        self.settle(now);
        let before = self.focused_bead();
        self.pointer_seen = false;
        if std::mem::take(&mut self.pointer_outside) && key == Key::Ok {
            self.lift_focused(before, now);
            return Outcome::Stay;
        }
        let outcome = if self.showing_inputs() {
            self.inputs_key(key, now)
        } else {
            self.controls_key(key, now, &tvcontrols::values())
        };
        self.lift_focused(before, now);
        outcome
    }

    fn focused_bead(&self) -> (u8, usize) {
        if self.showing_inputs() { return (2, self.input_index); }
        match &self.menu {
            Some(menu) => (1, menu.index),
            None => (0, cell_index(self.grid, cell_at(self.grid, self.row, self.x).0)),
        }
    }

    // For actions whose panel disappears immediately, the caller can draw
    // the press first. Don't expose submenu choices or a stale pointer focus.
    pub(crate) fn focused_handoff_target(&self) -> Option<HandoffTarget> {
        if self.closing || self.open_pending.is_some() || self.pointer_outside
            || self.input_request || self.picture_request.is_some() || self.sound_request.is_some()
        {
            return None;
        }
        if let Some(menu) = &self.menu {
            if menu.cell != Cell::Input || menu.ends_at.is_some() { return None; }
            let (id, _) = menu.options.get(menu.index)?;
            return (!id.is_empty()).then(|| HandoffTarget::Input { index: menu.index, app_id: id.clone() });
        }
        if self.showing_inputs() {
            let inputs = self.inputs.lock().ok()?;
            let input = inputs.as_ref()?.get(self.input_index)?;
            return Some(HandoffTarget::Input { index: self.input_index, app_id: input.app_id.clone() });
        }
        match cell_at(self.grid, self.row, self.x).0 {
            Cell::Art => Some(HandoffTarget::Screensaver),
            Cell::Settings => Some(HandoffTarget::QuickSettings),
            Cell::ScreenOff => Some(HandoffTarget::ScreenOff),
            Cell::Restart if self.restart_asked => Some(HandoffTarget::Restart),
            Cell::Input => Some(HandoffTarget::ShowInputs),
            _ => None,
        }
    }

    pub(crate) fn begin_confirmation(&mut self, now: u32) {
        if self.reduce_button_motion || self.closing || self.open_pending.is_some() || self.pointer_outside { return; }
        self.physical_press.begin(self.focused_bead(), now);
    }

    pub(crate) fn release_confirmation(&mut self, now: u32) -> bool {
        self.physical_press.release(now)
    }

    pub(crate) fn holding_confirmation(&self) -> bool {
        self.physical_press.held(self.focused_bead())
    }

    fn physical_depth(&self, target: (u8, usize), now: u32) -> f32 {
        self.physical_press.sample_for(target, now) * self.look.row_press_depth
    }

    pub(crate) fn press_handoff_target(&mut self, target: &HandoffTarget, now: u32) -> bool {
        if self.reduce_button_motion || self.focused_handoff_target().as_ref() != Some(target) {
            return false;
        }
        match target {
            HandoffTarget::Screensaver => self.press_cell_feedback(Cell::Art, now),
            HandoffTarget::QuickSettings => self.press_cell_feedback(Cell::Settings, now),
            HandoffTarget::ScreenOff => self.press_cell_feedback(Cell::ScreenOff, now),
            HandoffTarget::Restart => self.press_cell_feedback(Cell::Restart, now),
            HandoffTarget::ShowInputs => self.press_cell_feedback(Cell::Input, now),
            HandoffTarget::Input { index, .. } => {
                if let Some(menu) = self.menu.as_mut().filter(|m| m.cell == Cell::Input) {
                    if let Some(bead) = menu.beads.get_mut(*index) {
                        if !self.physical_press.held((1, *index)) { Self::kick_feedback(bead, &self.look, now); }
                    }
                } else {
                    let count = self.input_count();
                    self.press_input_feedback(*index, count, now);
                }
            }
        }
        true
    }

    pub(crate) fn set_reduce_button_motion(&mut self, reduce: bool) {
        if reduce && !self.reduce_button_motion {
            self.physical_press.clear();
            // Don't touch the original card-to-menu or menu-pick springs.
            for cell in [Cell::Art, Cell::ScreenOff, Cell::Settings, Cell::Backlight, Cell::Input, Cell::Restart] {
                self.beads[cell_index(self.grid, cell)].press.set(0.0);
            }
            for bead in &mut self.input_beads {
                bead.press.set(0.0);
            }
        }
        self.reduce_button_motion = reduce;
    }

    fn kick_feedback(bead: &mut Bead, look: &Look, now: u32) {
        // A pre-armed press (or rapid D-pad repeats) shouldn't add a second
        // kick to a spring that's already compressing.
        if bead.press.speed(now) <= 0.0 {
            bead.press(look.row_press_depth, look, now);
        }
    }

    fn press_cell_feedback(&mut self, cell: Cell, now: u32) {
        if self.reduce_button_motion {
            return;
        }
        let at = cell_index(self.grid, cell);
        // Key/pointer-up will release the physical preview; don't add a second dip.
        if self.physical_press.held((0, at)) { return; }
        Self::kick_feedback(&mut self.beads[at], &self.look, now);
    }

    fn input_count(&self) -> usize {
        self.inputs.lock().ok().and_then(|l| l.as_ref().map(Vec::len)).unwrap_or(0)
    }

    fn sync_input_beads(&mut self, count: usize) {
        if self.input_beads.len() != count {
            self.input_beads = (0..count).map(|i| Bead::still(if !self.pointer_outside && i == self.input_index { 1.0 } else { 0.0 })).collect();
        }
    }

    fn press_input_feedback(&mut self, index: usize, count: usize, now: u32) {
        if self.reduce_button_motion {
            return;
        }
        if self.physical_press.held((2, index)) { return; }
        self.sync_input_beads(count);
        if let Some(bead) = self.input_beads.get_mut(index) {
            Self::kick_feedback(bead, &self.look, now);
        }
    }

    fn lift_focused(&mut self, before: (u8, usize), now: u32) {
        let (lift_ms, bounce) = (self.look.row_lift_ms, self.look.row_lift_bounce);
        let after = self.focused_bead();
        self.sync_input_beads(self.input_count());
        let visible = !self.pointer_outside;
        let beads: &mut Vec<Bead> = match after.0 {
            2 => &mut self.input_beads,
            1 => match self.menu.as_mut() {
                Some(menu) if menu.ends_at.is_none() => &mut menu.beads,
                _ => return,
            },
            _ => &mut self.beads,
        };
        for (i, bead) in beads.iter_mut().enumerate() {
            let want = if visible && i == after.1 { 1.0 } else { 0.0 };
            focus_row(&mut bead.lift, want, (lift_ms, bounce), now);
        }
        let _ = before;
    }

    fn settle(&mut self, now: u32) {
        if self.menu.as_ref().and_then(|m| m.ends_at).is_some_and(|end| (now.wrapping_sub(end) as i32) >= 0) {
            self.menu = None;
            if self.pointer_outside {
                self.lift_focused(self.focused_bead(), now);
            }
        }
    }

    fn double_down(&mut self, now: u32) -> Outcome {
        if self.bottom_down.is_some_and(|at| now.wrapping_sub(at) < DOUBLE_DOWN_MS) {
            self.bottom_down = None;
            return Outcome::CloseDown;
        }
        self.bottom_down = Some(now);
        Outcome::Stay
    }

    fn go_to(&mut self, row: usize, x: usize) {
        self.row = row;
        self.x = x;
        self.bottom_down = None;
        self.restart_asked = false;
    }

    fn enabled_column(&self, row: usize, x: usize, values: &Controls) -> Option<usize> {
        self.grid[row].iter()
            .scan(0, |start, &(cell, width)| {
                let left = *start;
                *start += width;
                Some((cell, left, *start - 1))
            })
            .filter(|&(cell, _, _)| Self::cell_enabled(cell, values))
            .map(|(_, left, right)| x.clamp(left, right))
            .min_by_key(|col| x.abs_diff(*col))
    }

    fn move_off_disabled(&mut self, values: &Controls) -> bool {
        if self.menu.is_some() || Self::cell_enabled(cell_at(self.grid, self.row, self.x).0, values) {
            return false;
        }
        if let Some(x) = self.enabled_column(self.row, self.x, values) {
            self.go_to(self.row, x);
            return true;
        }
        false
    }

    fn initial_control_focus(&mut self, values: &Controls) {
        if self.move_off_disabled(values) {
            let at = self.focused_bead().1;
            for (i, bead) in self.beads.iter_mut().enumerate() {
                bead.lift.set(if !self.pointer_outside && i == at { 1.0 } else { 0.0 });
            }
        }
    }

    fn controls_key(&mut self, key: Key, now: u32, values: &Controls) -> Outcome {
        if self.picture_request.is_some() || self.sound_request.is_some() {
            if key == Key::Ok {
                return Outcome::Stay;
            }
            self.picture_request = None;
            self.sound_request = None;
            if key == Key::Back {
                return Outcome::Stay;
            }
        }
        if self.input_request {
            if key == Key::Back || key == Key::Up { self.input_request = false; }
            return Outcome::Stay;
        }
        if self.menu.as_ref().is_some_and(|m| m.ends_at.is_some()) {
            return Outcome::Stay;
        }
        if let Some(menu) = self.menu.as_mut() {
            if menu.cell == Cell::Input {
                match key {
                    Key::Up if menu.index == 0 => return self.close_menu(false, now),
                    Key::Ok => {
                        let (id, _) = &menu.options[menu.index];
                        return if id.is_empty() { Outcome::Stay } else { Outcome::Open(id.clone()) };
                    }
                    _ => {}
                }
            }
            let count = menu.options.len();
            return match key {
                Key::Back => self.close_menu(false, now),
                Key::Ok => self.close_menu(true, now),
                Key::Up => {
                    menu.index = menu.index.saturating_sub(1);
                    Outcome::Stay
                }
                Key::Down => {
                    menu.index = (menu.index + 1).min(count - 1);
                    Outcome::Stay
                }
                _ => Outcome::Stay,
            };
        }
        // If Sound became unavailable since the last frame, OK from the old
        // tile must not activate the tile that is about to gain focus.
        if self.move_off_disabled(values) && key == Key::Ok {
            return Outcome::Stay;
        }
        let (cell, start) = cell_at(self.grid, self.row, self.x);
        match key {
            Key::Back => Outcome::Close,
            Key::Ok => self.press(cell, now),
            Key::Left | Key::Right if cell == Cell::Backlight => {
                let by = if key == Key::Left { -BACKLIGHT_STEP } else { BACKLIGHT_STEP };
                let Some(backlight) = tvcontrols::values().backlight else { return Outcome::Stay };
                let level = (backlight + by).clamp(0, 100);
                if level != backlight {
                    self.press_cell_feedback(cell, now);
                }
                backlight_soon(level);
                Outcome::Stay
            }
            Key::Left | Key::Right => {
                let cells = self.grid[self.row];
                let i = cells.iter().position(|c| c.0 == cell).unwrap_or(0);
                let enabled = |j: &usize| Self::cell_enabled(cells[*j].0, values);
                let j = if key == Key::Left {
                    (0..i).rev().find(enabled)
                } else {
                    (i + 1..cells.len()).find(enabled)
                };
                if let Some(j) = j {
                    self.go_to(self.row, start_of(self.grid, self.row, j));
                }
                Outcome::Stay
            }
            Key::Up if self.row == 0 => Outcome::Close,
            Key::Down if self.row == self.grid.len() - 1 && self.grid == GRID => self.double_down(now),
            Key::Down if self.row == self.grid.len() - 1 => Outcome::Stay,
            Key::Up | Key::Down => {
                let row = if key == Key::Up { self.row - 1 } else { self.row + 1 };
                if let Some(x) = self.enabled_column(row, start, values) {
                    self.go_to(row, x);
                }
                Outcome::Stay
            }
            Key::Digit(_) => Outcome::Stay,
        }
    }

    fn press(&mut self, cell: Cell, now: u32) -> Outcome {
        if cell == Cell::Picture && cfg!(feature = "webos") {
            self.request_picture_menu();
            return Outcome::Stay;
        }
        let values = tvcontrols::values();
        if !Self::value_ready(cell, &values) {
            return Outcome::Stay;
        }
        if cell == Cell::Sound && cfg!(feature = "webos") {
            self.request_sound_menu();
            return Outcome::Stay;
        }
        if matches!(cell, Cell::Input | Cell::Art | Cell::Settings | Cell::ScreenOff | Cell::Restart) {
            self.press_cell_feedback(cell, now);
        }
        match cell {
            Cell::Input => Outcome::ShowInputs,
            Cell::Sound | Cell::Picture | Cell::Clock | Cell::Sleep => {
                self.open_menu(cell, now);
                Outcome::Stay
            }
            Cell::Art => Outcome::Action("art"),
            Cell::Settings => Outcome::Action("quick-settings"),
            Cell::ScreenOff => {
                tvcontrols::screen_off(|done| {
                    if done.is_err() {
                        toast_later("Couldn't turn the screen off (it needs the Homebrew Channel)");
                    }
                });
                Outcome::Close
            }
            Cell::Backlight => Outcome::Stay,
            Cell::Restart if !self.restart_asked => {
                self.restart_asked = true;
                Outcome::Stay
            }
            Cell::Restart => {
                crate::root::reboot(|done| {
                    if done.is_err() {
                        toast_later("Couldn't restart the TV (it needs the Homebrew Channel)");
                    }
                });
                Outcome::Close
            }
        }
    }

    fn chosen(&self, cell: Cell, values: &Controls) -> String {
        match cell {
            Cell::Sound => values.sound_output.as_deref().map_or("", tvcontrols::sound_output_menu_key).into(),
            Cell::Picture => values.picture.clone().unwrap_or_default(),
            Cell::Sleep => values.sleep.clone().unwrap_or_default(),
            _ => self.clock_format.clone(),
        }
    }

    fn request_sound_menu(&mut self) {
        if self.sound_request.is_some() {
            return;
        }
        let result = Arc::new(Mutex::new(None));
        self.sound_request = Some(Arc::clone(&result));
        root::sound_output_choices(move |reply| {
            if let Ok(mut result) = result.lock() {
                *result = Some(reply);
            }
            crate::wake();
        });
    }

    fn reveal_sound_menu(&mut self, now: u32) {
        let result = self.sound_request.as_ref().and_then(|slot| slot.lock().ok().and_then(|mut reply| reply.take()));
        let Some(result) = result else { return };
        self.sound_request = None;
        if self.closing || self.menu.is_some() || cell_at(self.grid, self.row, self.x).0 != Cell::Sound
            || tvcontrols::values().sound_output.is_none() {
            return;
        }
        match result {
            Ok(choices) => {
                let list = choices.outputs.into_iter().map(|output| {
                    let label = tvcontrols::sound_output_label(&output).to_string();
                    (output, label)
                }).collect();
                tvcontrols::patch(|c| c.sound_output = Some(choices.current.clone()));
                self.show_menu(Cell::Sound, list, tvcontrols::sound_output_menu_key(&choices.current), None, now);
            }
            Err(why) => crate::toast(why, true),
        }
    }

    fn request_picture_menu(&mut self) {
        if self.picture_request.is_some() {
            return;
        }
        let result = Arc::new(Mutex::new(None));
        self.picture_request = Some(Arc::clone(&result));
        root::picture_choices(move |reply| {
            if let Ok(mut result) = result.lock() {
                *result = Some(reply);
            }
            crate::wake();
        });
    }

    fn reveal_picture_menu(&mut self, now: u32) {
        let result = self.picture_request.as_ref().and_then(|slot| slot.lock().ok().and_then(|mut reply| reply.take()));
        let Some(result) = result else { return };
        self.picture_request = None;
        if self.closing || self.menu.is_some() || cell_at(self.grid, self.row, self.x).0 != Cell::Picture {
            return;
        }
        match result {
            Ok(choices) => self.open_picture_menu(choices, now),
            Err(why) => crate::toast(why, true),
        }
    }

    fn open_picture_menu(&mut self, choices: PictureChoices, now: u32) {
        let list = choices.modes.into_iter().map(|mode| {
            let label = tvcontrols::picture_label(&mode).to_string();
            (mode, label)
        }).collect();
        tvcontrols::patch(|c| c.picture = Some(choices.current.clone()));
        self.show_menu(Cell::Picture, list, &choices.current, Some(choices.signal), now);
    }

    fn open_menu(&mut self, cell: Cell, now: u32) {
        let current = self.chosen(cell, &tvcontrols::values());
        self.show_menu(cell, options(cell), &current, None, now);
    }

    fn show_menu(&mut self, cell: Cell, list: Vec<(String, String)>, chosen_value: &str, picture_signal: Option<PictureSignal>, now: u32) {
        let l = self.look.clone();
        let n = list.len();
        if n == 0 {
            return;
        }
        let width = if cell == Cell::Input { INPUTS_W } else { CONTROLS_W };
        let option_scale = if picture_signal.is_some() || matches!(cell, Cell::Sound | Cell::Input) {
            // A TV may expose more modes than the old fixed list. Keep all
            // offered rows (and their hit areas) inside the panel.
            let available = DESIGN_H - self.corner.1 - 28.0;
            (available / (n as f32 * (OPT_H + OPT_GAP) * FOCUS_LIFT)).min(1.0)
        } else { 1.0 };
        let chosen = list.iter().position(|o| o.0 == chosen_value).unwrap_or(0);
        let (x, y, w, h) = cell_box(self.grid, cell);
        let home = [x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0];
        let mut tile = home.map(Spring::still);
        let at = cell_index(self.grid, cell);
        if cell != Cell::Input { self.beads[at].press(l.row_press_depth, &l, now); }
        let mut tile_ink = Spring::still(1.0);
        tile_ink.to(0.0, 120.0, 0.0, now);
        let cells: Vec<(usize, f32)> = self.grid.iter().flat_map(|r| r.iter().map(|c| c.0)).map(|c| {
            let (cx, cy, cw, ch) = cell_box(self.grid, c);
            (cell_index(self.grid, c), ((cx + cw / 2.0 - home[0]).powi(2) + (cy + ch / 2.0 - home[1]).powi(2)).sqrt())
        }).collect();
        let mut recede = vec![Spring::still(0.0); self.beads.len()];
        let mut near = cells.clone();
        near.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (rank, (i, _)) in near.iter().enumerate() {
            if *i != at {
                recede[*i].to_after(rank as f32 * 18.0, 1.0, 260.0, 0.0, now);
            }
        }
        let far = chosen.max(n - 1 - chosen).max(1) as f32;
        let list_ms = l.cc_menu_ms * (n as f32 / 4.0).sqrt();
        let target = [CONTROLS_W - width / 2.0, option_y(chosen, option_scale), width / 2.0, OPT_H * option_scale / 2.0];
        for (s, to) in tile.iter_mut().zip(target) {
            s.to_after(60.0, to, l.cc_menu_ms, l.cc_menu_bounce, now);
        }
        let mut arrive = vec![Spring::still(0.0); n];
        for (j, s) in arrive.iter_mut().enumerate() {
            if j == chosen {
                s.set(1.0);
                continue;
            }
            let apart = (j as f32 - chosen as f32).abs();
            s.to_after(60.0 + apart * l.cc_menu_stagger, 1.0, list_ms * (0.65 + 0.35 * apart / far), l.cc_menu_bounce, now);
        }
        let mut ink = Spring::still(0.0);
        ink.to_after(140.0 + l.cc_menu_stagger * 2.0, 1.0, 220.0, 0.0, now);
        let beads = (0..n).map(|i| Bead::still(if i == chosen { 1.0 } else { 0.0 })).collect();
        self.menu = Some(Menu { cell, options: list, picture_signal, option_scale, width, input_icons: Vec::new(), index: chosen, chosen, beads, arrive, tile, home, ink, tile_ink, recede, return_focus: None, landing: None, ends_at: None });
    }

    fn close_menu(&mut self, pick: bool, now: u32) -> Outcome {
        let Some(menu) = self.menu.as_ref().filter(|m| m.ends_at.is_none()) else { return Outcome::Stay };
        let (cell, index) = (menu.cell, menu.index);
        let selection = if pick { menu.options.get(index).map(|(value, _)| value.clone()) } else { None };
        let signal = menu.picture_signal.clone();
        let outcome = selection.map_or(Outcome::Stay, |value| self.apply(cell, &value, signal));
        let l = self.look.clone();
        let parent = cell_index(self.grid, cell);
        // The menu option and the tile that opened the menu have separate
        // focus. Return the morph to the still-focused parent from whichever
        // option held focus, without shrinking it at the hand-off.
        let parent_focus = if Self::cell_enabled(cell, &tvcontrols::values()) { 1.0 } else { 0.0 };
        self.beads[parent].lift.set(parent_focus);
        let physically_held = self.physical_press.held((1, index));
        let Some(menu) = self.menu.as_mut() else { return outcome };
        let wait = if pick {
            if !physically_held {
                menu.beads[index].press(l.row_press_depth, &l, now);
            }
            90.0
        } else {
            0.0
        };
        let n = menu.arrive.len();
        let far = menu.chosen.max(n - 1 - menu.chosen).max(1) as f32;
        menu.ink.to_after(wait, 0.0, 110.0, 0.0, now);
        let pour_ms = l.cc_menu_ms * (n as f32 / 4.0).sqrt() * 0.75;
        let mut rows_done: f32 = 0.0;
        for (j, s) in menu.arrive.iter_mut().enumerate() {
            if j == menu.chosen {
                continue;
            }
            let apart = (j as f32 - menu.chosen as f32).abs();
            let (start, ms) = (wait + (far - apart) * l.cc_menu_stagger * 0.6, pour_ms * (0.65 + 0.35 * apart / far));
            s.to_after(start, 0.0, ms, 0.0, now);
            rows_done = rows_done.max(start + ms);
        }
        // Animate the painted size, not an unfocused box with focus added
        // later. The destination already includes the actual parent's focus.
        let start = now.wrapping_add(wait as u32);
        let (from_lift, from_focus) = menu.lift_and_focus(menu.chosen, start);
        let (from_w, from_h) = focused_extent(2.0 * menu.tile[2].at(start), 2.0 * menu.tile[3].at(start),
            from_lift, PressShape::Bar);
        let [w, h] = [2.0 * menu.home[2], 2.0 * menu.home[3]];
        let (to_w, to_h) = focused_extent(w, h, control_focus_lift(w, h, parent_focus), PressShape::for_button(w, h));
        // Fold any remaining confirm press into the starting size, so its
        // release spring can't add a second bounce during the landing.
        let p = menu.beads[menu.chosen].press.at(start)
            .max(self.physical_press.sample_for((1, menu.chosen), start) * l.row_press_depth);
        let (px, py) = PressShape::Bar.axes(p);
        let mut size = [Spring::still(from_w * px), Spring::still(from_h * py)];
        size[0].to(to_w, l.cc_return_ms, l.cc_menu_bounce, start);
        size[1].to(to_h, l.cc_return_ms, l.cc_menu_bounce, start);
        menu.landing = Some(MenuLanding { start, size });
        // The other rows keep their original return anchor and timing.
        for (s, to) in menu.tile.iter_mut().zip(menu.home) {
            s.to_after(wait, to, l.cc_return_ms, l.cc_menu_bounce, now);
        }
        menu.tile_ink.to_after(wait + 120.0, 1.0, 200.0, 0.0, now);
        let mut focus = Anim::still(from_focus);
        focus.go(parent_focus, (l.cc_return_ms * 0.65).max(1.0), &EASE, start);
        menu.return_focus = Some(focus);
        for (i, s) in menu.recede.iter_mut().enumerate() {
            s.to_after(wait + 40.0 + i as f32 * 14.0, 0.0, 320.0, l.cc_cell_wobble, now);
        }
        menu.ends_at = Some(now.wrapping_add((wait + (rows_done.max(l.cc_return_ms) + 200.0).max(320.0)) as u32));
        outcome
    }

    fn apply(&mut self, cell: Cell, value: &str, picture_signal: Option<PictureSignal>) -> Outcome {
        let values = tvcontrols::values();
        // Like LG Quick Settings, an explicit Sound Output pick can reapply
        // the selected row. Opening and canceling a menu never writes.
        if !Self::value_ready(cell, &values) || (cell != Cell::Sound && value == self.chosen(cell, &values)) {
            return Outcome::Stay;
        }
        let value = value.to_string();
        let generation = tvcontrols::generation();
        match cell {
            Cell::Sound => {
                // Do not show the requested output until the audio service
                // confirms what the TV is actually using.
                tvcontrols::set_sound_output(&value, move |done| {
                    if let Err(why) = done {
                        crate::toast(why, true);
                    }
                });
                Outcome::Stay
            }
            Cell::Picture => {
                if !cfg!(feature = "webos") {
                    tvcontrols::patch(|c| c.picture = Some(value));
                } else if let Some(signal) = picture_signal {
                    root::set_picture_choice(signal, value, move |done| {
                        if tvcontrols::generation() != generation {
                            return;
                        }
                        if let Err(why) = done {
                            crate::toast(why, true);
                        }
                        // A signal change can happen while the list is up.
                        // Show the actual readback, never the rejected selection.
                        root::get_setting("pictureMode", move |read| {
                            if let Ok(current) = read {
                                if !current.is_empty() && tvcontrols::patch_for(generation, |c| c.picture = Some(current)) {
                                    tvcontrols::invalidate_backlight(generation);
                                    tvcontrols::read_backlight_for(generation);
                                }
                            }
                        });
                    });
                }
                Outcome::Stay
            }
            Cell::Sleep => {
                let before = values.sleep;
                tvcontrols::patch(|c| c.sleep = Some(value.clone()));
                tvcontrols::set_sleep_timer(&value, move |done| {
                    if done.is_err() && tvcontrols::patch_for(generation, |c| c.sleep = before) {
                        toast_later("Couldn't set the sleep timer");
                    }
                });
                Outcome::Stay
            }
            _ => {
                self.clock_format = value.clone();
                Outcome::Setting("clockFormat", json!(value))
            }
        }
    }

    fn inputs_key(&mut self, key: Key, now: u32) -> Outcome {
        let shown = self.inputs.lock().ok().and_then(|l| l.clone()).unwrap_or_default();
        match key {
            Key::Up if self.input_index == 0 => Outcome::Close,
            Key::Up => {
                self.input_index -= 1;
                self.bottom_down = None;
                Outcome::Stay
            }
            Key::Down if self.input_index + 1 < shown.len() => {
                self.input_index += 1;
                self.bottom_down = None;
                Outcome::Stay
            }
            Key::Down => self.double_down(now),
            Key::Back => Outcome::Close,
            Key::Ok => {
                let Some(input) = shown.get(self.input_index) else { return Outcome::Stay };
                self.press_input_feedback(self.input_index, shown.len(), now);
                Outcome::Open(input.app_id.clone())
            }
            _ => Outcome::Stay,
        }
    }

    pub fn close(&mut self, now: u32, look: &Look) {
        if self.closing {
            return;
        }
        self.look = look.clone();
        self.closing = true;
        if let Some(generation) = self.controls_generation.take() {
            tvcontrols::stop_watching_picture(generation);
        }
        self.picture_request = None;
        self.sound_request = None;
        self.input_request = false;
        if self.open_pending.take().is_some() {
            self.shown.set(0.0);
            self.drawn_at_rest = true;
            return;
        }
        let l = &self.look;
        let growth = self.quick_backdrop_growth(now);
        if let Some(backdrop) = self.quick_backdrop.as_mut() {
            backdrop.close(growth, l.cc_close_ms, now);
        }
        if self.kind == Kind::Controls {
            // Preserve the visible content even if Back interrupts opening.
            // Only the panel fade removes it as the same geometry pinches.
            self.closing_content = Some(self.content_reveal(&self.place(now)));
            self.focus_caption.opacity.set(self.focus_caption.opacity.at(now));
        } else {
            self.input_ink.to(0.0, 110.0, 0.0, now);
        }
        let n = self.rows_in.len();
        for (r, s) in self.rows_in.iter_mut().enumerate() {
            s.to_after((n - 1 - r) as f32 * l.cc_row_stagger_ms * 0.5 + 40.0, 0.0, l.cc_close_ms, l.cc_close_bounce, now);
        }
        self.open_y.to_after(60.0, 0.0, l.cc_close_ms, l.cc_close_bounce, now);
        self.open_x.to_after(60.0 + l.cc_pinch_ms, 0.0, l.cc_close_ms, l.cc_close_bounce, now);
        self.shown.to_after(l.cc_close_ms * 0.55, 0.0, 120.0, 0.0, now);
    }

    pub fn closing(&self) -> bool {
        self.closing
    }

    pub fn closed(&self, now: u32) -> bool {
        self.closing && !self.shown.busy(now)
    }

    fn place(&self, now: u32) -> Place {
        let reach = |s: &Spring| 0.06 + 0.94 * s.at(now).max(0.0);
        Place { ox: self.origin.0, oy: self.origin.1, sx: reach(&self.open_x), sy: reach(&self.open_y) }
    }

    fn row_place(&self, r: usize, left: f32, top: f32, width: f32, step: f32, now: u32) -> (f32, f32, f32) {
        let v = self.rows_in.get(r).map_or(1.0, |s| s.at(now));
        let k = 0.9 + 0.1 * v.max(0.0);
        (left + width * 0.6, top + r as f32 * step + (1.0 - v) * -26.0 * (r as f32 + 1.0), k)
    }

    fn cell_glass(cx: f32, cy: f32, w: f32, h: f32, f: f32, alpha: f32) -> Glass {
        Glass { x: cx - w / 2.0, y: cy - h / 2.0, w, h, radius: h / 2.0, blur: f, sheen: 1.0 + 1.6 * f, rim: 1.0 + 0.6 * f, alpha }
    }

    fn glass(d: &Draw, cx: f32, cy: f32, w: f32, h: f32, f: f32, alpha: f32) {
        d.glass_bent(&Self::cell_glass(cx, cy, w, h, f, alpha), d.look.cc_glass_depth, d.look.cc_glass_bend);
    }

    fn mark(d: &mut Draw, path: &'static str, size: i32, cx: f32, cy: f32, k: f32, ink: [f32; 3], alpha: f32) {
        let picture = d.glyph(path, size, 1.8);
        let s = size as f32 * k;
        d.inked_picture(picture, cx - s / 2.0, cy - s / 2.0, s, s, [ink[0], ink[1], ink[2], alpha]);
    }

    fn row_inside(d: &mut Draw, row: &Row, cx: f32, cy: f32, scale: f32, alpha: f32) {
        if alpha <= 0.0 {
            return;
        }
        let left = -row.width / 2.0 + ROW_LEFT_INSET;
        let (mx, glyph_alpha) = (cx + (left + row.mark_box / 2.0) * scale, if row.ink == GLYPH_INK { GLYPH_ALPHA } else { 1.0 });
        let (icon_centre, tag_baseline) = tile_mark_positions(row.mark_box, row.signal_tag.is_some());
        match row.mark {
            Mark::Glyph(path, size) => Self::mark(d, path, size, mx, cy + icon_centre * scale, scale, row.ink, glyph_alpha * alpha),
            Mark::Picture(picture) => {
                let s = 50.0 * scale;
                d.inked_picture(picture, mx - s / 2.0, cy - s / 2.0, s, s, [1.0, 1.0, 1.0, GLYPH_ALPHA * alpha]);
            }
        }
        let tx = cx + (left + row.mark_box + ROW_MARK_GAP) * scale;
        if let Some(sub) = row.sub.as_deref() {
            let max_w = tile_label_budget(row.width, row.mark_box);
            let name = d.text_fit(row.name, &NAME, max_w);
            let sub = tile_label_candidate(sub, |full| d.text(full, &SUB).is_some_and(|t| t.advance <= max_w));
            let value = d.text_fit(sub, &SUB, max_w);
            let [name_y, value_y] = stacked_label_baselines(cy, scale,
                name.map_or([-16.0, 4.0], |t| t.ink_y), value.map_or([-16.0, 4.0], |t| t.ink_y));
            if let Some(text) = name {
                text.draw_scaled(d, tx, name_y, scale, alpha);
            }
            if let Some(tag) = row.signal_tag.and_then(|tag| d.text_fit(tag, &SIGNAL_TAG, row.mark_box)) {
                tag.draw_scaled(d, mx - tag.advance * scale / 2.0, cy + tag_baseline * scale, scale, 0.8 * alpha);
            }
            if let Some(text) = value {
                text.draw_scaled(d, tx, value_y, scale, 0.7 * alpha);
            }
        } else if let Some(text) = d.text(row.name, &NAME) {
            text.draw_scaled(d, tx, cy + 8.0 * scale, scale, alpha);
        }
    }

    fn tile_row<'a>(&'a self, cell: Cell, values: &'a Controls) -> Row<'a> {
        let (sub, signal_tag, on) = match cell {
            Cell::Sound => (values.sound_output.as_deref().map_or("—", tvcontrols::sound_output_tile_label).into(), None, false),
            Cell::Picture => {
                let (name, tag) = values.picture.as_deref().map_or(("—", None), picture_tile_parts);
                (name.to_string(), tag, false)
            }
            Cell::Sleep => (values.sleep.as_deref().map_or_else(|| "—".into(), tvcontrols::sleep_label), None, values.sleep.as_deref().is_some_and(|minutes| minutes != "off")),
            _ => (clock_label(&self.clock_format).to_string(), None, self.clock_format != "auto"),
        };
        Row {
            width: 2.0 * UNIT + GAP,
            mark: Mark::Glyph(list_glyph(cell), 40),
            mark_box: 40.0,
            name: cell_label(cell),
            sub: Some(sub),
            signal_tag,
            ink: if on { ACCENT_ON } else { GLYPH_INK },
        }
    }

    fn draw_cell(&self, d: &mut Draw, cell: Cell, cx: f32, cy: f32, w: f32, h: f32, content_w: f32, sx: f32, f: f32, alpha: f32, content_reveal: f32, values: &Controls) {
        if alpha <= 0.004 {
            return;
        }
        let glass = Self::cell_glass(cx, cy, w, h, f, alpha);
        d.glass_bent(&glass, d.look.cc_glass_depth, d.look.cc_glass_bend);
        let ink = content_reveal * alpha;
        if ink <= 0.0 {
            return;
        }
        match cell {
            Cell::Sound | Cell::Picture | Cell::Clock | Cell::Sleep => {
                let mut row = self.tile_row(cell, values);
                row.width = content_w / sx.max(0.001);
                Self::row_inside(d, &row, cx, cy, sx, ink);
            }
            Cell::Backlight => {
                let (_, _, bw, bh) = cell_box(self.grid, cell);
                if let Some(level) = values.backlight {
                    let fill = backlight_fill(d, bw, bh, level);
                    d.picture_in_glass(fill, &glass, (FILL_UNFOCUSED + (1.0 - FILL_UNFOCUSED) * f) * ink);
                }
                let left = cx - content_w / 2.0 + 22.0 * sx;
                Self::mark(d, SUN, 34, left + 17.0 * sx, cy, sx, GLYPH_INK, GLYPH_ALPHA * ink);
                if let Some(text) = d.text(cell_label(cell), &NAME) {
                    text.draw_scaled(d, left + (34.0 + 12.0) * sx, cy + 8.0 * sx, sx, ink);
                }
                let level = values.backlight.map_or_else(|| "—".into(), |level| level.to_string());
                if let Some(text) = d.text(&level, &NUMBER) {
                    text.draw_scaled(d, cx + content_w / 2.0 - (26.0 + text.advance) * sx, cy + 8.0 * sx, sx, ink);
                }
            }
            _ => {
                let size = if cell == Cell::Input { INPUT_GLYPH_SIZE } else { 44 };
                Self::mark(d, circle_glyph(cell), size, cx, cy, sx, GLYPH_INK, GLYPH_ALPHA * ink);
            }
        }
    }

    fn caption(&self, _values: &Controls) -> Option<Caption> {
        if self.menu.is_some() || self.pointer_outside {
            return None;
        }
        let cell = cell_at(self.grid, self.row, self.x).0;
        let text = match cell {
            Cell::Restart if self.restart_asked => "Press OK again",
            Cell::Input | Cell::Settings | Cell::Art | Cell::ScreenOff | Cell::Restart => cell_label(cell),
            _ => return None,
        };
        Some((cell, text))
    }

    fn animated_caption(&mut self, values: &Controls, now: u32) -> Option<(&'static str, f32)> {
        if self.closing {
            // Don't replace or fade out the caption separately once the panel is leaving.
            return self.focus_caption.visible(now);
        }
        self.focus_caption.sample(self.caption(values), self.look.fade_ms, now)
    }

    fn content_reveal(&self, place: &Place) -> f32 {
        self.closing_content.unwrap_or_else(|| {
            // Fade all ink in with the unfolding panel, not with a timer.
            // Width alone isn't enough: the opening starts with a flat pill.
            let t = ((place.sx.min(place.sy) - 0.06) / 0.80).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        })
    }

    fn draw_controls(&mut self, d: &mut Draw, now: u32, submenu_scene: Option<GlassScene>) {
        let values = tvcontrols::values();
        if self.menu.as_ref().is_some_and(|m| !Self::cell_enabled(m.cell, &values)) {
            self.close_menu(false, now);
        }
        let before = self.focused_bead();
        if !self.closing && self.move_off_disabled(&values) {
            self.lift_focused(before, now);
        }
        let place = self.place(now);
        let shown = self.opened(now);
        let content_reveal = self.content_reveal(&place);
        let (left, top) = (DESIGN_W - self.corner.0 - CONTROLS_W, self.corner.1);
        let menu_cell = self.menu.as_ref().map(|m| m.cell);
        let step = UNIT + GAP;
        for (r, cells) in self.grid.iter().enumerate() {
            let (rx, ry, rk) = self.row_place(r, left, top, CONTROLS_W, step, now);
            for &(cell, _) in cells.iter() {
                if Some(cell) == menu_cell {
                    continue;
                }
                let (x, y, w, h) = cell_box(self.grid, cell);
                let at = cell_index(self.grid, cell);
                let bead = &self.beads[at];
                let enabled = Self::cell_enabled(cell, &values);
                let f = if enabled { bead.lift.at(now) } else { 0.0 };
                let p = if enabled { bead.press.at(now).max(self.physical_depth((0, at), now)) } else { 0.0 };
                let shape = PressShape::for_button(w, h);
                let lift = control_focus_lift(w, h, f);
                let (px, py) = shape.axes(p);
                let (mut content_scale, mut alpha) = (1.0, shown);
                if let Some(menu) = &self.menu {
                    let rc = menu.recede[at].at(now);
                    content_scale *= 1.0 - 0.18 * rc;
                    alpha *= (1.0 - rc).clamp(0.0, 1.0);
                }
                let (cx, cy) = (left + x + w / 2.0, top + y + h / 2.0);
                let (cx, cy) = (rx + (cx - rx) * rk, ry + (cy - (top + r as f32 * step)) * rk);
                let (cx, cy) = place.at(cx, cy);
                let base = rk * content_scale;
                let [bw, bh] = [w * base * place.sx, h * base * place.sy];
                let (hit_w, hit_h) = focused_extent(bw, bh, lift, shape);
                let ink_base = base * place.ink();
                let content_scale = focused_content_scale(ink_base, bw, hit_w);
                let (w, h) = (hit_w * px, hit_h * py);
                let rect = [cx - w / 2.0, cy - h / 2.0, w, h];
                if alpha > 0.05 {
                    self.pointer_bounds.add(rect);
                    if enabled && self.menu.is_none() && !self.input_request {
                        let col = (x / step).round() as usize;
                        self.pointer_hits.add(PointerTarget::Cell(r, col), [cx - hit_w / 2.0, cy - hit_h / 2.0, hit_w, hit_h], None);
                    }
                }
                let alpha = if enabled { alpha } else { alpha * 0.48 };
                self.draw_cell(d, cell, cx, cy, w, h, hit_w, content_scale, f.clamp(0.0, 1.0), alpha, content_reveal, &values);
            }
        }
        if let Some((caption, opacity)) = self.animated_caption(&values, now).filter(|(_, opacity)| *opacity > 0.0) {
            if let Some(text) = d.text(caption, &CAPTION) {
                let (cx, cy) = place.at(left + CONTROLS_W / 2.0, top + self.grid.len() as f32 * step + CAPTION_H / 2.0);
                let k = place.ink();
                self.pointer_bounds.add([cx - text.advance * k / 2.0, cy - CAPTION_H * k / 2.0, text.advance * k, CAPTION_H * k]);
                text.draw_scaled(d, cx - text.advance * k / 2.0, cy + 8.0 * k, k, shown * content_reveal * opacity);
            }
        }
        self.draw_list(d, left, top, &place, shown, &values, now, submenu_scene);
    }

    fn draw_list(&mut self, d: &mut Draw, left: f32, top: f32, place: &Place, shown: f32, values: &Controls, now: u32, submenu_scene: Option<GlassScene>) {
        let Some(menu) = self.menu.as_ref() else { return };
        let cell = menu.cell;
        let list = &menu.options;
        let chosen_value = self.chosen(cell, values);
        let tile = menu.tile.map(|s| s.at(now));
        let rects: Vec<(f32, f32, f32, f32, f32)> = (0..list.len())
            .map(|j| {
                if j == menu.chosen {
                    return (tile[0], tile[1], tile[2].max(0.0), tile[3].max(0.0), 1.0);
                }
                let v = menu.arrive[j].at(now);
                let lerp = |a: f32, b: f32| a + (b - a) * v;
                (tile[0] + (CONTROLS_W - menu.width / 2.0 - tile[0]) * v.clamp(0.0, 1.0), lerp(tile[1], option_y(j, menu.option_scale)), lerp(tile[2], menu.width / 2.0).max(0.0), lerp(tile[3], OPT_H * menu.option_scale / 2.0).max(0.0), (v * 6.0).clamp(0.0, 1.0))
            })
            .collect();
        let shapes: Vec<(Shape, [f32; 2])> = rects
            .iter()
            .enumerate()
            .map(|(j, &(cx, cy, hw, hh, a))| {
                let bead = &menu.beads[j];
                let landing = j == menu.chosen && menu.landing.as_ref().is_some_and(|landing| landing.started(now));
                let p = if landing { 0.0 } else { bead.press.at(now).max(self.physical_depth((1, j), now)) };
                let (lift, f) = menu.lift_and_focus(j, now);
                let (x, y) = place.at(left + cx, top + cy);
                let (sx, sy) = PressShape::Bar.axes(p);
                let (w, h) = menu.row_extent(j, hw, hh, place, lift, now);
                let content = [w / 2.0, h / 2.0];
                (Shape { cx: x, cy: y, hw: content[0] * sx, hh: content[1] * sy, radius: 0.0, focus: f.clamp(0.0, 1.0), alpha: a * shown, list: false, tail: (0.0, 0.0), swell: (0.0, 0.0) }, content)
            })
            .collect();
        let mut order: Vec<usize> = (0..shapes.len()).filter(|&j| j != menu.chosen).collect();
        order.sort_by_key(|&j| std::cmp::Reverse((j as i32 - menu.chosen as i32).abs()));
        order.push(menu.chosen);
        for &j in &order {
            let (s, _) = shapes[j];
            if s.alpha > 0.004 && s.hw > 0.5 && s.hh > 0.5 {
                let f = s.focus;
                if s.alpha > 0.05 {
                    self.pointer_bounds.add([s.cx - s.hw, s.cy - s.hh, 2.0 * s.hw, 2.0 * s.hh]);
                }
                let glass = Self::cell_glass(s.cx, s.cy, 2.0 * s.hw, 2.0 * s.hh, f, s.alpha);
                let (depth, bend) = (d.look.cc_list_glass_depth, d.look.cc_list_glass_bend);
                d.control_list_glass(glass, depth, bend, submenu_scene);
            }
        }
        // The menu retains its own morph between the parent and option rows,
        // but every mark and label still follows the enclosing panel.
        let content = self.content_reveal(place);
        let (ink, tile_ink) = (menu.ink.at(now).clamp(0.0, 1.0) * content, menu.tile_ink.at(now).clamp(0.0, 1.0) * content);
        let (tile_shape, [tile_hw, _]) = shapes[menu.chosen];
        if tile_ink > 0.0 {
            // Preserve the parent's icon/text size through the same morph.
            let (_, _, base_hw, base_hh, _) = rects[menu.chosen];
            let [bw, bh] = [base_hw * place.sx, base_hh * place.sy];
            let base = (bh / (UNIT / 2.0)).min(bw / (cell_box(self.grid, cell).2 / 2.0));
            let sx = focused_content_scale(base, bw, tile_hw);
            if cell == Cell::Input {
                Self::mark(d, INPUT_GLYPH, INPUT_GLYPH_SIZE, tile_shape.cx, tile_shape.cy, sx,
                    GLYPH_INK, GLYPH_ALPHA * tile_ink * shown);
            } else {
                let mut row = self.tile_row(cell, values);
                row.width = 2.0 * tile_hw / sx.max(0.001);
                Self::row_inside(d, &row, tile_shape.cx, tile_shape.cy, sx, tile_ink * shown);
            }
        }
        if ink <= 0.0 {
            return;
        }
        for (j, (value, label)) in list.iter().enumerate() {
            let (s, [hw, hh]) = shapes[j];
            let landed = if j == menu.chosen { 1.0 } else { ((menu.arrive[j].at(now) - 0.6) / 0.4).clamp(0.0, 1.0) };
            let a = ink * shown * landed;
            if a <= 0.0 {
                continue;
            }
            if menu.ends_at.is_none() && a > 0.05 && (cell != Cell::Input || !value.is_empty()) {
                self.pointer_hits.add(PointerTarget::Menu(j), [s.cx - hw, s.cy - hh, 2.0 * hw, 2.0 * hh], None);
            }
            let (_, _, base_hw, base_hh, _) = rects[j];
            let [bw, bh] = [base_hw * place.sx, base_hh * place.sy];
            let base = (bh / (OPT_H / 2.0)).min(bw / (menu.width / 2.0));
            let scale = focused_content_scale(base, bw, hw);
            let (mark, mark_box) = if let Some(icon) = menu.input_icons.get(j) {
                (Mark::Picture(Self::input_icon(d, icon)), 48.0)
            } else { (Mark::Glyph(if cell == Cell::Input { INPUT_GLYPH } else { list_glyph(cell) }, 34), 34.0) };
            let row = Row { width: 2.0 * hw / scale.max(0.001), mark, mark_box, name: label, sub: None, signal_tag: None, ink: if cell != Cell::Input && *value == chosen_value { ACCENT_ON } else { GLYPH_INK } };
            Self::row_inside(d, &row, s.cx, s.cy, scale, a);
        }
    }

    fn input_icon(d: &mut Draw, name: &str) -> Tex {
        let key = format!("input:{name}");
        if let Some(picture) = d.pictures.find(&key) {
            return picture;
        }
        let loaded = decoded(&format!("{}/icons/inputs/{name}", d.app_dir)).or_else(|| decoded(&format!("{}/icons/inputs/{STAND_IN_ICON}", d.app_dir)));
        let Some(image) = loaded else { return Tex::default() };
        let picture = d.gfx.upload_rgba(&image.rgba, image.w, image.h);
        d.keep(&key, picture);
        picture
    }

    fn draw_inputs(&mut self, d: &mut Draw, now: u32) {
        let shown = self.inputs.lock().ok().and_then(|l| l.clone());
        let place = self.place(now);
        let (seen, ink) = (self.shown.at(now).clamp(0.0, 1.0), self.input_ink.at(now).clamp(0.0, 1.0));
        let (left, top) = (DESIGN_W - self.corner.0 - INPUTS_W, self.corner.1);
        if shown.as_ref().is_none_or(Vec::is_empty) {
            let message = if shown.is_none() { "Loading inputs…" } else { "No inputs selected: add some in Settings > Sources" };
            if let Some(text) = d.text(message, &CAPTION) {
                let (cx, cy) = place.at(left + INPUTS_W / 2.0, top + CAPTION_H / 2.0);
                let k = place.ink();
                self.pointer_bounds.add([cx - text.advance * k / 2.0, cy - CAPTION_H * k / 2.0, text.advance * k, CAPTION_H * k]);
                text.draw_scaled(d, cx - text.advance * k / 2.0, cy + 8.0 * k, k, seen * ink);
            }
            return;
        }
        let count = shown.as_ref().map_or(0, Vec::len);
        let row_scale = ((DESIGN_H - top - 28.0) / (count as f32 * (OPT_H + OPT_GAP) * FOCUS_LIFT)).min(1.0);
        let row_h = OPT_H * row_scale;
        let step = (OPT_H + OPT_GAP) * row_scale;
        for (i, input) in shown.iter().flatten().enumerate() {
            let bead = self.input_beads.get(i).copied().unwrap_or(Bead::still(if !self.pointer_outside && i == self.input_index { 1.0 } else { 0.0 }));
            let f = bead.lift.at(now);
            let p = bead.press.at(now).max(self.physical_depth((2, i), now));
            let (rx, ry, rk) = self.row_place(i, left, top, INPUTS_W, step, now);
            let (cx, cy) = (left + INPUTS_W / 2.0, top + i as f32 * step + row_h / 2.0);
            let (cx, cy) = place.at(rx + (cx - rx) * rk, ry + (cy - (top + i as f32 * step)) * rk);
            let lift = 1.0 + (OPTION_LIFT - 1.0) * f;
            let (px, py) = PressShape::Bar.axes(p);
            let [bw, bh] = [INPUTS_W * rk * place.sx, row_h * rk * place.sy];
            let (hit_w, hit_h) = focused_extent(bw, bh, lift, PressShape::Bar);
            let (w, h) = (hit_w * px, hit_h * py);
            let scale = focused_content_scale(rk * place.ink() * row_scale, bw, hit_w);
            if seen > 0.05 {
                let rect = [cx - w / 2.0, cy - h / 2.0, w, h];
                self.pointer_bounds.add(rect);
                self.pointer_hits.add(PointerTarget::Input(i), [cx - hit_w / 2.0, cy - hit_h / 2.0, hit_w, hit_h], None);
            }
            Self::glass(d, cx, cy, w, h, f.clamp(0.0, 1.0), seen);
            let icon = Self::input_icon(d, &input.icon);
            let row = Row { width: hit_w / scale.max(0.001), mark: Mark::Picture(icon), mark_box: 48.0, name: &input.label, sub: None, signal_tag: None, ink: GLYPH_INK };
            Self::row_inside(d, &row, cx, cy, scale, seen * ink);
        }
    }

    fn quick_backdrop_growth(&self, now: u32) -> f32 {
        let phase = |spring: &Spring| {
            let value = if spring.busy(now) { spring.at(now) } else { spring.target() };
            value.clamp(0.0, 1.0)
        };
        // Use the two panel axes (excluding the collapsed 6% base size) and
        // the glass opacity from the same frame; wait while height is still flat.
        phase(&self.open_x) * phase(&self.open_y) * self.opened(now)
    }

    pub(crate) fn quick_backdrop_alpha_for_frame(&mut self, now: u32) -> f32 {
        if self.quick_backdrop.is_none() {
            return 0.0;
        }
        let growth = if self.closing { 0.0 } else { self.quick_backdrop_growth(now) };
        self.quick_backdrop.as_mut().map_or(0.0, |shade| shade.sample_for_frame(growth, now))
    }

    pub(crate) fn quick_backdrop_waiting_for_clear_frame(&self) -> bool {
        self.closing && self.quick_backdrop.as_ref().is_some_and(|shade| !shade.drew_clear)
    }

    pub fn opened(&self, now: u32) -> f32 {
        self.shown.at(now).clamp(0.0, 1.0)
    }

    pub fn draw(&mut self, d: &mut Draw, now: u32) {
        self.draw_with_submenu_scene(d, now, None);
    }

    pub(crate) fn draw_with_submenu_scene(&mut self, d: &mut Draw, now: u32, submenu_scene: Option<GlassScene>) {
        self.pointer_hits.clear();
        self.pointer_bounds = crate::pointer::Bounds::default();
        if self.open_pending.is_some() {
            self.drawn_at_rest = true;
            return;
        }
        if self.look != d.look {
            self.look = d.look.clone();
        }
        self.settle(now);
        self.reveal_picture_menu(now);
        self.reveal_sound_menu(now);
        self.reveal_input_menu(now);
        if self.showing_inputs() {
            self.draw_inputs(d, now);
        } else {
            self.draw_controls(d, now, submenu_scene);
        }
        self.drawn_at_rest = !self.busy(now);
    }

    fn busy(&self, now: u32) -> bool {
        [&self.open_x, &self.open_y, &self.shown, &self.input_ink].iter().any(|s| s.busy(now))
            || self.focus_caption.opacity.busy(now)
            || self.quick_backdrop.as_ref().and_then(|shade| shade.fade_out).is_some_and(|fade| fade.busy(now))
            || self.rows_in.iter().any(|s| s.busy(now))
            || self.beads.iter().any(|b| b.busy(now))
            || self.input_beads.iter().any(|b| b.busy(now))
            || self.menu.as_ref().is_some_and(|m| {
                m.ends_at.is_some()
                    || m.beads.iter().any(|b| b.busy(now))
                    || m.arrive.iter().chain(m.tile.iter()).chain(m.recede.iter()).any(|s| s.busy(now))
                    || [&m.ink, &m.tile_ink].iter().any(|s| s.busy(now))
            })
    }

    pub fn moving(&self, now: u32) -> bool {
        if self.physical_press.active(now) { return true; }
        self.busy(now) || !self.drawn_at_rest
    }

    pub fn where_now(&self) -> Value {
        if let Some(menu) = self.menu.as_ref().filter(|m| m.cell == Cell::Input) {
            let focused: Vec<Value> = menu.options.get(menu.index).filter(|(id, _)| !id.is_empty())
                .map(|(id, label)| json!({"part": "input", "label": label, "id": id, "index": menu.index}))
                .into_iter().collect();
            return json!({"panel": "inputs", "focused": focused});
        }
        match self.showing_inputs() {
            false => {
                let focused = match &self.menu {
                    Some(menu) => {
                        let label = menu.options.get(menu.index).map(|o| o.1.clone()).unwrap_or_default();
                        json!({"part": "option", "label": label, "index": menu.index, "in": cell_label(menu.cell)})
                    }
                    None => json!({"part": "control", "label": cell_label(cell_at(self.grid, self.row, self.x).0), "row": self.row}),
                };
                json!({"panel": "controls", "focused": [focused]})
            }
            true => {
                let shown = self.inputs.lock().ok().and_then(|l| l.clone()).unwrap_or_default();
                let focused: Vec<Value> = shown.get(self.input_index).map(|i| json!({"part": "input", "label": i.label, "id": i.app_id, "index": self.input_index})).into_iter().collect();
                json!({"panel": "inputs", "focused": focused})
            }
        }
    }
}

fn backlight_fill(d: &mut Draw, w: f32, h: f32, percent: i32) -> Tex {
    let key = format!("shape:backlight:{percent}");
    if let Some(picture) = d.pictures.find(&key) {
        return picture;
    }
    let (w, h) = focused_extent(w, h, control_focus_lift(w, h, 1.0), PressShape::Bar);
    let (pw, ph) = (w.round() as usize, h.round() as usize);
    let rgba = backlight_fill_pixels(pw, ph, percent.clamp(0, 100) as f32 / 100.0, FOCUS_LIFT);
    let picture = d.gfx.upload_rgba(&rgba, pw as i32, ph as i32);
    d.keep(&key, picture);
    picture
}

fn backlight_fill_pixels(pw: usize, ph: usize, part: f32, px: f32) -> Vec<u8> {
    let (w, h) = (pw as f32, ph as f32);
    let filled = (w * part).round();
    let stop = |t: f32| {
        let i = FILL_STOPS.windows(2).position(|s| t <= s[1].0).unwrap_or(FILL_STOPS.len() - 2);
        let (a, b) = (FILL_STOPS[i], FILL_STOPS[i + 1]);
        a.1 + (b.1 - a.1) * ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
    };
    let mut rgba = vec![0u8; pw * ph * 4];
    for y in 0..ph {
        for x in 0..pw {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // Keep the original fill artwork unmasked. Its rounded edge
            // is drawn with the live glass geometry, not stretched from this texture.
            let (white, black) = if fx < filled {
                let t = ((fx / filled.max(1.0)) + fy / h) / 2.0;
                let edge = |d: f32| (1.0 - d / (1.5 * px)).clamp(0.0, 1.0);
                let light = FILL_RIM_LIGHT * edge(fy).max(edge(fx)) + FILL_RIM_DARK_SIDE * edge(h - fy).max(edge(filled - fx));
                let near = fx.min(fy).min(h - fy).min(filled - fx);
                let glow = FILL_GLOW.1 * (1.0 - near / (FILL_GLOW.0 * px)).clamp(0.0, 1.0);
                ((stop(t) + light + glow).min(1.0), 0.0)
            } else {
                let past = fx - filled - FILL_SHADOW.0 * px;
                let spread = FILL_SHADOW.1 * px;
                let shadow = if filled <= 0.0 { 0.0 } else { FILL_SHADOW.2 * (1.0 - ((past + spread / 2.0) / spread).clamp(0.0, 1.0)) };
                (0.0, shadow)
            };
            let a = white + black * (1.0 - white);
            let v = (white * 255.0).round() as u8;
            rgba[(y * pw + x) * 4..][..4].copy_from_slice(&[v, v, v, (a * 255.0).round() as u8]);
        }
    }
    rgba
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_input_shortcut_draws_the_same_source_list_on_home_and_overlay() {
        let sources = vec![
            Input { app_id: "hdmi2".into(), label: "HDMI 2".into(), icon: "hdmigeneric.png".into() },
            Input { app_id: "hdmi1".into(), label: "HDMI 1".into(), icon: "hdmigeneric.png".into() },
        ];
        for quick in [false, true] {
            let mut p = ControlCenter::inputs_ready(&Look::defaults(), sources.clone(), quick, 1_000);
            assert!(p.showing_inputs());
            assert_eq!(p.quick_backdrop.is_some(), quick);
            assert!(p.controls_generation.is_none());
            assert_eq!(p.inputs.lock().unwrap().as_ref(), Some(&sources));
            assert!(matches!(p.react(Key::Down, 2_000), Outcome::Stay));
            assert!(matches!(p.react(Key::Ok, 2_100), Outcome::Open(id) if id == "hdmi1"));
            assert!(matches!(p.react(Key::Back, 2_200), Outcome::Close));
        }
    }

    #[test]
    fn control_tiles_shorten_labels_without_renaming_menu_choices() {
        assert_eq!(picture_tile_parts("dolbyHdrCinemaBright"), ("Cinema Home", Some("DV")));
        assert_eq!(picture_tile_parts("hdrCinemaBright"), ("Cinema Home", Some("HDR")));
        assert_eq!(picture_tile_parts("hdrEffect"), ("HDR Effect", None));
        assert_eq!(picture_tile_parts("cinema"), ("Cinema", None));
        assert_eq!(picture_tile_parts("New mode"), ("New mode", None));
        assert_eq!(tvcontrols::picture_label("dolbyHdrCinemaBright"), "Dolby Vision Cinema Home");
        assert_eq!(tvcontrols::picture_label("hdrCinemaBright"), "HDR Cinema Home");
        assert_eq!(tile_label_candidate("Cinema Home", |_| true), "Cinema Home");
        assert_eq!(tile_label_candidate("Cinema Home", |_| false), "Cinema Home");
        assert_eq!(tile_label_candidate("Clear Voice", |_| false), "Clear Voice");
        assert_eq!(tile_label_candidate("Unavailable", |_| false), "Unavailable");
        assert_eq!(tile_mark_positions(40.0, false), (0.0, 0.0));
        let (icon_centre, baseline) = tile_mark_positions(40.0, true);
        let top = icon_centre - 20.0;
        let bottom = baseline + SIGNAL_TAG.px as f32 * 0.2;
        assert!((top + bottom).abs() < 0.001);
        assert_ne!(tile_label_candidate("Expert (bright room)", |_| false), tile_label_candidate("Expert (dark room)", |_| false));
        assert_eq!(tile_label_candidate("A new TV-specific mode", |_| false), "A new TV-specific mode");
        assert_eq!(tile_label_budget(2.0 * UNIT + GAP, 40.0), 112.0);
    }

    #[test]
    fn unconfirmed_sound_output_cannot_open_or_apply_a_choice_in_either_controls_panel() {
        let look = Look::defaults();
        let previous = tvcontrols::values();
        tvcontrols::patch(|values| values.sound_output = None);
        for grid in [GRID, QUICK_GRID] {
            let mut panel = ControlCenter::fresh(Kind::Controls, "auto", &look);
            panel.grid = grid;
            panel.pointer_hits.add(PointerTarget::Cell(0, 0), [0.0, 0.0, 100.0, 90.0], None);
            assert_eq!(panel.tile_row(Cell::Sound, &tvcontrols::values()).sub.as_deref(), Some("—"));
            assert!(panel.pointer_hit(45.0, 45.0).is_none());
            assert_eq!(panel.react(Key::Ok, 0), Outcome::Stay);
            assert!(panel.menu.is_none());
            assert_eq!(panel.apply(Cell::Sound, "external_arc", None), Outcome::Stay);
            assert!(tvcontrols::values().sound_output.is_none());
        }
        tvcontrols::patch(|values| *values = previous);
    }

    #[test]
    fn sound_popup_uses_the_tvs_outputs_in_home_and_overlay() {
        let before = tvcontrols::values();
        tvcontrols::patch(|v| v.sound_output = Some("external_arc".into()));
        for grid in [GRID, QUICK_GRID] {
            let mut p = panel();
            p.grid = grid;
            p.go_to(0, 0);
            p.sound_request = Some(Arc::new(Mutex::new(Some(Ok(SoundOutputChoices {
                current: "external_arc".into(),
                outputs: vec!["tv_speaker_bluetooth".into(), "external_arc".into(), "external_optical".into()],
            })))));
            p.reveal_sound_menu(1000);
            let menu = p.menu.as_ref().unwrap();
            assert_eq!(menu.options.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(),
                ["tv_speaker_bluetooth", "external_arc", "external_optical"]);
            assert_eq!(menu.options[0].1, "TV Speaker + Bluetooth Device");
            assert_eq!(menu.index, 1);
        }
        tvcontrols::patch(|values| *values = before);
    }

    #[test]
    fn explicit_sound_reselects_reach_the_same_writer_but_open_and_cancel_do_not() {
        let before = tvcontrols::values();
        for grid in [GRID, QUICK_GRID] {
            for pick in [false, true] {
                // The simulator writes the chosen code immediately; preserving
                // this readback alias proves whether the setter ran.
                tvcontrols::patch(|v| v.sound_output = Some("external_earc".into()));
                let mut panel = panel();
                panel.grid = grid;
                panel.go_to(0, 0);
                panel.sound_request = Some(Arc::new(Mutex::new(Some(Ok(SoundOutputChoices {
                    current: "external_earc".into(),
                    outputs: vec!["tv_speaker".into(), "external_arc".into()],
                })))));
                panel.reveal_sound_menu(1000);
                assert_eq!(panel.menu.as_ref().unwrap().index, 1);
                assert_eq!(tvcontrols::values().sound_output.as_deref(), Some("external_earc"));
                panel.close_menu(pick, 1500);
                assert_eq!(tvcontrols::values().sound_output.as_deref(),
                    Some(if pick { "external_arc" } else { "external_earc" }));
            }
            tvcontrols::patch(|v| v.sound_output = Some("tv_speaker_bt_surround".into()));
            let mut panel = panel();
            panel.grid = grid;
            panel.apply(Cell::Sound, "tv_speaker_bluetooth", None);
            assert_eq!(tvcontrols::values().sound_output.as_deref(), Some("tv_speaker_bluetooth"));
        }
        tvcontrols::patch(|v| *v = before);
    }

    #[test]
    fn submenu_uses_current_home_until_the_return_animation_finishes() {
        let mut panel = panel();
        assert!(!panel.submenu_uses_current_home());
        panel.open_menu(Cell::Clock, 0);
        assert!(panel.submenu_uses_current_home());
        panel.close_menu(false, 1000);
        let end = panel.menu.as_ref().unwrap().ends_at.unwrap();
        assert!(panel.submenu_uses_current_home());
        panel.settle(end);
        assert!(!panel.submenu_uses_current_home());
    }

    #[test]
    fn picture_popup_uses_only_the_received_modes_and_starts_on_the_live_mode() {
        let before = tvcontrols::values();
        for grid in [GRID, QUICK_GRID] {
            for (range, list) in [
                ("sdr", ["vivid", "normal"]),
                ("hdr", ["hdrVivid", "hdrCinema"]),
                ("dolbyHdr", ["dolbyHdrVivid", "dolbyHdrCinema"]),
            ] {
                let mut p = panel();
                p.grid = grid;
                p.go_to(0, 2);
                p.picture_request = Some(Arc::new(Mutex::new(Some(Ok(PictureChoices {
                    signal: PictureSignal { input: "default".into(), range: range.into() },
                    current: list[1].into(),
                    modes: list.iter().map(|v| v.to_string()).collect(),
                })))));
                p.reveal_picture_menu(1000);
                let menu = p.menu.as_ref().unwrap();
                assert_eq!(menu.options.iter().map(|v| v.0.as_str()).collect::<Vec<_>>(), list);
                assert_eq!(menu.index, 1);
                assert_eq!(tvcontrols::values().picture.as_deref(), Some(list[1]));
            }
        }
        tvcontrols::patch(|values| *values = before);
    }

    #[test]
    fn leaving_picture_before_readback_does_not_open_a_menu_later() {
        let mut p = panel();
        p.go_to(0, 2);
        let slot = Arc::new(Mutex::new(None));
        p.picture_request = Some(Arc::clone(&slot));
        p.react(Key::Down, 100);
        *slot.lock().unwrap() = Some(Ok(PictureChoices {
            signal: PictureSignal { input: "default".into(), range: "hdr".into() },
            current: "hdrCinema".into(), modes: vec!["hdrCinema".into()],
        }));
        p.reveal_picture_menu(300);
        assert!(p.menu.is_none());
        assert_eq!(p.row, 1);
    }

    #[test]
    fn dpad_skips_locked_sound_on_both_grids_and_starts_on_picture() {
        let locked = Controls::default();
        let unlocked = Controls { sound_output: Some("external_arc".into()), ..Controls::default() };
        for grid in [GRID, QUICK_GRID] {
            let mut p = panel();
            p.grid = grid;
            let selected = |p: &ControlCenter| cell_at(p.grid, p.row, p.x).0;
            p.initial_control_focus(&locked);
            assert_eq!(selected(&p), Cell::Picture);
            assert_eq!(p.beads[cell_index(grid, Cell::Picture)].lift.at(0), 1.0);
            assert_eq!(p.controls_key(Key::Left, 1, &locked), Outcome::Stay);
            assert_eq!(selected(&p), Cell::Picture);
            p.go_to(1, 0);
            p.controls_key(Key::Up, 2, &locked);
            assert_eq!(selected(&p), Cell::Picture);

            // Output becomes eligible again: focus stays on Picture until
            // the user moves it. If Sound locks under the cursor, move once.
            assert!(!p.move_off_disabled(&unlocked));
            assert_eq!(selected(&p), Cell::Picture);
            p.controls_key(Key::Left, 3, &unlocked);
            assert_eq!(selected(&p), Cell::Sound);
            assert_eq!(p.controls_key(Key::Ok, 4, &locked), Outcome::Stay);
            assert_eq!(selected(&p), Cell::Picture);
            assert!(p.menu.is_none());
        }
    }

    #[test]
    fn sound_menu_closes_before_focus_moves_to_picture_on_an_output_change() {
        let locked = Controls::default();
        for grid in [GRID, QUICK_GRID] {
            let mut p = panel();
            p.grid = grid;
            p.open_menu(Cell::Sound, 1);
            assert!(!p.move_off_disabled(&locked));
            p.close_menu(false, 1000);
            p.settle(p.menu.as_ref().unwrap().ends_at.unwrap());
            assert!(p.move_off_disabled(&locked));
            assert_eq!(cell_at(grid, p.row, p.x).0, Cell::Picture);
        }
    }

    #[test]
    fn inputs_reuses_the_source_picker_and_back_returns_to_its_control_in_both_layouts() {
        for grid in [GRID, QUICK_GRID] {
            let mut p = panel();
            p.grid = grid;
            let row = grid.iter().position(|cells| cells.last().is_some_and(|&(c, _)| c == Cell::Input)).unwrap();
            p.go_to(row, 3);
            assert_eq!(p.focused_handoff_target(), Some(HandoffTarget::ShowInputs));
            assert_eq!(p.react(Key::Ok, 100), Outcome::ShowInputs);
            // Seed the same state as an Inputs read without depending on a TV.
            p.input_request = true;
            *p.inputs.lock().unwrap() = Some(vec![Input { app_id: "com.webos.app.hdmi2".into(),
                label: "HDMI 2".into(), icon: "HDMI_2.png".into() }]);
            p.reveal_input_menu(110);
            let menu = p.menu.as_ref().unwrap();
            assert_eq!(menu.tile.map(|s| s.at(110)), menu.home);
            assert_eq!(menu.tile[0].target(), CONTROLS_W - INPUTS_W / 2.0);
            assert_eq!(menu.tile[2].target(), INPUTS_W / 2.0);
            assert!(p.submenu_uses_current_home());
            assert_eq!(p.where_now()["panel"], "inputs");
            assert_eq!(p.focused_handoff_target(), Some(HandoffTarget::Input { index: 0, app_id: "com.webos.app.hdmi2".into() }));
            assert_eq!(p.react(Key::Ok, 200), Outcome::Open("com.webos.app.hdmi2".into()));
            assert_eq!(p.react(Key::Back, 300), Outcome::Stay);
            assert!(p.submenu_uses_current_home());
            let returning = p.menu.as_ref().unwrap();
            assert_eq!(returning.tile.map(|s| s.target()), returning.home);
            p.settle(returning.ends_at.unwrap());
            assert!(!p.submenu_uses_current_home());
            assert_eq!(cell_at(grid, p.row, p.x).0, Cell::Input);
            assert_eq!(p.caption(&Controls::default()), Some((Cell::Input, "Inputs")));
        }
    }

    #[test]
    fn a_cancelled_inputs_read_never_opens_a_late_menu_and_an_empty_menu_cannot_launch() {
        let mut p = panel();
        let row = GRID.iter().position(|cells| cells.iter().any(|&(c, _)| c == Cell::Input)).unwrap();
        p.go_to(row, 3);
        p.input_request = true;
        assert_eq!(p.react(Key::Back, 20), Outcome::Stay);
        *p.inputs.lock().unwrap() = Some(Vec::new());
        p.reveal_input_menu(21);
        assert!(p.menu.is_none());
        p.input_request = true;
        p.reveal_input_menu(22);
        assert!(p.menu.is_some());
        assert!(p.focused_handoff_target().is_none());
        assert_eq!(p.react(Key::Ok, 100), Outcome::Stay);
        assert_eq!(p.react(Key::Back, 101), Outcome::Stay);
        let end = p.menu.as_ref().unwrap().ends_at.unwrap();
        p.settle(end);
        assert!(p.menu.is_none());
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Input);
    }

    #[test]
    fn neither_controls_panel_shows_missing_tv_values_as_defaults() {
        for grid in [GRID, QUICK_GRID] {
            let mut panel = panel();
            panel.grid = grid;
            let mut values = Controls::default();
            for cell in [Cell::Sound, Cell::Picture, Cell::Sleep] {
                assert_eq!(panel.tile_row(cell, &values).sub.as_deref(), Some("—"));
                assert!(!ControlCenter::value_ready(cell, &values));
            }
            assert!(!ControlCenter::value_ready(Cell::Backlight, &values));
            assert!(ControlCenter::value_ready(Cell::Input, &values));
            assert!(ControlCenter::value_ready(Cell::Clock, &values));
            assert!(ControlCenter::value_ready(Cell::Settings, &values));
            let input_row = grid.iter().position(|cells| cells.iter().any(|&(c, _)| c == Cell::Input)).unwrap();
            let input_index = grid[input_row].iter().position(|&(c, _)| c == Cell::Input).unwrap();
            panel.go_to(input_row, start_of(grid, input_row, input_index));
            assert_eq!(panel.caption(&values), Some((Cell::Input, "Inputs")));
            values.sound_output = Some("external_arc".into());
            assert_eq!(panel.tile_row(Cell::Sound, &values).sub.as_deref(), Some("HDMI ARC"));
            assert!(ControlCenter::value_ready(Cell::Sound, &values));
        }
    }

    #[test]
    fn the_panel_backdrop_excludes_controls_and_the_gaps_between_them() {
        let look = Look::defaults();
        let mut panel = ControlCenter::fresh(Kind::Controls, "auto", &look);
        assert!(!panel.backdrop_at(0.0, 0.0)); // No painted panel yet.
        panel.pointer_bounds.add([100.0, 100.0, 50.0, 100.0]);
        panel.pointer_bounds.add([170.0, 100.0, 50.0, 100.0]);
        assert!(!panel.backdrop_at(130.0, 120.0));
        assert!(!panel.backdrop_at(160.0, 120.0));
        assert!(panel.backdrop_at(90.0, 120.0));
        assert!(panel.backdrop_at(160.0, 200.0));
        panel.close(1, &look);
        assert!(!panel.backdrop_at(90.0, 120.0));
    }

    #[test]
    fn stacked_ink_scales_as_one_centred_group_with_the_plate_width() {
        let cy = 200.0;
        let upper = [-16.0, 0.0];
        let lower = [-17.0, 3.0];
        for base in [0.18, 0.62, 1.0] {
            let (w, h) = (198.0 * base, 90.0 * base);
            for lift in [1.0, 1.03, 1.07, 1.10] {
                let (fw, _) = focused_extent(w, h, lift, PressShape::Bar);
                let scale = focused_content_scale(base, w, fw);
                let [name, value] = stacked_label_baselines(cy, scale, upper, lower);
                let midpoint = (name + upper[0] * scale + value + lower[1] * scale) * 0.5;
                let gap = value + lower[0] * scale - (name + upper[1] * scale);
                assert!((midpoint - cy).abs() < 0.001);
                assert!((gap / scale - 9.4).abs() < 0.001);
                assert!((198.0 * scale - fw).abs() < 0.001);
            }
        }
    }

    #[test]
    fn home_shortcuts_cannot_steal_the_open_panel_hover_or_its_gaps() {
        let mut p = panel();
        p.pointer_bounds.add([1500.0, 160.0, 150.0, 85.0]);
        p.pointer_bounds.add([1660.0, 160.0, 150.0, 85.0]);
        p.pointer_hits.add(PointerTarget::Cell(0, 2), [1660.0, 160.0, 150.0, 85.0], None);
        assert!(p.allows_home_shortcuts_at(1750.0, 93.0));
        assert!(p.allows_home_shortcuts_at(1900.0, 0.0));
        for (x, y) in [(1690.0, 170.0), (1655.0, 180.0), (1500.0, 160.0)] {
            assert!(!p.allows_home_shortcuts_at(x, y));
        }
        assert!(p.pointer_hit(1655.0, 180.0).is_none(), "the gap belongs to the panel too");
        assert_eq!(p.pointer_hit(1690.0, 170.0), Some(PointerTarget::Cell(0, 2)));
        assert!(p.point(1690.0, 170.0, 100));
        assert!(!p.pointer_outside);
        p.close(101, &Look::defaults());
        assert!(!p.allows_home_shortcuts_at(1750.0, 93.0));
    }

    #[test]
    fn pointer_releases_control_lift_in_empty_space_but_keeps_the_dpad_cell() {
        for grid in [GRID, QUICK_GRID] {
            let mut panel = ControlCenter::fresh(Kind::Controls, "auto", &Look::defaults());
            panel.grid = grid;
            panel.pointer_hits.add(PointerTarget::Cell(0, 2), [10.0, 10.0, 20.0, 20.0], None);
            assert!(panel.point(20.0, 80.0, 100));
            assert!(panel.beads.iter().all(|b| b.lift.target() == 0.0));
            assert!(!panel.point(20.0, 80.0, 101));
            assert!(panel.point(20.0, 20.0, 110));
            assert!(panel.point(20.0, 80.0, 120));
            assert_eq!((panel.row, panel.x), (0, 2));
            assert_eq!(panel.react(Key::Ok, 130), Outcome::Stay);
            assert_eq!(panel.beads[panel.focused_bead().1].lift.target(), 1.0);
        }
    }

    #[test]
    fn closing_pinches_back_toward_its_button_and_is_gone_once_it_has_faded() {
        let look = Look::defaults();
        let mut panel = ControlCenter::fresh(Kind::Controls, "auto", &look);
        panel.close(1000, &look);
        assert!(panel.opened(1000) > 0.99);
        let half = 1000 + (look.cc_close_ms * 0.5) as u32;
        let place = panel.place(half);
        assert!(place.sy < place.sx, "it pinches top to bottom first");
        assert!(!panel.closed(half));
        assert!(panel.closed(1000 + (look.cc_close_ms * 0.55 + 1500.0) as u32));
    }

    #[test]
    fn control_content_appears_while_growing_and_fades_with_the_closing_panel() {
        let look = Look::defaults();
        let values = tvcontrols::values();
        for grid in [GRID, QUICK_GRID] {
            let mut panel = ControlCenter::fresh(Kind::Controls, "auto", &look);
            panel.grid = grid;
            // Close while the caption is still fading in. It must not brighten
            // or disappear independently as focus leaves the panel.
            panel.focus_caption.sample(Some((Cell::Art, "Screensaver")), 220.0, 1000);
            let close_at = 1060;
            let (caption, opacity) = panel.focus_caption.visible(close_at).unwrap();
            assert_eq!(caption, "Screensaver");
            assert!(opacity > 0.0 && opacity < 1.0);
            let place_before = panel.place(close_at);
            let reveal = panel.content_reveal(&place_before);
            assert_eq!(reveal, 1.0);
            panel.close(close_at, &look);
            let before_fade = close_at + 150;
            assert_eq!(panel.shown.at(before_fade), 1.0);
            let shrinking = panel.place(before_fade);
            assert!(shrinking.ink() < place_before.ink());
            assert_eq!(panel.content_reveal(&shrinking) * panel.opened(before_fade), reveal);
            assert_eq!(panel.animated_caption(&values, before_fade), Some((caption, opacity)));

            let during = close_at + (look.cc_close_ms * 0.55) as u32 + 75;
            assert!(panel.shown.at(during) > 0.0 && panel.shown.at(during) < 1.0);
            assert_eq!(panel.content_reveal(&panel.place(during)), reveal);
            assert!(panel.content_reveal(&panel.place(during)) * panel.opened(during) < reveal);
            assert_eq!(panel.animated_caption(&values, during), Some((caption, opacity)));
            assert!(panel.closed(close_at + 1600));
        }
    }

    #[test]
    fn interrupting_open_freezes_only_the_visible_amount_of_all_control_content() {
        let look = Look::defaults();
        for grid in [GRID, QUICK_GRID] {
            let mut panel = ControlCenter::fresh(Kind::Controls, "auto", &look);
            panel.grid = grid;
            let start = 1_000;
            let wait = 30.0;
            panel.pour(wait, start);
            let flat = start + wait as u32 + (look.cc_squash_ms / 2.0) as u32;
            assert_eq!(panel.content_reveal(&panel.place(flat)), 0.0);
            // Before the old delayed ink timer would have shown anything.
            let growing = start + wait as u32 + look.cc_squash_ms as u32 + 35;
            assert!(growing < start + wait as u32 + look.cc_ink_wait_ms as u32);
            let pose = panel.place(growing);
            let reveal = panel.content_reveal(&pose);
            assert!(reveal > 0.0 && reveal < 1.0);
            assert!(pose.ink() < 1.0);
            let visible = reveal * panel.opened(growing);
            panel.close(growing, &look);
            assert_eq!(panel.content_reveal(&panel.place(growing)) * panel.opened(growing), visible);
            assert_eq!(panel.content_reveal(&panel.place(growing + 150)), reveal);
        }
    }

    #[test]
    fn quick_backdrop_fades_in_and_clears_in_a_rendered_frame_before_quitting() {
        let look = Look::defaults();
        let mut panel = ControlCenter::quick(&look, 1_000);
        assert_eq!(panel.quick_backdrop_alpha_for_frame(1_000), 0.0);
        // Width has started to unfold, but the height has not grown yet.
        assert!(panel.open_x.at(1_050) > 0.0);
        assert_eq!(panel.open_y.at(1_050), 0.0);
        assert_eq!(panel.quick_backdrop_alpha_for_frame(1_050), 0.0);
        let early = panel.quick_backdrop_alpha_for_frame(1_100);
        let later = panel.quick_backdrop_alpha_for_frame(1_200);
        assert!(0.0 < early && early < later && later < 1.0);
        assert_eq!(panel.quick_backdrop_alpha_for_frame(1_900), 1.0);

        panel.close(2_000, &look);
        assert_eq!(panel.quick_backdrop_alpha_for_frame(2_000), 1.0);
        let fading = panel.quick_backdrop_alpha_for_frame(2_100);
        assert!(fading > 0.0 && fading < 1.0);
        // A finished timer alone is not a transparent frame.
        assert!(panel.quick_backdrop_waiting_for_clear_frame());
        assert_eq!(panel.quick_backdrop_alpha_for_frame(2_380), 0.0);
        assert!(!panel.quick_backdrop_waiting_for_clear_frame());
    }

    #[test]
    fn closing_quick_settings_during_entrance_does_not_jump_the_backdrop() {
        let look = Look::defaults();
        let mut panel = ControlCenter::quick(&look, 1_000);
        let current = panel.quick_backdrop_alpha_for_frame(1_125);
        assert!(current > 0.0 && current < 1.0);
        panel.close(1_125, &look);
        assert_eq!(panel.quick_backdrop_alpha_for_frame(1_125), current);
        let fading = panel.quick_backdrop_alpha_for_frame(1_200);
        assert!(fading > 0.0 && fading < current);
        assert_eq!(panel.quick_backdrop_alpha_for_frame(1_505), 0.0);
    }

    #[test]
    fn closing_quick_settings_before_height_grows_never_shows_a_backdrop() {
        let look = Look::defaults();
        let mut panel = ControlCenter::quick(&look, 1_000);
        panel.close(1_035, &look);
        assert!(panel.quick_backdrop_waiting_for_clear_frame());
        assert_eq!(panel.quick_backdrop_alpha_for_frame(1_035), 0.0);
        assert!(!panel.quick_backdrop_waiting_for_clear_frame());
        assert_eq!(panel.quick_backdrop_alpha_for_frame(1_120), 0.0);
    }

    #[test]
    fn quick_backdrop_never_pulses_as_the_panel_springs_settle() {
        let mut look = Look::defaults();
        look.cc_open_bounce = 0.7;
        let mut panel = ControlCenter::quick(&look, 1_000);
        let mut previous = 0.0;
        for time in (1_000..=3_000).step_by(8) {
            let alpha = panel.quick_backdrop_alpha_for_frame(time);
            assert!(alpha >= previous, "shade pulsed at {time}: {alpha} < {previous}");
            previous = alpha;
        }
        assert_eq!(previous, 1.0);
    }

    #[test]
    fn home_controls_do_not_gain_the_quick_settings_backdrop() {
        let look = Look::defaults();
        let mut panel = ControlCenter::new(Kind::Controls, "auto", &look, 0.0, 1602.0, 1_000);
        assert_eq!(panel.quick_backdrop_alpha_for_frame(1_125), 0.0);
        assert_eq!(panel.quick_backdrop_alpha_for_frame(1_900), 0.0);
        panel.close(2_000, &look);
        assert_eq!(panel.quick_backdrop_alpha_for_frame(2_100), 0.0);
        assert!(!panel.quick_backdrop_waiting_for_clear_frame());
    }

    #[test]
    fn a_new_panel_waits_for_the_drip_then_pours_out_row_by_row() {
        let look = Look::defaults();
        let panel = ControlCenter::new(Kind::Controls, "auto", &look, 200.0, 1602.0, 1000);
        assert_eq!(panel.opened(1100), 0.0);
        let early = 1000 + 200 + (look.cc_open_ms * 0.4) as u32;
        assert!(panel.rows_in[0].at(early) > panel.rows_in[3].at(early));
        assert!(panel.opened(3000) > 0.99);
    }

    #[test]
    fn quick_backdrop_stays_clear_through_readiness_and_the_start_of_panel_growth() {
        let look = Look::defaults();
        let mut panel = ControlCenter::fresh(Kind::Controls, "auto", &look);
        panel.grid = QUICK_GRID;
        panel.open_pending = Some((1_450, 0.0));
        panel.shown.set(0.0);
        assert_eq!(panel.quick_backdrop_alpha_for_frame(1_449), 0.0);
        assert_eq!(panel.open_wait_ms(1_450), None);
        assert_eq!(panel.quick_backdrop_alpha_for_frame(1_450), 0.0);
        assert_eq!(panel.quick_backdrop_alpha_for_frame(1_500), 0.0);
        assert!(panel.quick_backdrop_alpha_for_frame(1_550) > 0.0);
    }

    #[test]
    fn no_data_keeps_the_backdrop_and_panel_hidden_until_the_deadline() {
        let look = Look::defaults();
        let mut panel = ControlCenter::fresh(Kind::Controls, "auto", &look);
        panel.grid = QUICK_GRID;
        panel.open_pending = Some((1450, 0.0));
        panel.shown.set(0.0);
        assert_eq!(panel.quick_backdrop_alpha_for_frame(1200), 0.0);
        assert_eq!(panel.react(Key::Ok, 1200), Outcome::Stay);
        assert_eq!(panel.react(Key::Back, 1200), Outcome::Close);
        panel.close(1200, &look);
        assert!(panel.closed(1200));
        assert!(!panel.quick_backdrop_waiting_for_clear_frame());
    }

    #[test]
    fn control_bars_preserve_shape_and_their_existing_horizontal_growth_budget() {
        for (w, h, target) in [(198.0, 90.0, FOCUS_LIFT), (306.0, 90.0, FOCUS_LIFT),
            (414.0, 72.0, OPTION_LIFT), (306.0, 72.0, OPTION_LIFT), (160.0, 55.0, FOCUS_LIFT)] {
            for f in [0.0, 0.25, 0.6, 1.0, 1.04] {
                let lift = 1.0 + (target - 1.0) * f;
                let (fw, fh) = focused_extent(w, h, lift, PressShape::Bar);
                assert!(((fw - w) - h * (lift - 1.0)).abs() < 0.0001);
                assert!((fw / w - fh / h).abs() < 0.0001);
            }
        }
        let (short, _) = focused_extent(198.0, 90.0, FOCUS_LIFT, PressShape::Bar);
        let (long, _) = focused_extent(306.0, 90.0, FOCUS_LIFT, PressShape::Bar);
        let (w, h) = focused_extent(90.0, 90.0, FOCUS_LIFT, PressShape::Circle);
        assert!(w / 90.0 > short / 198.0 && short / 198.0 > long / 306.0);
        assert_eq!((w.round(), h.round()), (99.0, 99.0));
        assert_eq!(focused_extent(0.0, 90.0, FOCUS_LIFT, PressShape::Bar), (0.0, 90.0));
    }

    #[test]
    fn backlight_gains_height_uniformly_and_stays_clear_of_the_next_button() {
        let scaled = |w, f| focused_extent(w, 90.0, control_focus_lift(w, 90.0, f), PressShape::Bar);
        let (short_w, short_h) = scaled(198.0, 1.0);
        let (long_w, long_h) = scaled(306.0, 1.0);
        assert!((short_w - 210.0).abs() < 0.001);
        assert!((long_w - 321.0).abs() < 0.001);
        assert!((long_h / 90.0 - long_w / 306.0).abs() < 0.001);
        assert!((long_h - short_h).abs() < 1.1 && long_h < 99.0);
        assert!(scaled(306.0, 0.7).0 < long_w && long_w < scaled(306.0, 1.04).0);
        let (circle_w, _) = focused_extent(90.0, 90.0, control_focus_lift(90.0, 90.0, 1.0), PressShape::Circle);
        assert!((circle_w - 99.0).abs() < 0.001);
        let peak_short = scaled(198.0, 1.15).0 - 198.0;
        assert!(GAP - peak_short > 4.0, "even two overshooting neighbours keep a gap");
        let max_circle = (circle_w - 90.0) / 2.0;
        let max_long = (long_w - 306.0) / 2.0;
        assert!(GAP - 1.15 * (max_circle + max_long) > 2.0);
    }

    #[test]
    fn focused_menu_rows_gain_visible_width_without_closing_the_row_gap() {
        for w in [CONTROLS_W, INPUTS_W] {
            let (fw, fh) = focused_extent(w, OPT_H, OPTION_LIFT, PressShape::Bar);
            assert!((fw - w - 18.0).abs() < 0.001);
            assert!((fw / w - fh / OPT_H).abs() < 0.001);
            let peak = 1.0 + (OPTION_LIFT - 1.0) * 1.15;
            let (_, peak_h) = focused_extent(w, OPT_H, peak, PressShape::Bar);
            assert!(OPT_GAP - (peak_h - OPT_H) > 7.0);
        }
    }

    #[test]
    fn text_and_icon_use_the_same_uniform_focus_as_the_unpressed_plate() {
        for (w, h, lift) in [(306.0, 90.0, FOCUS_LIFT), (198.0, 90.0, FOCUS_LIFT),
            (414.0, 72.0, OPTION_LIFT), (306.0, 72.0, OPTION_LIFT), (210.0, 40.0, OPTION_LIFT)] {
            for (base_scale, progress) in [(1.0, 1.0), (0.56, 0.3), (1.0, 0.0)] {
                let (fw, fh) = focused_extent(w, h, 1.0 + (lift - 1.0) * progress, PressShape::Bar);
                let scale = focused_content_scale(base_scale, w, fw);
                assert!((scale / base_scale * w - fw).abs() < 0.0001);
                assert!((scale / base_scale * h - fh).abs() < 0.0001);
            }
        }
    }

    #[test]
    fn a_moved_option_collapses_into_the_already_focused_parent() {
        for grid in [GRID, QUICK_GRID] {
            for finish in [Key::Back, Key::Ok] {
                let mut p = panel();
                p.grid = grid;
                press(&mut p, &[Key::Right], 100);
                p.open_menu(Cell::Picture, 900);
                press(&mut p, &[Key::Down], 1800);
                let menu = p.menu.as_ref().unwrap();
                assert_ne!(menu.index, menu.chosen);
                assert!(menu.beads[menu.chosen].lift.at(2500) < 0.05);
                p.react(finish, 2500);
                let menu = p.menu.as_ref().unwrap();
                let end = menu.ends_at.unwrap();
                let (lift, focus) = menu.lift_and_focus(menu.chosen, end);
                let [w, h] = [2.0 * menu.home[2], 2.0 * menu.home[3]];
                let parent_lift = control_focus_lift(w, h, 1.0);
                assert!((focus - 1.0).abs() < 0.001);
                let expected = focused_extent(w, h, parent_lift, PressShape::for_button(w, h));
                let unit = Place { ox: 0.0, oy: 0.0, sx: 1.0, sy: 1.0 };
                assert_eq!(menu.row_extent(menu.chosen, w / 2.0, h / 2.0, &unit, lift, end), expected);
                p.settle(end);
                let focused = cell_index(p.grid, Cell::Picture);
                assert_eq!(p.focused_bead(), (0, focused));
                assert_eq!(p.beads[focused].lift.at(end), 1.0);
            }
        }
    }

    #[test]
    fn the_return_spring_targets_the_focused_size_without_replaying_panel_open() {
        let mut p = panel();
        let look = p.look.clone();
        let close = 2000;
        p.open_menu(Cell::Picture, 10);
        let menu = p.menu.as_ref().unwrap();
        let old = menu.tile;
        let [w, h] = [2.0 * menu.home[2], 2.0 * menu.home[3]];
        let from_lift = menu.lift_and_focus(menu.chosen, close).0;
        let from = focused_extent(2.0 * old[2].at(close), 2.0 * old[3].at(close), from_lift, PressShape::Bar);
        let to = focused_extent(w, h, control_focus_lift(w, h, 1.0), PressShape::Bar);
        p.close_menu(false, close);
        let m = p.menu.as_ref().unwrap();
        let landing = m.landing.as_ref().unwrap();
        assert_eq!(landing.at(close), Some([from.0, from.1]));
        assert_eq!(landing.at(close + 1000), Some([to.0, to.1]));
        for axis in 0..2 {
            let mut expected = Spring::still([from.0, from.1][axis]);
            expected.to([to.0, to.1][axis], look.cc_return_ms, look.cc_menu_bounce, close);
            let mut original = old[axis + 2];
            original.to(m.home[axis + 2], look.cc_return_ms, look.cc_menu_bounce, close);
            for delay in [0, 70, 170, 280, 500] {
                assert_eq!(landing.size[axis].at(close + delay), expected.at(close + delay));
                assert_eq!(m.tile[axis + 2].at(close + delay), original.at(close + delay));
            }
        }
        assert!((close..close + 500).any(|now| landing.at(now).unwrap()[0] < to.0),
            "the tile overshoots the focused size, rather than landing at the smaller unfocused size");
    }

    #[test]
    fn the_unmasked_backlight_art_keeps_the_original_fill_and_shadow() {
        let (w, h) = (300, 90);
        let pixels = backlight_fill_pixels(w, h, 0.5, 1.0);
        let white = |x: usize, y: usize| pixels[(y * w + x) * 4];
        let cover = |x: usize, y: usize| pixels[(y * w + x) * 4 + 3];
        assert!(white(140, 45) > 0);
        assert_eq!(white(160, 45), 0);
        assert!(cover(155, 45) > 0, "the fill throws a shadow past its end");
        assert_eq!(cover(250, 45), 0);
        assert!(cover(0, 0) > 0, "the live glass, not the texture, masks the round end");
    }

    fn panel() -> ControlCenter {
        ControlCenter::fresh(Kind::Controls, "auto", &Look::defaults())
    }

    fn press(panel: &mut ControlCenter, keys: &[Key], now: u32) -> Outcome {
        keys.iter().fold(Outcome::Stay, |_, key| panel.react(*key, now))
    }

    #[test]
    fn every_sleep_time_offered_is_one_the_tv_takes_and_the_list_is_no_longer_than_picture_modes() {
        assert!(SLEEP_CHOICES.iter().all(|m| crate::root::SLEEP_MINUTES.contains(m)));
        assert!(options(Cell::Sleep).len() <= options(Cell::Picture).len());
    }

    #[test]
    fn down_keeps_the_column_so_restart_leads_to_inputs_and_screen_off_to_the_backlight() {
        let mut p = panel();
        press(&mut p, &[Key::Down, Key::Down, Key::Right, Key::Right, Key::Right, Key::Right], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Restart);
        press(&mut p, &[Key::Down], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Input);
        press(&mut p, &[Key::Up, Key::Left], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::ScreenOff);
        press(&mut p, &[Key::Down], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Backlight);
    }

    #[test]
    fn control_captions_fade_in_and_out_on_dpad_and_pointer_focus() {
        let mut p = panel();
        let values = tvcontrols::values();
        assert_eq!(p.animated_caption(&values, 0), None);
        press(&mut p, &[Key::Down, Key::Down], 20);
        assert_eq!(p.animated_caption(&values, 20), Some(("Screensaver", 0.0)));
        let (_, opacity) = p.animated_caption(&values, 75).unwrap();
        assert!(opacity > 0.0 && opacity < 1.0);
        assert_eq!(p.animated_caption(&values, 500), Some(("Screensaver", 1.0)));

        p.pointer_hits.add(PointerTarget::Cell(2, 1), [100.0, 120.0, 90.0, 90.0], None);
        assert!(p.point(140.0, 150.0, 510));
        assert_eq!(p.animated_caption(&values, 510), Some(("Screensaver", 1.0)));
        let (outgoing, opacity) = p.animated_caption(&values, 565).unwrap();
        assert_eq!(outgoing, "Screensaver");
        assert!(opacity > 0.0 && opacity < 1.0);
        assert_eq!(p.animated_caption(&values, 621), Some(("Quick Settings", 0.0)));
        assert_eq!(p.animated_caption(&values, 900), Some(("Quick Settings", 1.0)));

        press(&mut p, &[Key::Up], 910);
        assert_eq!(p.animated_caption(&values, 910), Some(("Quick Settings", 1.0)));
        let (outgoing, opacity) = p.animated_caption(&values, 965).unwrap();
        assert_eq!(outgoing, "Quick Settings");
        assert!(opacity > 0.0 && opacity < 1.0);
        assert_eq!(p.animated_caption(&values, 1_021), None);
    }

    #[test]
    fn home_and_overlay_control_buttons_open_lg_quick_settings() {
        for grid in [GRID, QUICK_GRID] {
            let mut p = panel();
            p.grid = grid;
            let (row, col) = grid.iter().enumerate().find_map(|(row, cells)| {
                cells.iter().position(|&(cell, _)| cell == Cell::Settings).map(|col| (row, col))
            }).unwrap();
            let start = start_of(grid, row, col);
            p.go_to(row, start);
            assert_eq!(p.caption(&tvcontrols::values()), Some((Cell::Settings, "Quick Settings")));
            assert_eq!(p.react(Key::Ok, 0), Outcome::Action("quick-settings"));
            let at = cell_index(grid, Cell::Settings);
            assert!(p.beads[at].press.at(48) > 0.0);

            // Clicking uses this same OK path after focusing the painted tile.
            p.go_to(0, 2);
            p.pointer_hits.add(PointerTarget::Cell(row, start), [10.0, 10.0, 20.0, 20.0], None);
            assert!(p.point(20.0, 20.0, 5_000));
            assert_eq!(p.react(Key::Ok, 5_000), Outcome::Action("quick-settings"));
            assert!(p.beads[at].press.at(5_048) > 0.0);
        }
    }

    #[test]
    fn physical_release_runs_action_without_kicking_a_second_press() {
        let mut p = panel();
        let row = p.grid.iter().position(|cells| cells.contains(&(Cell::Art, 1))).unwrap();
        p.go_to(row, 0);
        let at = cell_index(p.grid, Cell::Art);
        p.begin_confirmation(100);
        let before = p.physical_depth((0, at), 148);
        assert!(before > 0.0);
        assert_eq!(p.react(Key::Ok, 148), Outcome::Action("art"));
        assert_eq!(p.beads[at].press.at(196), 0.0);
        assert!(p.release_confirmation(148));
        assert_eq!(p.physical_depth((0, at), 148), before);
        assert!(p.physical_depth((0, at), 280) > 0.0);
        assert_eq!(p.physical_depth((0, at), 363), 0.0);
    }

    #[test]
    fn handoff_feedback_does_not_activate_the_control_or_an_abandoned_focus() {
        for grid in [GRID, QUICK_GRID] {
            let mut p = panel();
            p.grid = grid;
            let row = grid.iter().position(|cells| cells.contains(&(Cell::Art, 1))).unwrap();
            p.go_to(row, 0);
            let target = p.focused_handoff_target().unwrap();
            assert_eq!(target, HandoffTarget::Screensaver);
            assert!(p.press_handoff_target(&target, 100));
            assert_eq!(p.focused_handoff_target(), Some(target.clone()));
            let at = cell_index(grid, Cell::Art);
            let speed = p.beads[at].press.speed(140);
            assert!(p.beads[at].press.at(140) > 0.0);
            assert!(speed > 0.0);
            assert_eq!(p.react(Key::Ok, 140), Outcome::Action("art"));
            assert_eq!(p.beads[at].press.speed(140), speed);

            p.go_to(row, 1);
            assert!(!p.press_handoff_target(&target, 150));
            assert_eq!(p.focused_handoff_target(), Some(HandoffTarget::QuickSettings));
            assert!(p.pointer_outside(150));
            assert_eq!(p.focused_handoff_target(), None);
        }
    }

    #[test]
    fn reduce_button_motion_only_removes_new_press_feedback() {
        let mut p = panel();
        assert_eq!(p.press(Cell::Art, 10), Outcome::Action("art"));
        let art = cell_index(p.grid, Cell::Art);
        assert!(p.beads[art].press.at(50) > 0.0);
        p.set_reduce_button_motion(true);
        assert_eq!(p.beads[art].press.at(50), 0.0);
        assert_eq!(p.press(Cell::Art, 90), Outcome::Action("art"));
        assert_eq!(p.beads[art].press.at(130), 0.0);

        assert_eq!(p.press(Cell::Clock, 200), Outcome::Stay);
        assert!(p.menu.is_some());
        assert!(p.beads[cell_index(p.grid, Cell::Clock)].press.at(240) > 0.0);
    }

    #[test]
    fn caption_fade_ignores_abandoned_targets_and_keeps_live_text_on_the_same_button() {
        let mut fade = CaptionFade::new();
        let a = Some((Cell::Art, "Screensaver"));
        let b = Some((Cell::Input, "Inputs"));
        let c = Some((Cell::Restart, "Restart"));
        assert_eq!(fade.sample(a, 220.0, 0), Some(("Screensaver", 0.0)));
        assert_eq!(fade.sample(a, 220.0, 400), Some(("Screensaver", 1.0)));
        fade.sample(b, 220.0, 410);
        assert_eq!(fade.sample(c, 220.0, 521), Some(("Restart", 0.0)));
        assert_eq!(fade.sample(c, 220.0, 900), Some(("Restart", 1.0)));
        assert_eq!(fade.sample(Some((Cell::Restart, "Press OK again")), 220.0, 910), Some(("Press OK again", 1.0)));
    }

    #[test]
    fn restart_restarts_only_on_a_second_ok() {
        let mut p = panel();
        p.grid = QUICK_GRID;
        press(&mut p, &[Key::Down, Key::Down, Key::Right, Key::Right, Key::Right], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Restart);
        assert_eq!(p.focused_handoff_target(), None);
        assert_eq!(press(&mut p, &[Key::Ok], 0), Outcome::Stay);
        assert!(p.beads[cell_index(p.grid, Cell::Restart)].press.at(48) > 0.0);
        assert_eq!(p.caption(&tvcontrols::values()).map(|(_, text)| text), Some("Press OK again"));
        assert_eq!(p.focused_handoff_target(), Some(HandoffTarget::Restart));
        press(&mut p, &[Key::Left, Key::Right], 0);
        assert_eq!(p.caption(&tvcontrols::values()).map(|(_, text)| text), Some("Restart"));
        assert_eq!(p.focused_handoff_target(), None);
        press(&mut p, &[Key::Left], 0);
        assert_eq!(p.focused_handoff_target(), Some(HandoffTarget::ScreenOff));
        press(&mut p, &[Key::Right], 0);
        press(&mut p, &[Key::Up], 0);
        assert_eq!(cell_at(p.grid, p.row, p.x).0, Cell::Input);
    }

    #[test]
    fn control_center_and_quick_settings_have_the_same_small_buttons_in_the_same_order_under_the_big_ones() {
        let small = |grid: Grid| grid.iter().find(|r| r.len() == COLUMNS).map(|r| r.iter().map(|c| c.0).collect::<Vec<_>>());
        let order = Some(vec![Cell::Art, Cell::Settings, Cell::ScreenOff, Cell::Restart]);
        assert_eq!(small(GRID), order);
        assert_eq!(small(QUICK_GRID), order);
        assert_eq!(QUICK_GRID.last().map(|r| r.len()), Some(COLUMNS));
        assert!(!QUICK_GRID.iter().flat_map(|r| r.iter()).any(|c| matches!(c.0, Cell::Clock | Cell::Sleep)));
    }

    #[test]
    fn quick_settings_sits_closer_to_the_corner_than_control_center() {
        let (quick, home) = (ControlCenter::quick(&Look::defaults(), 0), panel());
        assert!(quick.corner.0 < home.corner.0 && quick.corner.1 < home.corner.1);
    }

    #[test]
    fn up_past_the_top_closes_and_down_twice_at_the_bottom_goes_to_the_glass_bar() {
        assert_eq!(press(&mut panel(), &[Key::Up], 0), Outcome::Close);
        let mut p = panel();
        assert_eq!(press(&mut p, &[Key::Down, Key::Down, Key::Down, Key::Down], 5000), Outcome::Stay);
        assert_eq!(press(&mut p, &[Key::Down], 7000), Outcome::Stay);
        assert_eq!(press(&mut p, &[Key::Down], 7400), Outcome::CloseDown);
    }

    #[test]
    fn a_list_moves_as_soon_as_it_opens_and_a_clock_format_picked_comes_back_as_the_setting() {
        let mut p = panel();
        press(&mut p, &[Key::Down, Key::Ok], 0);
        assert_eq!(press(&mut p, &[Key::Down], 10), Outcome::Stay);
        assert_eq!(p.menu.as_ref().map(|m| m.index), Some(1));
        assert_eq!(press(&mut p, &[Key::Ok], 1000), Outcome::Setting("clockFormat", json!("12h")));
        assert_eq!(p.clock_format, "12h");
        press(&mut p, &[Key::Back], 2000);
        assert!(p.menu.is_none());
    }

    #[test]
    fn inputs_open_the_one_chosen_and_up_past_the_first_closes() {
        let mut p = ControlCenter::fresh(Kind::Inputs(Vec::new()), "auto", &Look::defaults());
        *p.inputs.lock().unwrap() = Some(vec![
            Input { app_id: "com.webos.app.livetv".into(), label: "Live TV".into(), icon: "tv.png".into() },
            Input { app_id: "com.webos.app.hdmi1".into(), label: "Chromecast".into(), icon: "HDMI_1.png".into() },
        ]);
        assert_eq!(press(&mut p, &[Key::Down, Key::Ok], 0), Outcome::Open("com.webos.app.hdmi1".into()));
        assert!(p.input_beads[1].press.at(48) > 0.0);
        assert_eq!(p.input_beads[0].press.at(48), 0.0);
        assert_eq!(press(&mut p, &[Key::Down], 5000), Outcome::Stay);
        assert_eq!(press(&mut p, &[Key::Down], 5100), Outcome::CloseDown);
        assert_eq!(press(&mut p, &[Key::Up, Key::Up], 9000), Outcome::Close);
    }

    #[test]
    fn an_input_handoff_target_checks_the_app_id_not_just_the_row() {
        let mut p = ControlCenter::fresh(Kind::Inputs(Vec::new()), "auto", &Look::defaults());
        let input = |id: &str| Input { app_id: id.into(), label: "Input".into(), icon: "tv.png".into() };
        *p.inputs.lock().unwrap() = Some(vec![input("com.webos.app.hdmi1")]);
        let old = p.focused_handoff_target().unwrap();
        *p.inputs.lock().unwrap() = Some(vec![input("com.webos.app.hdmi2")]);
        assert!(!p.press_handoff_target(&old, 1));
        assert!(p.input_beads.is_empty());
        let new = p.focused_handoff_target().unwrap();
        assert_eq!(new, HandoffTarget::Input { index: 0, app_id: "com.webos.app.hdmi2".into() });
        assert!(p.press_handoff_target(&new, 1));
        assert!(p.input_beads[0].press.at(49) > 0.0);
        assert_eq!(p.react(Key::Ok, 49), Outcome::Open("com.webos.app.hdmi2".into()));
    }
}
