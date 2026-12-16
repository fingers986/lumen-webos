use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Installed-version history is separate from tile data: replacing a package
/// can leave its launch point, icon and title unchanged.
#[derive(Default)]
pub struct AppBadges {
    versions: Option<BTreeMap<String, String>>,
    pending: BTreeSet<String>,
}

impl AppBadges {
    pub fn kept(text: &str) -> Option<Self> {
        let saved: Value = serde_json::from_str(text).ok()?;
        let versions = saved["versions"].as_object()?.iter()
            .map(|(id, version)| Some((id.clone(), version.as_str()?.to_owned())))
            .collect::<Option<BTreeMap<_, _>>>()?;
        let pending = saved["pending"].as_array()?.iter()
            .filter_map(Value::as_str).filter(|id| versions.contains_key(*id)).map(str::to_owned).collect();
        Some(Self { versions: Some(versions), pending })
    }

    pub fn snapshot(&self) -> String {
        json!({"versions":self.versions,"pending":self.pending}).to_string()
    }

    pub(crate) fn is_snapshot(reply: &Value) -> bool {
        reply["returnValue"].as_bool() == Some(true)
            && reply["apps"].as_array().is_some_and(|rows| !rows.is_empty())
    }

    #[cfg(test)]
    pub fn observe(&mut self, reply: &Value) -> bool {
        self.observe_with_installs(reply, &BTreeSet::new())
    }

    pub(crate) fn observe_with_installs(&mut self, reply: &Value, installs: &BTreeSet<String>) -> bool {
        if !Self::is_snapshot(reply) { return false; }
        let rows = reply["apps"].as_array().unwrap();
        let mut versions = BTreeMap::new();
        let mut incomplete = false;
        for row in rows {
            let id = row["id"].as_str().filter(|id| !id.is_empty());
            let version = row["version"].as_str().filter(|v| !v.is_empty());
            if let (Some(id), Some(version)) = (id, version) {
                versions.insert(id.to_owned(), version.to_owned());
            } else {
                incomplete = true;
            }
        }
        if versions.is_empty() { return false; }
        let before = self.pending.clone();
        if let Some(old) = &self.versions {
            if incomplete {
                // One malformed app must not block unrelated updates or
                // turn an incomplete reply into mass uninstalls.
                for (id, version) in old { versions.entry(id.clone()).or_insert_with(|| version.clone()); }
            }
            self.pending.retain(|id| versions.contains_key(id));
            self.pending.extend(versions.iter().filter(|(id, version)| old.get(*id) != Some(*version)).map(|(id, _)| id.clone()));
        }
        // A real install event still counts if remove + re-install happened
        // between snapshots, even when the version ended at its old value.
        self.pending.extend(installs.iter().filter(|id| versions.contains_key(*id)).cloned());
        let changed = self.versions.as_ref() != Some(&versions) || self.pending != before;
        self.versions = Some(versions);
        changed
    }

    pub fn contains(&self, id: &str) -> bool {
        self.pending.contains(id)
    }

    pub fn opened(&mut self, id: &str) -> bool {
        self.pending.remove(id)
    }
}

/// Both LG SAM subscriptions first send a complete snapshot. Subsequent
/// listApps changes carry a nested app, but LG's listLaunchPoints sends the
/// launch point at top level (OSE callers can also send it nested).
#[derive(Clone, Copy, Debug)]
pub(crate) enum AppFeed { Installed, Tiles }

impl AppFeed {
    fn index(self) -> usize { match self { Self::Installed => 0, Self::Tiles => 1 } }

    fn valid(self, reply: &Value) -> bool {
        let list = match self { Self::Installed => "apps", Self::Tiles => "launchPoints" };
        reply["subscribed"].as_bool() == Some(true) && (reply[list].is_array()
            || matches!(reply["change"].as_str(), Some("added" | "updated" | "removed")))
    }

    fn added_app(self, reply: &Value) -> Option<&str> {
        if reply["change"].as_str() != Some("added") || reply["changeReason"].as_str() != Some("appInstalled") { return None; }
        match self {
            Self::Installed => reply["app"]["id"].as_str(),
            Self::Tiles => reply["id"].as_str().or_else(|| reply["launchPoint"]["id"].as_str()),
        }.filter(|id| !id.is_empty())
    }
}

pub(crate) const APP_EVENT_BATCH_MS: u32 = 55;
const APP_FALLBACK_MS: u32 = 15_000;

/// Event-driven on TV; the timer is only a fallback for a rejected or missing
/// subscription, or to retry a failed paired snapshot.
#[derive(Default)]
pub(crate) struct AppWatch {
    connected: [bool; 2],
    due: Option<u32>,
    attempted: Option<u32>,
    installs: BTreeSet<String>,
}

impl AppWatch {
    fn queue(&mut self, now: u32, after: u32) {
        if self.due.is_none_or(|when| (when.wrapping_sub(now) as i32) > after as i32) {
            self.due = Some(now.wrapping_add(after));
        }
    }

    pub(crate) fn observe(&mut self, feed: AppFeed, reply: Option<&Value>, now: u32) {
        let ready = std::mem::replace(&mut self.connected[feed.index()], reply.is_some_and(|reply| feed.valid(reply)));
        let Some(reply) = reply.filter(|reply| feed.valid(reply)) else { return; };
        // The installed-app stream owns the badge when it is available.
        // A later launch-point echo must not re-arm an already opened badge.
        if matches!(feed, AppFeed::Installed) || !self.connected[AppFeed::Installed.index()] {
            if let Some(id) = feed.added_app(reply) { self.installs.insert(id.to_owned()); }
        }
        if ready || reply["change"].is_string() {
            self.queue(now, APP_EVENT_BATCH_MS);
        }
    }

    pub(crate) fn begin(&mut self, now: u32) -> BTreeSet<String> {
        self.attempted = Some(now);
        self.due = None;
        std::mem::take(&mut self.installs)
    }

    pub(crate) fn retry(&mut self, installs: BTreeSet<String>, now: u32) {
        self.installs.extend(installs);
        self.queue(now, APP_FALLBACK_MS);
    }

    pub(crate) fn remaining(&self, now: u32) -> Option<u32> {
        let due = self.due.or_else(|| (!self.connected.iter().all(|on| *on))
            .then(|| self.attempted.map_or(now, |at| at.wrapping_add(APP_FALLBACK_MS))))?;
        Some((due.wrapping_sub(now) as i32).max(0) as u32)
    }
}

pub const HIDDEN_IDS: [&str; 4] = [
    "com.samrenfrew.lumen.native", "google.assistant.promo",
    "com.fingers986.lumen.shortcut.settings", "com.fingers986.lumen.shortcut.home",
];

#[derive(Clone, PartialEq, Debug)]
pub enum Icon {
    Bundled(String),
    OnTv(String),
    Glyph(&'static str),
    Missing,
}

pub const SETTINGS_TILE: &str = "lumen:settings";
pub const INPUTS_TILE: &str = "lumen:inputs";
const GEAR: &str = "M19.14 12.94c.04-.3.06-.61.06-.94 0-.32-.02-.64-.07-.94l2.03-1.58c.18-.14.23-.41.12-.61l-1.92-3.32c-.12-.22-.37-.29-.59-.22l-2.39.96c-.5-.38-1.03-.7-1.62-.94l-.36-2.54c-.04-.24-.24-.41-.48-.41h-3.84c-.24 0-.43.17-.47.41l-.36 2.54c-.59.24-1.13.57-1.62.94l-2.39-.96c-.22-.08-.47 0-.59.22L2.74 8.87c-.12.21-.08.47.12.61l2.03 1.58c-.05.3-.09.63-.09.94s.02.64.07.94l-2.03 1.58c-.18.14-.23.41-.12.61l1.92 3.32c.12.22.37.29.59.22l2.39-.96c.5.38 1.03.7 1.62.94l.36 2.54c.05.24.24.41.48.41h3.84c.24 0 .44-.17.47-.41l.36-2.54c.59-.24 1.13-.56 1.62-.94l2.39.96c.22.08.47 0 .59-.22l1.92-3.32c.12-.22.07-.47-.12-.61l-2.01-1.58zM12 15.6c-1.98 0-3.6-1.62-3.6-3.6s1.62-3.6 3.6-3.6 3.6 1.62 3.6 3.6-1.62 3.6-3.6 3.6z";
const PICTURE: &str = "M3.5 5.5h17v11h-17zM8 20h8M12 16.5V20";
const INPUTS: &str = "M3.5 7.5h17v7.2a2 2 0 0 1-2 2h-3.2l-1 2.3H9.7l-1-2.3H5.5a2 2 0 0 1-2-2zM8 10.5v2.4M12 10.5v2.4M16 10.5v2.4";
const BUILTINS: [(&str, &str, [f32; 3], &str); 3] = [
    (SETTINGS_TILE, "Settings", [0.541, 0.553, 0.6], GEAR),
    ("com.palm.app.settings", "TV Settings", [0.302, 0.306, 0.424], PICTURE),
    (INPUTS_TILE, "Inputs", [0.227, 0.392, 0.784], INPUTS),
];

pub fn with_builtins(mut apps: Vec<App>) -> Vec<App> {
    for (id, title, color, glyph) in BUILTINS {
        if !apps.iter().any(|a| a.id == id) {
            apps.push(App { id: id.into(), title: title.into(), icon: Icon::Glyph(glyph), color: Some(color) });
        }
    }
    apps
}

#[derive(Clone, PartialEq, Debug)]
pub struct App {
    pub id: String,
    pub title: String,
    pub icon: Icon,
    pub color: Option<[f32; 3]>,
}

pub struct Known {
    pub id: String,
    pub title: String,
    pub icon: String,
    pub color: Option<[f32; 3]>,
}

pub fn hex_color(text: &str) -> Option<[f32; 3]> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let part = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok().map(|v| v as f32 / 255.0);
    Some([part(0)?, part(2)?, part(4)?])
}

pub fn catalogue(tsv: &str) -> Vec<Known> {
    tsv.lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let (id, title, icon, color) = (fields.next()?, fields.next()?, fields.next().unwrap_or(""), fields.next().unwrap_or(""));
            Some(Known { id: id.into(), title: title.into(), icon: icon.into(), color: hex_color(color) })
        })
        .collect()
}

fn without_tagline(title: &str) -> &str {
    let chars: Vec<(usize, char)> = title.char_indices().collect();
    for window in chars.windows(3) {
        if window[0].1.is_whitespace() && "-–—:|".contains(window[1].1) && window[2].1.is_whitespace() {
            return title[..window[0].0].trim_end();
        }
    }
    title
}

pub fn listed(launch_points: &Value, known: &[Known]) -> Vec<App> {
    let Some(points) = launch_points["launchPoints"].as_array() else { return Vec::new() };
    let installed = points
        .iter()
        .filter_map(|point| {
            let (id, title) = (point["id"].as_str()?, point["title"].as_str()?);
            if id.is_empty() || title.is_empty() || HIDDEN_IDS.contains(&id) {
                return None;
            }
            let known = known.iter().find(|k| k.id == id);
            let on_tv = [&point["largeIcon"], &point["icon"]].iter().find_map(|path| path.as_str().filter(|p| !p.is_empty()));
            let icon = match (known.filter(|k| !k.icon.is_empty()), on_tv) {
                (Some(k), _) => Icon::Bundled(k.icon.clone()),
                (None, Some(path)) => Icon::OnTv(path.to_string()),
                (None, None) => Icon::Missing,
            };
            Some(App { id: id.into(), title: known.map_or_else(|| without_tagline(title).to_string(), |k| k.title.clone()), icon, color: known.and_then(|k| k.color) })
        })
        .collect();
    with_builtins(installed)
}

pub fn in_order(apps: &[App], ids: &[String]) -> Vec<App> {
    ids.iter().filter_map(|id| apps.iter().find(|app| &app.id == id).cloned()).collect()
}

pub fn kept_icon_name(path_on_tv: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in path_on_tv.bytes() {
        hash = (hash ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}.png")
}

/// Same edge sample positions, alpha cutoff and colour voting as the web launcher.
pub fn background_of(rgba: &[u8], w: usize, h: usize) -> Option<[f32; 3]> {
    const SIDE: usize = 16;
    const SPOTS: [(usize, usize); 8] = [(1, 1), (14, 1), (1, 14), (14, 14), (8, 1), (1, 8), (14, 8), (8, 14)];
    if w == 0 || h == 0 || rgba.len() < w.checked_mul(h)?.checked_mul(4)? {
        return None;
    }
    let mut votes = [([0u8; 3], [0u8; 3], 0u8); SPOTS.len()];
    let (mut used, mut best) = (0, None::<usize>);
    for (x, y) in SPOTS {
        // Area-filter only the eight sampled texels of a 16×16 copy. Weight
        // colour by alpha so thin opaque logo strokes don't tint the tile.
        let (x0, x1, y0, y1) = (x * w, (x + 1) * w, y * h, (y + 1) * h);
        let (mut weight, mut alpha, mut rgb) = (0u64, 0u64, [0u64; 3]);
        for py in y0 / SIDE..y1.div_ceil(SIDE) {
            let wy = y1.min((py + 1) * SIDE) - y0.max(py * SIDE);
            for px in x0 / SIDE..x1.div_ceil(SIDE) {
                let wx = x1.min((px + 1) * SIDE) - x0.max(px * SIDE);
                let area = (wx * wy) as u64;
                let at = (py * w + px) * 4;
                let a = area * u64::from(rgba[at + 3]);
                weight += area;
                alpha += a;
                for c in 0..3 {
                    rgb[c] += a * u64::from(rgba[at + c]);
                }
            }
        }
        if (alpha + weight / 2) / weight <= 200 {
            continue;
        }
        let rgb = rgb.map(|value| ((value + alpha / 2) / alpha) as u8);
        let bucket = rgb.map(|c| c >> 4);
        let at = votes[..used].iter().position(|v| v.0 == bucket).unwrap_or_else(|| {
            let at = used;
            votes[at] = (bucket, rgb, 0);
            used += 1;
            at
        });
        votes[at].2 += 1;
        if best.is_none_or(|old| votes[at].2 > votes[old].2) {
            best = Some(at);
        }
    }
    Some(votes[best?].1.map(|value| f32::from(value) / 255.0))
}

pub type VerticalGradient = [[f32; 3]; 2];

/// Recognize a smooth, opaque vertical colour ramp shared by both sides.
/// Rounded transparent edges and artwork in the middle are not samples.
pub fn vertical_icon_gradient(rgba: &[u8], w: usize, h: usize) -> Option<VerticalGradient> {
    if w < 32 || h < 32 || rgba.len() < w.checked_mul(h)?.checked_mul(4)? {
        return None;
    }
    const XS: [usize; 4] = [16, 22, 78, 84];
    const YS: [usize; 5] = [23, 38, 50, 62, 77];
    let mut bands = [[0.0; 3]; YS.len()];
    for (i, y) in YS.into_iter().enumerate() {
        let py = ((h - 1) * y + 50) / 100;
        let mut min = [255u8; 3];
        let mut max = [0u8; 3];
        let mut sum = [0u32; 3];
        for x in XS {
            let px = ((w - 1) * x + 50) / 100;
            for row in py - 1..=py + 1 {
                for col in px - 1..=px + 1 {
                    let at = (row * w + col) * 4;
                    if rgba[at + 3] < 250 {
                        return None;
                    }
                    for c in 0..3 {
                        let value = rgba[at + c];
                        min[c] = min[c].min(value);
                        max[c] = max[c].max(value);
                        sum[c] += u32::from(value);
                    }
                }
            }
        }
        if (0..3).any(|c| max[c] - min[c] > 3) {
            return None;
        }
        bands[i] = sum.map(|value| value as f32 / 36.0);
    }
    let first = bands[0];
    let last = bands[bands.len() - 1];
    let delta = std::array::from_fn::<_, 3, _>(|c| last[c] - first[c]);
    // Subtle edge shading, quantization, and nearly solid colours stay flat.
    if !delta.iter().any(|d| d.abs() >= 10.0) {
        return None;
    }
    let at = |y: f32, c: usize| first[c] + delta[c] * ((y - 23.0) / 54.0);
    for (y, band) in YS.into_iter().zip(bands) {
        if (0..3).any(|c| (band[c] - at(y as f32, c)).abs() > 3.0) {
            return None;
        }
    }
    Some([0.0, 100.0].map(|y| std::array::from_fn(|c| at(y, c).clamp(0.0, 255.0) / 255.0)))
}

pub fn tile_backdrop(colour: Option<[f32; 3]>, focus: f32) -> [f32; 4] {
    match colour {
        Some([r, g, b]) => [r, g, b, 1.0],
        None => [1.0, 1.0, 1.0, 0.10 + (0.18 - 0.10) * focus.clamp(0.0, 1.0)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn detects_mahta_like_vertical_background_behind_the_logo() {
        let rgba = gradient_icon(|x, y| {
            if (35..65).contains(&x) && (25..75).contains(&y) {
                return [255, 20, 120, 255];
            }
            let alpha = if (x < 9 || x > 90) && (y < 9 || y > 90) { 96 } else { 255 };
            [34 - (13 * y / 99) as u8, 41 - (17 * y / 99) as u8, 51 - (22 * y / 99) as u8, alpha]
        });
        let [top, bottom] = vertical_icon_gradient(&rgba, 100, 100).unwrap();
        for c in 0..3 {
            assert!(top[c] > bottom[c]);
        }
        assert!((top[2] * 255.0 - 51.0).abs() < 2.0);
        assert!((bottom[2] * 255.0 - 29.0).abs() < 2.0);
    }

    fn gradient_icon(mut pixel: impl FnMut(usize, usize) -> [u8; 4]) -> Vec<u8> {
        let mut rgba = Vec::with_capacity(100 * 100 * 4);
        for y in 0..100 {
            for x in 0..100 {
                rgba.extend(pixel(x, y));
            }
        }
        rgba
    }

    #[test]
    fn flat_transparent_and_unreliable_edges_keep_the_existing_backdrop() {
        let flat = gradient_icon(|x, y| [0, 0, 0, if x < 4 || y < 4 { 128 } else { 255 }]);
        let transparent = gradient_icon(|_, y| [20, 20, 34 - (y / 4) as u8, 180]);
        let horizontal = gradient_icon(|x, _| [20, 20, 20 + (x / 3) as u8, 255]);
        let one_side = gradient_icon(|x, y| [10, 10, if x < 30 { 70 - (y / 3) as u8 } else { 50 }, 255]);
        let hard_stop = gradient_icon(|_, y| [10, 10, if y < 50 { 75 } else { 15 }, 255]);
        for image in [flat, transparent, horizontal, one_side, hard_stop] {
            assert_eq!(vertical_icon_gradient(&image, 100, 100), None);
        }
    }

    fn known() -> Vec<Known> {
        catalogue("youtube.leanback.v4\tYouTube\tyoutube.leanback.v4.png\t\ncom.webos.app.discovery\tApp Store\t\t#a50034\n")
    }

    #[test]
    fn a_known_app_takes_the_catalogues_title_icon_and_colour() {
        let apps = listed(&json!({"launchPoints": [
            {"id": "youtube.leanback.v4", "title": "YouTube AdFree", "largeIcon": "/media/developer/yt/largeIcon.png"},
            {"id": "com.webos.app.discovery", "title": "Apps", "largeIcon": "/mnt/store.png"}
        ]}), &known());
        assert_eq!(apps[0], App { id: "youtube.leanback.v4".into(), title: "YouTube".into(), icon: Icon::Bundled("youtube.leanback.v4.png".into()), color: None });
        assert_eq!(apps[1].title, "App Store");
        assert_eq!(apps[1].icon, Icon::OnTv("/mnt/store.png".into()));
        assert_eq!(apps[1].color, Some([165.0 / 255.0, 0.0, 52.0 / 255.0]));
    }

    #[test]
    fn the_stable_plxnative_tile_is_not_the_official_plex_tile() {
        let known = catalogue(include_str!("../assets/catalog.tsv"));
        let apps = listed(&json!({"launchPoints": [
            {"id": "com.beb.plxnative", "title": "PlxNative", "largeIcon": "/plxnative/largeIcon.png"},
            {"id": "cdp-30", "title": "Plex", "largeIcon": "/plex/largeIcon.png"},
            {"id": "com.beb.plxnative.debug", "title": "PlxNative debug", "largeIcon": "/debug/largeIcon.png"},
            {"id": "com.beb.plxnative.nightly", "title": "Plyn Nightly", "largeIcon": "/nightly/largeIcon.png"}
        ]}), &known);
        assert_eq!(apps[0].title, "PlxNative");
        assert_eq!(apps[0].icon, Icon::Bundled("com.beb.plxnative.png".into()));
        assert_eq!(apps[1].title, "Plex");
        assert_eq!(apps[1].icon, Icon::Bundled("cdp-30.png".into()));
        assert_eq!(apps[2].icon, Icon::OnTv("/debug/largeIcon.png".into()));
        assert_eq!(apps[3].icon, Icon::OnTv("/nightly/largeIcon.png".into()));
    }

    #[test]
    fn an_unknown_app_loses_its_tagline_and_falls_back_to_its_small_icon() {
        let apps = listed(&json!({"launchPoints": [
            {"id": "spotify", "title": "Spotify - Music and Podcasts", "largeIcon": "", "icon": "/a/icon.png"},
            {"id": "plain", "title": "Wi-Fi Tool"}
        ]}), &known());
        assert_eq!(apps[0].title, "Spotify");
        assert_eq!(apps[0].icon, Icon::OnTv("/a/icon.png".into()));
        assert_eq!(apps[1].title, "Wi-Fi Tool");
        assert_eq!(apps[1].icon, Icon::Missing);
    }

    #[test]
    fn lumen_itself_and_entries_with_no_id_or_title_are_left_out() {
        let apps = listed(&json!({"launchPoints": [
            {"id": "com.samrenfrew.lumen.native", "title": "Home"},
            {"id": "", "title": "Nameless"},
            {"id": "untitled"},
            {"id": "kept", "title": "Kept"}
        ]}), &known());
        assert_eq!(apps.iter().map(|a| a.id.as_str()).filter(|id| !matches!(*id, SETTINGS_TILE | INPUTS_TILE | "com.palm.app.settings")).collect::<Vec<_>>(), ["kept"]);
    }

    #[test]
    fn lumens_own_tiles_follow_the_apps_and_an_installed_tv_settings_keeps_its_icon() {
        let apps = listed(&json!({"launchPoints": [{"id": "com.palm.app.settings", "title": "Settings", "icon": "/usr/palm/s.png"}, {"id": "a", "title": "A"}]}), &known());
        assert_eq!(apps.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["com.palm.app.settings", "a", SETTINGS_TILE, INPUTS_TILE]);
        assert_eq!(apps[0].icon, Icon::OnTv("/usr/palm/s.png".into()));
        assert!(matches!(apps[2].icon, Icon::Glyph(_)));
    }

    #[test]
    fn the_home_screen_shows_the_chosen_apps_in_the_chosen_order_without_the_missing_ones() {
        let apps = listed(&json!({"launchPoints": [{"id": "a", "title": "A"}, {"id": "b", "title": "B"}, {"id": "c", "title": "C"}]}), &known());
        let shown = in_order(&apps, &["c".to_string(), "gone".to_string(), "a".to_string()]);
        assert_eq!(shown.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["c", "a"]);
    }

    #[test]
    fn an_icons_background_is_the_colour_most_of_its_edges_share() {
        let (w, h) = (32, 32);
        let mut rgba = vec![0u8; w * h * 4];
        for (i, px) in rgba.chunks_exact_mut(4).enumerate() {
            let on_logo = i % w < 6 && (12..20).contains(&(i / w));
            px.copy_from_slice(if on_logo { &[255, 0, 0, 255] } else { &[250, 250, 250, 255] });
        }
        assert_eq!(background_of(&rgba, w, h), Some([250.0 / 255.0; 3]));
    }

    #[test]
    fn a_see_through_icon_gives_no_background() {
        assert_eq!(background_of(&vec![0u8; 16 * 16 * 4], 16, 16), None);
    }

    #[test]
    fn a_single_opaque_logo_pixel_does_not_paint_the_plate() {
        let side = 256;
        let mut rgba = vec![0; side * side * 4];
        // Precisely the point the old Native sampler read at (1, 1).
        let at = (24 * side + 24) * 4;
        rgba[at..at + 4].copy_from_slice(&[10, 10, 10, 255]);
        assert_eq!(background_of(&rgba, side, side), None);
    }

    #[test]
    fn the_web_vote_keeps_the_first_bucket_to_reach_a_tied_count() {
        let side = 16;
        let mut rgba = vec![0; side * side * 4];
        for (x, y, rgb) in [(1, 1, 64), (14, 1, 224), (1, 14, 224), (14, 14, 64)] {
            let at = (y * side + x) * 4;
            rgba[at..at + 4].copy_from_slice(&[rgb, rgb, rgb, 255]);
        }
        assert_eq!(background_of(&rgba, side, side), Some([224.0 / 255.0; 3]));
    }

    #[test]
    fn only_tiles_without_an_opaque_colour_use_the_web_translucency() {
        assert_eq!(tile_backdrop(None, 0.0), [1.0, 1.0, 1.0, 0.10]);
        assert_eq!(tile_backdrop(None, 1.0), [1.0, 1.0, 1.0, 0.18]);
        assert_eq!(tile_backdrop(Some([0.0; 3]), 1.0), [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn youtube_uses_the_dark_asset_and_an_opaque_black_backdrop() {
        let known = catalogue(include_str!("../assets/catalog.tsv"));
        let apps = listed(&json!({"launchPoints": [
            {"id": "youtube.leanback.v4", "title": "YouTube AdFree", "largeIcon": "/yt/white.png"}
        ]}), &known);
        assert_eq!(apps[0].icon, Icon::Bundled("youtube.leanback.v4-dark.png".into()));
        assert_eq!(apps[0].color, Some([0.0; 3]));
    }

    #[test]
    fn only_chromium_browser_uses_the_full_colour_chrome_mark_on_black() {
        let known = catalogue(include_str!("../assets/catalog.tsv"));
        let apps = listed(&json!({"launchPoints": [
            {"id": "io.github.sarahahzub.chromium", "title": "Chromium Browser", "largeIcon": "/chromium/original.png"},
            {"id": "com.webos.app.browser", "title": "Browser", "largeIcon": "/lg/browser.png"}
        ]}), &known);
        assert_eq!(apps[0].id, "io.github.sarahahzub.chromium");
        assert_eq!(apps[0].title, "Chromium Browser");
        assert_eq!(apps[0].icon, Icon::Bundled("chromium-browser-chrome-dark.png".into()));
        assert_eq!(tile_backdrop(apps[0].color, 0.0), [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(apps[1].icon, Icon::Bundled("com.webos.app.browser.png".into()));
        assert_eq!(apps[1].color, None);
    }

    #[test]
    fn the_lg_apps_tile_has_no_forced_background_colour() {
        let known = catalogue(include_str!("../assets/catalog.tsv"));
        let apps = listed(&json!({"launchPoints": [
            {"id": "com.webos.app.discovery", "title": "Apps", "largeIcon": "/mnt/store.png"}
        ]}), &known);
        assert_eq!(apps[0].icon, Icon::OnTv("/mnt/store.png".into()));
        assert_eq!(apps[0].color, None);
    }

    #[test]
    fn kept_icon_names_are_plain_file_names_that_differ_by_path() {
        let (a, b) = (kept_icon_name("/usr/palm/a/icon.png"), kept_icon_name("/usr/palm/b/icon.png"));
        assert_ne!(a, b);
        assert!(a.len() == 20 && a.chars().all(|c| c.is_ascii_hexdigit() || c == '.' || c == 'p' || c == 'n' || c == 'g'));
    }

    #[test]
    fn colours_are_read_from_six_digit_hex_only() {
        assert_eq!(hex_color("#ffffff"), Some([1.0; 3]));
        assert_eq!(hex_color("black"), None);
        assert_eq!(hex_color("#fff"), None);
        assert_eq!(hex_color("#ffééff"), None);
    }
}


#[cfg(test)]
mod app_badge_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn observed_g3_added_events_coalesce_and_healthy_streams_stop_periodic_scans() {
        let mut watch = AppWatch::default();
        watch.observe(AppFeed::Installed, Some(&json!({"subscribed":true,"apps":[]})), 0);
        watch.observe(AppFeed::Tiles, Some(&json!({"subscribed":true,"launchPoints":[]})), 1);
        assert_eq!(watch.remaining(60_000), None);
        watch.observe(AppFeed::Tiles, Some(&json!({"subscribed":true,"change":"added","changeReason":"appInstalled","id":"space.nuvio.webos"})), 10);
        watch.observe(AppFeed::Installed, Some(&json!({"subscribed":true,"change":"added","changeReason":"appInstalled","app":{"id":"space.nuvio.webos","version":"1.0.1"}})), 13);
        assert_eq!(watch.remaining(64), Some(1));
        assert_eq!(watch.begin(65).into_iter().collect::<Vec<_>>(), ["space.nuvio.webos"]);
        watch.observe(AppFeed::Installed, Some(&json!({"subscribed":true,"change":"updated","app":{"id":"space.nuvio.webos","version":"1.0.2"}})), 70);
        assert_eq!(watch.remaining(125), Some(0), "an event during an in-flight snapshot is not lost");
        watch.observe(AppFeed::Tiles, None, 130);
        assert!(watch.begin(130).is_empty());
        assert_eq!(watch.remaining(131), Some(14_999));
    }

    #[test]
    fn updates_compare_versions_and_an_explicit_same_version_reinstall_still_counts() {
        let sample = |version: &str| json!({"returnValue":true, "apps":[{"id":"nuvio","version":version},{"id":"second","version":"1"}]});
        let mut badges = AppBadges::default();
        assert!(badges.observe(&sample("1.0.1")));
        assert!(!badges.observe(&sample("1.0.1")));
        assert!(!badges.contains("nuvio"));
        let install = ["nuvio".into()].into_iter().collect();
        assert!(badges.observe_with_installs(&sample("1.0.1"), &install));
        assert!(badges.opened("nuvio"));
        assert!(!badges.observe(&sample("1.0.1")));
        assert!(badges.observe(&json!({"returnValue":true,"apps":[{"id":"nuvio","version":"1.0.2"},{"id":"broken"}]})));
        assert!(badges.contains("nuvio"));
        assert!(!badges.contains("second"));
        assert!(badges.snapshot().contains("second"), "don't infer removal from incomplete data");
    }

    #[test]
    fn app_badges_seed_once_and_remember_new_and_replaced_apps_until_opened() {
        let sample = |rows: &[(&str, &str)]| json!({"returnValue":true,"apps":
            rows.iter().map(|(id, version)| json!({"id":id,"version":version})).collect::<Vec<_>>()
        });
        let mut badges = AppBadges::default();
        assert!(badges.observe(&sample(&[("a", "1"), ("b", "1")])));
        assert!(!badges.contains("a"));
        assert!(badges.observe(&sample(&[("a", "2"), ("b", "1"), ("c", "1")])));
        assert!(badges.contains("a") && badges.contains("c") && !badges.contains("b"));
        assert!(!badges.observe(&json!({"returnValue":true,"apps":[{"id":"a"}]})));
        let mut badges = AppBadges::kept(&badges.snapshot()).unwrap();
        assert!(badges.contains("a"));
        assert!(badges.opened("a"));
        assert!(!badges.observe(&sample(&[("a", "2"), ("b", "1"), ("c", "1")])));
        assert!(!badges.contains("a"));
        assert!(badges.observe(&sample(&[("a", "2"), ("b", "1")])));
        assert!(!badges.contains("c"));
        assert!(badges.observe(&sample(&[("a", "2"), ("b", "1"), ("c", "1")])));
        assert!(badges.contains("c"));
    }
}
