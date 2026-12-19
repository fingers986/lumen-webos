mod anim;
mod apps;
mod bus;
mod card;
mod clock;
mod compose;
#[cfg(feature = "dev")]
mod control;
mod control_center;
mod control_cache;
mod curtain;
mod dock;
mod draw;
mod ffi;
mod folder;
mod gfx;
mod guide;
mod home;
mod lab;
mod liquid;
mod message;
mod live;
mod livetv;
mod inputs;
mod look;
mod picker;
mod preview;
mod pictures;
mod pointer;
mod root;
mod saver;
mod saver_mode;
mod settings;
mod settings_options;
mod settings_screen;
mod settings_tv;
mod side_apps;
mod shaders;
mod store;
mod text;
mod tile_motion;
mod tvcontrols;
mod thumbs;
mod util;
mod vector;
mod wallpaper;
mod weather;

use draw::{decoded, Decoded, Draw};
use ffi::*;
use gfx::{DESIGN_H, DESIGN_W};
use home::{Action, Home, Key, KeySource, Shown};
use look::Look;
use serde_json::{json, Value};
use settings::{ClockFormat, Settings};
use std::collections::{HashMap, HashSet};
use std::ffi::{c_int, CStr, CString};
use std::sync::Mutex;
use std::time::Instant;
use util::status_kb;

pub const APP_ID: &str = "com.fingers986.lumen.native";
pub const LEGACY_APP_ID: &str = "com.samrenfrew.lumen.native";
const OPEN_APPS_READ_MS: [u64; 2] = [1500, 5000];
const WEBOS_BACK_SCANCODE: c_int = 482;
// From LG's SDL_webOS.h and xkbcommon-webos-keysyms.h, respectively.
const WEBOS_CURSOR_SHOW_SCANCODE: c_int = 484;
const WEBOS_CURSOR_HIDE_SCANCODE: c_int = 485;
const WEBOS_CURSOR_SHOW_KEYSYM: i32 = 0x0120_0201;
const WEBOS_CURSOR_HIDE_KEYSYM: i32 = 0x0120_0202;
const SDL_SCANCODE_MASK: i32 = 1 << 30;
const SHELL_FULL_SCREEN: c_int = 3;
const LAUNCH: &str = "luna://com.webos.applicationManager/launch";
const LAUNCH_POINTS: &str = "luna://com.webos.applicationManager/listLaunchPoints";
const REGISTER: &str = "luna://com.webos.applicationManager/registerApp";
const PREFERENCES: &str = "luna://com.webos.service.systemservice/getPreferences";
const SETTINGS_FILE: &str = "lumen-config.json";
const APP_BADGES_FILE: &str = "app-badges.json";
const LIST_INSTALLED_APPS: &str = "luna://com.webos.applicationManager/listApps";
const LAUNCH_POINTS_FILE: &str = "launch-points.json";
const LOOK_FILE: &str = "look";
const MANUAL_OPEN_FILE: &str = "manual-open";
const APPS_WITHOUT_SETTINGS: usize = 24;
const PLAIN_W: i32 = 384;
const PLAIN_H: i32 = 216;
const BOOT_WINDOW_MS: u128 = 5000;
const HOME_DOCK_IDLE_MS: u32 = 30_000;
const HOME_TILE_HOLD_MS: u32 = 300;
const SHOT_SETTLED_MS: u32 = 100_000;
const FIXED_UNIX_NOW: u64 = 1_795_555_020;
const SHOT_MAY_DIFFER_BY: i32 = 8;
const SHOT_PIXELS_THAT_MAY_DIFFER: usize = 200;

type Job = Box<dyn FnOnce(&mut App) + Send>;
static INBOX: Mutex<Vec<Job>> = Mutex::new(Vec::new());

pub fn post(job: impl FnOnce(&mut App) + Send + 'static) {
    if let Ok(mut inbox) = INBOX.lock() {
        inbox.push(Box::new(job));
    }
    let mut wake = SDL_Event { padding: [0; 7] };
    wake.kind = SDL_USEREVENT;
    unsafe { SDL_PushEvent(&mut wake) };
}

pub fn wake() {
    post(|app| app.redraw = true);
}

pub fn toast(text: String, error: bool) {
    post(move |app| {
        app.home.toast(&text, error, ticks());
        app.redraw = true;
    });
}

// Cursor taps match the actual surface and target at both ends of the press.
// In particular, do not translate blank-space presses into OK on stale focus.
#[derive(Clone, Copy, Debug, PartialEq)]
enum PointerClick {
    Home(home::HomePointerTarget),
    HomeMenuBackdrop(u32),
    ReorderDrop(ConfirmSurface),
    Dock(home::HomePointerTarget),
    Guide(guide::GuidePointerTarget),
    Settings(settings_screen::PointerTarget),
    Panel(control_center::PointerTarget),
    PanelShortcut(home::HomePointerTarget),
    Backdrop(Option<side_apps::Side>),
    Saver(Key),
    Lab(lab::PointerTarget),
}

impl PointerClick {
    fn is_settings_tile(self) -> bool {
        matches!(self, Self::Settings(settings_screen::PointerTarget::Grid(_) | settings_screen::PointerTarget::Wallpaper(_)))
    }
}

#[derive(Debug, PartialEq)]
enum PanelShortcutHandoff {
    Toggle,
    Open(Action),
}

fn panel_shortcut_handoff(action: Option<Action>) -> Option<PanelShortcutHandoff> {
    match action? {
        Action::Top("controls") => Some(PanelShortcutHandoff::Toggle),
        action @ Action::Top("settings" | "notifications") => Some(PanelShortcutHandoff::Open(action)),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct PointerPress {
    target: PointerClick,
    start: (f32, f32),
    current: (f32, f32),
    button: u8,
    at: u32,
}

const MAX_TAP_DRIFT: f32 = 18.0;

impl PointerPress {
    fn new(target: PointerClick, start: (f32, f32), button: u8, at: u32) -> Self {
        Self { target, start, current: start, button, at }
    }

    fn near(&self, point: (f32, f32)) -> bool {
        (self.start.0 - point.0).hypot(self.start.1 - point.1) <= MAX_TAP_DRIFT
    }

    fn releases_on(&self, target: Option<PointerClick>, point: (f32, f32), button: u8) -> bool {
        self.button == button && self.near(point) && Some(self.target) == target
    }
}

// None means the hold has reached its threshold and should fire now.
fn hold_time_left(since: u32, now: u32, threshold: u32) -> Option<u32> {
    let left = threshold.saturating_sub(now.wrapping_sub(since));
    (left > 0).then_some(left)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ConfirmSurface { Home, Dock, Settings, Panel, Guide, Lab, Saver }

struct PendingTileLaunch {
    id: String,
    surface: ConfirmSurface,
    released_at: u32,
}

impl PendingTileLaunch {
    fn wait(&self, now: u32) -> Option<u32> {
        hold_time_left(self.released_at, now, anim::TILE_RELEASE_MS)
    }
}

#[derive(Clone, Copy)]
struct RemoteConfirm {
    surface: ConfirmSurface,
    settings_tile: bool,
}

impl RemoteConfirm {
    fn accepts_release(self, current: Option<ConfirmSurface>, same_settings_tile: bool) -> bool {
        current == Some(self.surface) && (!self.settings_tile || same_settings_tile)
    }
}

#[derive(Clone, Copy)]
struct RemoteHold {
    since: u32,
    threshold: u32,
}

impl RemoteHold {
    fn start(since: u32, context_menu: bool) -> Self {
        let threshold = if context_menu { HOME_TILE_HOLD_MS } else { home::HOLD_MS };
        Self { since, threshold }
    }

    fn wait_ms(self, now: u32) -> Option<u32> {
        hold_time_left(self.since, now, self.threshold)
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct SettingsRefresh {
    apps: bool,
    live: bool,
    clock: bool,
    wallpaper: bool,
    wallpaper_fetch: bool,
    weather: bool,
    recents: bool,
}

impl SettingsRefresh {
    fn between(before: &Settings, after: &Settings) -> Self {
        let source = before.wallpaper_type != after.wallpaper_type;
        let city = before.weather_city != after.weather_city;
        Self {
            apps: before.app_ids != after.app_ids || before.app_ids_explicit_empty != after.app_ids_explicit_empty || before.folders != after.folders || before.first_row != after.first_row,
            live: before.live_tv_row != after.live_tv_row || before.live_channels != after.live_channels,
            clock: before.clock_format != after.clock_format || before.show_am_pm != after.show_am_pm,
            wallpaper: source || before.wallpaper_dim != after.wallpaper_dim
                || before.print_look != after.print_look || before.captions != after.captions,
            wallpaper_fetch: source || before.wallpaper_picks != after.wallpaper_picks
                || before.new_wallpaper_on_launch != after.new_wallpaper_on_launch
                || (after.wallpaper_type == "immich" && (before.immich_picks != after.immich_picks
                    || before.immich_recent_days != after.immich_recent_days)),
            weather: city || before.show_weather != after.show_weather || before.home_forecast != after.home_forecast
                || before.saver_forecast != after.saver_forecast,
            recents: !before.show_recents && after.show_recents,
        }
    }
}

struct HomeOrderPreview {
    moving: String,
    original: Vec<String>,
    proposed: Vec<String>,
}

impl HomeOrderPreview {
    fn confirmed(self, commit: bool) -> Option<Vec<String>> {
        (commit && self.original != self.proposed).then_some(self.proposed)
    }
}

// Reorder only the visible top-level apps. Hidden, unavailable and folder
// entries keep their slots in appIds rather than being appended or discarded.
fn preview_app_order(order: &[String], visible: &HashSet<String>, id: &str, by: isize) -> Option<Vec<String>> {
    let shown: Vec<String> = order.iter().filter(|app| visible.contains(*app)).cloned().collect();
    let mut moved = home::moved_in_order(&shown, id, by)?.into_iter();
    Some(order.iter().map(|app| {
        if visible.contains(app) { moved.next().expect("same number of visible apps") } else { app.clone() }
    }).collect())
}

fn wheel_rows(y: i32, direction: u32) -> i32 {
    // SDL reports positive y as up; a flipped device reverses it.
    if direction == SDL_MOUSEWHEEL_FLIPPED { y } else { y.saturating_neg() }
}

fn is_cursor_visibility_event(event: &SDL_Event) -> bool {
    // The compositor can send these as keys after hiding the pointer itself.
    // They are neither remote presses nor a reason to change Lumen's focus.
    unsafe {
        if !matches!(event.kind, SDL_KEYDOWN | SDL_KEYUP) {
            return false;
        }
        let sym = event.key.keysym.sym;
        let scancode = event.key.keysym.scancode;
        matches!(scancode, WEBOS_CURSOR_SHOW_SCANCODE | WEBOS_CURSOR_HIDE_SCANCODE)
            || matches!(sym, WEBOS_CURSOR_SHOW_KEYSYM | WEBOS_CURSOR_HIDE_KEYSYM)
            || ((sym & SDL_SCANCODE_MASK) != 0
                && matches!(sym & !SDL_SCANCODE_MASK, WEBOS_CURSOR_SHOW_SCANCODE | WEBOS_CURSOR_HIDE_SCANCODE))
    }
}

fn has_pointer_motion(event: &SDL_Event) -> bool {
    unsafe { event.kind == SDL_MOUSEMOTION && (event.motion.xrel != 0 || event.motion.yrel != 0) }
}

fn is_saver_dismiss_input(event: &SDL_Event, saver_open: bool) -> bool {
    unsafe {
        match event.kind {
            // When a saver is already open, let its existing photo controls handle Left/Right.
            SDL_KEYDOWN => {
                let keysym = event.key.keysym;
                !is_cursor_visibility_event(event) && (keysym.sym != 0 || keysym.scancode != 0)
                    && (!saver_open || !matches!(keysym.sym, SDLK_LEFT | SDLK_RIGHT))
            }
            SDL_MOUSEBUTTONDOWN => true,
            SDL_MOUSEMOTION => has_pointer_motion(event),
            SDL_MOUSEWHEEL => event.wheel.x != 0 || event.wheel.y != 0,
            // Ignore focus notifications, synthetic zero movement and release of
            // the button that may have opened the screensaver.
            _ => false,
        }
    }
}

// Count only uninterrupted time on an eligible Home, independent of the screensaver.
fn home_idle_left(since: &mut Option<u32>, eligible: bool, now: u32) -> Option<u32> {
    if !eligible {
        *since = None;
        return None;
    }
    Some(HOME_DOCK_IDLE_MS.saturating_sub(now.wrapping_sub(*since.get_or_insert(now))))
}

fn append_installed_apps(before: &[apps::App], after: &[apps::App], settings: &Settings) -> Option<Vec<String>> {
    // No previous roster on a first run: let Home choose its normal initial order.
    if before.is_empty() {
        return None;
    }
    let previous: HashSet<&str> = before.iter().map(|app| app.id.as_str()).collect();
    let mut order = effective_home_order(settings, before);
    let mut placed: HashSet<String> = order.iter().cloned()
        .chain(settings.folders.iter().flat_map(|folder| folder.app_ids.iter().cloned())).collect();
    let len = order.len();
    for app in after {
        let id = &app.id;
        if !previous.contains(id.as_str()) && !id.starts_with("lumen:") && id != side_apps::OVERLAY_APP_ID && placed.insert(id.clone()) {
            order.push(id.clone());
        }
    }
    (len != order.len()).then_some(order)
}

pub struct App {
    window: *mut SDL_Window,
    draw: Draw,
    home: Home,
    panel: Option<control_center::ControlCenter>,
    screen: Option<settings_screen::SettingsScreen>,
    settings_jobs: settings_tv::Shared,
    lab: Option<lab::Lab>,
    saver: Option<saver::Saver>,
    saver_at: Option<u32>,
    alone: bool,
    guide: Option<guide::Guide>,
    curtain: Option<curtain::Curtain>,
    live: live::Live,
    over_live_tv: bool,
    side: Option<side_apps::Side>,
    quit_at: Option<u32>,
    dock_exit_waiting: Option<(usize, home::DockExit)>,
    settings: Settings,
    saved: Value,
    known: Vec<apps::Known>,
    launch_points: Value,
    launch_points_in_flight: bool,
    app_watch_started: bool,
    app_watch: apps::AppWatch,
    launch_points_pending: Option<Value>,
    initial_settings_ready: bool,
    icons_asked_for: HashSet<String>,
    tv_clock_is_24_hour: bool,
    fixed_clock: Option<(String, String)>,
    fetching_wallpaper: bool,
    fetch_wallpapers: bool,
    weather_asked_at: Option<Instant>,
    wallpaper_clock: wallpaper::HomeClock,
    held_since: Option<RemoteHold>,
    remote_confirm: Option<RemoteConfirm>,
    hold_context: Option<(bool, String)>,
    pointer_press: Option<PointerPress>,
    pending_tile_launch: Option<PendingTileLaunch>,
    pending_home_button: Option<(home::HomePointerTarget, u32, KeySource)>,
    notification_probe_at: Option<u32>,
    notification_probe_active: bool,
    opening_notifications: bool,
    pending_panel_button: Option<(control_center::HandoffTarget, u32)>,
    input_shortcut_request: Option<std::sync::Arc<()>>,
    pending_lab_open: Option<u32>,
    pointer_entry_pending: bool,
    reorder_arrows: u8,
    home_order_preview: Option<HomeOrderPreview>,
    touched_at: u32,
    home_idle_since: Option<u32>,
    preview: preview::Preview,
    placed_video: Option<[i32; 4]>,
    hold_fired: bool,
    frames: std::collections::VecDeque<(u32, f32)>,
    shown_once: bool,
    hidden: bool,
    redraw: bool,
    running: bool,
    began: Instant,
    boot: Vec<String>,
    boot_written: bool,
}

fn ticks() -> u32 {
    unsafe { SDL_GetTicks() }
}

fn sdl_error() -> String {
    unsafe { CStr::from_ptr(SDL_GetError()) }.to_string_lossy().into_owned()
}

fn gl_string(name: GLenum) -> String {
    let s = unsafe { glGetString(name) };
    if s.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned()
}

fn key_of(sym: i32, scancode: c_int) -> Option<Key> {
    Some(match sym {
        SDLK_0..=SDLK_9 => Key::Digit((sym - SDLK_0) as usize),
        SDLK_KP_0 => Key::Digit(0),
        _ if (SDLK_KP_1..SDLK_KP_1 + 9).contains(&sym) => Key::Digit((sym - SDLK_KP_1 + 1) as usize),
        SDLK_LEFT => Key::Left,
        SDLK_RIGHT => Key::Right,
        SDLK_UP => Key::Up,
        SDLK_DOWN => Key::Down,
        SDLK_RETURN | SDLK_KP_ENTER => Key::Ok,
        SDLK_ESCAPE | SDLK_BACKSPACE | SDLK_AC_BACK => Key::Back,
        _ if scancode == WEBOS_BACK_SCANCODE => Key::Back,
        _ => return None,
    })
}

fn key_named(name: &str) -> Option<Key> {
    Some(match name {
        "left" => Key::Left,
        "right" => Key::Right,
        "up" => Key::Up,
        "down" => Key::Down,
        "ok" | "enter" => Key::Ok,
        "back" => Key::Back,
        digit if digit.len() == 1 && ("0"..="9").contains(&digit) => Key::Digit(digit.parse().unwrap_or(0)),
        _ => return None,
    })
}

fn glyph_of(icon: &apps::Icon) -> Option<&'static str> {
    match icon {
        apps::Icon::Glyph(path) => Some(path),
        _ => None,
    }
}

fn effective_home_order(settings: &Settings, listed: &[apps::App]) -> Vec<String> {
    if settings.uses_default_home_order() {
        listed.iter().take(APPS_WITHOUT_SETTINGS).map(|app| app.id.clone()).collect()
    } else {
        settings.app_ids.clone()
    }
}

fn set_home_order(config: &mut serde_json::Map<String, Value>, order: Vec<String>) {
    // Older settings use a missing or empty appIds list for automatic selection.
    // Mark only deliberately empty lists so existing layouts keep their meaning.
    store_home_order(config, json!(order));
}

fn store_home_order(config: &mut serde_json::Map<String, Value>, ids: Value) {
    if ids.as_array().is_some_and(Vec::is_empty) {
        config.insert("appIdsExplicitEmpty".into(), json!(true));
    } else {
        config.remove("appIdsExplicitEmpty");
    }
    config.insert("appIds".into(), ids);
}

fn prune_folder_membership(config: &mut serde_json::Map<String, Value>, id: &str, order: Vec<String>) {
    config.insert("appIds".into(), json!(order));
    strip_from_folders(config, id);
    // Count the remaining slots after removing any final folder token.
    let ids = config.remove("appIds").expect("home order was just stored");
    store_home_order(config, ids);
}

fn remove_from_home(config: &mut serde_json::Map<String, Value>, id: &str, mut order: Vec<String>) {
    order.retain(|slot| slot.as_str() != id);
    prune_folder_membership(config, id, order);
}

fn take_out_of_folder(config: &mut serde_json::Map<String, Value>, id: &str, mut order: Vec<String>) -> bool {
    let Some(folders) = config.get("folders").and_then(Value::as_array) else { return false; };
    let Some(parent) = folders.iter().find(|folder| folder["appIds"].as_array()
        .is_some_and(|ids| ids.iter().any(|item| item.as_str() == Some(id))))
        .and_then(|folder| folder["name"].as_str()) else { return false; };
    if !order.iter().any(|item| item.as_str() == id) {
        // Home appends folders that have never had a stored root slot.
        // Preserve that visible ordering before placing the extracted tile.
        for folder in folders.iter().filter_map(|f| f["name"].as_str()) {
            let slot = format!("folder:{folder}");
            if !order.contains(&slot) { order.push(slot); }
        }
        let slot = format!("folder:{parent}");
        let after = order.iter().position(|item| item == &slot).map_or(order.len(), |i| i + 1);
        order.insert(after, id.to_owned());
    }
    // If this was the last member, removing the folder token leaves the
    // app in its old place, or exactly where the folder was if it had no slot.
    prune_folder_membership(config, id, order);
    true
}

fn strip_from_folders(config: &mut serde_json::Map<String, Value>, id: &str) {
    let Some(folders) = config.get_mut("folders").and_then(Value::as_array_mut) else { return };
    for folder in folders.iter_mut() {
        if let Some(ids) = folder["appIds"].as_array_mut() {
            ids.retain(|x| x.as_str() != Some(id));
        }
    }
    folders.retain(|f| f["appIds"].as_array().is_some_and(|ids| !ids.is_empty()));
    let folder_ids: HashSet<String> = folders.iter().filter_map(|f| f["name"].as_str())
        .map(|name| format!("folder:{name}")).collect();
    if let Some(app_order) = config.get_mut("appIds").and_then(Value::as_array_mut) {
        app_order.retain(|item| item.as_str().is_none_or(|id| !id.starts_with("folder:") || folder_ids.contains(id)));
    }
}

fn set_folder_order(config: &mut serde_json::Map<String, Value>, name: &str, order: &[String]) -> bool {
    let Some(ids) = config.get_mut("folders").and_then(Value::as_array_mut)
        .and_then(|all| all.iter_mut().find(|f| f["name"].as_str() == Some(name)))
        .and_then(|folder| folder["appIds"].as_array_mut()) else { return false; };
    let visible: HashSet<&str> = order.iter().map(String::as_str).collect();
    if visible.len() != order.len()
        || ids.iter().filter(|v| v.as_str().is_some_and(|id| visible.contains(id))).count() != order.len()
        || !visible.iter().all(|id| ids.iter().any(|v| v.as_str() == Some(*id)))
    { return false; }
    // Keep unavailable apps at their original slots; never drop or add a member.
    let mut ordered = order.iter();
    for id in ids {
        if id.as_str().is_some_and(|id| visible.contains(id)) {
            *id = json!(ordered.next().expect("same number of visible folder apps"));
        }
    }
    true
}

fn move_app_to_folder(config: &mut serde_json::Map<String, Value>, id: &str, name: &str, create: bool) -> bool {
    let existing = config.get("folders").and_then(Value::as_array)
        .and_then(|all| all.iter().find(|f| f["name"].as_str() == Some(name)));
    if create {
        if settings::folder_name_error(&Value::Object(config.clone()), None, name).is_some() {
            return false;
        }
    } else if existing.is_none_or(|folder| !folder["appIds"].is_array()) {
        return false;
    } else if existing.is_some_and(|folder| folder["appIds"].as_array()
        .is_some_and(|ids| ids.iter().any(|item| item.as_str() == Some(id)))) {
        return true;
    }
    strip_from_folders(config, id);
    let folders = config.entry("folders").or_insert_with(|| json!([]));
    if !folders.is_array() { *folders = json!([]); }
    let folders = folders.as_array_mut().expect("folder array");
    if create {
        folders.push(json!({"name": name, "appIds": [id]}));
    } else if let Some(ids) = folders.iter_mut().find(|f| f["name"].as_str() == Some(name))
        .and_then(|f| f["appIds"].as_array_mut())
    {
        ids.push(json!(id));
    }
    true
}

fn move_into_folder(
    config: &mut serde_json::Map<String, Value>,
    id: &str,
    name: &str,
    create: bool,
    automatic: Option<Vec<String>>,
) -> bool {
    if !move_app_to_folder(config, id, name, create) {
        return false;
    }
    if let Some(order) = automatic {
        set_home_order(config, order);
    }
    true
}

pub fn launch_view(launch_argument: &str) -> Option<String> {
    let launch: Value = serde_json::from_str(launch_argument).ok()?;
    launch["parameters"]["view"].as_str().map(String::from)
}

pub fn launched_as(launch_argument: &str) -> Option<String> {
    let launch: Value = serde_json::from_str(launch_argument).ok()?;
    launch["appId"].as_str().map(String::from)
}

impl App {
    fn on_its_own(&self) -> bool {
        self.alone || self.side.is_some()
    }

    fn mark(&mut self, stage: &str) {
        let at = self.began.elapsed().as_millis();
        if at < BOOT_WINDOW_MS {
            self.boot.push(format!("{stage} {at}"));
        }
    }

    fn write_boot_line(&mut self) {
        self.boot_written = true;
        let line = format!("boot native{} {}, RSS {} kB", self.side.map_or(String::new(), |s| format!(" {}", s.name())), self.boot.join(", "), status_kb("VmRSS"));
        note!("{}", line);
        root::append_log(&format!("{} {}\n", util::utc_stamp(clock::unix_now()), line));
    }

    fn load_kept(&mut self) {
        self.known = apps::catalogue(&std::fs::read_to_string(format!("{}/assets/catalog.tsv", self.draw.app_dir)).unwrap_or_default());
        if let Some(text) = store::read(SETTINGS_FILE) {
            if let Some(kept) = Settings::parse(&text) {
                self.settings = kept;
                self.saved = serde_json::from_str(&text).unwrap_or(Value::Null);
            }
        }
        self.home.app_badges = store::read(APP_BADGES_FILE).and_then(|text| apps::AppBadges::kept(&text)).unwrap_or_default();
        self.home.weather = weather::kept(&self.settings.weather_city);
        self.launch_points = store::read(LAUNCH_POINTS_FILE).and_then(|text| serde_json::from_str(&text).ok()).unwrap_or(Value::Null);
        if self.settings.new_wallpaper_on_launch {
            wallpaper::promote_next();
        }
        self.show_wallpaper();
        self.mark("wallpaper");
        self.live.load_kept();
        self.show_apps();
        self.tick_clock();
        self.show_live();
    }

    fn show_wallpaper(&mut self) {
        self.home.print_idle = self.settings.print_look.ambient();
        if self.settings.wallpaper_type == "plain" {
            self.home.night = self.is_night();
            self.home.print = false;
            let (w, h) = (PLAIN_W, PLAIN_H);
            let fade = self.shown_once;
            self.home.set_wallpaper(&mut self.draw, &Decoded { rgba: wallpaper::plain(w, h), w, h }, fade, ticks());
            self.home.caption = None;
            self.redraw = true;
            return;
        }
        let bundled = format!("{}/wallpaper.jpg", self.draw.app_dir);
        let kept = decoded(&store::path(wallpaper::SHOWN));
        let from_store = kept.is_some();
        let Some(picture) = kept.or_else(|| decoded(&bundled)) else { return note!("wallpaper: none could be read") };
        self.home.night = self.is_night();
        self.home.print = self.settings.print_look.wallpaper();
        let fade = self.shown_once;
        self.home.set_wallpaper(&mut self.draw, &picture, fade, ticks());
        let listed = std::fs::read_to_string(format!("{}/assets/wallpapers.tsv", self.draw.app_dir)).unwrap_or_default();
        let pick = if from_store { store::read(wallpaper::SHOWN_PICK) } else { None };
        self.home.caption = pick.and_then(|pick| wallpaper::caption_of(&listed, pick.trim())).filter(|_| self.settings.captions);
        self.redraw = true;
    }

    fn icon_file(&mut self, icon: &apps::Icon, to_copy: &mut Vec<(String, String)>) -> Option<String> {
        match icon {
            apps::Icon::Bundled(file) => Some(format!("{}/icons/apps/{}", self.draw.app_dir, file)),
            apps::Icon::Glyph(path) if *path == home::INPUTS => Some(format!("{}/icons/inputs/{}", self.draw.app_dir, inputs::HDMI_ICON)),
            apps::Icon::Glyph(_) | apps::Icon::Missing => None,
            apps::Icon::OnTv(path) => {
                let name = apps::kept_icon_name(path);
                let kept = store::path(&format!("icons/{name}"));
                if std::fs::File::open(&kept).is_ok() {
                    return Some(kept);
                }
                if std::fs::File::open(path).is_ok() {
                    return Some(path.clone());
                }
                if self.icons_asked_for.insert(path.clone()) {
                    to_copy.push((path.clone(), name));
                }
                None
            }
        }
    }

    fn show_apps(&mut self) {
        self.show_apps_ordering(false);
    }

    fn show_apps_ordering(&mut self, animate_order: bool) {
        if self.on_its_own() && self.side != Some(side_apps::Side::Dock) {
            return;
        }
        let listed = apps::listed(&self.launch_points, &self.known);
        let ids = self.home_order_preview.as_ref().map_or(self.settings.app_ids.as_slice(), |draft| &draft.proposed);
        let chosen = if self.home_order_preview.is_none() && self.settings.uses_default_home_order() {
            listed.iter().take(APPS_WITHOUT_SETTINGS).cloned().collect()
        } else {
            apps::in_order(&listed, ids)
        };
        let places: HashMap<String, usize> = ids.iter().cloned().enumerate().rev().map(|(i, id)| (id, i)).collect();
        let mut to_copy = Vec::new();
        let in_folder: Vec<String> = self.settings.folders.iter().flat_map(|f| f.app_ids.iter().cloned()).collect();
        let mut shown: Vec<Shown> = Vec::new();
        for app in chosen.into_iter().filter(|app| !in_folder.contains(&app.id)) {
            shown.push(Shown { icon_file: self.icon_file(&app.icon, &mut to_copy), glyph: glyph_of(&app.icon), id: app.id, title: app.title, color: app.color, inside: None });
        }
        for folder in self.settings.folders.clone() {
            let mut inside = Vec::new();
            for app in apps::in_order(&listed, &folder.app_ids) {
                inside.push(Shown { icon_file: self.icon_file(&app.icon, &mut to_copy), glyph: glyph_of(&app.icon), id: app.id, title: app.title, color: app.color, inside: None });
            }
            if !inside.is_empty() {
                shown.push(Shown { id: format!("folder:{}", folder.name), title: folder.name, icon_file: None, glyph: None, color: None, inside: Some(inside) });
            }
        }
        // Prior configs contain only app IDs: any new folder still starts at the end.
        // Once a folder is moved, its token participates in exactly the same order.
        shown.sort_by_key(|item| places.get(item.id.as_str()).copied().unwrap_or(usize::MAX));
        self.home.folder_targets = self.settings.folders.iter().filter(|folder| !folder.app_ids.is_empty())
            .map(|folder| folder.name.clone()).collect();
        self.apply_home_preferences();
        self.home.set_apps(&mut self.draw, shown, self.settings.first_row, ticks(), animate_order);
        if self.home_order_preview.is_some() && !self.home.reordering() {
            self.home_order_preview = None;
            return self.show_apps();
        }
        self.show_live();
        self.redraw = true;
        if !to_copy.is_empty() {
            note!("icons: asking for {} the app cannot read", to_copy.len());
            root::copy_icons(&to_copy, &store::path("icons"), |copied| match copied {
                Ok(_) => post(|app| app.show_apps()),
                Err(why) => note!("icons: {}", why),
            });
        }
    }

    fn apply_home_preferences(&mut self) {
        self.home.reduce_motion = self.settings.reduce_motion;
        if let Some(panel) = self.panel.as_mut() {
            panel.set_reduce_button_motion(self.settings.reduce_motion);
        }
        if let Some(lab) = self.lab.as_mut() {
            lab.set_reduce_motion(self.settings.reduce_motion);
        }
        let liquid = self.settings.liquid_glass && self.side != Some(side_apps::Side::Dock);
        if self.draw.liquid != liquid {
            self.draw.liquid = liquid;
            self.home.look_changed(&mut self.draw);
        }
        self.home.hide_names = self.settings.hide_names;
        if !self.settings.show_recents {
            self.home.open_apps.clear();
        }
        self.home.weather_line = self.settings.show_weather;
        self.home.forecast = self.settings.home_forecast;
    }

    fn is_night(&self) -> bool {
        let hour = clock::local(clock::unix_now()).hour;
        match self.settings.wallpaper_dim.as_str() {
            "always" => true,
            "night" => !(6..19).contains(&hour),
            _ => false,
        }
    }

    fn tick_clock(&mut self) -> u32 {
        if self.is_night() != self.home.night && self.fixed_clock.is_none() && !self.on_its_own() {
            self.home.night = self.is_night();
            self.show_wallpaper();
        }
        let now = clock::local(clock::unix_now());
        let twenty_four_hour = match self.settings.clock_format {
            ClockFormat::TwentyFour => true,
            ClockFormat::Twelve => false,
            ClockFormat::FollowTv => self.tv_clock_is_24_hour,
        };
        let (time, period) = clock::time_text(&now, twenty_four_hour);
        let (time, date) = self.fixed_clock.clone().unwrap_or((time, clock::date_text(&now)));
        let period = if self.settings.show_am_pm && self.fixed_clock.is_none() { period } else { "" };
        self.home.twenty_four_hour = twenty_four_hour;
        self.home.unix_now = if self.fixed_clock.is_some() { FIXED_UNIX_NOW } else { clock::unix_now() };
        if let Some(s) = self.saver.as_mut() {
            (s.clock, s.twenty_four_hour, s.unix_now) = ((time.clone(), period.to_string(), date.clone()), twenty_four_hour, self.home.unix_now);
        }
        if self.home.set_clock(time, period.to_string(), date) {
            self.redraw = true;
        }
        (60 - now.second.min(59)) * 1000 + 50
    }

    fn refresh_from_tv(&mut self) {
        // Use the saved Home order before deciding where a new app goes.
        root::copy_shared_file(SETTINGS_FILE, store::dir(), |copied| post(move |app| {
            match copied {
                Ok(_) => { app.settings_copied(); }
                Err(why) => note!("settings: {}", why),
            }
            app.initial_settings_ready = true;
            app.refresh_launch_points();
        }));
        bus::call(PREFERENCES, json!({"keys": ["timeFormat"]}), 4000, |reply| {
            if let Ok(preferences) = reply {
                let twenty_four_hour = preferences["timeFormat"].as_str() != Some("HH12");
                post(move |app| {
                    app.tv_clock_is_24_hour = twenty_four_hour;
                    app.tick_clock();
                });
            }
        });
        self.fetch_a_wallpaper_if_wanted();
        self.ask_for_weather();
        self.read_open_apps();
    }

    fn read_open_apps(&self) {
        if self.on_its_own() || !self.settings.show_recents {
            return;
        }
        for wait in OPEN_APPS_READ_MS {
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(wait));
                root::running_apps(|found| match found {
                    Ok(ids) => post(move |app| {
                        if app.settings.show_recents && app.home.open_apps != ids {
                            app.home.open_apps = ids;
                            app.redraw = true;
                        }
                    }),
                    Err(why) => note!("open apps: {}", why),
                });
            });
        }
    }

    fn ask_for_weather(&mut self) {
        let city = self.settings.weather_city.clone();
        let wanted = self.settings.show_weather || self.settings.home_forecast != settings::Forecast::Off || self.settings.saver_forecast != settings::Forecast::Off;
        if city.is_empty() || !wanted || !self.fetch_wallpapers {
            return;
        }
        if self.weather_asked_at.is_some_and(|at| at.elapsed().as_secs() < 60) {
            return;
        }
        let fresh = self.home.weather.as_ref().is_some_and(|w| clock::unix_now().saturating_sub(w.taken) < weather::MAX_AGE_S);
        if fresh {
            return;
        }
        self.weather_asked_at = Some(Instant::now());
        let cities = std::fs::read_to_string(format!("{}/assets/cities.tsv", self.draw.app_dir)).unwrap_or_default();
        weather::fetch(city, &cities, clock::unix_now(), |read| match read {
            Ok(w) => post(move |app| {
                note!("weather: {}°, {} hours", w.temp, w.hours.len());
                app.home.weather = Some(w);
                app.redraw = true;
            }),
            Err(why) => note!("weather: {}", why),
        });
    }

    fn settings_copied(&mut self) -> bool {
        self.mark("settings");
        let Some(text) = store::read(SETTINGS_FILE) else { note!("settings: the copy could not be read"); return false; };
        let Some(copied) = Settings::parse(&text) else { note!("settings: the copy could not be read"); return false; };
        self.saved = serde_json::from_str(&text).unwrap_or(Value::Null);
        if copied == self.settings {
            return true;
        }
        let city_changed = copied.weather_city != self.settings.weather_city;
        if copied.app_ids != self.settings.app_ids || copied.app_ids_explicit_empty != self.settings.app_ids_explicit_empty || copied.folders != self.settings.folders {
            self.home_order_preview = None;
            self.home.cancel_reorder();
        }
        self.settings = copied;
        if city_changed {
            self.home.weather = weather::kept(&self.settings.weather_city);
        }
        self.show_apps();
        self.tick_clock();
        self.fetch_a_wallpaper_if_wanted();
        self.ask_for_weather();
        true
    }

    fn edit_settings(&mut self, change: impl FnOnce(&mut serde_json::Map<String, Value>)) {
        if self.save_settings_edit(change).is_some() {
            self.show_apps();
            self.show_live();
        }
    }

    fn save_settings_edit(&mut self, change: impl FnOnce(&mut serde_json::Map<String, Value>)) -> Option<Settings> {
        let mut whole = if self.saved.is_object() { self.saved.clone() } else { json!({"version": 1, "config": {}}) };
        let wrapped = whole.get("config").is_some_and(Value::is_object);
        let config = if wrapped { &mut whole["config"] } else { &mut whole };
        let map = config.as_object_mut()?;
        change(map);
        let text = serde_json::to_string_pretty(&whole).unwrap_or_default();
        let parsed = Settings::parse(&text)?;
        if self.home_order_preview.is_some()
            && (parsed.app_ids != self.settings.app_ids || parsed.app_ids_explicit_empty != self.settings.app_ids_explicit_empty || parsed.folders != self.settings.folders)
        {
            self.home_order_preview = None;
            self.home.cancel_reorder();
        }
        self.saved = whole;
        let before = std::mem::replace(&mut self.settings, parsed);
        store::write(SETTINGS_FILE, text.as_bytes());
        root::write_shared_file(SETTINGS_FILE, &text, |written| {
            if let Err(why) = written {
                note!("settings: not saved: {}", why);
            }
        });
        Some(before)
    }

    fn move_home_preview(&mut self, id: String, by: isize) {
        if self.home_order_preview.as_ref().is_some_and(|draft| draft.moving != id) {
            self.home_order_preview = None;
        }
        let listed = apps::listed(&self.launch_points, &self.known);
        let visible: HashSet<String> = self.home.visible_tile_ids().map(str::to_owned).collect();
        let original = self.home_order_preview.as_ref().map_or_else(|| {
            let mut order = effective_home_order(&self.settings, &listed);
            // A folder first created under the old logic was only appended
            // visually; add those missing tokens before taking the reorder preview.
            for shown in self.home.visible_tile_ids().filter(|id| id.starts_with("folder:")) {
                if !order.iter().any(|id| id == shown) {
                    order.push(shown.to_owned());
                }
            }
            order
        }, |draft| draft.original.clone());
        let currently_shown = self.home_order_preview.as_ref().map_or(original.as_slice(), |draft| &draft.proposed);
        let Some(proposed) = preview_app_order(currently_shown, &visible, &id, by) else { return };
        self.home_order_preview = Some(HomeOrderPreview { moving: id, original, proposed });
        self.show_apps_ordering(true);
    }

    fn finish_home_preview(&mut self, commit: bool) {
        let Some(draft) = self.home_order_preview.take() else { return };
        if let Some(order) = draft.confirmed(commit) {
            self.edit_settings(|c| set_home_order(c, order));
        } else {
            // No mutation of settings, on disk or through the Homebrew API.
            self.show_apps_ordering(true);
        }
    }

    fn current_home_order(&self) -> Vec<String> {
        effective_home_order(&self.settings, &apps::listed(&self.launch_points, &self.known))
    }

    fn move_home_app_to_folder(&mut self, id: &str, name: &str, create: bool) {
        let automatic = self.settings.uses_default_home_order().then(|| self.current_home_order());
        self.edit_settings(|c| { move_into_folder(c, id, name, create, automatic); });
    }

    fn act(&mut self, action: Action) {
        if !matches!(&action, Action::Move(..) | Action::FinishMove(_)) {
            self.finish_home_preview(false);
        }
        match action {
            Action::Open(id) if id == apps::SETTINGS_TILE => {
                self.home.leave_folder_for_launch();
                self.open_settings();
            }
            Action::Open(id) if id == apps::INPUTS_TILE => {
                self.home.leave_folder_for_launch();
                self.open_panel(control_center::Kind::Inputs(self.settings.source_ids.clone()));
            }
            Action::Open(id) => self.queue_tile_launch(id, ConfirmSurface::Home),
            Action::Guide => self.open_guide(self.settings.guide_full),
            Action::Channel(id) => self.watch(id),
            Action::Top("controls") => self.open_panel(control_center::Kind::Controls),
            Action::Top("settings") => self.open_settings(),
            Action::Top("notifications") => self.open_lg_notifications(),
            Action::Top(which) => {
                note!("top: {}", which);
                self.home.toast(&format!("{} is not built yet", home::TOP_ITEMS.iter().find(|t| t.0 == which).map_or(which, |t| t.1)), false, ticks());
            }
            Action::Move(id, by) => self.move_home_preview(id, by),
            Action::FinishMove(commit) => self.finish_home_preview(commit),
            Action::Remove(id) => {
                let order = self.current_home_order();
                self.edit_settings(|c| remove_from_home(c, &id, order));
            }
            Action::FolderAdd(id, name) => self.move_home_app_to_folder(&id, &name, false),
            Action::FolderOut(id) => {
                let order = self.current_home_order();
                self.edit_settings(|c| { take_out_of_folder(c, &id, order); });
            }
            Action::FolderOrder(name, order) => self.edit_settings(|c| { set_folder_order(c, &name, &order); }),
            Action::RenameFolder(name) => self.open_folder_name_editor(name, false),
            Action::NewFolder(id) => self.open_folder_name_editor(id, true),
            Action::Uninstall(id) => {
                note!("uninstall {}", id);
                root::uninstall(&id.clone(), move |gone| {
                    post(move |app| {
                        match gone {
                            Ok(true) => {
                                app.home.toast("Uninstalled", false, ticks());
                                let order = app.current_home_order();
                                app.edit_settings(|c| remove_from_home(c, &id, order));
                                app.refresh_launch_points();
                            }
                            _ => app.home.toast("The TV kept the app", true, ticks()),
                        }
                        app.redraw = true;
                    })
                });
            }
        }
    }

    fn open_lg_notifications(&mut self) {
        const LG_NOTIFICATIONS: &str = "com.webos.app.notificationcenter";
        if self.opening_notifications { return; }
        self.opening_notifications = true;
        self.redraw = true;
        bus::call(LAUNCH, json!({"id": LG_NOTIFICATIONS}), 5000, |reply| {
            let opened = reply.is_ok_and(|response| response["returnValue"].as_bool() == Some(true));
            post(move |app| {
                app.opening_notifications = false;
                if !opened {
                    app.home.toast("Could not open LG Notifications", true, ticks());
                }
                app.redraw = true;
            });
        });
    }

    fn notification_probe_wait_ms(&mut self, now: u32) -> Option<u32> {
        const REFRESH_MS: u32 = 5_000;
        if !cfg!(feature = "webos") || self.hidden || self.on_its_own() || self.screen.is_some()
            || self.guide.is_some() || self.lab.is_some() || self.saver.is_some()
            || self.saver_at.is_some() || !self.home.top_shortcuts_expanded() {
            self.notification_probe_at = None;
            self.redraw |= self.home.set_notification_count(None);
            return None;
        }
        if self.notification_probe_active { return None; }
        if let Some(wait) = self.notification_probe_at.and_then(|at| hold_time_left(at, now, REFRESH_MS)) {
            return Some(wait);
        }
        self.notification_probe_at = Some(now);
        self.notification_probe_active = true;
        root::notification_count(|result| post(move |app| {
            app.notification_probe_active = false;
            app.redraw |= app.home.set_notification_count(result);
        }));
        Some(REFRESH_MS)
    }

    fn open_panel(&mut self, kind: control_center::Kind) {
        let clock = match self.settings.clock_format {
            ClockFormat::Twelve => "12h",
            ClockFormat::TwentyFour => "24h",
            ClockFormat::FollowTv => "auto",
        };
        let now = ticks();
        let origin_x = home::pill_left(home::CONTROLS_BUTTON) + home::PILL / 2.0;
        let mut panel = control_center::ControlCenter::new(kind, clock, &self.draw.look, 0.0, origin_x, now);
        panel.set_reduce_button_motion(self.settings.reduce_motion);
        self.panel = Some(panel);
        self.redraw = true;
    }

    fn input_shortcut(&mut self) {
        self.pointer_press = None;
        self.touched_at = ticks();
        if self.input_shortcut_request.take().is_some()
            || self.panel.as_ref().is_some_and(|p| p.showing_inputs() && !p.closing())
        {
            if self.side.is_some() {
                self.close_side();
            } else if let Some(panel) = self.panel.as_mut() {
                panel.close(ticks(), &self.draw.look);
            }
            self.redraw = true;
            return;
        }
        self.quit_at = None;
        self.panel = None;
        let token = std::sync::Arc::new(());
        self.input_shortcut_request = Some(token.clone());
        inputs::read(move |read| post(move |app| {
            if !app.input_shortcut_request.as_ref().is_some_and(|active| std::sync::Arc::ptr_eq(active, &token)) {
                return;
            }
            app.input_shortcut_request = None;
            if app.hidden || app.quit_at.is_some() {
                return;
            }
            match read {
                Ok(all) => match inputs::shortcut(&all, &app.settings.source_ids) {
                    inputs::Shortcut::Open(id) => {
                        app.open(id);
                        if app.side.is_some() { app.close_side(); }
                    }
                    inputs::Shortcut::Menu(list) => {
                        let mut panel = control_center::ControlCenter::inputs_ready(
                            &app.draw.look, list, app.side.is_some(), ticks());
                        panel.set_reduce_button_motion(app.settings.reduce_motion);
                        app.panel = Some(panel);
                    }
                },
                Err(_) => app.home.toast("Could not read the inputs", true, ticks()),
            }
            app.redraw = true;
        }));
        self.redraw = true;
    }

    fn open_folder_name_editor(&mut self, id_or_name: String, creating: bool) {
        let config = self.saved.get("config").filter(|value| value.is_object()).unwrap_or(&self.saved).clone();
        let now = ticks();
        let mut screen = if creating {
            settings_screen::SettingsScreen::new_folder(config, id_or_name, now)
        } else {
            settings_screen::SettingsScreen::rename_folder(config, id_or_name, now)
        };
        if !self.settings.reduce_motion { screen.skip_enter(); }
        self.screen = Some(screen);
        self.raise_curtain(None);
        self.redraw = true;
    }

    fn open_settings(&mut self) {
        self.home.release_shortcut_hover(&self.draw, ticks());
        let config = if self.saved.get("config").is_some_and(Value::is_object) { self.saved["config"].clone() } else { self.saved.clone() };
        let listed = apps::listed(&self.launch_points, &self.known);
        let mut screen = settings_screen::SettingsScreen::new(config, listed, ticks())
            .with_tv_jobs(self.settings_jobs.clone());
        screen.online = self.fetch_wallpapers;
        screen.channels = self.live.channels.iter().map(|c| settings_screen::ChannelTile { id: c.id.clone(), number: c.number.clone(), name: c.name.clone(), logo: c.logo_path.as_ref().and_then(|p| self.live.logos.get(p)).cloned() }).collect();
        if !self.settings.reduce_motion {
            screen.skip_enter();
        }
        self.screen = Some(screen);
        self.refresh_launch_points();
        self.raise_curtain(None);
        self.redraw = true;
    }

    fn raise_curtain(&mut self, wait_ms: Option<f32>) {
        if !self.settings.reduce_motion {
            self.curtain = Some(curtain::Curtain::opening(self.curtain.take(), wait_ms, &self.draw.look, ticks()));
        }
    }

    fn lower_curtain(&mut self, leaving: curtain::Leaving) {
        if !self.settings.reduce_motion {
            self.curtain = Some(curtain::Curtain::closing(self.curtain.take(), leaving, &self.draw.look, ticks()));
        }
    }

    fn curtain_ready(&mut self) {
        if let Some(c) = self.curtain.as_mut().filter(|c| c.leaving.is_none()) {
            c.ready(&self.draw.look, ticks());
        }
        self.redraw = true;
    }

    fn close_settings(&mut self) {
        if let Some(screen) = self.screen.take() {
            self.lower_curtain(curtain::Leaving::Settings(Box::new(screen)));
        }
    }

    fn restore_settings(&mut self) {
        let Some(epoch) = settings_tv::begin_job(&self.settings_jobs, "restore-backup",
            Some("Restoring settings from the TV…".into())) else { return };
        root::restore_settings_copy(store::dir(), move |copied| {
            post(move |app| {
                let (message, error) = if copied.is_err() {
                    ("Couldn’t copy the settings backup from the TV", true)
                } else if !app.settings_copied() {
                    ("Couldn’t read the settings backup from the TV", true)
                } else {
                    let config = app.saved.get("config").filter(|v| v.is_object()).unwrap_or(&app.saved).clone();
                    if let Some(screen) = app.screen.as_mut() { screen.set_config(config); }
                    ("Settings restored from the TV", false)
                };
                settings_tv::finish_job(&app.settings_jobs, epoch, message.into(), error);
                app.redraw = true;
            })
        });
    }

    fn screen_key(&mut self, key: Key, source: KeySource) {
        if self.pending_lab_open.is_some() {
            if key == Key::Ok { return; }
            self.pending_lab_open = None;
        }
        let Some(screen) = self.screen.as_mut() else { return };
        self.redraw = true;
        let was_apps = screen.showing_app_grid();
        let outcome = screen.key(&self.draw, key, source, ticks());
        if !was_apps && screen.showing_app_grid() {
            self.refresh_launch_points();
        }
        match outcome {
            settings_screen::Outcome::Stay => {}
            settings_screen::Outcome::Close => self.close_settings(),
            settings_screen::Outcome::CreatedFolder(id, name) => {
                self.move_home_app_to_folder(&id, &name, true);
                self.close_settings();
            }
            settings_screen::Outcome::RenamedFolder(old, new) => {
                if old != new {
                    self.edit_settings(|config| { settings::rename_folder(config, &old, &new); });
                }
                self.close_settings();
            }
            settings_screen::Outcome::Setting(name, value) => self.settings_changed(vec![(name, value)]),
            settings_screen::Outcome::Settings(changes) => self.settings_changed(changes),
            settings_screen::Outcome::Restore => self.restore_settings(),
            settings_screen::Outcome::Toast(text, error) => self.home.toast(&text, error, ticks()),
            settings_screen::Outcome::GlassLab if self.settings.reduce_motion => self.open_lab(),
            settings_screen::Outcome::GlassLab => self.pending_lab_open = Some(ticks()),
        }
    }

    fn finish_lab_open(&mut self, now: u32) -> Option<u32> {
        let start = self.pending_lab_open?;
        if self.hidden || self.screen.is_none() {
            self.pending_lab_open = None;
            return None;
        }
        if let Some(wait) = hold_time_left(start, now, anim::ButtonPress::<()>::ATTACK_MS) {
            return Some(wait);
        }
        self.pending_lab_open = None;
        self.open_lab();
        None
    }

    fn open_lab(&mut self) {
        self.pending_lab_open = None;
        self.close_saver();
        self.screen = None;
        self.panel = None;
        self.home.go_home(&self.draw, ticks());
        self.home.lab = Some(false);
        let mut lab = lab::Lab::new(ticks());
        lab.set_reduce_motion(self.settings.reduce_motion);
        self.lab = Some(lab);
        self.redraw = true;
    }

    fn close_lab(&mut self) {
        if self.lab.take().is_some() {
            self.home.lab = None;
            self.home.go_home(&self.draw, ticks());
            self.redraw = true;
        }
    }

    fn lab_key(&mut self, key: Key) {
        let Some(lab) = self.lab.as_mut() else { return };
        self.redraw = true;
        let outcome = lab.key(key, &self.draw.look, self.draw.liquid, ticks());
        self.home.lab = Some(lab.show_focus);
        match outcome {
            lab::Outcome::Stay => {}
            lab::Outcome::Exit => self.close_lab(),
            lab::Outcome::Wallpaper => self.lab_wallpaper(),
            lab::Outcome::Reset => {
                let defaults = Look::defaults();
                for name in lab::GLASS_LOOK {
                    self.draw.look.set(name, defaults.get(name).unwrap_or(0.0));
                }
                self.look_edited();
            }
            lab::Outcome::Set(name, value) => {
                self.draw.look.set(name, value);
                self.look_edited();
            }
            lab::Outcome::Switched(lab::Toggle::Liquid, on) => self.edit_settings(|c| {
                c.insert("liquidGlass".into(), json!(on));
            }),
            lab::Outcome::Switched(_, _) => {}
        }
    }

    fn look_edited(&mut self) {
        store::write(LOOK_FILE, self.draw.look.changed_from_defaults().as_bytes());
        self.home.look_changed(&mut self.draw);
        self.redraw = true;
    }

    fn lab_tick(&mut self, now: u32) {
        let Some(lab) = self.lab.as_mut() else { return };
        if lab.finish_press(now) {
            self.close_lab();
            return;
        }
        let Some(mut right) = lab.auto_step(now) else { return };
        let Some((focus, count)) = self.home.bar_focus() else { return };
        if (right && focus + 1 >= count) || (!right && focus == 0) {
            lab.turn_back();
            right = !right;
        }
        self.home.key_from(&self.draw, if right { Key::Right } else { Key::Left }, KeySource::Animated, now);
    }

    fn lab_wallpaper(&mut self) {
        if self.fetching_wallpaper {
            return;
        }
        let listed = std::fs::read_to_string(format!("{}/assets/wallpapers.tsv", self.draw.app_dir)).unwrap_or_default();
        let picks: Vec<String> = listed.lines().filter_map(|line| line.split('\t').next()).filter(|id| !id.is_empty()).map(|id| format!("cloud:{id}")).collect();
        let shown = store::read(wallpaper::SHOWN_PICK);
        let chance = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64 / 1000);
        let Some(pick) = wallpaper::another(&picks, shown.as_deref().map(str::trim), chance) else { return self.home.toast("No wallpapers listed in this build", true, ticks()) };
        let Some(url) = wallpaper::url_of(&listed, &pick) else { return };
        self.fetching_wallpaper = true;
        self.home.toast("Fetching a wallpaper", false, ticks());
        wallpaper::fetch(pick.clone(), url, false, move |fetched| {
            note!("lab wallpaper {}: {}", pick, fetched.as_ref().map_or_else(|why| why.as_str(), |_| "fetched"));
            post(move |app| {
                app.fetching_wallpaper = false;
                match fetched {
                    Ok(_) => app.show_wallpaper(),
                    Err(_) => app.home.toast("Could not fetch a wallpaper", true, ticks()),
                }
            });
        });
    }

    fn settings_changed(&mut self, changes: Vec<(String, Value)>) {
        let Some(before) = self.save_settings_edit(|c| {
            for (name, value) in changes {
                if name == "appIds" {
                    store_home_order(c, value);
                } else {
                    c.insert(name, value);
                }
            }
        }) else { return; };
        let refresh = SettingsRefresh::between(&before, &self.settings);
        // A stationary switch used to re-decode/re-upload the wallpaper on
        // confirmation and start a new background fade underneath Settings.
        // Only refresh a surface or service whose inputs actually changed.
        if refresh.apps {
            self.show_apps(); // also refreshes Live when Home is present
        } else {
            self.apply_home_preferences();
        }
        if refresh.live && (!refresh.apps || (self.on_its_own() && self.side != Some(side_apps::Side::Dock))) {
            self.show_live();
        }
        if refresh.wallpaper { self.show_wallpaper(); }
        if refresh.clock { self.tick_clock(); }
        if refresh.wallpaper_fetch { self.fetch_a_wallpaper_if_wanted(); }
        if refresh.weather {
            if before.weather_city != self.settings.weather_city {
                self.home.weather = weather::kept(&self.settings.weather_city);
                self.weather_asked_at = None;
            }
            self.ask_for_weather();
        }
        if refresh.recents { self.read_open_apps(); }
        self.redraw = true;
    }

    fn queue_panel_button(&mut self, now: u32) -> bool {
        if self.panel.as_ref().is_some_and(|panel| panel.holding_confirmation()) { return false; }
        if self.pending_panel_button.is_some() {
            return true;
        }
        if self.settings.reduce_motion {
            return false;
        }
        let Some(panel) = self.panel.as_mut() else { return false };
        let Some(target) = panel.focused_handoff_target() else { return false };
        if !panel.press_handoff_target(&target, now) {
            return false;
        }
        self.pending_panel_button = Some((target, now));
        self.redraw = true;
        true
    }

    fn finish_panel_button(&mut self, now: u32) -> Option<u32> {
        let (target, start) = self.pending_panel_button.as_ref()?;
        if self.hidden || self.saver.is_some() || self.quit_at.is_some()
            || self.panel.as_ref().and_then(control_center::ControlCenter::focused_handoff_target).as_ref() != Some(target)
        {
            self.pending_panel_button = None;
            return None;
        }
        if let Some(wait) = hold_time_left(*start, now, anim::ButtonPress::<()>::ATTACK_MS) {
            return Some(wait);
        }
        let (target, _) = self.pending_panel_button.take().expect("validated button");
        if let control_center::HandoffTarget::Input { app_id, .. } = target {
            // Use the ID that was validated, not a fresh lookup by row index.
            self.panel = None;
            self.redraw = true;
            self.open(app_id);
            if self.side.is_some() {
                self.close_side();
            }
        } else {
            self.panel_key(Key::Ok);
        }
        None
    }

    fn panel_key(&mut self, key: Key) {
        let Some(panel) = self.panel.as_mut() else { return };
        self.redraw = true;
        match panel.key(&self.draw, key, ticks()) {
            control_center::Outcome::Stay => {}
            control_center::Outcome::ShowInputs => panel.show_input_submenu(self.settings.source_ids.clone(), ticks()),
            control_center::Outcome::Close => panel.close(ticks(), &self.draw.look),
            control_center::Outcome::CloseDown => {
                panel.close(ticks(), &self.draw.look);
                self.home.go_to_bar(&self.draw, ticks());
            }
            control_center::Outcome::Open(id) => {
                self.panel = None;
                self.open(id);
            }
            control_center::Outcome::Action(what) => {
                self.panel = None;
                match what {
                    "art" if self.side.is_some() => return self.become_saver(&json!({"mode": "saver"})),
                    "art" => {
                        self.sleep_then_saver();
                        self.redraw = true;
                    }
                    "quick-settings" => root::open_lg_quick_settings(|result| {
                        if let Err(why) = result {
                            note!("open LG Quick Settings: {}", why);
                            post(|app| app.home.toast("Couldn't open LG Quick Settings", true, ticks()));
                        }
                    }),
                    other => self.home.toast(&format!("{other} is not built yet"), false, ticks()),
                }
            }
            control_center::Outcome::Setting(name, value) => {
                self.edit_settings(|c| {
                    c.insert(name.to_string(), value);
                });
                self.tick_clock();
            }
            control_center::Outcome::Toast(text, error) => self.home.toast(&text, error, ticks()),
        }
        if self.side.is_some() && self.panel.as_ref().is_none_or(control_center::ControlCenter::closing) {
            self.close_side();
        }
    }

    fn queue_tile_launch(&mut self, id: String, surface: ConfirmSurface) {
        if self.pending_tile_launch.is_some() { return; }
        if self.settings.reduce_motion {
            self.dispatch_tile_launch(id, surface);
        } else {
            let released_at = ticks();
            self.home.release_tile_for_launch(&id, released_at);
            self.pending_tile_launch = Some(PendingTileLaunch { id, surface, released_at });
            self.redraw = true;
        }
    }

    fn cancel_pending_tile_launch(&mut self) {
        if self.pending_tile_launch.take().is_some() {
            self.redraw |= self.home.reset_tile_press();
        }
    }

    fn tile_launch_wait(&mut self, now: u32) -> Option<u32> {
        let pending = self.pending_tile_launch.as_ref()?;
        let selected = match pending.surface {
            ConfirmSurface::Home => self.home.hold_context_target().is_some_and(|(_, id)| id == pending.id),
            ConfirmSurface::Dock => self.home.dock_focus().is_some_and(|(_, tile)| tile.id == pending.id),
            _ => false,
        };
        if !selected || self.confirm_surface() != Some(pending.surface) {
            self.cancel_pending_tile_launch();
            return None;
        }
        let wait = pending.wait(now);
        self.redraw |= wait.is_none();
        wait
    }

    fn launch_after_painted_frame(&mut self, painted_at: u32) {
        if self.pending_tile_launch.as_ref().is_some_and(|p| p.wait(painted_at).is_none()) {
            let pending = self.pending_tile_launch.take().expect("ready tile launch");
            self.dispatch_tile_launch(pending.id, pending.surface);
        }
    }

    fn dispatch_tile_launch(&mut self, id: String, surface: ConfirmSurface) {
        self.home.commit_tile_press(&id);
        self.home.leave_folder_for_launch();
        self.open(id);
        if surface == ConfirmSurface::Dock { self.close_side(); }
    }

    fn open(&mut self, id: String) {
        note!("open {}", id);
        // The boot watcher must not pull Home back over an app or input the
        // user just picked here, even before SAM's launch appears in its log.
        if let Ok(since_epoch) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            store::write(MANUAL_OPEN_FILE, format!("{} {}\n", since_epoch.as_secs(), id).as_bytes());
        }
        bus::call(LAUNCH, json!({"id": id}), 6000, move |reply| {
            if let Err(why) = reply {
                note!("open {}: {}", id, why);
                post(move |app| {
                    app.redraw |= app.home.cancel_tile_launch(&id);
                    app.home.toast("The app did not open", true, ticks());
                });
            } else if reply.ok().is_some_and(|reply| reply["returnValue"].as_bool() == Some(true)) {
                post(move |app| {
                    if !app.on_its_own() && app.home.app_badges.opened(&id) {
                        app.save_app_badges();
                    }
                });
            } else {
                post(move |app| { app.redraw |= app.home.cancel_tile_launch(&id); });
            }
        });
    }

    fn save_app_badges(&mut self) {
        store::write(APP_BADGES_FILE, self.home.app_badges.snapshot().as_bytes());
        self.redraw = true;
    }

    fn watch_app_events(&mut self) {
        if self.app_watch_started { return; }
        self.app_watch_started = true;
        for (feed, uri) in [(apps::AppFeed::Installed, LIST_INSTALLED_APPS), (apps::AppFeed::Tiles, LAUNCH_POINTS)] {
            bus::subscribe(uri, json!({"subscribe": true}), move |reply| post(move |app| {
                if let Err(why) = &reply { note!("app change feed {:?}: {}", feed, why); }
                app.app_watch.observe(feed, reply.as_ref().ok(), ticks());
            }));
        }
    }

    fn refresh_launch_points(&mut self) {
        if self.on_its_own() || !self.initial_settings_ready || self.launch_points_in_flight {
            return;
        }
        self.watch_app_events();
        let installs = self.app_watch.begin(ticks());
        self.launch_points_in_flight = true;
        bus::call(LAUNCH_POINTS, json!({}), 8000, |points| {
            // Read versions after the roster, then hand both to the same UI
            // job so a new tile can never paint before its matching badge.
            bus::call(LIST_INSTALLED_APPS, json!({}), 6000, move |versions| post(move |app| {
                app.launch_points_in_flight = false;
                let version_ok = versions.as_ref().is_ok_and(apps::AppBadges::is_snapshot);
                let points_ok = points.as_ref().is_ok_and(|reply| reply["launchPoints"].as_array().is_some_and(|rows| !rows.is_empty()));
                if version_ok && app.home.app_badges.observe_with_installs(versions.as_ref().unwrap(), &installs) {
                    app.save_app_badges();
                }
                if !version_ok || !points_ok {
                    app.app_watch.retry(if version_ok { Default::default() } else { installs }, ticks());
                }
                match points {
                    Ok(points) => app.launch_points_arrived(points),
                    Err(why) => note!("apps: {}", why),
                }
            }));
        });
    }

    fn app_order_being_edited(&self) -> bool {
        self.held_since.is_some() || self.remote_confirm.is_some() || self.pointer_press.is_some()
            || self.pending_tile_launch.is_some() || self.home.reordering()
            || self.screen.as_ref().is_some_and(|screen| screen.holding_app())
    }

    fn launch_points_wait_ms(&mut self, now: u32) -> Option<u32> {
        if self.app_order_being_edited() {
            return None;
        }
        if let Some(points) = self.launch_points_pending.take() {
            self.launch_points_arrived(points);
        }
        let showing_list = self.screen.as_ref().is_none_or(|s| s.showing_app_grid());
        if self.hidden || self.on_its_own() || !self.shown_once || !self.initial_settings_ready
            || self.launch_points_in_flight || !showing_list || self.saver.is_some() || self.saver_at.is_some()
            || self.guide.is_some() || self.lab.is_some() || self.panel.is_some() {
            return None;
        }
        let remaining = self.app_watch.remaining(now)?;
        if remaining == 0 {
            self.refresh_launch_points();
            None
        } else {
            Some(remaining)
        }
    }

    fn change_wallpaper_if_due(&mut self) {
        let minutes = self.settings.wp_auto_minutes;
        let in_lumen = !self.hidden && self.guide.is_none() && self.screen.is_none();
        let on_home = in_lumen && self.saver.is_none();
        if !self.wallpaper_clock.due(on_home, in_lumen, ticks(), minutes) {
            return;
        }
        if self.on_its_own() || self.fetching_wallpaper || !self.fetch_wallpapers || !matches!(self.settings.wallpaper_type.as_str(), "pictures" | "immich") {
            return;
        }
        self.wallpaper_clock.changed();
        self.fetch_wallpaper(false);
    }

    fn launch_points_arrived(&mut self, points: Value) {
        // Partial or bad bus replies must never wipe a valid installed-app list.
        if !points["launchPoints"].as_array().is_some_and(|items| !items.is_empty()) {
            return;
        }
        self.mark("apps");
        if self.app_order_being_edited() {
            self.launch_points_pending = Some(points);
            return;
        }
        if points == self.launch_points {
            return;
        }
        let previous = apps::listed(&self.launch_points, &self.known);
        let listed = apps::listed(&points, &self.known);
        if previous == listed {
            return;
        }
        let order = (!self.on_its_own()).then(|| append_installed_apps(&previous, &listed, &self.settings)).flatten();
        self.launch_points = points;
        if let Some(order) = order {
            self.edit_settings(|config| set_home_order(config, order));
        } else {
            self.show_apps();
        }
        // The main app owns the persistent baseline; an Overlay must not
        // consume an installation before Home has a chance to add it.
        if !self.on_its_own() {
            store::write(LAUNCH_POINTS_FILE, self.launch_points.to_string().as_bytes());
        }
        if let Some(screen) = self.screen.as_mut() {
            let config = if self.saved["config"].is_object() { self.saved["config"].clone() } else { self.saved.clone() };
            screen.update_app_list(listed, config, ticks());
        }
    }

    fn fetch_a_wallpaper_if_wanted(&mut self) {
        if !self.fetch_wallpapers || self.on_its_own() || self.fetching_wallpaper || !matches!(self.settings.wallpaper_type.as_str(), "pictures" | "immich") {
            return;
        }
        let shown = store::read(wallpaper::SHOWN_PICK).map(|p| p.trim().to_string());
        let picked = &self.settings.wallpaper_picks;
        if self.settings.wallpaper_type == "pictures" && !picked.is_empty() && shown.is_some_and(|p| !picked.contains(&p)) {
            self.wallpaper_clock.changed();
            return self.fetch_wallpaper(false);
        }
        let as_next = store::has(wallpaper::SHOWN);
        if as_next && (!self.settings.new_wallpaper_on_launch || store::has(wallpaper::NEXT)) {
            return;
        }
        self.fetch_wallpaper(as_next);
    }

    fn fetch_wallpaper(&mut self, as_next: bool) {
        if self.settings.wallpaper_type == "immich" {
            self.fetching_wallpaper = true;
            return saver::fetch_immich_wallpaper(&self.draw.app_dir, saver_mode::wallpaper_wants(&self.settings), as_next, move |fetched| {
                note!("wallpaper from Immich: {}", fetched.as_ref().map_or_else(|why| why.as_str(), |_| if as_next { "kept for the next launch" } else { "fetched" }));
                post(move |app| {
                    app.fetching_wallpaper = false;
                    if fetched.is_ok() && !as_next {
                        app.show_wallpaper();
                    }
                });
            });
        }
        let shown = store::read(wallpaper::SHOWN_PICK);
        let listed = std::fs::read_to_string(format!("{}/assets/wallpapers.tsv", self.draw.app_dir)).unwrap_or_default();
        let known_picks: Vec<String> = self.settings.wallpaper_picks.iter().filter(|pick| wallpaper::url_of(&listed, pick).is_some()).cloned().collect();
        let chance = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
        let Some(pick) = wallpaper::another(&known_picks, shown.as_deref(), chance) else { return };
        let Some(url) = wallpaper::url_of(&listed, &pick) else { return };
        self.fetching_wallpaper = true;
        wallpaper::fetch(pick.clone(), url, as_next, move |fetched| {
            note!("wallpaper {}: {}", pick, fetched.as_ref().map_or_else(|why| why.as_str(), |_| if as_next { "kept for the next launch" } else { "fetched" }));
            post(move |app| {
                app.fetching_wallpaper = false;
                if fetched.is_ok() && !as_next {
                    app.show_wallpaper();
                }
            });
        });
    }

    fn queue_home_button(&mut self, target: home::HomePointerTarget, source: KeySource, now: u32) -> bool {
        if self.pending_home_button.is_some() {
            return true;
        }
        if self.home.holding_button(target) || !self.home.start_button_press(target, now) {
            return false;
        }
        self.pending_home_button = Some((target, now, source));
        self.redraw = true;
        true
    }

    fn finish_home_button(&mut self, now: u32) -> Option<u32> {
        let (target, start, source) = self.pending_home_button?;
        if self.hidden || self.quit_at.is_some() || self.on_its_own() || self.screen.is_some()
            || self.saver.is_some() || self.saver_at.is_some() || self.guide.is_some()
            || self.panel.is_some() || self.lab.is_some()
        {
            self.pending_home_button = None;
            return None;
        }
        if let Some(wait) = hold_time_left(start, now, anim::ButtonPress::<()>::ATTACK_MS) {
            return Some(wait);
        }
        self.pending_home_button = None;
        let action = if source == KeySource::Dpad {
            if self.home.focused_button_target() != Some(target) {
                return None;
            }
            self.home.key_from(&self.draw, Key::Ok, source, now)
        } else {
            self.home.pointer_button_ok(&self.draw, target, now)
        };
        self.redraw = true;
        if let Some(action) = action {
            self.act(action);
        }
        None
    }

    fn confirm_surface(&self) -> Option<ConfirmSurface> {
        if self.hidden || self.quit_at.is_some() || self.saver_at.is_some() { return None; }
        Some(if self.saver.is_some() { ConfirmSurface::Saver }
            else if self.side == Some(side_apps::Side::Dock) { ConfirmSurface::Dock }
            else if self.guide.is_some() { ConfirmSurface::Guide }
            else if self.screen.is_some() { ConfirmSurface::Settings }
            else if self.lab.is_some() { ConfirmSurface::Lab }
            else if self.panel.as_ref().is_some_and(|panel| !panel.closing()) { ConfirmSurface::Panel }
            else { ConfirmSurface::Home })
    }

    fn release_confirmation_feedback(&mut self, now: u32) {
        self.redraw |= self.home.release_button_press(now);
        if let Some(screen) = self.screen.as_mut() { self.redraw |= screen.release_confirmation(now); }
        if let Some(panel) = self.panel.as_mut() { self.redraw |= panel.release_confirmation(now); }
        if let Some(guide) = self.guide.as_mut() { self.redraw |= guide.release_confirmation(now); }
        if let Some(lab) = self.lab.as_mut() { self.redraw |= lab.release_confirmation(now); }
        if let Some(saver) = self.saver.as_mut() { self.redraw |= saver.release_confirmation(now); }
    }

    fn begin_pointer_confirmation(&mut self, target: PointerClick, now: u32) {
        match target {
            PointerClick::Home(target) => {
                if let Some(id) = self.home.pointer_hold_id(target).or_else(|| self.home.pointer_live_press_id(target)).map(str::to_owned) {
                    self.redraw |= self.home.press_tile(&id, now);
                } else {
                    self.home.begin_button_press(target, now);
                }
            }
            PointerClick::Dock(_) => {
                if let Some(id) = self.home.dock_focus().map(|(_, app)| app.id.clone()) {
                    self.redraw |= self.home.press_tile(&id, now);
                }
            }
            PointerClick::Settings(_) => {
                if let Some(screen) = self.screen.as_mut() { screen.begin_confirmation(now); }
            }
            PointerClick::Panel(_) => {
                if let Some(panel) = self.panel.as_mut() { panel.begin_confirmation(now); }
            }
            PointerClick::Guide(target) => {
                let t = self.unix_minute();
                if let Some(guide) = self.guide.as_mut() { guide.begin_confirmation(&self.live, Some(target), now, t); }
            }
            PointerClick::Lab(target) => {
                if let Some(lab) = self.lab.as_mut() { lab.begin_confirmation(Some(target), now); }
            }
            PointerClick::Saver(key) => {
                if let Some(saver) = self.saver.as_mut() { saver.begin_confirmation(key, now); }
            }
            PointerClick::PanelShortcut(target) => self.home.begin_button_press(target, now),
            PointerClick::ReorderDrop(ConfirmSurface::Home) => { self.home.begin_reorder_confirmation(now); }
            PointerClick::ReorderDrop(ConfirmSurface::Settings) => {
                if let Some(screen) = self.screen.as_mut() { screen.begin_confirmation(now); }
            }
            PointerClick::ReorderDrop(_) => {}
            PointerClick::Backdrop(_) | PointerClick::HomeMenuBackdrop(_) => {}
        }
        self.redraw = true;
    }

    fn key(&mut self, key: Key) {
        self.pointer_press = None;
        if key != Key::Ok {
            self.remote_confirm = None;
            self.release_confirmation_feedback(ticks());
            if self.held_since.is_some() {
                self.hold_fired = true;
            }
            self.redraw |= self.home.clear_tile_press();
        }
        self.key_from(key, KeySource::Dpad);
    }

    fn key_from(&mut self, key: Key, source: KeySource) {
        self.touched_at = ticks();
        if self.pending_tile_launch.is_some() {
            if key == Key::Ok { return; }
            self.cancel_pending_tile_launch();
        }
        if key != Key::Ok {
            self.pending_home_button = None;
            self.pending_panel_button = None;
        }
        if self.quit_at.is_some() {
            return;
        }
        if key == Key::Back && self.input_shortcut_request.take().is_some() {
            if self.side.is_some() { self.close_side(); }
            return;
        }
        if self.wake_idle_dock(self.touched_at) {
            return;
        }
        if self.saver.is_some() {
            return self.saver_key(key);
        }
        if self.saver_at.is_some() {
            return;
        }
        if self.side == Some(side_apps::Side::Dock) {
            return self.dock_key(key);
        }
        if self.guide.is_some() {
            return self.guide_key(key);
        }
        if self.screen.is_some() {
            return self.screen_key(key, source);
        }
        if self.lab.is_some() {
            return self.lab_key(key);
        }
        if self.panel.as_ref().is_some_and(control_center::ControlCenter::closing) {
            if self.side.is_some() {
                return;
            }
            self.panel = None;
        }
        if self.panel.is_some() {
            if key != Key::Ok || !self.queue_panel_button(ticks()) {
                self.panel_key(key);
            }
            return;
        }
        if key == Key::Ok && self.home.focused_button_target().is_some_and(|target| self.queue_home_button(target, source, ticks())) {
            return;
        }
        self.redraw = true;
        if let Some(action) = self.home.key_from(&self.draw, key, source, ticks()) {
            self.act(action);
        }
    }

    fn wheel(&mut self, rows: i32) {
        if self.hidden || self.quit_at.is_some() { return; }
        if rows != 0 { self.cancel_pending_tile_launch(); }
        self.pointer_press = None;
        let now = ticks();
        self.release_confirmation_feedback(now);
        self.touched_at = now;
        self.remote_confirm = None;
        // Consume the wake tick and repeats while the idle view is fading.
        if self.wake_idle_dock(now) || self.home.idle_wallpaper_in_view(now) || rows == 0 {
            return;
        }
        if self.held_since.is_some() || self.saver.is_some() || self.saver_at.is_some() || self.lab.is_some()
        {
            return;
        }
        if self.side == Some(side_apps::Side::Dock) {
            // Use the existing Down hand-off verbatim. The receiving Home
            // decides whether to keep its open grid or reveal it.
            if rows > 0 { self.dock_key(Key::Down); }
            return;
        }
        if let Some(guide) = self.guide.as_mut() {
            if let Some(row) = guide.wheel(rows, self.live.channels.len(), &self.draw.look, now) {
                // This steers the schedule reader toward what's visible; it is not the UI focus.
                self.live.focus.store(row, std::sync::atomic::Ordering::Relaxed);
                self.redraw = true;
            }
        } else if let Some(screen) = self.screen.as_mut() {
            self.redraw |= screen.wheel(rows, now);
        } else if self.side.is_none() && self.panel.is_none() {
            self.redraw |= self.home.wheel(rows, &self.draw.look, now);
        }
    }

    fn pointer_coords(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 * DESIGN_W / self.draw.gfx.screen_w as f32, y as f32 * DESIGN_H / self.draw.gfx.screen_h as f32)
    }

    fn reorder_arrow(&mut self, key: Key, down: bool) {
        let mask = match key {
            Key::Up => 1, Key::Down => 2, Key::Left => 4, Key::Right => 8,
            _ => return,
        };
        if down { self.reorder_arrows |= mask; }
        else { self.reorder_arrows &= !mask; }
    }

    fn reorder_surface(&self) -> Option<ConfirmSurface> {
        match self.confirm_surface()? {
            ConfirmSurface::Home if self.side.is_none() && self.home.reordering() => Some(ConfirmSurface::Home),
            ConfirmSurface::Settings if self.screen.as_ref().is_some_and(|s| s.carrying_tile()) => Some(ConfirmSurface::Settings),
            _ => None,
        }
    }

    fn pointer_moved(&mut self, x: i32, y: i32) {
        self.touched_at = ticks();
        if self.hidden || self.quit_at.is_some() || self.saver_at.is_some() || self.pending_tile_launch.is_some() {
            return;
        }
        if self.wake_idle_dock(self.touched_at) {
            return;
        }
        if self.remote_confirm.is_some() { return; }
        let point @ (dx, dy) = self.pointer_coords(x, y);
        // Leave or drag off a control: release the visual without
        // ever confirming the tile under the cursor at the end of the drag.
        if let Some(press) = self.pointer_press {
            if !press.releases_on(self.pointer_target(point, self.touched_at), point, press.button) {
                self.pointer_press = None;
                self.release_confirmation_feedback(self.touched_at);
                self.redraw |= self.home.clear_tile_press();
            }
        }
        if let Some(press) = self.pointer_press.as_mut() {
            if press.near((dx, dy)) {
                press.current = (dx, dy);
            } else {
                self.pointer_press = None;
            }
        }
        // While carrying, the pointer moves the tile itself, not Home
        // hover, Settings focus or a neighboring control.
        if let Some(surface) = self.reorder_surface() {
            if self.pointer_press.is_none() && self.reorder_arrows == 0 {
                match surface {
                    ConfirmSurface::Home => {
                        let (changed, action) = self.home.drag_reorder([dx, dy], self.touched_at);
                        self.redraw |= changed;
                        if let Some(action) = action { self.act(action); }
                    }
                    ConfirmSurface::Settings => {
                        if let Some(screen) = self.screen.as_mut() {
                            self.redraw |= screen.drag_reorder([dx, dy], self.touched_at);
                        }
                    }
                    _ => {}
                }
            }
            return;
        }
        if let Some(saver) = self.saver.as_mut() {
            self.redraw |= saver.pointer_move(dx, dy, ticks());
            return;
        }
        if self.guide.is_some() {
            self.guide_point(dx, dy);
            return;
        }
        if let Some(screen) = self.screen.as_mut() {
            self.redraw |= self.home.clear_pointer_tilt();
            self.redraw |= screen.point(dx, dy, ticks());
            if !screen.tile_press_is_current() {
                self.redraw |= screen.cancel_tile_press(ticks());
            }
            return;
        }
        if let Some(panel) = self.panel.as_mut() {
            self.redraw |= self.home.clear_pointer_tilt();
            let (changed, on_shortcuts) = if self.side.is_none() && panel.is_controls() && !panel.closing() {
                if panel.allows_home_shortcuts_at(dx, dy) {
                    self.home.point_shortcut_over_panel(&self.draw, dx, dy, self.touched_at)
                } else {
                    (self.home.release_shortcut_hover(&self.draw, self.touched_at), false)
                }
            } else { (false, false) };
            self.redraw |= changed;
            self.redraw |= if on_shortcuts { panel.pointer_left(self.touched_at) }
                else { panel.point(dx, dy, self.touched_at) };
            return;
        }
        if let Some(lab) = self.lab.as_mut() {
            self.redraw |= lab.point(dx, dy);
            return;
        }
        if self.side.is_none() || self.side == Some(side_apps::Side::Dock) {
            self.redraw |= self.home.point(&self.draw, dx, dy, ticks());
        }
    }

    fn pointer_target(&self, (x, y): (f32, f32), now: u32) -> Option<PointerClick> {
        if self.hidden || self.quit_at.is_some() || self.saver_at.is_some()
            || !(0.0..DESIGN_W).contains(&x) || !(0.0..DESIGN_H).contains(&y)
        {
            return None;
        }
        if let Some(surface) = self.reorder_surface() {
            return Some(PointerClick::ReorderDrop(surface));
        }
        if let Some(saver) = self.saver.as_ref() {
            return Some(PointerClick::Saver(saver.pointer_key(x, y, now)));
        }
        if let Some(guide) = self.guide.as_ref() {
            return guide.pointer_hit(x, y).map(PointerClick::Guide)
                .or_else(|| guide.backdrop_at(x).then_some(PointerClick::Backdrop(self.side)));
        }
        if let Some(screen) = self.screen.as_ref() {
            return screen.pointer_hit(x, y).map(PointerClick::Settings);
        }
        if let Some(panel) = self.panel.as_ref() {
            if let Some(target) = panel.pointer_hit(x, y) {
                return Some(PointerClick::Panel(target));
            }
            if self.side.is_none() && panel.allows_home_shortcuts_at(x, y) {
                if let Some(target) = self.home.shortcut_pointer_at(x, y) {
                    return Some(PointerClick::PanelShortcut(target));
                }
            }
            return panel.backdrop_at(x, y).then_some(PointerClick::Backdrop(self.side));
        }
        if let Some(lab) = self.lab.as_ref() {
            return lab.pointer_hit(x, y).map(PointerClick::Lab);
        }
        match self.side {
            None => self.home.pointer_hit(x, y, now).map(PointerClick::Home)
                .or_else(|| self.home.context_backdrop_at(x, y, now).map(PointerClick::HomeMenuBackdrop)),
            Some(side_apps::Side::Dock) => self.home.pointer_hit(x, y, now).map(PointerClick::Dock)
                .or_else(|| self.home.dock_backdrop_at(x, y, now).then_some(PointerClick::Backdrop(self.side))),
            _ => None,
        }
    }

    fn pointer_down(&mut self, x: i32, y: i32, button: u8) {
        if !matches!(button, 1 | 3) || self.held_since.is_some() || self.remote_confirm.is_some()
            || self.pending_tile_launch.is_some() {
            return;
        }
        self.touched_at = ticks();
        self.pointer_press = None;
        self.release_confirmation_feedback(self.touched_at);
        if self.wake_idle_dock(self.touched_at) {
            return;
        }
        let start = self.pointer_coords(x, y);
        let at = ticks();
        let Some(target) = self.pointer_target(start, at) else { return };
        if button == 3 && !matches!(target, PointerClick::Home(_) | PointerClick::HomeMenuBackdrop(_)) {
            return;
        }
        if !matches!(target, PointerClick::Saver(_) | PointerClick::ReorderDrop(_)) {
            self.pointer_moved(x, y);
        }
        if button == 1 {
            self.begin_pointer_confirmation(target, at);
        }
        self.pointer_press = Some(PointerPress::new(target, start, button, at));
    }

    fn pointer_hold_threshold(&self, target: home::HomePointerTarget) -> Option<u32> {
        self.home.pointer_hold_id(target).map(|_| HOME_TILE_HOLD_MS)
    }

    fn pointer_hold_wait_ms(&mut self, now: u32) -> Option<u32> {
        let press = self.pointer_press.filter(|press| press.button == 1)?;
        let PointerClick::Home(target) = press.target else { return None };
        let threshold = self.pointer_hold_threshold(target)?;
        if !press.releases_on(self.pointer_target(press.current, now), press.current, 1) {
            return None;
        }
        if let Some(left) = hold_time_left(press.at, now, threshold) {
            return Some(left);
        }
        if self.home.pointer_hold(&self.draw, target, now) {
            // The hold consumed the gesture; release must not launch the app or select a row.
            self.pointer_press = None;
            self.redraw = true;
        }
        None
    }

    fn pointer_up(&mut self, x: i32, y: i32, button: u8) {
        let Some(press) = self.pointer_press.filter(|p| p.button == button) else { return };
        self.pointer_press = None;
        let point @ (dx, dy) = self.pointer_coords(x, y);
        let now = ticks();
        if !press.releases_on(self.pointer_target(point, now), point, button) {
            self.redraw |= self.home.clear_tile_press();
            self.release_confirmation_feedback(now);
            return;
        }
        if press.target.is_settings_tile() {
            self.pointer_moved(x, y);
            if self.screen.as_ref().is_some_and(|screen| screen.tile_press_is_current()) {
                self.screen_key(Key::Ok, KeySource::Animated);
            }
            self.release_confirmation_feedback(now);
            return;
        }
        if button == 3 && !matches!(press.target, PointerClick::HomeMenuBackdrop(_)) {
            self.redraw |= matches!(press.target, PointerClick::Home(_))
                && self.home.pointer_context(&self.draw, dx, dy, now);
            return;
        }
        // If the event loop got down/up together, still handle a completed hold once.
        if let PointerClick::Home(target) = press.target {
            if self.pointer_hold_threshold(target).is_some_and(|threshold| hold_time_left(press.at, now, threshold).is_none())
                && self.home.pointer_hold(&self.draw, target, now)
            {
                self.redraw = true;
                return;
            }
        }
        // A tap dispatches now. An actual app launch owns the pressed
        // pose until the window is hidden; no other click can retain it.
        match press.target {
            PointerClick::ReorderDrop(_) => self.key_from(Key::Ok, KeySource::Dpad),
            PointerClick::Guide(_) => self.guide_pointer_click(dx, dy),
            PointerClick::Saver(key) => self.saver_key(key),
            PointerClick::Home(target) => {
                if self.queue_home_button(target, KeySource::Animated, now) {
                    return;
                }
                self.redraw = true;
                if let Some(action) = self.home.pointer_ok(&self.draw, dx, dy, now) {
                    self.act(action);
                }
                self.redraw |= self.home.clear_tile_press();
            }
            PointerClick::Dock(_) => {
                self.pointer_moved(x, y);
                self.dock_key(Key::Ok);
            }
            PointerClick::Settings(target) => {
                self.pointer_moved(x, y);
                if let settings_screen::PointerTarget::Row(row) = target {
                    if !self.screen.as_mut().is_some_and(|screen| screen.pointer_row_is_current(row)) {
                        self.release_confirmation_feedback(now);
                        return;
                    }
                }
                self.screen_key(Key::Ok, KeySource::Animated);
            }
            PointerClick::Panel(_) => {
                self.pointer_moved(x, y);
                if !self.queue_panel_button(now) {
                    self.panel_key(Key::Ok);
                }
            }
            PointerClick::HomeMenuBackdrop(opened_at) => {
                self.redraw |= self.home.click_context_backdrop(&self.draw, opened_at, now);
            }
            PointerClick::Backdrop(Some(side_apps::Side::Guide)) => self.close_guide(),
            PointerClick::Backdrop(Some(_)) => self.close_side(),
            PointerClick::PanelShortcut(target) => {
                let action = self.home.pointer_button_ok(&self.draw, target, now);
                match panel_shortcut_handoff(action) {
                    Some(PanelShortcutHandoff::Toggle) => {
                        if let Some(panel) = self.panel.as_mut() {
                            panel.close(now, &self.draw.look);
                        }
                    }
                    Some(PanelShortcutHandoff::Open(action)) => {
                        self.pending_panel_button = None;
                        self.panel = None;
                        self.act(action);
                    }
                    _ => {}
                }
                self.redraw = true;
            }
            PointerClick::Backdrop(None) => {
                if let Some(panel) = self.panel.as_mut() {
                    panel.close(now, &self.draw.look);
                    self.redraw = true;
                }
            }
            PointerClick::Lab(_) => {
                self.pointer_moved(x, y);
                self.lab_key(Key::Ok);
            }
        }
        self.release_confirmation_feedback(now);
        self.redraw |= self.home.clear_tile_press();
    }

    fn ok_down(&mut self) {
        if self.remote_confirm.is_some() || self.held_since.is_some() || self.pending_tile_launch.is_some() { return; }
        let now = ticks();
        self.pointer_press = None;
        self.release_confirmation_feedback(now);
        self.touched_at = now;
        if self.wake_idle_dock(now) { return; }
        let Some(surface) = self.confirm_surface() else { return; };
        if surface == ConfirmSurface::Home && self.side.is_none() && self.home.can_hold() {
            self.hold_fired = false;
            self.hold_context = self.home.hold_context_target();
            if let Some((_, id)) = self.hold_context.as_ref() {
                self.redraw |= self.home.press_tile(id, now);
            }
            self.held_since = Some(RemoteHold::start(now, self.hold_context.is_some()));
            return;
        }
        let mut settings_tile = false;
        match surface {
            ConfirmSurface::Home => {
                if let Some(target) = self.home.focused_button_target() {
                    self.home.begin_button_press(target, now);
                } else if !self.home.begin_reorder_confirmation(now) {
                    if let Some(id) = self.home.focused_live_press_id().map(str::to_owned) {
                        self.redraw |= self.home.press_tile(&id, now);
                    }
                }
            }
            ConfirmSurface::Settings => {
                settings_tile = self.screen.as_mut().is_some_and(|screen| screen.begin_confirmation(now));
            }
            ConfirmSurface::Panel => {
                if let Some(panel) = self.panel.as_mut() { panel.begin_confirmation(now); }
            }
            ConfirmSurface::Guide => {
                let t = self.unix_minute();
                if let Some(guide) = self.guide.as_mut() { guide.begin_confirmation(&self.live, None, now, t); }
            }
            ConfirmSurface::Lab => {
                if let Some(lab) = self.lab.as_mut() { lab.begin_confirmation(None, now); }
            }
            ConfirmSurface::Dock => {
                if let Some(id) = self.home.dock_focus().map(|(_, app)| app.id.clone()) {
                    self.redraw |= self.home.press_tile(&id, now);
                }
            }
            ConfirmSurface::Saver => {}
        }
        self.remote_confirm = Some(RemoteConfirm { surface, settings_tile });
        self.redraw = true;
    }

    fn home_hold_context_current(&self, target: &(bool, String)) -> bool {
        !self.hidden && !self.on_its_own() && self.screen.is_none() && self.panel.is_none() && self.guide.is_none()
            && self.saver.is_none() && self.saver_at.is_none() && self.lab.is_none()
            && self.home.hold_context_target().as_ref() == Some(target)
    }

    fn ok_up(&mut self) {
        if let Some(press) = self.remote_confirm.take() {
            if press.accepts_release(self.confirm_surface(), self.screen.as_ref().is_some_and(|screen| screen.tile_press_is_current())) {
                self.key_from(Key::Ok, KeySource::Dpad);
            }
            self.release_confirmation_feedback(ticks());
            self.redraw |= self.home.clear_tile_press();
            return;
        }
        if self.held_since.is_none() {
            return;
        }
        self.hold_wait_ms(ticks());
        self.held_since = None;
        let target = self.hold_context.take();
        if !self.hold_fired && target.as_ref().is_none_or(|target| self.home_hold_context_current(target)) {
            self.key(Key::Ok);
        }
        self.redraw |= self.home.clear_tile_press();
    }

    fn wake_idle_dock(&mut self, now: u32) -> bool {
        self.home_idle_since = None;
        let woke = self.home.show_idle_wallpaper(false, now);
        self.redraw |= woke;
        woke
    }

    fn home_dock_wait_ms(&mut self, now: u32) -> Option<u32> {
        let eligible = self.settings.home_dock_after_idle && self.shown_once && !self.hidden && !self.on_its_own()
            && self.quit_at.is_none() && self.screen.is_none() && self.panel.is_none() && self.guide.is_none()
            && self.lab.is_none() && self.saver.is_none() && self.saver_at.is_none() && self.curtain.is_none()
            && self.held_since.is_none() && self.pointer_press.is_none() && self.home.can_hide_idle_dock();
        let Some(left) = home_idle_left(&mut self.home_idle_since, eligible, now) else {
            self.wake_idle_dock(now);
            return None;
        };
        if self.home.idle_wallpaper_active() {
            return None;
        }
        if left == 0 {
            self.redraw |= self.home.show_idle_wallpaper(true, now);
            return None;
        }
        Some(left)
    }

    fn idle_wait_ms(&mut self) -> Option<u32> {
        // This timer is separate from the Home-only After idle wallpaper.
        if !self.settings.saver_enabled {
            return None;
        }
        let idle_ms = self.settings.idle_seconds * 1000;
        let on_home = self.screen.is_none() && self.lab.is_none() && self.panel.is_none() && self.saver.is_none() && self.guide.is_none();
        if idle_ms == 0 || self.hidden || self.on_its_own() || !on_home || self.saver_at.is_some() {
            return None;
        }
        let left_alone = ticks().wrapping_sub(self.touched_at);
        if left_alone >= idle_ms {
            self.open_saver();
            self.redraw = true;
            return None;
        }
        Some(idle_ms - left_alone)
    }

    fn hold_wait_ms(&mut self, now: u32) -> Option<u32> {
        let hold = self.held_since?;
        if self.hold_fired {
            return None;
        }
        if let Some(left) = hold.wait_ms(now) {
            return Some(left);
        }
        self.hold_fired = true;
        self.redraw = true;
        if let Some(target) = self.hold_context.as_ref() {
            // Do not retarget a press if focus or the surface changed while holding.
            if self.home_hold_context_current(target) {
                self.touched_at = now;
                self.home_idle_since = None;
                self.home.hold(&self.draw, now);
            }
        } else if self.screen.is_none() && self.home.hold_context_target().is_none() {
            self.home.hold(&self.draw, now);
        }
        None
    }

    fn relaunched(&mut self, parameters: Value) {
        self.remote_confirm = None;
        self.release_confirmation_feedback(ticks());
        self.redraw |= self.home.reset_tile_press();
        self.pending_home_button = None;
        self.pending_panel_button = None;
        self.pending_lab_open = None;
        self.touched_at = ticks();
        self.wake_idle_dock(self.touched_at);
        if self.alone && parameters["mode"].as_str() == Some("inputs") {
            return self.input_over_saver(&parameters);
        }
        if self.alone && side_apps::is_home_press(&parameters) {
            note!("relaunch {}: Home pressed over the screensaver, so it closes", parameters);
            return self.close_saver();
        }
        if self.alone {
            return note!("relaunch {}: already up as the screensaver", parameters);
        }
        if self.side.is_some() {
            return self.side_relaunched(&parameters);
        }
        #[cfg(feature = "webos")]
        let came_forward = unsafe { lumen_shell_state(SHELL_FULL_SCREEN) };
        #[cfg(not(feature = "webos"))]
        let came_forward = SHELL_FULL_SCREEN;
        note!("relaunch {}: asked for full screen, {}", parameters, came_forward);
        self.refresh_launch_points();
        if let Some((col, exit)) = dock::arrival(&parameters) {
            return self.arrive_from_dock(col, exit);
        }
        let view = parameters["view"].as_str().map(String::from);
        self.pointer_press = None;
        if self.home_order_preview.is_some() {
            self.home.cancel_reorder();
            self.finish_home_preview(false);
        }
        if view.is_none() && !self.hidden {
            self.home.go_home(&self.draw, ticks());
        }
        self.apply_view(view.as_deref());
        self.ask_for_weather();
        self.redraw = true;
    }

    fn apply_view(&mut self, view: Option<&str>) {
        if view != Some("inputs") {
            self.input_shortcut_request = None;
        }
        if view != Some("guide") && self.guide.is_some() && !self.over_live_tv {
            self.close_guide();
        }
        match view {
            None => {
                self.close_saver();
                self.screen = None;
                self.panel = None;
                self.close_lab();
            }
            Some("glass-lab") => self.open_lab(),
            Some("recent") => {
                self.screen = None;
                self.panel = None;
                self.home.go_to_grid(&self.draw, ticks());
            }
            Some("controls") => {
                self.screen = None;
                match self.panel.as_mut() {
                    Some(panel) if !panel.closing() => panel.close(ticks(), &self.draw.look),
                    _ => self.open_panel(control_center::Kind::Controls),
                }
                self.redraw = true;
            }
            Some("inputs") => {
                self.close_saver();
                self.screen = None;
                self.close_lab();
                self.input_shortcut();
            }
            Some("ambient") => self.open_saver(),
            Some("guide") if self.settings.live_tv_row && !self.over_live_tv => {
                self.screen = None;
                self.panel = None;
                self.open_guide(self.settings.guide_full);
            }
            Some(other) => note!("view {}: not built yet", other),
        }
        self.redraw = true;
    }

    fn prepare_launch_tile_return(&mut self, now: u32) {
        if !self.home.launch_tile_return_pending() { return; }
        let home_visible = self.screen.is_none() && self.panel.is_none() && self.guide.is_none()
            && self.lab.is_none() && self.saver.is_none() && self.saver_at.is_none()
            && (self.side.is_none() || self.side == Some(side_apps::Side::Dock));
        if home_visible && (self.pointer_entry_pending || self.home.return_pointer_owned()) {
            if unsafe { SDL_GetMouseFocus() } == self.window {
                // Resolve actionable pointer focus before painting the returning tile,
                // using the Home hit map saved from before switching apps.
                if self.home.has_painted_pointer_map() {
                    self.pointer_entry_pending = true;
                    self.sample_pointer_entry(now);
                }
            } else if self.home.return_pointer_owned() {
                self.redraw |= self.home.pointer_left(&self.draw, now);
            }
        }
        self.home.finish_launch_tile_return(home_visible, now);
    }

    fn sample_pointer_entry(&mut self, now: u32) {
        if !std::mem::take(&mut self.pointer_entry_pending) || self.hidden
            || self.screen.is_some() || self.guide.is_some() || self.lab.is_some()
            || self.saver.is_some() || self.saver_at.is_some() || self.reorder_surface().is_some()
            || self.pending_tile_launch.is_some() || unsafe { SDL_GetMouseFocus() } != self.window
        {
            return;
        }
        // SDL has announced a pointer on this window; use its current position
        // against the fresh painted hit regions, not the previous app's focus.
        let (mut x, mut y) = (0, 0);
        unsafe { SDL_GetMouseState(&mut x, &mut y); }
        let (x, y) = self.pointer_coords(x, y);
        if let Some(panel) = self.panel.as_mut() {
            if !panel.closing() && panel.opened(now) <= 0.05 {
                self.pointer_entry_pending = true;
                return;
            }
            self.redraw |= panel.point(x, y, now);
        } else if self.side.is_none() || self.side == Some(side_apps::Side::Dock) {
            self.redraw |= self.home.point(&self.draw, x, y, now);
        }
    }

    fn window_event(&mut self, event: u8) {
        match event {
            SDL_WINDOWEVENT_ENTER => {
                self.pointer_entry_pending = true;
                self.redraw = true;
            },
            SDL_WINDOWEVENT_LEAVE => {
                self.pointer_entry_pending = false;
                if self.pointer_press.take().is_some() {
                    self.release_confirmation_feedback(ticks());
                }
                if !self.hidden && self.screen.is_none() && self.panel.is_none() && self.guide.is_none()
                    && self.saver.is_none() && self.lab.is_none() && (self.side.is_none() || self.side == Some(side_apps::Side::Dock))
                {
                    if self.pending_tile_launch.is_none() {
                        self.redraw |= self.home.pointer_left(&self.draw, ticks());
                    }
                } else {
                    self.redraw |= self.home.clear_pointer_tilt();
                }
                if let Some(panel) = self.panel.as_mut() {
                    self.redraw |= self.home.release_shortcut_hover(&self.draw, ticks());
                    self.redraw |= panel.pointer_left(ticks());
                }
                if let Some(saver) = self.saver.as_mut() {
                    self.redraw |= saver.pointer_leave();
                }
            },
            SDL_WINDOWEVENT_FOCUS_LOST if self.alone => note!("focus lost: the screensaver stays until a key"),
            SDL_WINDOWEVENT_FOCUS_LOST => {
                self.cancel_pending_tile_launch();
                self.reorder_arrows = 0;
                self.input_shortcut_request = None;
                self.pending_home_button = None;
                self.pending_panel_button = None;
                self.pointer_entry_pending = false;
                self.pointer_press = None;
                self.held_since = None;
                self.remote_confirm = None;
                self.release_confirmation_feedback(ticks());
                self.hold_context = None;
                self.home.clear_pointer_tilt();
                if self.home.reordering() || self.home_order_preview.is_some() {
                    self.home.cancel_reorder();
                    self.finish_home_preview(false);
                }
                self.close_saver();
                self.hidden = true;
                self.home.hidden(&mut self.draw);
                note!("hidden: {} kB of pictures kept", (self.draw.pictures.bytes() + self.home.backdrop_bytes()) / 1024);
            }
            SDL_WINDOWEVENT_FOCUS_GAINED => {
                self.hidden = false;
                self.wake_idle_dock(ticks());
                self.redraw = true;
                self.read_open_apps();
                self.refresh_launch_points();
                if let Some(screen) = self.screen.as_ref() {
                    screen.refresh_remote_settings();
                }
                note!("shown");
            }
            _ => self.redraw = true,
        }
    }

    fn stats(&self) -> Value {
        json!({
            "rss_kb": status_kb("VmRSS"),
            "peak_kb": status_kb("VmHWM"),
            "pictures": self.draw.pictures.count(),
            "picture_kb": self.draw.pictures.bytes() / 1024,
            "backdrop_kb": self.home.backdrop_bytes() / 1024,
            "refresh_ms": self.home.refresh_ms,
            "last_move": self.home.last_move,
            "hidden": self.hidden,
            "up_ms": self.began.elapsed().as_millis() as u64,
            "preview": format!("{:?}", self.preview.phase()),
        })
    }

    fn draw_frame(&mut self, now: u32) {
        self.draw.veil_fade = self.home.cover_wallpaper_fade_at(now);
        self.draw.settings_ambient = self.home.settings_ambient_at(now);
        let settings_notice = self.home.settings_notice_showing();
        if self.saver.is_some() {
            self.draw_saver(now);
            if settings_notice {
                self.home.toast_over(&mut self.draw, now, self.side.is_some());
            }
            return;
        }
        let printed_notice = self.draw_scene(now, !settings_notice);
        // Capture only after every Native layer (including transitions and
        // panels) is composed, and never capture or paint the notice twice.
        let overlay = self.side.is_some();
        if settings_notice || (!printed_notice && !(self.side == Some(side_apps::Side::Guide) && self.guide.is_none())) {
            self.home.toast_over(&mut self.draw, now, overlay);
        }
    }

    fn draw_scene(&mut self, now: u32, allow_idle_notice: bool) -> bool {
        if self.side == Some(side_apps::Side::Dock) {
            self.home.draw_dock(&mut self.draw, now);
            return false;
        }
        if self.side.is_some_and(side_apps::Side::uses_panel) {
            self.draw_side_panel(now);
            return false;
        }
        if self.side == Some(side_apps::Side::Guide) && self.guide.is_none() {
            self.draw.gfx.into_screen();
            unsafe {
                glClearColor(0.0, 0.0, 0.0, 0.0);
                glClear(GL_COLOR_BUFFER_BIT);
            }
            return false;
        }
        let covered = self.guide.is_some() || self.screen.is_some();
        if covered && self.curtain.as_ref().is_some_and(|c| c.leaving.is_some()) {
            self.curtain.take().map(|c| c.free(&self.draw));
        }
        if covered && self.curtain.is_none() {
            self.draw_cover(now);
            return false;
        }
        if !covered && self.curtain.as_ref().is_some_and(|c| c.leaving.is_none()) {
            self.curtain.take().map(|c| c.free(&self.draw));
        }
        let printed_notice = self.draw_home(now, allow_idle_notice);
        self.draw_curtain(now);
        printed_notice
    }

    fn draw_cover(&mut self, now: u32) {
        if let Some(guide) = self.guide.as_mut() {
            Self::draw_guide(&mut self.draw, guide, self.over_live_tv, &self.live, &self.home, now);
        } else if let Some(screen) = self.screen.as_mut() {
            Self::draw_settings(&mut self.draw, screen, now);
        }
    }

    fn draw_guide(d: &mut Draw, guide: &mut guide::Guide, over_live_tv: bool, live: &live::Live, home: &Home, now: u32) {
        d.pictures.next_frame();
        d.gfx.into_screen();
        unsafe {
            glClearColor(0.0, 0.0, 0.0, if over_live_tv { 0.0 } else { d.clear_alpha() });
            glClear(GL_COLOR_BUFFER_BIT);
            glDisable(GL_BLEND);
        }
        guide.draw(d, now, live, home.unix_now, home.twenty_four_hour);
    }

    fn draw_settings(d: &mut Draw, screen: &mut settings_screen::SettingsScreen, now: u32) {
        d.pictures.next_frame();
        d.gfx.into_screen();
        unsafe {
            glClearColor(0.0, 0.0, 0.0, d.clear_alpha());
            glClear(GL_COLOR_BUFFER_BIT);
            glDisable(GL_BLEND);
        }
        screen.draw(d, now);
        d.pictures.next_frame();
    }

    fn draw_curtain(&mut self, now: u32) {
        let Some(mut c) = self.curtain.take() else { return };
        c.tick(&self.draw.look, now);
        if c.shown(now) > 0.0 && c.needs_drawing() {
            let layer = c.layer(&self.draw);
            self.draw.gfx.screen_is(Some(layer));
            match c.leaving.as_mut() {
                Some(curtain::Leaving::Guide(guide)) => Self::draw_guide(&mut self.draw, guide, false, &self.live, &self.home, now),
                Some(curtain::Leaving::Settings(screen)) => Self::draw_settings(&mut self.draw, screen, now),
                None => self.draw_cover(now),
            }
            self.draw.gfx.screen_is(None);
        }
        if c.shown(now) > 0.0 {
            let bands = match (&c.leaving, self.guide.as_ref(), self.screen.as_mut()) {
                (None, Some(guide), _) => guide.bands(&self.live),
                (None, None, Some(screen)) => screen.bands(),
                _ => Vec::new(),
            };
            let settings_backdrop = match c.leaving.as_ref() {
                Some(curtain::Leaving::Settings(_)) => true,
                Some(curtain::Leaving::Guide(_)) => false,
                None => self.guide.is_none() && self.screen.is_some(),
            };
            c.show(&self.draw, &bands, settings_backdrop, now);
        }
        if c.done(&self.draw.look, now) {
            c.free(&self.draw);
        } else {
            self.curtain = Some(c);
        }
    }

    fn draw_home(&mut self, now: u32, allow_idle_notice: bool) -> bool {
        self.lab_tick(now);
        self.home.active_shortcut = self.panel.as_ref().filter(|p| !p.closing() && p.is_controls())
            .map(|_| home::CONTROLS_BUTTON)
            .or_else(|| self.screen.is_some().then_some(home::SETTINGS_BUTTON))
            .or_else(|| self.opening_notifications.then_some(home::NOTIFICATIONS_BUTTON));
        let controls_alpha = self.panel.as_ref().filter(|p| p.is_controls()).map_or(0.0, |panel| {
            if self.settings.reduce_motion { f32::from(!panel.closing()) } else { panel.opened(now) }
        });
        let plain_home = self.panel.is_none() && self.curtain.is_none() && self.lab.is_none();
        let printed_notice = self.home.draw(&mut self.draw, now, plain_home && allow_idle_notice, controls_alpha);
        let liquid = self.draw.liquid;
        if let Some(lab) = self.lab.as_mut() {
            lab.draw(&mut self.draw, liquid, now);
        }
        let controls = self.panel.as_ref().is_some_and(|p| p.is_controls());
        let scene = self.panel.as_ref().map(|panel| if controls {
            home::PanelScene::Controls { submenu: panel.submenu_uses_current_home() }
        } else {
            home::PanelScene::Inputs
        });
        let (parent_scene, submenu_scene) = self.home.panel_glass_scenes(&self.draw, now, scene);
        if let Some(panel) = self.panel.as_mut() {
            let fade = self.home.glass_wallpaper_fade_at(now);
            let veil = self.home.glass_home_veil_at(now);
            // Only the Control Center over the actual app grid needs the
            // bounded lens. Its submenu draws in this same scoped pass.
            self.draw.with_grid_control_glass(controls && parent_scene.is_some(), |d| {
                d.with_home_glass(fade, veil, parent_scene, |d| panel.draw_with_submenu_scene(d, now, submenu_scene));
            });
        }
        if self.panel.as_ref().is_some_and(|p| p.closed(now)) {
            self.panel = None;
            self.home.panel_glass_scenes(&self.draw, now, None);
        }
        printed_notice
    }

    fn moving(&self, now: u32) -> bool {
        if self.home.settings_notice_moving() { return true; }
        if let Some(moving) = self.saver_moving(now) {
            return moving;
        }
        if self.side.is_none() && (self.screen.is_some() || self.guide.is_some())
            && self.home.cover_wallpaper_fade_at(now).is_some()
        {
            return true;
        }
        if self.curtain.as_ref().is_some_and(|c| !c.done(&self.draw.look, now)) {
            return true;
        }
        if self.home.toast_showing() && !(self.side == Some(side_apps::Side::Guide) && self.guide.is_none()) {
            return true;
        }
        if let Some(guide) = &self.guide {
            return guide.moving(now);
        }
        if self.side == Some(side_apps::Side::Dock) {
            return self.home.moving(now);
        }
        if self.side.is_some() {
            return self.panel.as_ref().is_some_and(|p| p.moving(now));
        }
        if let Some(screen) = &self.screen {
            return screen.moving(now);
        }
        if let Some(lab) = &self.lab {
            return lab.moving(now) || self.home.moving(now);
        }
        self.home.moving(now) || self.panel.as_ref().is_some_and(|p| p.moving(now))
    }

    fn frame_pixels(&mut self, now: u32) -> *mut SDL_Surface {
        self.draw_frame(now);
        unsafe { glFinish() }
        self.draw.gfx.read_screen()
    }

    #[cfg(feature = "dev")]
    pub fn control(&mut self, line: &str, answer: control::Answer) {
        use control::said;
        let mut words = line.splitn(3, ' ');
        let (verb, first, rest) = (words.next().unwrap_or(""), words.next().unwrap_or(""), words.next().unwrap_or(""));
        match verb {
            "where" if self.side == Some(side_apps::Side::Dock) => said(&answer, json!({"screen": "dock", "home": self.home.where_now()})),
            "where" if self.saver.is_some() => said(&answer, self.saver.as_ref().map_or(Value::Null, |s| s.where_now(ticks()))),
            "where" if self.guide.is_some() => said(&answer, self.guide.as_ref().map(|g| g.where_now(&self.live)).unwrap_or_default()),
            "where" if self.lab.is_some() => said(&answer, self.lab.as_ref().map_or(Value::Null, |l| l.where_now(&self.draw.look, self.draw.liquid))),
            "where" => said(&answer, match (self.screen.as_mut(), &self.panel) {
                (Some(screen), _) => screen.where_now(),
                (None, Some(panel)) => panel.where_now(),
                (None, None) => self.home.where_now(),
            }),
            "stats" => said(&answer, self.stats()),
            "toast" => {
                let text = line.splitn(2, ' ').nth(1).unwrap_or("").to_string();
                self.home.toast(&text, false, ticks());
                self.redraw = true;
                said(&answer, json!({"shown": text}));
            }
            "frames" => {
                let shown: Vec<Value> = self.frames.drain(..).map(|(at, ms)| json!([at, (ms * 10.0).round() / 10.0])).collect();
                said(&answer, json!({"now": ticks(), "frames": shown}))
            }
            "get" => said(&answer, Look::names().iter().map(|name| (name.to_string(), json!(self.draw.look.get(name)))).collect::<serde_json::Map<_, _>>().into()),
            "set" | "reset" => {
                let taken = if verb == "reset" {
                    self.draw.look = Look::defaults();
                    true
                } else {
                    rest.parse().is_ok_and(|value| self.draw.look.set(first, value))
                };
                store::write(LOOK_FILE, self.draw.look.changed_from_defaults().as_bytes());
                self.home.look_changed(&mut self.draw);
                self.redraw = true;
                said(&answer, json!({"set": taken, "kept": self.draw.look.changed_from_defaults()}));
            }
            "key" => {
                let keys: Vec<Key> = line.split(' ').skip(1).filter_map(key_named).collect();
                for key in &keys {
                    self.key(*key);
                }
                if self.screen.is_none() && line.split(' ').any(|word| word == "hold") {
                    self.home.hold(&self.draw, ticks());
                    self.redraw = true;
                }
                said(&answer, json!({"pressed": keys.len()}));
            }
            "shot" => {
                let path = format!("/tmp/lumen-native-{}/shot.png", unsafe { getuid() });
                let shot = self.frame_pixels(ticks());
                let saved = !shot.is_null() && unsafe { IMG_SavePNG(shot, CString::new(path.as_str()).unwrap_or_default().as_ptr()) } == 0;
                unsafe { SDL_FreeSurface(shot) }
                self.redraw = true;
                match std::fs::read(&path).ok().filter(|_| saved) {
                    Some(png) => {
                        let mut bytes = format!("{}\n", json!({"png": png.len()})).into_bytes();
                        bytes.extend(png);
                        let _ = answer.send(bytes);
                    }
                    None => said(&answer, json!({"error": "no picture"})),
                }
            }
            "call" => match serde_json::from_str::<Value>(if rest.is_empty() { "{}" } else { rest }) {
                Ok(payload) => {
                    let began = Instant::now();
                    bus::call(first, payload, 8000, move |reply| {
                        let ms = began.elapsed().as_millis() as u64;
                        said(&answer, match reply {
                            Ok(reply) => json!({"ms": ms, "reply": reply}),
                            Err(why) => json!({"ms": ms, "error": why}),
                        });
                    });
                }
                Err(e) => said(&answer, json!({"error": e.to_string()})),
            },
            "quit" => {
                self.running = false;
                said(&answer, json!({"quit": true}));
            }
            _ => said(&answer, json!({"error": "where, stats, get, set <name> <value>, reset, key <left|right|up|down|ok|back>..., shot, call <uri> <json>, quit"})),
        }
    }
}

fn differing_pixels(a: *mut SDL_Surface, b: *mut SDL_Surface) -> Option<usize> {
    unsafe {
        if a.is_null() || b.is_null() || (*a).w != (*b).w || (*a).h != (*b).h {
            return None;
        }
        let (w, h) = ((*a).w as usize, (*a).h as usize);
        let mut differing = 0;
        for y in 0..h {
            let row = |s: *mut SDL_Surface| std::slice::from_raw_parts((*s).pixels.cast::<u8>().add(y * (*s).pitch as usize), w * 4);
            differing += row(a).chunks_exact(4).zip(row(b).chunks_exact(4)).filter(|(p, q)| (0..3).any(|c| (p[c] as i32 - q[c] as i32).abs() > SHOT_MAY_DIFFER_BY)).count();
        }
        Some(differing)
    }
}

fn save_shot(app: &mut App, args: &[String]) -> i32 {
    let mut out = None;
    let (mut at_ms, mut against) = (SHOT_SETTLED_MS, None);
    let mut rest = args.iter().skip(2);
    while let Some(arg) = rest.next() {
        if let Some((_, start, _)) = app.pending_home_button {
            app.finish_home_button(start.wrapping_add(anim::ButtonPress::<()>::ATTACK_MS));
        }
        if let Some((_, start)) = app.pending_panel_button.as_ref() {
            app.finish_panel_button(start.wrapping_add(anim::ButtonPress::<()>::ATTACK_MS));
        }
        if let Some(start) = app.pending_lab_open {
            app.finish_lab_open(start.wrapping_add(anim::ButtonPress::<()>::ATTACK_MS));
        }
        match arg.as_str() {
            "--at" => at_ms = rest.next().and_then(|ms| ms.parse().ok()).unwrap_or(SHOT_SETTLED_MS),
            "--against" => against = rest.next().cloned(),
            "saver" => app.open_saver_for_shot(),
            "dock" => app.open_dock_for_shot(),
            "lab" => app.open_lab(),
            "hold" if app.screen.is_none() => app.home.hold(&app.draw, 1000),
            "hold" => {},
            name => match key_named(name) {
                Some(key) => app.key(key),
                None if out.is_none() => out = Some(name.to_string()),
                None => {}
            },
        }
    }
    if let Some((_, start, _)) = app.pending_home_button {
        app.finish_home_button(start.wrapping_add(anim::ButtonPress::<()>::ATTACK_MS));
    }
    if let Some((_, start)) = app.pending_panel_button.as_ref() {
        app.finish_panel_button(start.wrapping_add(anim::ButtonPress::<()>::ATTACK_MS));
    }
    if let Some(start) = app.pending_lab_open {
        app.finish_lab_open(start.wrapping_add(anim::ButtonPress::<()>::ATTACK_MS));
    }
    let Some(out) = out else {
        eprintln!("usage: lumen --shot <out.png> [--at <ms after the last key>] [--against <kept.png>] [left|right|up|down|ok|back|hold|1-6 ...]");
        return 2;
    };
    app.preview_tick(ticks());
    let shot = app.frame_pixels(1000 + at_ms);
    let saved = !shot.is_null() && unsafe { IMG_SavePNG(shot, CString::new(out.as_str()).unwrap_or_default().as_ptr()) } == 0;
    println!("{} {}", if saved { "saved" } else { "could not save" }, out);
    let Some(kept_path) = against else { return if saved { 0 } else { 1 } };
    let kept = unsafe {
        let loaded = IMG_Load(CString::new(kept_path.as_str()).unwrap_or_default().as_ptr());
        if loaded.is_null() { loaded } else { SDL_ConvertSurfaceFormat(loaded, SDL_PIXELFORMAT_RGBA32, 0) }
    };
    match differing_pixels(shot, kept) {
        Some(differing) if differing <= SHOT_PIXELS_THAT_MAY_DIFFER => {
            println!("same as {kept_path} ({differing} pixels differ)");
            0
        }
        Some(differing) => {
            println!("DIFFERENT from {kept_path}: {differing} pixels differ");
            1
        }
        None => {
            println!("DIFFERENT from {kept_path}: it is missing or another size");
            1
        }
    }
}

fn heard_from_the_app_manager(reply: bus::Reply) {
    let Ok(event) = reply else { return note!("app manager: {:?}", reply) };
    match event["event"].as_str() {
        Some("relaunch") => post(move |app| app.relaunched(event["parameters"].clone())),
        Some("close") => {
            note!("close: the app manager asked");
            post(|app| app.running = false);
        }
        other => note!("app manager: {}", other.unwrap_or("?")),
    }
}

fn main() {
    std::process::exit(run());
}

fn run() -> i32 {
    let began = Instant::now();
    if std::env::var_os("EGL_PLATFORM").is_none() {
        std::env::set_var("EGL_PLATFORM", "wayland");
    }
    if std::env::var_os("XDG_RUNTIME_DIR").is_none() {
        std::env::set_var("XDG_RUNTIME_DIR", "/tmp/xdg");
    }
    util::init();
    let args: Vec<String> = std::env::args().collect();
    let taking_a_shot = args.get(1).is_some_and(|a| a == "--shot");
    let alone = saver_mode::runs_alone(&args);
    note!("start: {}", args.get(1).map_or("no launch argument", String::as_str));
    let start_view = args.get(1).and_then(|launch| launch_view(launch));
    let side = if alone { None } else { side_apps::side_of(&args) };
    let over_live_tv = side == Some(side_apps::Side::Guide);
    let overlay = alone || side.is_some();

    let (window, context, app_dir);
    let (mut screen_w, mut screen_h) = (0, 0);
    unsafe {
        lumen_abi_checked();
        SDL_SetHint(c"SDL_WEBOS_ACCESS_POLICY_KEYS_BACK".as_ptr(), c"true".as_ptr());
        if overlay {
            SDL_SetHint(c"SDL_WEBOS_ACCESS_POLICY_KEYS_EXIT".as_ptr(), c"true".as_ptr());
        }
        if bus::start(&side_apps::bus_name(&args)) {
            bus::subscribe(REGISTER, json!({}), heard_from_the_app_manager);
        }
        // Give LG's SDL pointer its own idle timer. Do not force visibility off:
        // the system should still be able to bring the pointer back on remote motion.
        #[cfg(feature = "webos")]
        if !overlay && !taking_a_shot {
            SDL_SetHint(c"SDL_WEBOS_CURSOR_SLEEP_TIME".as_ptr(), c"5000".as_ptr());
        }
        if SDL_Init(SDL_INIT_VIDEO | SDL_INIT_EVENTS) != 0 {
            note!("SDL_Init: {}", sdl_error());
            return 1;
        }
        IMG_Init(IMG_INIT_JPG | IMG_INIT_PNG);
        let base = SDL_GetBasePath();
        app_dir = if base.is_null() {
            ".".to_string()
        } else {
            let dir = CStr::from_ptr(base).to_string_lossy().into_owned();
            SDL_free(base.cast());
            if dir.len() > 1 { dir.trim_end_matches('/').to_string() } else { dir }
        };
        SDL_GL_SetAttribute(SDL_GL_CONTEXT_PROFILE_MASK, SDL_GL_CONTEXT_PROFILE_ES);
        SDL_GL_SetAttribute(SDL_GL_CONTEXT_MAJOR_VERSION, 2);
        SDL_GL_SetAttribute(SDL_GL_CONTEXT_MINOR_VERSION, 0);
        SDL_GL_SetAttribute(SDL_GL_RED_SIZE, 8);
        SDL_GL_SetAttribute(SDL_GL_GREEN_SIZE, 8);
        SDL_GL_SetAttribute(SDL_GL_BLUE_SIZE, 8);
        SDL_GL_SetAttribute(SDL_GL_ALPHA_SIZE, 8);
        SDL_GL_SetAttribute(SDL_GL_DOUBLEBUFFER, 1);
        SDL_GL_SetAttribute(SDL_GL_DEPTH_SIZE, 0);
        SDL_GL_SetAttribute(SDL_GL_STENCIL_SIZE, 0);
        #[cfg(feature = "webos")]
        {
            let mut display = SDL_DisplayMode { format: 0, w: 0, h: 0, refresh_rate: 0, driverdata: std::ptr::null_mut() };
            if SDL_GetCurrentDisplayMode(0, &mut display) != 0 || display.w == 0 {
                display.w = DESIGN_W as c_int;
                display.h = DESIGN_H as c_int;
            }
            window = SDL_CreateWindow(c"Lumen".as_ptr(), 0, 0, display.w, display.h, SDL_WINDOW_OPENGL | SDL_WINDOW_FULLSCREEN | SDL_WINDOW_SHOWN);
        }
        #[cfg(not(feature = "webos"))]
        {
            window = SDL_CreateWindow(c"Lumen".as_ptr(), 0, 0, DESIGN_W as c_int, DESIGN_H as c_int, SDL_WINDOW_OPENGL | SDL_WINDOW_SHOWN);
        }
        if window.is_null() {
            note!("window: {}", sdl_error());
            return 1;
        }
        #[cfg(feature = "webos")]
        match lumen_claim_window(window, overlay as c_int) {
            1 => note!("window: no wayland info"),
            2 => note!("window: no wl_webos_shell"),
            _ => {}
        }
        context = SDL_GL_CreateContext(window);
        if context.is_null() {
            note!("context: {}", sdl_error());
            return 1;
        }
        SDL_GL_SetSwapInterval(1);
        SDL_GL_GetDrawableSize(window, &mut screen_w, &mut screen_h);
        if overlay && !taking_a_shot {
            glClearColor(0.0, 0.0, 0.0, 0.0);
            glClear(GL_COLOR_BUFFER_BIT);
            SDL_GL_SwapWindow(window);
        }
    }
    let window_at = began.elapsed().as_millis();
    note!("open: {}x{}, {}, {}, {} ms after start", screen_w, screen_h, gl_string(GL_RENDERER), gl_string(GL_VERSION), window_at);

    store::open(&app_dir);
    let mut look = Look::defaults();
    look.apply(&store::read(LOOK_FILE).unwrap_or_default());
    let mut app = App {
        window,
        draw: Draw::new(screen_w, screen_h, &app_dir, look),
        home: Home::new(),
        panel: None,
        screen: None,
        settings_jobs: settings_tv::Shared::default(),
        lab: None,
        saver: None,
        saver_at: None,
        alone,
        guide: None,
        curtain: None,
        live: live::Live::new(),
        over_live_tv,
        side,
        quit_at: None,
        dock_exit_waiting: None,
        settings: Settings::defaults(),
        saved: Value::Null,
        known: Vec::new(),
        launch_points: Value::Null,
        launch_points_in_flight: false,
        app_watch_started: false,
        app_watch: Default::default(),
        launch_points_pending: None,
        initial_settings_ready: false,
        icons_asked_for: HashSet::new(),
        tv_clock_is_24_hour: true,
        fixed_clock: std::env::var("LUMEN_CLOCK").ok().and_then(|clock| clock.split_once('|').map(|(time, date)| (time.to_string(), date.to_string()))),
        fetching_wallpaper: false,
        fetch_wallpapers: !taking_a_shot,
        weather_asked_at: None,
        wallpaper_clock: wallpaper::HomeClock::default(),
        held_since: None,
        remote_confirm: None,
        hold_context: None,
        pointer_press: None,
        pending_tile_launch: None,
        pending_home_button: None,
        notification_probe_at: None,
        notification_probe_active: false,
        opening_notifications: false,
        pending_panel_button: None,
        input_shortcut_request: None,
        pending_lab_open: None,
        pointer_entry_pending: false,
        reorder_arrows: 0,
        home_order_preview: None,
        touched_at: 0,
        home_idle_since: None,
        preview: preview::Preview::new(),
        placed_video: None,
        hold_fired: false,
        frames: std::collections::VecDeque::new(),
        shown_once: false,
        hidden: false,
        redraw: true,
        running: true,
        began,
        boot: vec![format!("window {window_at}")],
        boot_written: false,
    };
    app.mark("programs");
    if alone {
        app.start_alone();
    } else if let Some(side) = side {
        let launch = args.get(1).and_then(|a| serde_json::from_str::<Value>(a).ok()).unwrap_or(Value::Null);
        app.start_side(side, &launch);
    } else {
        app.load_kept();
        app.refresh_from_tv();
        if !taking_a_shot { control_cache::start(); }
        let start = args.get(1).and_then(|a| serde_json::from_str::<Value>(a).ok()).unwrap_or(Value::Null);
        if let Some((col, exit)) = dock::arrival(&start["parameters"]) {
            app.arrive_from_dock(col, exit);
        } else if start_view.is_some() {
            app.apply_view(start_view.as_deref());
        }
    }

    if taking_a_shot {
        for job in INBOX.lock().map(|mut inbox| std::mem::take(&mut *inbox)).unwrap_or_default() {
            job(&mut app);
        }
        return save_shot(&mut app, &args);
    }

    #[cfg(feature = "dev")]
    control::start(if app.on_its_own() { control::OVERLAY_PORT } else { control::PORT });
    let per_ms = 1000.0 / unsafe { SDL_GetPerformanceFrequency() } as f64;
    let mut first_frame_shown = false;
    let mut wait_ms = 0;
    let mut was_moving = false;
    let mut reorder_cursor = pointer::ReorderCursor::default();

    while app.running {
        let mut e = SDL_Event { padding: [0; 7] };
        let mut waited = unsafe { if wait_ms > 0 { SDL_WaitEventTimeout(&mut e, wait_ms as c_int) } else { SDL_PollEvent(&mut e) } };
        while waited != 0 {
            let carrying = app.reorder_surface().is_some();
            if is_cursor_visibility_event(&e) {
                reorder_cursor.sync(carrying, app.hidden);
                waited = unsafe { SDL_PollEvent(&mut e) };
                continue;
            }
            #[cfg(feature = "webos")]
            if !carrying && has_pointer_motion(&e) {
                pointer::saver_cursor::restore_after_motion();
            }
            reorder_cursor.sync(carrying, app.hidden || has_pointer_motion(&e));
            if !app.hidden && (app.saver.is_some() || app.saver_at.is_some()) && is_saver_dismiss_input(&e, app.saver.is_some()) {
                // Dismissal is consumed here; never scroll or click through.
                let now = ticks();
                app.touched_at = now;
                app.pointer_entry_pending = false;
                app.pointer_press = None;
                app.held_since = None;
                app.remote_confirm = None;
                app.release_confirmation_feedback(now);
                app.hold_context = None;
                if app.saver.is_some() {
                    // OK uses the normal saver fade-out without stepping photos.
                    app.saver_key(Key::Ok);
                } else {
                    app.close_saver();
                    app.redraw = true;
                }
                if !app.running {
                    break;
                }
                waited = unsafe { SDL_PollEvent(&mut e) };
                continue;
            }
            match unsafe { e.kind } {
                SDL_QUIT => {
                    note!("close: quit");
                    app.running = false;
                }
                SDL_WINDOWEVENT => app.window_event(unsafe { e.window.event }),
                SDL_KEYDOWN => {
                    app.pointer_entry_pending = false;
                    let (sym, scancode, repeat) = unsafe { (e.key.keysym.sym, e.key.keysym.scancode, e.key.repeat != 0) };
                    match key_of(sym, scancode) {
                        Some(Key::Ok | Key::Back | Key::Digit(_)) if repeat => {}
                        Some(Key::Ok) => app.ok_down(),
                        Some(key) => {
                            app.reorder_arrow(key, true);
                            app.key(key);
                        }
                        None => note!("key {}, scancode {}", sym, scancode),
                    }
                }
                SDL_MOUSEMOTION => {
                    if !carrying || has_pointer_motion(&e) {
                        let (x, y) = unsafe { (e.motion.x, e.motion.y) };
                        app.pointer_moved(x, y);
                    }
                }
                SDL_MOUSEBUTTONDOWN => {
                    let (x, y, button) = unsafe { (e.button.x, e.button.y, e.button.button) };
                    app.pointer_down(x, y, button);
                }
                SDL_MOUSEBUTTONUP => {
                    let (x, y, button) = unsafe { (e.button.x, e.button.y, e.button.button) };
                    app.pointer_up(x, y, button);
                }
                SDL_MOUSEWHEEL => {
                    let (x, y, direction) = unsafe { (e.wheel.x, e.wheel.y, e.wheel.direction) };
                    if x != 0 || y != 0 {
                        app.wheel(wheel_rows(y, direction));
                    }
                }
                SDL_KEYUP => {
                    let (sym, scancode) = unsafe { (e.key.keysym.sym, e.key.keysym.scancode) };
                    match key_of(sym, scancode) {
                        Some(Key::Ok) => app.ok_up(),
                        Some(key) if key.is_direction() => {
                            app.reorder_arrow(key, false);
                            app.redraw |= app.home.release_directional_key(key, ticks());
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
            waited = unsafe { SDL_PollEvent(&mut e) };
        }
        for job in INBOX.lock().map(|mut inbox| std::mem::take(&mut *inbox)).unwrap_or_default() {
            job(&mut app);
        }
        if !app.running {
            break;
        }

        let until_next_minute = app.tick_clock();
        let saver_wait = app.tick_saver(ticks());
        let side_wait = app.side_wait_ms();
        if !app.running {
            break;
        }
        app.change_wallpaper_if_due();
        app.live_tick();
        let now = ticks();
        let hold_wait = app.hold_wait_ms(now);
        let pointer_hold_wait = app.pointer_hold_wait_ms(now);
        if hold_wait.is_none() && pointer_hold_wait.is_none() && app.remote_confirm.is_none() && app.pointer_press.is_none() {
            app.redraw |= app.home.clear_tile_press();
        }
        let button_wait = app.finish_home_button(now);
        let launch_wait = app.tile_launch_wait(now);
        reorder_cursor.sync(app.reorder_surface().is_some(), app.hidden);
        let panel_button_wait = app.finish_panel_button(now);
        let lab_open_wait = app.finish_lab_open(now);
        let idle_saver_wait = app.idle_wait_ms();
        let idle_dock_wait = app.home_dock_wait_ms(ticks());
        let app_list_wait = app.launch_points_wait_ms(ticks());
        let notification_wait = app.notification_probe_wait_ms(ticks());
        let sound_output_wait = if app.hidden { None } else { app.panel.as_mut().and_then(|panel| panel.sound_output_wait_ms(ticks())) };
        app.preview_tick(ticks());
        let cache_wait = control_cache::wait_ms();
        let panel_open_wait = if app.hidden {
            None
        } else {
            app.panel.as_mut().and_then(|panel| panel.open_wait_ms(ticks()))
        };
        let hold_wait = hold_wait.into_iter().chain(pointer_hold_wait).chain(button_wait).chain(launch_wait).chain(panel_button_wait).chain(lab_open_wait).chain(app.guide_wait_ms()).chain(idle_saver_wait)
            .chain(idle_dock_wait).chain(app_list_wait).chain(notification_wait).chain(app.preview.wait_ms(ticks())).chain(sound_output_wait).chain(side_wait).chain(cache_wait).chain(panel_open_wait).min();
        if !app.boot_written && first_frame_shown && app.began.elapsed().as_millis() >= BOOT_WINDOW_MS {
            app.write_boot_line();
        }
        let now = ticks();
        let moving = app.moving(now);
        if !moving && app.home.move_ended(now) {
            app.redraw = true;
        }
        if was_moving && !moving {
            app.redraw = true;
        }
        was_moving = moving;
        if app.hidden || (!moving && !app.redraw) {
            wait_ms = if app.boot_written { until_next_minute } else { until_next_minute.min(1000) };
            if let Some(hold) = hold_wait {
                wait_ms = wait_ms.min(hold.max(1));
            }
            if let Some(saver) = saver_wait {
                wait_ms = wait_ms.min(saver.max(1));
            }
            if app.settings.wp_auto_minutes > 0.0 {
                wait_ms = wait_ms.min(2_000);
            }
            if app.settings.live_tv_row {
                wait_ms = wait_ms.min(livetv::TICK_MS as u32);
            }
            continue;
        }
        wait_ms = 0;
        app.redraw = false;

        let draw_from = unsafe { SDL_GetPerformanceCounter() };
        app.prepare_launch_tile_return(now);
        app.draw_frame(now);
        app.sample_pointer_entry(now);
        if app.draw.look.finish != 0.0 || app.lab.is_some() {
            unsafe { glFinish() }
        }
        let draw_ms = (unsafe { SDL_GetPerformanceCounter() } - draw_from) as f64 * per_ms;
        unsafe { SDL_GL_SwapWindow(app.window) }
        app.launch_after_painted_frame(now);
        app.home.frame_shown(ticks(), draw_ms);
        if app.frames.len() >= 600 {
            app.frames.pop_front();
        }
        app.frames.push_back((ticks(), draw_ms as f32));
        app.dock_exit_after_frame();
        if let Some(lab) = app.lab.as_mut() {
            lab.frame_shown(ticks(), draw_ms);
        }
        if !first_frame_shown {
            first_frame_shown = true;
            app.shown_once = true;
            app.mark("first-frame");
            note!("first frame shown {} ms after start, RSS {} kB", app.began.elapsed().as_millis(), status_kb("VmRSS"));
            if app.side.is_some() {
                app.write_boot_line();
            }
        }
    }

    app.close_preview_now();
    drop(reorder_cursor);
    note!("RSS {} kB, peak {} kB", status_kb("VmRSS"), status_kb("VmHWM"));
    unsafe {
        SDL_GL_DeleteContext(context);
        SDL_DestroyWindow(window);
        IMG_Quit();
        SDL_Quit();
    }
    0
}

#[cfg(test)]
mod tests {

    #[test]
    fn tile_launch_requires_the_timestamp_of_the_settled_frame() {
        use super::{anim::TILE_RELEASE_MS, ConfirmSurface, PendingTileLaunch};
        let at = u32::MAX - 10;
        let launch = PendingTileLaunch { id: "app".into(), surface: ConfirmSurface::Home, released_at: at };
        assert_eq!(launch.wait(at), Some(TILE_RELEASE_MS));
        assert_eq!(launch.wait(at.wrapping_add(TILE_RELEASE_MS - 1)), Some(1));
        assert_eq!(launch.wait(at.wrapping_add(TILE_RELEASE_MS)), None);
    }

    #[test]
    fn static_non_wallpaper_switches_do_not_reload_background_or_rebuild_lists() {
        let before = super::Settings::parse("{}").unwrap();
        for (key, new) in [("hideNames", serde_json::json!(true)), ("reduceMotion", serde_json::json!(true)),
            ("homeDockAfterIdle", serde_json::json!(true)), ("guidePreview", serde_json::json!(true)),
            ("showAllApps", serde_json::json!(true)), ("ambientOn", serde_json::json!(true))] {
            let mut config = serde_json::json!({});
            config[key] = new;
            let after = super::Settings::parse(&config.to_string()).unwrap();
            assert_eq!(super::SettingsRefresh::between(&before, &after), super::SettingsRefresh::default(), "{key}");
        }
    }

    #[test]
    fn a_settings_change_refreshes_only_its_dependent_surface() {
        let before = super::Settings::parse("{}").unwrap();
        let after = super::Settings::parse(r#"{"wallpaperType":"plain","showAmPm":false,"liveTvRow":false}"#).unwrap();
        assert_eq!(super::SettingsRefresh::between(&before, &after), super::SettingsRefresh {
            live: true, clock: true, wallpaper: true, wallpaper_fetch: true, ..super::SettingsRefresh::default()
        });
        let after = super::Settings::parse(r#"{"wallpaperPicks":["cloud:a"]}"#).unwrap();
        assert_eq!(super::SettingsRefresh::between(&before, &after), super::SettingsRefresh {
            wallpaper_fetch: true, ..super::SettingsRefresh::default()
        });
    }

    use super::*;

    #[test]
    fn physical_confirmation_cannot_cross_surface_or_retarget_a_tile() {
        let panel = RemoteConfirm { surface: ConfirmSurface::Panel, settings_tile: false };
        assert!(panel.accepts_release(Some(ConfirmSurface::Panel), false));
        assert!(!panel.accepts_release(Some(ConfirmSurface::Home), false));
        assert!(!panel.accepts_release(None, true));
        let tile = RemoteConfirm { surface: ConfirmSurface::Settings, settings_tile: true };
        assert!(tile.accepts_release(Some(ConfirmSurface::Settings), true));
        assert!(!tile.accepts_release(Some(ConfirmSurface::Settings), false));
    }

    #[test]
    fn creating_folders_is_opt_in_and_can_keep_more_than_three() {
        let mut c = serde_json::Map::new();
        assert!(!move_app_to_folder(&mut c, "0", "Games", false));
        assert!(!c.contains_key("folders"));
        for (id, name) in [("a","Series"), ("b","Movies"), ("c","Tools"), ("d","Games")] {
            assert!(move_app_to_folder(&mut c, id, name, true));
        }
        assert!(!move_app_to_folder(&mut c, "e", "series", true));
        assert!(!move_app_to_folder(&mut c, "e", " ", true));
        assert!(move_app_to_folder(&mut c, "e", "Series", false));
        assert_eq!(c["folders"].as_array().unwrap().len(), 4);
        assert_eq!(c["folders"][0]["appIds"], json!(["a","e"]));
    }

    #[test]
    fn home_order_moves_a_folder_like_a_tile_and_cleans_its_slot_when_emptied() {
        let keys: Vec<String> = ["a", "b", "folder:Tools", "c"].map(str::to_owned).to_vec();
        let visible: HashSet<String> = keys.iter().cloned().collect();
        assert_eq!(preview_app_order(&keys, &visible, "folder:Tools", -2).unwrap(), ["folder:Tools", "a", "b", "c"]);
        let mut saved = json!({"appIds":keys,"folders":[{"name":"Tools","appIds":["x"]}]});
        strip_from_folders(saved.as_object_mut().unwrap(), "x");
        assert_eq!(saved["folders"], json!([]));
        assert_eq!(saved["appIds"], json!(["a","b","c"]));
    }

    fn ids(values: &[&str]) -> Vec<String> {
        values.iter().map(|&value| value.to_owned()).collect()
    }

    fn installed(values: &[&str]) -> Vec<apps::App> {
        let launch_points: Vec<_> = values.iter().map(|&id| json!({"id": id, "title": id})).collect();
        apps::listed(&json!({"launchPoints": launch_points}), &[])
    }

    #[test]
    fn remove_from_home_preserves_the_other_automatic_app_slots() {
        let mut config = json!({"appIds": [], "folders":[{"name":"Tools","appIds":["b"]}]});
        let defaults = Settings::parse(&config.to_string()).unwrap();
        let roster = installed(&["a", "b", "c"]);
        let before = effective_home_order(&defaults, &roster);
        assert!(before.iter().any(|id| id.as_str() == "b"));
        remove_from_home(config.as_object_mut().unwrap(), "b", before.clone());
        let after = Settings::parse(&config.to_string()).unwrap();
        assert_eq!(after.app_ids, before.into_iter().filter(|id| id.as_str() != "b").collect::<Vec<_>>());
        assert!(!after.uses_default_home_order());
        assert!(after.folders.is_empty());
        assert!(roster.iter().any(|app| app.id == "b"), "hiding is not uninstalling");
    }

    #[test]
    fn removing_the_last_root_slot_or_folder_does_not_reenable_automatic_apps() {
        for (doc, order) in [
            (json!({"appIds":["a"]}), ids(&["a"])),
            (json!({"appIds":["a","folder:Tools"],"folders":[{"name":"Tools","appIds":["a"]}]}), ids(&["a", "folder:Tools"])),
        ] {
            let mut config = doc;
            remove_from_home(config.as_object_mut().unwrap(), "a", order);
            assert_eq!(config["appIds"], json!([]));
            assert_eq!(config["appIdsExplicitEmpty"], json!(true));
            let parsed = Settings::parse(&config.to_string()).unwrap();
            assert!(effective_home_order(&parsed, &installed(&["a", "b"])).is_empty());
        }
        assert!(Settings::parse(r#"{"appIds":[]}"#).unwrap().uses_default_home_order());
    }

    #[test]
    fn entering_a_folder_from_automatic_home_keeps_the_original_root_slot() {
        let mut config = json!({});
        let order = ids(&["a","b","c"]);
        assert!(!move_into_folder(config.as_object_mut().unwrap(), "b", "", true, Some(order.clone())));
        assert_eq!(config, json!({}));
        assert!(move_into_folder(config.as_object_mut().unwrap(), "b", "Tools", true, Some(order.clone())));
        assert_eq!(config["appIds"], json!(["a","b","c"]));
        assert_eq!(config["folders"][0]["appIds"], json!(["b"]));
        assert!(take_out_of_folder(config.as_object_mut().unwrap(), "b", order));
        assert_eq!(config["appIds"], json!(["a","b","c"]));
        assert_eq!(config["folders"], json!([]));
    }

    #[test]
    fn taking_out_an_app_keeps_existing_home_slots() {
        let mut config = json!({"folders":[{"name":"Tools","appIds":["a","b"]}]});
        assert!(take_out_of_folder(config.as_object_mut().unwrap(), "a", ids(&["c","a","folder:Tools","d"])));
        assert_eq!(config["appIds"], json!(["c","a","folder:Tools","d"]));
        assert_eq!(config["folders"][0]["appIds"], json!(["b"]));
        let untouched = config.clone();
        assert!(!take_out_of_folder(config.as_object_mut().unwrap(), "a", ids(&["a"])));
        assert_eq!(config, untouched);
    }

    #[test]
    fn taking_out_without_a_slot_inserts_next_to_or_replaces_its_folder() {
        let mut config = json!({"folders":[{"name":"Tools","appIds":["a","b"]}]});
        assert!(take_out_of_folder(config.as_object_mut().unwrap(), "a", ids(&["c","folder:Tools","d"])));
        assert_eq!(config["appIds"], json!(["c","folder:Tools","a","d"]));
        assert!(take_out_of_folder(config.as_object_mut().unwrap(), "b", ids(&["c","folder:Tools","a","d"])));
        assert_eq!(config["appIds"], json!(["c","b","a","d"]));
        assert_eq!(config["folders"], json!([]));
    }

    #[test]
    fn taking_out_from_an_unanchored_folder_respects_the_existing_folder_order() {
        let mut config = json!({"folders":[{"name":"Tools","appIds":["a","b"]},{"name":"Media","appIds":["e"]}]});
        assert!(take_out_of_folder(config.as_object_mut().unwrap(), "a", ids(&["c","d"])));
        assert_eq!(config["appIds"], json!(["c","d","folder:Tools","a","folder:Media"]));
    }

    #[test]
    fn folder_order_saves_only_visible_slots_and_preserves_membership() {
        let mut config = json!({"appIds":["folder:Tools"],"folders":[{"name":"Tools","appIds":["a","unavailable","b"]}]});
        let c = config.as_object_mut().unwrap();
        assert!(set_folder_order(c, "Tools", &["b".into(), "a".into()]));
        assert_eq!(c["folders"][0]["appIds"], json!(["b","unavailable","a"]));
        assert_eq!(c["appIds"], json!(["folder:Tools"]));
        assert!(!set_folder_order(c, "Tools", &["a".into(), "missing".into()]));
        assert!(!set_folder_order(c, "Tools", &["a".into(), "a".into()]));
        assert_eq!(c["folders"][0]["appIds"], json!(["b","unavailable","a"]));
    }

    #[test]
    fn home_order_preview_preserves_hidden_slots_and_only_ok_can_produce_a_save() {
        let names = |seq: &[&str]| seq.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let original = names(&["A", "unavailable", "B", "in-folder", "C"]);
        let visible = names(&["A", "B", "C"]).into_iter().collect();
        let proposed = preview_app_order(&original, &visible, "A", 2).unwrap();
        assert_eq!(proposed, names(&["B", "unavailable", "C", "in-folder", "A"]));
        assert_eq!(original, names(&["A", "unavailable", "B", "in-folder", "C"]));
        let draft = || HomeOrderPreview { moving: "A".into(), original: original.clone(), proposed: proposed.clone() };
        assert_eq!(draft().confirmed(false), None);
        assert_eq!(draft().confirmed(true), Some(proposed.clone()));
        let unchanged = preview_app_order(&proposed, &visible, "A", -2).unwrap();
        assert_eq!(HomeOrderPreview { moving: "A".into(), original, proposed: unchanged }.confirmed(true), None);
    }

    #[test]
    fn newly_installed_apps_append_without_readding_hidden_or_folder_apps() {
        fn apps(ids: &[&str]) -> Vec<apps::App> {
            let points: Vec<_> = ids.iter().map(|&id| json!({"id": id, "title": id})).collect();
            apps::listed(&json!({"launchPoints": points}), &[])
        }
        let settings = Settings::parse(r#"{"appIds":["b","a","temporarily-unavailable"],"folders":[{"name":"Tools","appIds":["already-in-folder"]}]}"#).unwrap();
        let before = apps(&["a", "b", "hidden-by-user"]);
        let after = apps(&["brand-new", "b", "hidden-by-user", "a", "already-in-folder", "brand-new",
            side_apps::OVERLAY_APP_ID]);
        assert!(!after.iter().any(|app| app.id.starts_with("com.fingers986.lumen.shortcut.")));
        assert_eq!(append_installed_apps(&before, &after, &settings).unwrap(), ["b", "a", "temporarily-unavailable", "brand-new"]);
        assert_eq!(append_installed_apps(&after, &after, &settings), None);
        assert_eq!(append_installed_apps(&[], &after, &settings), None);

        let defaults = Settings::defaults();
        assert_eq!(append_installed_apps(&apps(&["a", "b"]), &apps(&["new", "b", "a"]), &defaults).unwrap(), ["a", "b", "lumen:settings", "com.palm.app.settings", "lumen:inputs", "new"]);
    }

    #[test]
    fn saver_dismisses_on_remote_press_pointer_movement_or_scroll() {
        let mut event = SDL_Event { padding: [0; 7] };
        event.kind = SDL_KEYDOWN;
        assert!(!is_saver_dismiss_input(&event, true));
        event.key.keysym.sym = SDLK_RETURN;
        assert!(is_saver_dismiss_input(&event, true));
        event.key.keysym.sym = 0;
        event.key.keysym.scancode = WEBOS_BACK_SCANCODE;
        assert!(is_saver_dismiss_input(&event, true));
        event.key.keysym.scancode = 0;
        event.kind = SDL_MOUSEBUTTONDOWN;
        assert!(is_saver_dismiss_input(&event, true));
        for kind in [SDL_KEYUP, SDL_MOUSEBUTTONUP, SDL_WINDOWEVENT, SDL_MOUSEMOTION, SDL_MOUSEWHEEL] {
            event.kind = kind;
            assert!(!is_saver_dismiss_input(&event, true));
        }
        event.kind = SDL_MOUSEMOTION;
        event.motion.yrel = -1;
        assert!(is_saver_dismiss_input(&event, true));

        let mut wheel = SDL_Event { padding: [0; 7] };
        wheel.kind = SDL_MOUSEWHEEL;
        wheel.wheel.x = 1;
        assert!(is_saver_dismiss_input(&wheel, true));
        wheel.wheel.x = 0;
        wheel.wheel.y = -1;
        assert!(is_saver_dismiss_input(&wheel, true));
    }

    #[test]
    fn automatic_cursor_visibility_keys_never_dismiss_the_saver() {
        for kind in [SDL_KEYDOWN, SDL_KEYUP] {
            for (sym, scancode) in [
                (0, WEBOS_CURSOR_SHOW_SCANCODE),
                (0, WEBOS_CURSOR_HIDE_SCANCODE),
                (0x0120_0201, 0),
                (0x0120_0202, 0),
                (SDL_SCANCODE_MASK | WEBOS_CURSOR_SHOW_SCANCODE, 0),
                (SDL_SCANCODE_MASK | WEBOS_CURSOR_HIDE_SCANCODE, 0),
            ] {
                let mut event = SDL_Event { padding: [0; 7] };
                event.kind = kind;
                event.key.keysym.sym = sym;
                event.key.keysym.scancode = scancode;
                assert!(is_cursor_visibility_event(&event));
                assert!(!is_saver_dismiss_input(&event, true));
                assert!(!is_saver_dismiss_input(&event, false));
            }
        }
    }

    #[test]
    fn left_and_right_reach_the_open_savers_photo_controls() {
        let mut event = SDL_Event { padding: [0; 7] };
        event.kind = SDL_KEYDOWN;
        for sym in [SDLK_LEFT, SDLK_RIGHT] {
            event.key.keysym.sym = sym;
            assert!(!is_saver_dismiss_input(&event, true));
            assert!(is_saver_dismiss_input(&event, false));
        }
        event.key.keysym.sym = SDLK_UP;
        assert!(is_saver_dismiss_input(&event, true));
    }

    #[test]
    fn regular_home_wheel_preserves_direction() {
        assert_eq!(wheel_rows(-2, 0), 2);
        assert_eq!(wheel_rows(2, 0), -2);
        assert_eq!(wheel_rows(2, SDL_MOUSEWHEEL_FLIPPED), 2);
        assert_eq!(wheel_rows(0, SDL_MOUSEWHEEL_FLIPPED), 0);
    }

    #[test]
    fn home_idle_timer_requires_thirty_uninterrupted_seconds_on_home() {
        let mut since = None;
        assert_eq!(home_idle_left(&mut since, false, 100_000), None);
        assert_eq!(home_idle_left(&mut since, true, 100_000), Some(30_000));
        assert_eq!(home_idle_left(&mut since, true, 129_999), Some(1));
        assert_eq!(home_idle_left(&mut since, false, 130_000), None);
        assert_eq!(home_idle_left(&mut since, true, 150_000), Some(30_000));
        assert_eq!(home_idle_left(&mut since, true, 180_000), Some(0));
        since = None; // Input re-arms the timer.
        assert_eq!(home_idle_left(&mut since, true, 180_010), Some(30_000));
        since = Some(u32::MAX - 500);
        assert_eq!(home_idle_left(&mut since, true, 499), Some(29_000));
    }

    #[test]
    fn remote_tile_menu_opens_at_300ms() {
        let since = 500;
        let hold = RemoteHold::start(since, true);
        assert_eq!(hold.wait_ms(since), Some(300));
        assert_eq!(hold.wait_ms(since + 299), Some(1));
        assert_eq!(hold.wait_ms(since + 300), None);

        let other_hold = RemoteHold::start(since, false);
        assert_eq!(other_hold.wait_ms(since + 300), Some(300));
        assert_eq!(other_hold.wait_ms(since + 599), Some(1));
        assert_eq!(other_hold.wait_ms(since + 600), None);

        let wrapped = RemoteHold::start(u32::MAX - 150, true);
        assert_eq!(wrapped.wait_ms(148), Some(1));
        assert_eq!(wrapped.wait_ms(149), None);
    }

    #[test]
    fn a_context_backdrop_tap_cannot_click_through_or_dismiss_a_new_menu() {
        let at = (200.0, 100.0);
        let old = PointerClick::HomeMenuBackdrop(50);
        let press = PointerPress::new(old, at, 1, 60);
        assert!(press.releases_on(Some(old), at, 1));
        assert!(!press.releases_on(None, at, 1));
        assert!(!press.releases_on(Some(PointerClick::HomeMenuBackdrop(61)), at, 1));
        assert!(!press.releases_on(Some(old), (220.0, 120.0), 1));
    }

    #[test]
    fn cursor_release_only_activates_the_original_target_and_not_a_drag() {
        let press = PointerPress::new(PointerClick::Panel(control_center::PointerTarget::Cell(1, 2)), (200.0, 112.0), 1, 5);
        assert!(press.releases_on(Some(press.target), (201.0, 120.0), 1));
        assert!(!press.releases_on(Some(PointerClick::Panel(control_center::PointerTarget::Cell(1, 3))), (205.0, 115.0), 1));
        assert!(!press.releases_on(None, (205.0, 115.0), 1));
        assert!(!press.releases_on(Some(press.target), (230.0, 112.0), 1));
        assert!(!press.releases_on(Some(press.target), (200.0, 112.0), 3));
    }

    #[test]
    fn dismissing_on_the_backdrop_requires_a_tap_outside_the_same_overlay() {
        let target = PointerClick::Backdrop(Some(side_apps::Side::Quick));
        let press = PointerPress::new(target, (500.0, 300.0), 1, 5);
        assert!(press.releases_on(Some(target), (502.0, 302.0), 1));
        assert!(!press.releases_on(None, (502.0, 302.0), 1)); // Gap inside the panel.
        assert!(!press.releases_on(Some(PointerClick::Panel(control_center::PointerTarget::Cell(0, 0))), (502.0, 302.0), 1));
        assert!(!press.releases_on(Some(PointerClick::Backdrop(Some(side_apps::Side::Dock))), (502.0, 302.0), 1));
        assert!(!press.releases_on(Some(target), (550.0, 300.0), 1)); // Drag, not a tap.
    }

    #[test]
    fn the_other_top_buttons_open_their_destination_instead_of_toggling_the_panel() {
        assert_eq!(panel_shortcut_handoff(Some(Action::Top("controls"))), Some(PanelShortcutHandoff::Toggle));
        for which in ["settings", "notifications"] {
            assert_eq!(panel_shortcut_handoff(Some(Action::Top(which))),
                Some(PanelShortcutHandoff::Open(Action::Top(which))));
        }
        assert_eq!(panel_shortcut_handoff(None), None);
    }

    #[test]
    fn a_panel_shortcut_release_cannot_become_a_panel_option_or_backdrop() {
        let press = PointerPress::new(PointerClick::Panel(control_center::PointerTarget::Input(0)), (1750.0, 116.0), 1, 5);
        assert!(press.releases_on(Some(press.target), (1750.0, 116.0), 1));
        assert!(!press.releases_on(Some(PointerClick::Backdrop(None)), (1750.0, 120.0), 1));
        assert!(!press.releases_on(None, (1750.0, 120.0), 1));
    }

    #[test]
    fn the_view_asked_for_at_launch_is_read_from_the_app_managers_argument() {
        assert_eq!(launch_view(r#"{"event":"launch","appId":"com.fingers986.lumen.native","parameters":{"view":"ambient"},"interfaceVersion":2}"#).as_deref(), Some("ambient"));
        assert_eq!(launch_view(r#"{"event":"launch","parameters":{}}"#), None);
        assert_eq!(launch_view("--shot"), None);
    }

    #[test]
    fn the_remotes_back_key_is_known_by_its_scancode_alone() {
        assert_eq!(key_of(0, WEBOS_BACK_SCANCODE), Some(Key::Back));
        assert_eq!(key_of(SDLK_RETURN, 0), Some(Key::Ok));
        assert_eq!(key_of(0, 0), None);
    }
}
