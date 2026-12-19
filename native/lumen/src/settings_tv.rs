use crate::inputs::from_tv as inputs_from;
pub use crate::inputs::Input;
use crate::{bus, root};
use serde_json::{json, Value};
use std::cmp::Ordering;
use std::sync::{Arc, Mutex};

const INPUT_STATUS: &str = "luna://com.webos.service.eim/getAllInputStatus";
const APP_LOAD_STATUS: &str = "luna://com.webos.applicationManager/getAppLoadStatus";
const LIVE_TV: &str = "com.webos.app.livetv";
// The fork's release catalogue supplies the exact IPK URL and checksum.
const SIDE_LISTING: Option<&str> = Some("https://raw.githubusercontent.com/fingers986/lumen-webos/hbc-repo/stable/apps.json");
// Pause background version comparisons, not the explicit install readback.
const AUTO_COMPARE_TV_SCRIPTS: bool = false;
const VERIFY_FAILED: &str = "Couldn’t verify the change on the TV";

pub(crate) const INPUT_ASSIGNED_LABEL: &str = "Assigned in Mahta";
const MAHTA_COMMANDS_NOTICE: &str = "In Mahta > Remote, turn on Enable Run command shortcuts.";

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) enum RemoteCommands {
    Enabled,
    Disabled,
    Untrusted,
    #[default]
    Unknown,
}

impl RemoteCommands {
    pub(crate) fn notice(self) -> Option<&'static str> {
        match self {
            Self::Disabled => Some(MAHTA_COMMANDS_NOTICE),
            Self::Untrusted => Some("Mahta cannot run commands with its current remote configuration."),
            _ => None,
        }
    }
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct TvState {
    pub scripts: String,
    pub home: String,
    pub(crate) home_dock: bool,
    pub(crate) home_key: String,
    pub(crate) input_key: String,
    pub(crate) remote_commands: RemoteCommands,
    pub(crate) stock_home: bool,
    pub native: String,
    pub power_on: String,
    pub power_on_support: String,
    pub power_on_loaded: String,
    pub tv_input: Option<bool>,
    pub agreements: Option<i64>,
    pub backup: bool,
    pub lmt: String,
    pub live_plus: String,
    pub hosts: bool,
    pub hosts_writable: bool,
    pub services: bool,
    pub services_running: i64,
    pub updates: bool,
    pub node: bool,
    pub web: String,
    pub overlay_off: Vec<String>,
}

pub const OVERLAY_FEATURES: [&str; 5] = ["guide", "quick", "inputs", "saver", "dock"];

pub fn parse_tv_state(text: &str) -> TvState {
    let field = |name: &str| text.lines().filter_map(|line| line.split_once('=')).find(|(key, _)| key.trim() == name).map_or(String::new(), |(_, value)| value.trim().to_string());
    let number = |name: &str| field(name).parse::<i64>().ok();
    let stock_home = field("home_route") == "unmounted" && serde_json::from_str::<Value>(&field("home_appinfo"))
        .ok().is_some_and(|reply| {
            let app = &reply["appInfo"];
            reply["returnValue"].as_bool() == Some(true)
                && app["id"].as_str() == Some("com.webos.app.home")
                && app["vendor"].as_str().is_some_and(|name| ["LG Electronics", "LG", "LGE"]
                    .iter().any(|vendor| name.eq_ignore_ascii_case(vendor)))
        });
    TvState {
        scripts: field("scripts"),
        home: field("home"),
        home_dock: field("home_dock") == "on",
        home_key: field("home_key"),
        input_key: field("input_key"),
        remote_commands: match field("mahta_commands").as_str() {
            "on" => RemoteCommands::Enabled,
            "off" => RemoteCommands::Disabled,
            "untrusted" => RemoteCommands::Untrusted,
            _ => RemoteCommands::Unknown,
        },
        stock_home,
        native: field("native"),
        power_on: field("poweron"),
        power_on_support: field("poweron_support"),
        power_on_loaded: Some(field("poweron_loaded")).filter(|v| !v.is_empty()).unwrap_or_else(|| "unknown".into()),
        tv_input: match field("tv_input").as_str() { "on" => Some(true), "off" => Some(false), _ => None },
        agreements: number("agreements"),
        backup: field("backup") == "yes",
        lmt: field("lmt"),
        live_plus: field("liveplus").to_lowercase(),
        hosts: field("hosts") == "on",
        hosts_writable: field("hosts_writable") == "yes",
        services: field("services") == "on",
        services_running: number("services_running").unwrap_or(0),
        updates: field("updates") == "on",
        node: field("node") == "yes",
        web: field("web"),
        overlay_off: OVERLAY_FEATURES.iter().filter(|f| field(&format!("overlay_{f}")) == "off").map(|f| f.to_string()).collect(),
    }
}

impl TvState {
    pub(crate) fn dock_uses_home(&self) -> bool {
        self.home_dock || self.home_key == "dock"
    }

    pub(crate) fn home_button_action(&self) -> &'static str {
        if self.dock_uses_home() || self.home_key == "lumen"
            || ["com.samrenfrew.lumen", "com.samrenfrew.lumen.dev", crate::APP_ID, crate::LEGACY_APP_ID].contains(&self.home.as_str())
        { "nativeOff" } else { "nativeOn" }
    }

    pub(crate) fn lg_home_restored(&self) -> bool {
        self.stock_home && (self.home.is_empty() || self.home == "com.webos.app.home")
            && self.home_key == "none" && !self.home_dock
    }

    pub(crate) fn input_shortcut_on(&self) -> bool {
        self.input_key == "lumen" && !self.overlay_off.iter().any(|f| f == "inputs")
    }

    pub fn scripts_ready(&self) -> bool {
        matches!(self.scripts.as_str(), "ok" | "installed")
    }

    pub fn power_on_pending(&self) -> bool {
        self.power_on_loaded != "unknown" && self.power_on != "foreign" && self.power_on != self.power_on_loaded
    }

    pub fn native_why(&self) -> &'static str {
        match self.native.as_str() {
            "ok" => "",
            "no-lumen" => "No Lumen build is installed where the TV scripts look for it.",
            "no-block" => "This TV's app manager cannot be made to read a replacement Home app, so this cannot work here.",
            "no-lghome" => "LG Home's app folder is not where the TV scripts look for it. Left alone.",
            _ => "The TV did not say.",
        }
    }

    pub fn power_on_why(&self) -> &'static str {
        if self.power_on == "foreign" {
            return "Another tool has written the start-up file. Lumen leaves it alone.";
        }
        match self.power_on_support.as_str() {
            "ok" => "",
            "no-bootd" => "This TV's start-up service does not read a replacement file, so this cannot work here.",
            "no-table" => "This TV's start-up file has no table of power-on apps, so this cannot work here.",
            "no-node" => "This TV has no node to write the start-up file safely.",
            _ => "The TV did not say.",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub sha256: String,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct SideApps {
    pub installed: Vec<(String, String)>,
    pub latest: Option<Vec<(String, Release)>>,
    pub offline: bool,
}

pub fn side_title(id: &str) -> &'static str {
    match id {
        "com.samrenfrew.lumen.native.guide" => "Lumen Guide",
        "com.samrenfrew.lumen.native.quick" => "Lumen Quick Settings",
        "com.samrenfrew.lumen.native.saver" => "Lumen Screensaver",
        _ => "Lumen Overlay",
    }
}

pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let parts = |v: &str| v.split('.').map(|p| p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    let (x, y) = (parts(a), parts(b));
    (0..x.len().max(y.len())).map(|i| x.get(i).unwrap_or(&0).cmp(y.get(i).unwrap_or(&0))).find(|o| *o != Ordering::Equal).unwrap_or(Ordering::Equal)
}

pub fn releases_in(listing: &Value) -> Vec<(String, Release)> {
    listing["packages"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter_map(|p| {
            let id = p["id"].as_str().filter(|id| root::SIDE_APPS.contains(id))?;
            let m = &p["manifest"];
            let release = Release { version: m["version"].as_str()?.into(), url: m["ipkUrl"].as_str()?.into(), sha256: m["ipkHash"]["sha256"].as_str()?.into() };
            Some((id.to_string(), release))
        })
        .collect()
}

impl SideApps {
    pub fn installed(&self, id: &str) -> Option<&str> {
        self.installed.iter().find(|(i, _)| i == id).map(|(_, v)| v.as_str())
    }

    pub fn latest(&self, id: &str) -> Option<&Release> {
        self.latest.as_ref()?.iter().find(|(i, _)| i == id).map(|(_, r)| r)
    }

    pub fn behind(&self) -> Vec<&'static str> {
        root::SIDE_APPS.into_iter().filter(|id| matches!((self.installed(id), self.latest(id)), (Some(have), Some(next)) if compare_versions(have, &next.version) == Ordering::Less)).collect()
    }
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Test {
    #[default]
    Idle,
    Testing,
    Failed,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Immich {
    pub ready: bool,
    pub albums: Vec<(String, String)>,
    pub url: String,
    pub key: String,
    pub test: Test,
}

pub fn tidy_address(url: &str) -> String {
    let trimmed = url.trim().trim_end_matches('/');
    let bare = trimmed.strip_suffix("/api").unwrap_or(trimmed);
    if bare.is_empty() || bare.starts_with("http://") || bare.starts_with("https://") {
        bare.to_string()
    } else {
        format!("http://{bare}")
    }
}

pub fn albums_in(text: &str) -> Option<Vec<(String, String)>> {
    let list: Value = serde_json::from_str(text).ok()?;
    Some(
        list.as_array()?
            .iter()
            .filter(|a| a["assetCount"].as_u64().unwrap_or(0) > 0)
            .filter_map(|a| Some((a["id"].as_str()?.to_string(), a["albumName"].as_str()?.to_string())))
            .collect(),
    )
}

#[derive(Default)]
pub struct Live {
    pub tv: Option<TvState>,
    pub tv_failed: bool,
    pending: Option<PendingJob>,
    job_epoch: u64,
    pub side: Option<SideApps>,
    pub side_failed: bool,
    pub inputs: Option<Vec<Input>>,
    pub immich: Immich,
    pub changed: u32,
}

pub type Shared = Arc<Mutex<Live>>;

fn change(shared: &Shared, edit: impl FnOnce(&mut Live)) {
    if let Ok(mut live) = shared.lock() {
        edit(&mut live);
        live.changed = live.changed.wrapping_add(1);
    }
    crate::wake();
}

fn idle_epoch(shared: &Shared) -> Option<u64> {
    let live = shared.lock().ok()?;
    live.pending.is_none().then_some(live.job_epoch)
}

fn apply_if_idle(shared: &Shared, epoch: u64, edit: impl FnOnce(&mut Live)) {
    if let Ok(mut live) = shared.lock() {
        if live.job_epoch != epoch || live.pending.is_some() { return; }
        edit(&mut live);
        live.changed = live.changed.wrapping_add(1);
    }
    crate::wake();
}

fn read_tv_state(text: &str) -> Option<TvState> {
    let state = parse_tv_state(text);
    matches!(state.scripts.as_str(), "ok" | "installed" | "old" | "missing" | "unshipped").then_some(state)
}

pub fn read_tv(shared: &Shared, app_dir: &str) {
    let Some(epoch) = idle_epoch(shared) else { return };
    let to = shared.clone();
    root::tv_status(app_dir, AUTO_COMPARE_TV_SCRIPTS, move |out| {
        apply_if_idle(&to, epoch, |live| {
            live.tv = out.ok().and_then(|text| read_tv_state(&text));
            live.tv_failed = live.tv.is_none();
        });
    });
}

pub fn read_side(shared: &Shared, online: bool) {
    if let Some(epoch) = idle_epoch(shared) {
        let to = shared.clone();
        root::side_app_versions(move |found| {
            apply_if_idle(&to, epoch, |live| {
                if let Ok(installed) = found {
                    let side = live.side.get_or_insert_with(SideApps::default);
                    side.installed = installed;
                    if SIDE_LISTING.is_none() {
                        // We know the local versions, but have no remote catalogue.
                        side.offline = true;
                        side.latest = None;
                    }
                    live.side_failed = false;
                } else {
                    live.side_failed = true;
                }
            });
        });
    }
    let Some(url) = SIDE_LISTING else { return };
    if !online { return; }
    let to = shared.clone();
    std::thread::spawn(move || {
        let listing = crate::util::http_get(url).ok().and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
        change(&to, |live| {
            let side = live.side.get_or_insert_with(SideApps::default);
            side.offline = listing.is_none();
            side.latest = listing.map(|l| releases_in(&l));
        });
    });
}

pub fn read_inputs(shared: &Shared) {
    let to = shared.clone();
    bus::call(APP_LOAD_STATUS, json!({"appId": LIVE_TV}), 4000, move |tuner| {
        let has_tuner = tuner.is_ok_and(|r| r["exist"].as_bool() == Some(true));
        bus::call(INPUT_STATUS, json!({}), 4000, move |reply| {
            change(&to, |live| live.inputs = Some(reply.map(|r| inputs_from(&r, has_tuner)).unwrap_or_else(|_| inputs_from(&Value::Null, has_tuner))));
        });
    });
}

pub fn read_immich(shared: &Shared) {
    let to = shared.clone();
    root::read_shared_file("immich.json", move |text| {
        let saved: Value = text.ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
        let (url, key) = (tidy_address(saved["url"].as_str().unwrap_or("")), saved["key"].as_str().unwrap_or("").trim().to_string());
        if key.is_empty() || url.is_empty() {
            return change(&to, |live| live.immich.ready = false);
        }
        change(&to, |live| {
            live.immich.url = url.clone();
            live.immich.key = key.clone();
            live.immich.ready = true;
        });
        let to_albums = to.clone();
        root::immich_request(&url, &key, "/api/albums", move |text| {
            change(&to_albums, |live| live.immich.albums = text.ok().and_then(|t| albums_in(&t)).unwrap_or_default());
        });
    });
}

pub fn test_immich(shared: &Shared) {
    let (url, key) = match shared.lock() {
        Ok(live) => (tidy_address(&live.immich.url), live.immich.key.trim().to_string()),
        Err(_) => return,
    };
    let problem = if url.is_empty() {
        Some("Type the server address first")
    } else if !root::immich_address_ok(&url) {
        Some("The address should look like http://192.168.1.10:2283, with no path")
    } else if key.is_empty() {
        Some("Type the API key first")
    } else if !root::immich_key_ok(&key) {
        Some("That API key has characters an Immich key never has")
    } else {
        None
    };
    if let Some(problem) = problem {
        change(shared, |live| live.immich.test = Test::Failed);
        return crate::toast(problem.to_string(), true);
    }
    change(shared, |live| live.immich.test = Test::Testing);
    let to = shared.clone();
    root::immich_request(&url.clone(), &key.clone(), "/api/server/version", move |answered| {
        if answered.is_err() {
            change(&to, |live| live.immich.test = Test::Failed);
            return crate::toast(format!("No answer from {url}"), true);
        }
        root::immich_request(&url.clone(), &key.clone(), "/api/albums", move |text| {
            let Some(albums) = text.ok().and_then(|t| albums_in(&t)) else {
                change(&to, |live| live.immich.test = Test::Failed);
                return crate::toast("The server answered, but it refused the API key".into(), true);
            };
            let saved = json!({"url": url, "key": key}).to_string();
            root::write_shared_file("immich.json", &saved, move |written| {
                if written.is_err() {
                    change(&to, |live| live.immich.test = Test::Failed);
                    return crate::toast("Couldn't save the Immich settings on the TV".into(), true);
                }
                change(&to, |live| {
                    live.immich = Immich { ready: true, albums, url, key, test: Test::Idle };
                });
                crate::toast("Connected to Immich".into(), false);
            });
        });
    });
}

#[derive(Clone, Debug)]
struct PendingJob {
    id: &'static str,
    notice: Option<String>,
}

impl Live {
    pub(crate) fn has_pending_job(&self) -> bool { self.pending.is_some() }

    pub(crate) fn busy_row(&self) -> &str {
        self.pending.as_ref().filter(|job| job.notice.is_some()).map_or("", |job| job.id)
    }
}

fn begin(live: &mut Live, id: &'static str, notice: Option<String>) -> Option<u64> {
    if live.pending.is_some() { return None; }
    live.job_epoch = live.job_epoch.wrapping_add(1);
    live.pending = Some(PendingJob { id, notice });
    live.changed = live.changed.wrapping_add(1);
    Some(live.job_epoch)
}

pub(crate) fn begin_job(shared: &Shared, id: &'static str, notice: Option<String>) -> Option<u64> {
    let epoch = shared.lock().ok().and_then(|mut live| begin(&mut live, id, notice.clone()));
    if let Some(epoch) = epoch {
        crate::post(move |app| {
            if let Some(text) = notice.as_deref() { app.home.settings_job_wait(epoch, text, crate::ticks()); }
            app.redraw = true;
        });
    }
    // The existing pending notice already explains why a repeated OK does nothing.
    epoch
}

fn complete(live: &mut Live, epoch: u64, result: Option<Readback>) -> Option<bool> {
    if live.job_epoch != epoch { return None; }
    let had_notice = live.pending.take()?.notice.is_some();
    match result {
        Some(Readback::Tv(state)) => {
            live.tv = state;
            live.tv_failed = live.tv.is_none();
        }
        Some(Readback::Side { versions, fresh_tv }) => {
            live.side_failed = versions.is_none();
            if let Some(versions) = versions {
                live.side.get_or_insert_with(SideApps::default).installed = versions;
            }
            if let Some(state) = fresh_tv {
                live.tv = Some(state);
                live.tv_failed = false;
            }
        }
        None => {}
    }
    live.changed = live.changed.wrapping_add(1);
    Some(had_notice)
}

pub(crate) fn finish_job(shared: &Shared, epoch: u64, text: String, error: bool) {
    finish(shared, epoch, None, text, error);
}

fn finish(shared: &Shared, epoch: u64, result: Option<Readback>, text: String, error: bool) {
    if let Some(had_notice) = shared.lock().ok().and_then(|mut live| complete(&mut live, epoch, result)) {
        crate::post(move |app| {
            let now = crate::ticks();
            if had_notice { app.home.settings_job_result(epoch, &text, error, now); }
            else { app.home.toast(&text, error, now); }
            app.redraw = true;
        });
    }
}

enum Readback {
    Tv(Option<TvState>),
    Side { versions: Option<Vec<(String, String)>>, fresh_tv: Option<TvState> },
}

pub(crate) enum Verify {
    None,
    Scripts,
    Tv(&'static str),
    // None as the version means the app must not be installed.
    Side { expected: Vec<(&'static str, Option<String>)>, first_install: bool },
}

fn field<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().filter_map(|line| line.split_once('='))
        .find_map(|(k, v)| (k.trim() == key).then_some(v.trim()))
}

fn tv_matches(action: &str, raw: &str, state: &TvState) -> bool {
    let see = |key, want: &str| field(raw, key).is_some_and(|v| v.eq_ignore_ascii_case(want));
    match action {
        "nativeOn" => state.home == "com.fingers986.lumen.native",
        "nativeOff" => state.lg_home_restored(),
        "powerOnOn" => state.power_on == "com.fingers986.lumen.native",
        "powerOnOff" => state.power_on == "off",
        "tvInputOn" => state.tv_input == Some(true),
        "tvInputOff" => state.tv_input == Some(false),
        "retireWeb" => matches!(state.web.as_str(), "none" | "pending"),
        "agreementsOff" => state.agreements == Some(0),
        "agreementsRestore" => state.agreements.is_some_and(|n| n > 0),
        "lmtOn" => see("lmt", "on"),
        "lmtOff" => see("lmt", "off"),
        "livePlusOn" => see("liveplus", "on"),
        "livePlusOff" => see("liveplus", "off"),
        "hostsOn" => see("hosts", "on"),
        "hostsOff" => see("hosts", "off"),
        "servicesOn" => see("services", "on"),
        "servicesOff" => see("services", "off"),
        "updatesOn" => see("updates", "on"),
        "updatesOff" => see("updates", "off"),
        "overlayGuideOn" => see("overlay_guide", "on"),
        "overlayGuideOff" => see("overlay_guide", "off"),
        "overlayQuickOn" => see("overlay_quick", "on"),
        "overlayQuickOff" => see("overlay_quick", "off"),
        "overlayInputsOn" => see("overlay_inputs", "on") && state.input_shortcut_on()
            && state.remote_commands == RemoteCommands::Enabled,
        "overlayInputsOff" => see("overlay_inputs", "off") && matches!(state.input_key.as_str(), "assigned" | "unassigned"),
        "overlaySaverOn" => see("overlay_saver", "on"),
        "overlaySaverOff" => see("overlay_saver", "off"),
        "overlayDockOn" => see("overlay_dock", "on"),
        "overlayDockOff" => see("overlay_dock", "off"),
        _ => false,
    }
}

// Script tags are useful in the TV log, not in the toast. Match whole
// recognized tags so ordinary sentences, titles and URLs keep their colons.
fn job_notice_text(line: &str) -> String {
    let line = line.trim();
    let Some((tag, body)) = line.split_once(':') else { return line.into() };
    let base = tag.split_once(" (").map_or(tag, |(name, _)| name);
    let body = body.trim();
    let named = match base {
        "lmt" => "Limit ad tracking",
        "liveplus" => "Live Plus",
        "overlay guide" => "Guide",
        "overlay quick" => "Quick Settings",
        "overlay inputs" => "Input shortcut",
        "overlay saver" => "Screensaver",
        "overlay dock" => "Dock",
        _ => "",
    };
    if !named.is_empty() {
        return match body {
            "on" | "off" => format!("{named} turned {body}"),
            _ => format!("{named}: {body}"),
        };
    }
    let friendly = match (base, body) {
        ("agreements", "withdrawn") => "Optional LG data agreements withdrawn",
        ("agreements", "already withdrawn") => "Optional LG data agreements already withdrawn",
        ("hosts", "unblocked") => "LG ad servers unblocked",
        ("updates", "blocked from the next restart") => "TV software updates will be blocked after the next restart",
        ("updates", "allowed from the next restart") => "TV software updates will be allowed after the next restart",
        ("native-home on", body) if body.starts_with("Home, Exit and Back out of an app open ") => "Home button now opens Lumen",
        ("native-home off", body) if body.starts_with("LG Home is back") => "Home button now opens LG Home",
        ("power-on on", body) if body.starts_with("written to ") => "Lumen will open at startup after the next TV restart",
        ("power-on off", body) if body.starts_with("copy removed;") => "The TV will open its last input after the next restart",
        _ if !body.is_empty() && matches!(base, "lg-home" | "native-home" | "native-home on" | "native-home off"
            | "power-on" | "power-on on" | "power-on off" | "tv-input" | "retire-web" | "retire-side"
            | "saver-mount" | "saver-mount on" | "saver-mount off" | "agreements" | "agreements restore"
            | "hosts" | "services" | "updates") => body,
        _ => return line.into(),
    };
    let mut chars = friendly.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

fn job_result(id: &str, out: Result<String, String>) -> (String, bool) {
    let clean = |text: String| {
        let text = job_notice_text(&text);
        if text.chars().count() > 145 { format!("{}…", text.chars().take(144).collect::<String>()) }
        else { text.to_string() }
    };
    match out {
        Ok(text) => {
            if let Some(reply) = text.lines().find_map(|line| line.trim().strip_prefix("agreements restore:")) {
                // The legacy script prints a service reply, not user-facing text.
                let acknowledged = serde_json::from_str::<Value>(reply.trim()).ok()
                    .is_some_and(|v| v["returnValue"].as_bool() == Some(true));
                return if acknowledged { ("Optional LG data agreements restored".into(), false) }
                    else { ("Could not restore optional LG data agreements".into(), true) };
            }
            let last = text.lines().map(str::trim).filter(|l| !l.is_empty()).last()
                .unwrap_or(if id == "lg-home" { "Could not open LG Home" } else { "Done" });
            let lower = last.to_lowercase();
            let error = ["refused", "could not", "cannot", "not ours", "no node", "failed", "not in a release", "timed out", "not installed"]
                .iter().any(|w| lower.contains(w));
            (clean(last.to_string()), error)
        }
        Err(why) => (clean(why), true),
    }
}

fn verified_result(command: (String, bool), matched: bool) -> (String, bool) {
    if matched || command.1 { command }
    else { (VERIFY_FAILED.into(), true) }
}

fn scripts_result(acknowledged: bool, state: Option<&TvState>) -> (String, bool) {
    // "ok" compares installed files with this build. It does not prove the
    // restart ran, particularly when reinstalling an already-current copy.
    let (text, error) = match state.map(|s| s.scripts.as_str()) {
        Some("ok") if acknowledged => ("TV scripts installed", false),
        Some("ok") => ("TV scripts are up to date; restart not verified", false),
        Some("old" | "missing") => ("TV scripts are not up to date on the TV", true),
        Some("unshipped") => ("This build has no TV scripts in it", true),
        _ => ("Couldn’t verify TV script installation", true),
    };
    (text.into(), error)
}

fn post_install_notice(text: String, state: Option<&TvState>) -> String {
    let Some(notice) = state.and_then(|tv| tv.remote_commands.notice()) else { return text };
    format!("{text}. {notice}")
}

fn verify_job(shared: Shared, epoch: u64, dir: String, verify: Verify, command: (String, bool), retry: bool) {
    match verify {
        Verify::None => finish_job(&shared, epoch, command.0, command.1),
        Verify::Scripts => {
            let at = dir.clone();
            root::tv_status(&at, true, move |out| {
                let state = out.ok().and_then(|raw| read_tv_state(&raw));
                if retry && !state.as_ref().is_some_and(|s| s.scripts == "ok") {
                    // A timeout only describes the reply, not the TV work.
                    // Retry the read, never the install or watcher restart.
                    return delay_verification(shared, epoch, dir, Verify::Scripts, command);
                }
                let (text, error) = if command.1 && (command.0.starts_with("Install the new Lumen Overlay") || command.0.starts_with("Could not ") && command.0 != "Could not install the TV scripts") {
                    command
                } else { scripts_result(!command.1, state.as_ref()) };
                finish(&shared, epoch, Some(Readback::Tv(state)), text, error);
            });
        }
        Verify::Tv(action) => {
            let at = dir.clone();
            root::tv_status(&at, AUTO_COMPARE_TV_SCRIPTS, move |out| {
                let raw = out.ok();
                let state = raw.as_deref().and_then(read_tv_state);
                let matches = raw.as_deref().zip(state.as_ref()).is_some_and(|(r, s)| tv_matches(action, r, s));
                if retry && !matches && !command.1 {
                    // The TV can publish settings after the script exits. Read
                    // once more before reporting an unconfirmed change. Never rerun the command.
                    return delay_verification(shared, epoch, dir, Verify::Tv(action), command);
                }
                let (text, error) = if action == "nativeOff" && !command.1 {
                    if matches { ("LG Home restored".into(), false) }
                    else if state.as_ref().is_some_and(|s| s.stock_home && s.home_key == "remapped") {
                        ("LG Home is back, but LG Input Hook still remaps the Home button.".into(), true)
                    } else { verified_result(command, matches) }
                } else { verified_result(command, matches) };
                finish(&shared, epoch, Some(Readback::Tv(state)), text, error);
            });
        }
        Verify::Side { expected, first_install } => {
            root::side_app_versions(move |out| {
                let installed = out.ok();
                let matches = installed.as_ref().is_some_and(|apps| expected.iter().all(|(id, want)| {
                    let have = apps.iter().find(|(app, _)| app == id).map(|(_, version)| version);
                    have == want.as_ref()
                }));
                if retry && !matches && !command.1 {
                    return delay_verification(shared, epoch, dir, Verify::Side { expected, first_install }, command);
                }
                let (text, error) = verified_result(command, matches);
                if first_install && matches && !error {
                    root::tv_status(&dir, AUTO_COMPARE_TV_SCRIPTS, move |out| {
                        let fresh_tv = out.ok().and_then(|raw| read_tv_state(&raw));
                        let text = post_install_notice(text, fresh_tv.as_ref());
                        finish(&shared, epoch, Some(Readback::Side { versions: installed, fresh_tv }), text, false);
                    });
                } else {
                    finish(&shared, epoch, Some(Readback::Side { versions: installed, fresh_tv: None }), text, error);
                }
            });
        }
    }
}

fn delay_verification(shared: Shared, epoch: u64, dir: String, verify: Verify, command: (String, bool)) {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        verify_job(shared, epoch, dir, verify, command, false);
    });
}

pub fn run_job(shared: &Shared, id: &'static str, app_dir: &str, notice: Option<String>, verify: Verify,
    job: impl FnOnce(Box<dyn FnOnce(Result<String, String>) + Send>))
{
    let Some(epoch) = begin_job(shared, id, notice) else { return };
    let (to, dir) = (shared.clone(), app_dir.to_string());
    job(Box::new(move |out| verify_job(to, epoch, dir, verify, job_result(id, out), true)));
}

pub(crate) fn progress_text(action: &str) -> Option<String> {
    let text = match action {
        "nativeOn" => "Setting the Home button to open Lumen…",
        "nativeOff" => "Setting the Home button to open LG Home…",
        "powerOnOn" => "Setting startup to Lumen…",
        "powerOnOff" => "Setting startup to Last Input…",
        "tvInputOn" => "Adding Lumen to TV inputs…",
        "tvInputOff" => "Removing Lumen from TV inputs…",
        "retireWeb" => "Removing the old Lumen…",
        "agreementsOff" => "Withdrawing optional LG data agreements…",
        "agreementsRestore" => "Restoring optional LG data agreements…",
        "lmtOn" => "Turning Limit ad tracking on…",
        "lmtOff" => "Turning Limit ad tracking off…",
        "livePlusOn" => "Turning Live Plus on…",
        "livePlusOff" => "Turning Live Plus off…",
        "hostsOn" => "Blocking LG ad servers…",
        "hostsOff" => "Unblocking LG ad servers…",
        "servicesOn" => "Stopping LG tracking services…",
        "servicesOff" => "Re-enabling LG tracking services…",
        "updatesOn" => "Blocking TV software updates…",
        "updatesOff" => "Unblocking TV software updates…",
        "overlayGuideOn" => "Turning Guide on…",
        "overlayGuideOff" => "Turning Guide off…",
        "overlayQuickOn" => "Turning Quick Settings on…",
        "overlayQuickOff" => "Turning Quick Settings off…",
        "overlayInputsOn" => "Turning Input shortcut on…",
        "overlayInputsOff" => "Turning Input shortcut off…",
        "overlaySaverOn" => "Turning Screensaver on…",
        "overlaySaverOff" => "Turning Screensaver off…",
        "overlayDockOn" => "Turning Dock on…",
        "overlayDockOff" => "Turning Dock off…",
        _ => return None,
    };
    Some(text.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_permission_flag_does_not_stand_in_for_the_active_mahta_binding() {
        for (raw, on, off) in [
            ("overlay_inputs=on\ninput_key=lumen\nmahta_commands=on", true, false),
            ("overlay_inputs=on\ninput_key=assigned\nmahta_commands=on", false, false),
            ("overlay_inputs=on\ninput_key=lumen\nmahta_commands=off", false, false),
            ("overlay_inputs=off\ninput_key=assigned", false, true),
            ("overlay_inputs=off\ninput_key=unassigned", false, true),
            ("overlay_inputs=off\ninput_key=lumen", false, false),
            ("overlay_inputs=off\ninput_key=unknown", false, false),
        ] {
            let state = parse_tv_state(raw);
            assert_eq!(tv_matches("overlayInputsOn", raw, &state), on, "{raw}");
            assert_eq!(tv_matches("overlayInputsOff", raw, &state), off, "{raw}");
        }
    }

    #[test]
    fn a_job_holds_one_guard_and_one_notice_until_readback_finishes() {
        let mut live = Live::default();
        let before = live.changed;
        let epoch = begin(&mut live, "tv-input", progress_text("tvInputOn")).unwrap();
        assert_ne!(live.changed, before);
        assert_eq!(live.busy_row(), "tv-input");
        assert_eq!(live.pending.as_ref().unwrap().notice.as_deref(), Some("Adding Lumen to TV inputs…"));
        assert!(begin(&mut live, "tv-input", None).is_none());
        assert!(begin(&mut live, "restore-backup", None).is_none());
        assert_eq!(complete(&mut live, epoch.wrapping_sub(1), None), None);
        assert_eq!(live.busy_row(), "tv-input");
        let tv = read_tv_state("scripts=ok
tv_input=on").unwrap();
        assert_eq!(complete(&mut live, epoch, Some(Readback::Tv(Some(tv)))), Some(true));
        assert_eq!(live.busy_row(), "");
        assert_eq!(live.tv.as_ref().unwrap().tv_input, Some(true));
        assert_eq!(complete(&mut live, epoch, None), None);
    }

    #[test]
    fn lg_home_has_only_a_final_message_without_the_script_prefix() {
        assert!(progress_text("lgHome").is_none());
        let mut live = Live::default();
        let epoch = begin(&mut live, "lg-home", None).unwrap();
        assert!(live.has_pending_job());
        assert_eq!(live.busy_row(), "");
        assert_eq!(complete(&mut live, epoch, None), Some(false));
        assert_eq!(job_result("lg-home", Ok("log
lg-home: LG Home opened
".into())), ("LG Home opened".into(), false));
        assert_eq!(job_result("lg-home", Ok("lg-home: LG Home cannot open".into())), ("LG Home cannot open".into(), true));
        assert!(job_result("lg-home", Ok("".into())).1);
        assert_eq!(job_result("tv-restart", Ok("Restart requested".into())), ("Restart requested".into(), false));
    }

    #[test]
    fn script_notices_hide_tags_without_losing_outcomes() {
        for (raw, expected, error) in [
            ("overlay quick: off", "Quick Settings turned off", false),
            ("lmt: on", "Limit ad tracking turned on", false),
            ("liveplus: the TV refused", "Live Plus: the TV refused", true),
            ("native-home off: LG Home is back (native)", "Home button now opens LG Home", false),
            ("native-home: the mount failed", "The mount failed", true),
            ("agreements: withdrawn", "Optional LG data agreements withdrawn", false),
            ("retire-web: could not uninstall", "Could not uninstall", true),
            ("Could not register Lumen: install a Native package", "Could not register Lumen: install a Native package", true),
        ] {
            assert_eq!(job_result("setting", Ok(format!("debug\n{raw}"))), (expected.into(), error), "{raw}");
        }
        for (raw, expected, error) in [
            (r#"agreements restore: {"returnValue":true}"#, "Optional LG data agreements restored", false),
            (r#"agreements restore: {"returnValue":false,"errorCode":42}"#, "Could not restore optional LG data agreements", true),
        ] {
            assert_eq!(job_result("privacy-agreements", Ok(raw.into())), (expected.into(), error));
        }
        assert_eq!(job_result("setting", Err("privacy transport: timed out".into())),
            ("privacy transport: timed out".into(), true));
    }

    #[test]
    fn presence_alone_is_not_an_install_verification() {
        let present = read_tv_state("scripts=installed").unwrap();
        assert!(present.scripts_ready());
        assert_eq!(scripts_result(true, Some(&present)), ("Couldn’t verify TV script installation".into(), true));
    }

    #[test]
    fn install_notification_uses_the_confirmed_files_even_after_a_timeout() {
        let ok = read_tv_state("scripts=ok").unwrap();
        let old = read_tv_state("scripts=old").unwrap();
        let missing = read_tv_state("scripts=missing").unwrap();
        let timeout = job_result("tv-scripts", Err("The operation timed out".into()));
        assert!(timeout.1);
        assert_eq!(scripts_result(!timeout.1, Some(&ok)), ("TV scripts are up to date; restart not verified".into(), false));
        assert_eq!(scripts_result(true, Some(&ok)), ("TV scripts installed".into(), false));
        // A returned OK alone cannot override a failed or unavailable readback.
        for state in [Some(&old), Some(&missing), None] {
            assert!(scripts_result(false, state).1);
            assert!(scripts_result(true, state).1);
        }
        assert_eq!(scripts_result(false, None), ("Couldn’t verify TV script installation".into(), true));
    }

    #[test]
    fn lg_home_verification_uses_stock_app_and_free_key_even_when_default_app_is_blank() {
        let stock = concat!("scripts=installed\nhome=\nhome_route=unmounted\n",
            "home_appinfo={\"returnValue\":true,\"appInfo\":{\"id\":\"com.webos.app.home\",",
            "\"type\":\"flutter\",\"vendor\":\"LG Electronics\"}}\n");
        let raw = format!("{stock}home_key=none\nhome_dock=off\n");
        assert!(tv_matches("nativeOff", &raw, &parse_tv_state(&raw)));
        for raw in [
            stock.to_string(), format!("{stock}home_key=dock\n"), format!("{stock}home_key=remapped\n"),
            raw.replace("home_dock=off", "home_dock=on"),
            raw.replace("home_route=unmounted", "home_route=override"),
            raw.replace("LG Electronics", "Lumen"),
            raw.replace("home=\n", "home=com.fingers986.lumen.native\n"),
            "scripts=installed\nhome=com.webos.app.home\n".into(),
        ] {
            assert!(!tv_matches("nativeOff", &raw, &parse_tv_state(&raw)), "{raw}");
        }
    }

    #[test]
    fn a_missing_or_unchanged_readback_is_not_confirmed() {
        let before = "scripts=ok
tv_input=on";
        let state = read_tv_state(before).unwrap();
        assert!(!tv_matches("tvInputOff", before, &state));
        assert!(tv_matches("tvInputOn", before, &state));
        assert!(!tv_matches("hostsOff", before, &state)); // missing != off
        assert!(read_tv_state("").is_none());
        assert_eq!(verified_result(("Done".into(), false), false), (VERIFY_FAILED.into(), true));
        assert_eq!(verified_result(("Denied".into(), true), false), ("Denied".into(), true));
    }

    #[test]
    fn a_read_started_before_a_job_cannot_overwrite_the_result() {
        let shared = Shared::default();
        let earlier = idle_epoch(&shared).unwrap();
        {
            let mut live = shared.lock().unwrap();
            let epoch = begin(&mut live, "tv-input", progress_text("tvInputOn")).unwrap();
            assert_eq!(complete(&mut live, epoch, Some(Readback::Tv(read_tv_state("scripts=ok
tv_input=on")))), Some(true));
        }
        apply_if_idle(&shared, earlier, |_| panic!("stale snapshot applied"));
        assert_eq!(shared.lock().unwrap().tv.as_ref().unwrap().tv_input, Some(true));
    }


    #[test]
    fn tv_input_status_is_not_inferred_from_power_on_policy() {
        assert_eq!(parse_tv_state("poweron=off\ntv_input=on\n").tv_input, Some(true));
        assert_eq!(parse_tv_state("poweron=com.fingers986.lumen.native\ntv_input=off\n").tv_input, Some(false));
        assert_eq!(parse_tv_state("poweron=off\ntv_input=unknown\n").tv_input, None);
    }

    #[test]
    fn the_tv_scripts_state_lines_are_read_and_a_missing_field_has_its_default() {
        let state = parse_tv_state("scripts=ok\nhome=com.samrenfrew.lumen\nagreements=3\nliveplus=ON\nhosts=on\nnoise\n");
        assert!(state.scripts_ready());
        assert_eq!(state.home, "com.samrenfrew.lumen");
        assert_eq!(state.agreements, Some(3));
        assert_eq!(state.live_plus, "on");
        assert!(state.hosts && !state.services);
        assert_eq!(state.power_on_loaded, "unknown");
        assert!(!state.power_on_pending());
    }

    #[test]
    fn a_side_app_is_behind_only_when_a_newer_release_is_listed() {
        let listing = json!({"packages": [
            {"id": "com.fingers986.lumen.native.overlay", "manifest": {"version": "1.10.0", "ipkUrl": "u", "ipkHash": {"sha256": "s"}}},
            {"id": "com.samrenfrew.lumen.native.guide", "manifest": {"version": "9.0.0", "ipkUrl": "u", "ipkHash": {"sha256": "s"}}},
            {"id": "someone.else", "manifest": {"version": "9.0.0", "ipkUrl": "u", "ipkHash": {"sha256": "s"}}}
        ]});
        let behind = |have: &str| SideApps { installed: vec![("com.fingers986.lumen.native.overlay".into(), have.into())], latest: Some(releases_in(&listing)), offline: false }.behind();
        assert_eq!(behind("1.9.3"), ["com.fingers986.lumen.native.overlay"]);
        assert!(behind("1.10.0").is_empty());
    }

    #[test]
    fn mahta_command_permission_is_not_inferred_from_tv_scripts() {
        for (field, state) in [
            ("on", RemoteCommands::Enabled), ("off", RemoteCommands::Disabled),
            ("untrusted", RemoteCommands::Untrusted), ("unknown", RemoteCommands::Unknown),
        ] {
            assert_eq!(parse_tv_state(&format!("scripts=ok\nmahta_commands={field}")).remote_commands, state);
        }
        assert_eq!(parse_tv_state("scripts=ok").remote_commands, RemoteCommands::Unknown);
    }

    #[test]
    fn verified_overlay_install_notice_recognizes_actual_command_permission() {
        let installed = "Lumen Overlay 3.2.0 installed";
        let off = parse_tv_state("scripts=ok\nmahta_commands=off");
        assert_eq!(post_install_notice(installed.into(), Some(&off)),
            format!("{installed}. {MAHTA_COMMANDS_NOTICE}"));
        let enabled = parse_tv_state("scripts=ok\nmahta_commands=on");
        assert_eq!(post_install_notice(installed.into(), Some(&enabled)), installed);
        assert_eq!(post_install_notice(installed.into(), None), installed);
    }

    #[test]
    fn the_overlays_switched_off_features_are_read_from_the_tv_state() {
        let state = parse_tv_state("home=x\noverlay_guide=on\noverlay_quick=off\noverlay_saver=on\noverlay_dock=off\n");
        assert_eq!(state.overlay_off, ["quick", "dock"]);
        assert!(parse_tv_state("home=x\n").overlay_off.is_empty());
    }

    #[test]
    fn sources_are_live_tv_then_the_inputs_by_port() {
        let reply = json!({"devices": [
            {"id": "HDMI_3", "label": "HDMI 3", "port": 3, "appId": "com.webos.app.hdmi3", "icon": "HDMI_3.png"},
            {"id": "HDMI_1", "label": "Chromecast", "port": 1, "appId": "com.webos.app.hdmi1", "icon": "../x.png"},
            {"id": "MVPD_IP-com.fingers986.lumen.native", "label": "Home", "port": 1, "appId": crate::APP_ID,
             "icon": "/media/developer/apps/usr/palm/applications/com.fingers986.lumen.native/icon.png"},
            {"id": "X", "label": "", "port": 2, "appId": "com.webos.app.x"}
        ]});
        let labels: Vec<(String, String)> = inputs_from(&reply, true).into_iter().map(|i| (i.label, i.icon)).collect();
        assert_eq!(labels, [("Live TV".to_string(), "tv.png".to_string()), ("Chromecast".into(), "hdmigeneric.png".into()), ("Home".into(), "tv.png".into()), ("HDMI 3".into(), "hdmigeneric.png".into())]);
    }

    #[test]
    fn a_typed_immich_address_loses_its_slash_and_api_and_gains_a_scheme() {
        assert_eq!(tidy_address(" 192.168.1.10:2283/api/ "), "http://192.168.1.10:2283");
        assert_eq!(tidy_address("https://photos.home/"), "https://photos.home");
        assert_eq!(tidy_address(""), "");
    }
}
