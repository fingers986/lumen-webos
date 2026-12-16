use crate::root;
use std::sync::{Mutex, Once};

const ON_TV: bool = cfg!(feature = "webos");
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Controls {
    pub picture: Option<String>,
    pub sound_output: Option<String>,
    pub backlight: Option<i32>,
    pub eye_comfort: Option<bool>,
    pub sleep: Option<String>,
}

fn before_any_read() -> Controls {
    if ON_TV {
        Controls::default()
    } else {
        // Keep the existing desktop preview values without treating them as TV readback.
        Controls { picture: Some("normal".into()), sound_output: Some("tv_speaker".into()),
            backlight: Some(100), eye_comfort: Some(false), sleep: Some("off".into()) }
    }
}

const BACKLIGHT_EDIT: usize = 0;
const EYE_EDIT: usize = 1;

#[derive(Clone, Copy)]
pub(crate) struct PictureEdit { generation: u64, field: usize, epoch: u64 }

struct ReadState {
    values: Option<Controls>,
    generation: u64,
    sound_read_pending: bool,
    sound_epoch: u64,
    backlight_read: u64,
    picture_signal: Option<root::PictureSignal>,
    picture_observed: bool,
    picture_visible: bool,
    picture_reading: bool,
    picture_dirty: bool,
    picture_edits: [u64; 2], // odd while a local write is queued or in flight
}

impl ReadState {
    const fn new() -> Self {
        Self { values: None, generation: 0, sound_read_pending: false, sound_epoch: 0, backlight_read: 0,
            picture_signal: None, picture_observed: false, picture_visible: false, picture_reading: false, picture_dirty: false, picture_edits: [0; 2] }
    }

    fn begin(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.values = Some(Controls::default());
        self.sound_read_pending = false;
        self.sound_epoch = 0;
        self.backlight_read = 0;
        self.picture_signal = None;
        self.picture_observed = false;
        self.picture_visible = false;
        self.picture_reading = false;
        self.picture_dirty = false;
        self.picture_edits = [0; 2];
        self.generation
    }

    // Don't let a delayed cache reply undo picture data already confirmed
    // by the TV, or disturb other fields while switching picture banks.
    fn seed(&mut self, generation: u64, mut snapshot: Controls) -> bool {
        let was_read = self.picture_observed;
        let [light, eye] = self.picture_edits;
        let live_sound_started = self.sound_epoch != 0;
        let Some(value) = self.current(generation) else { return false };
        if was_read {
            snapshot.picture = value.picture.clone();
        }
        if was_read || light % 2 != 0 { snapshot.backlight = value.backlight; }
        if was_read || eye % 2 != 0 { snapshot.eye_comfort = value.eye_comfort; }
        if live_sound_started || value.sound_output.is_some() {
            snapshot.sound_output.clone_from(&value.sound_output);
        }
        *value = snapshot;
        true
    }

    fn begin_edit(&mut self, field: usize) -> PictureEdit {
        let epoch = (self.picture_edits[field] | 1).wrapping_add(2);
        self.picture_edits[field] = epoch;
        PictureEdit { generation: self.generation, field, epoch }
    }

    fn owns_edit(&self, edit: PictureEdit) -> bool {
        self.generation == edit.generation && self.picture_edits[edit.field] == edit.epoch
    }

    fn merge_picture(&mut self, generation: u64, sample: root::LivePicture, read_edits: [u64; 2]) -> bool {
        if self.generation != generation { return false }
        let v = self.values.get_or_insert_with(before_any_read);
        let scope_changed = self.picture_signal.is_some() && sample.signal.is_some() && self.picture_signal != sample.signal;
        let mode_changed = v.picture.as_deref() != Some(sample.mode.as_str());
        self.picture_observed = true;
        if sample.signal.is_some() {
            self.picture_signal = sample.signal;
        }
        let before = (v.picture.clone(), v.backlight, v.eye_comfort);
        v.picture = Some(sample.mode);
        if scope_changed || mode_changed {
            v.backlight = sample.backlight;
            v.eye_comfort = sample.eye_comfort;
            self.picture_edits = self.picture_edits.map(|epoch| (epoch | 1).wrapping_add(1));
            // Backlight results from an older picture bank must not arrive
            // later and repopulate the newly selected bank.
            self.backlight_read = self.backlight_read.wrapping_add(1);
        } else {
            // A reply started before/during a local write can carry the old value.
            // With no write competing, use the TV's latest readback in this bank.
            if read_edits[BACKLIGHT_EDIT] == self.picture_edits[BACKLIGHT_EDIT] && read_edits[BACKLIGHT_EDIT] % 2 == 0 {
                v.backlight = sample.backlight.or(v.backlight);
            }
            if read_edits[EYE_EDIT] == self.picture_edits[EYE_EDIT] && read_edits[EYE_EDIT] % 2 == 0 {
                v.eye_comfort = sample.eye_comfort.or(v.eye_comfort);
            }
        }
        before != (v.picture.clone(), v.backlight, v.eye_comfort)
    }

    fn current(&mut self, generation: u64) -> Option<&mut Controls> {
        if self.generation != generation {
            return None;
        }
        Some(self.values.get_or_insert_with(before_any_read))
    }
}

static LAST: Mutex<ReadState> = Mutex::new(ReadState::new());
static PICTURE_FEED: Once = Once::new();

pub fn picture_label(mode: &str) -> &str {
    match mode {
        "vivid" => "Vivid",
        "normal" => "Standard",
        "eco" => "Eco",
        "cinema" => "Cinema",
        "sports" => "Sports",
        "game" => "Game",
        "filmMaker" => "FILMMAKER",
        "expert1" => "Expert (bright room)",
        "expert2" => "Expert (dark room)",
        "personalized" => "Personalized",
        "hdrEffect" => "HDR Effect",
        "hdrPersonalized" => "HDR Personalized",
        "hdrVivid" => "HDR Vivid",
        "hdrStandard" => "HDR Standard",
        "hdrEco" => "HDR Eco",
        "hdrCinemaBright" => "HDR Cinema Home",
        "hdrCinema" => "HDR Cinema",
        "hdrGame" => "HDR Game Optimizer",
        "hdrFilmMaker" => "HDR FILMMAKER",
        "dolbyHdrPersonalized" => "Dolby Vision Personalized",
        "dolbyHdrVivid" => "Dolby Vision Vivid",
        "dolbyHdrStandard" => "Dolby Vision Standard",
        "dolbyHdrCinemaBright" => "Dolby Vision Cinema Home",
        "dolbyHdrCinema" => "Dolby Vision Cinema",
        "dolbyHdrGame" => "Dolby Vision Game Optimizer",
        other => other,
    }
}

// Normalize the audio service's runtime aliases only for display and menu highlights.
pub fn sound_output_menu_key(output: &str) -> &str {
    match output {
        "tv_speaker_bt_surround" => "tv_speaker_bluetooth",
        "bt_audio" => "bt_soundbar",
        "external_earc" | "external_arc_bno" | "external_arc_sound_mode_sync" => "external_arc",
        "tv_speaker_external_arc_harmony" => "tv_speaker_external_arc",
        "tv_speaker_optical" => "tv_external_speaker",
        "external_headphone" => "headphone",
        "tv_external_headphone" => "tv_speaker_headphone",
        other => other,
    }
}

pub fn sound_output_label(output: &str) -> &'static str {
    match sound_output_menu_key(output) {
        "tv_speaker" => "TV Speaker",
        "tv_speakerbar" => "TV Speaker + Soundbar",
        "external_arc" => "HDMI ARC Device",
        "external_optical" => "Optical Out Device",
        "bt_soundbar" => "Bluetooth Device",
        "tv_speaker_bluetooth" => "TV Speaker + Bluetooth Device",
        "tv_external_speaker" => "TV Speaker + Optical Out Device",
        "tv_speaker_external_arc" => "TV Speaker + HDMI ARC Device",
        "tv_speaker_optical_arc" => "TV Speaker + Optical / HDMI ARC",
        "wow_cast" => "LG WOWCAST Device",
        "tv_speaker_wow_cast" => "TV Speaker + LG WOWCAST Device",
        "wisa_speaker" => "WiSA Speakers",
        "mobile_phone" => "Mobile Device",
        "usb_speaker" => "USB Speaker",
        "lineout" => "Line Out",
        "headphone" => "Wired Headphones",
        "tv_speaker_headphone" => "TV Speaker + Wired Headphones",
        "tv_speakerbar_headphone" => "Soundbar + Wired Headphones",
        "builtin_soundbar" => "Built-in Soundbar",
        "external_speaker" | "soundbar" => "External Speaker",
        "flex_connector" => "Flex Connector",
        "external_arc_sound_alive" => "TV Sound Mode Share",
        _ => "Unknown Output",
    }
}

pub fn sound_output_tile_label(output: &str) -> &'static str {
    match sound_output_menu_key(output) {
        "tv_speaker" => "TV Speaker",
        "wow_cast" => "WOWCAST",
        "external_optical" => "Optical",
        "tv_external_speaker" => "TV + Optical",
        "external_arc" => "HDMI ARC",
        "bt_soundbar" => "Bluetooth",
        "tv_speaker_bluetooth" => "TV + Bluetooth",
        "mobile_phone" => "Mobile",
        "wisa_speaker" => "WiSA",
        _ => sound_output_label(output),
    }
}

#[cfg(test)]
mod sound_output_label_tests {
    use super::{sound_output_label, sound_output_menu_key, sound_output_tile_label};

    #[test]
    fn the_tile_uses_short_names_without_renaming_the_menu_options() {
        for (code, short) in [
            ("tv_speaker", "TV Speaker"), ("wow_cast", "WOWCAST"), ("external_optical", "Optical"),
            ("tv_external_speaker", "TV + Optical"), ("external_arc", "HDMI ARC"),
            ("bt_soundbar", "Bluetooth"), ("tv_speaker_bluetooth", "TV + Bluetooth"),
            ("mobile_phone", "Mobile"), ("wisa_speaker", "WiSA"),
        ] {
            assert_eq!(sound_output_tile_label(code), short);
        }
        assert_eq!(sound_output_tile_label("tv_speaker_bt_surround"), "TV + Bluetooth");
        assert_eq!(sound_output_label("tv_speaker_bt_surround"), "TV Speaker + Bluetooth Device");
        assert_eq!(sound_output_label("external_arc"), "HDMI ARC Device");
    }

    #[test]
    fn all_g3_sound_output_catalogue_entries_have_user_facing_names() {
        for code in [
            "tv_speaker", "tv_speakerbar", "external_optical", "external_arc", "bt_soundbar",
            "wisa_speaker", "mobile_phone", "lineout", "builtin_soundbar", "headphone", "bt_audio",
            "tv_external_speaker", "tv_speaker_headphone", "tv_speaker_bluetooth",
            "tv_speakerbar_headphone", "tv_speaker_external_arc", "usb_speaker",
            "tv_speaker_optical_arc", "wow_cast", "tv_speaker_wow_cast", "flex_connector",
        ] {
            let label = sound_output_label(code);
            assert_ne!(label, "Unknown Output", "{code}");
            assert!(!label.contains('_'), "{label}");
        }
        assert_eq!(sound_output_label("future_backend_code"), "Unknown Output");
    }

    #[test]
    fn runtime_routes_share_the_same_names_and_menu_highlights_as_their_options() {
        for (route, option) in [
            ("tv_speaker_bt_surround", "tv_speaker_bluetooth"),
            ("bt_audio", "bt_soundbar"),
            ("external_earc", "external_arc"),
            ("external_arc_bno", "external_arc"),
            ("external_arc_sound_mode_sync", "external_arc"),
            ("tv_speaker_external_arc_harmony", "tv_speaker_external_arc"),
            ("tv_speaker_optical", "tv_external_speaker"),
            ("external_headphone", "headphone"),
            ("tv_external_headphone", "tv_speaker_headphone"),
        ] {
            assert_eq!(sound_output_menu_key(route), option);
            assert_eq!(sound_output_label(route), sound_output_label(option));
        }
        assert_eq!(sound_output_label("external_arc_sound_alive"), "TV Sound Mode Share");
        assert_eq!(sound_output_label("tv_speaker_bt_surround"), "TV Speaker + Bluetooth Device");
    }
}

pub fn values() -> Controls {
    LAST.lock().ok().and_then(|last| last.values.clone()).unwrap_or_else(before_any_read)
}

pub fn generation() -> u64 {
    LAST.lock().map_or(0, |last| last.generation)
}

pub fn patch(change: impl FnOnce(&mut Controls)) {
    if let Ok(mut last) = LAST.lock() {
        change(last.values.get_or_insert_with(before_any_read));
    }
    crate::wake();
}

pub fn patch_for(generation: u64, change: impl FnOnce(&mut Controls)) -> bool {
    let changed = if let Ok(mut last) = LAST.lock() {
        if let Some(values) = last.current(generation) {
            change(values);
            true
        } else {
            false
        }
    } else {
        false
    };
    if changed {
        crate::wake();
    }
    changed
}

fn backlight_level(text: &str) -> Option<i32> {
    text.parse::<i32>().ok().filter(|level| (0..=100).contains(level))
}

pub(crate) fn sleep_readback(text: &str) -> Option<String> {
    if text == "off" || text == "0" {
        Some("off".into())
    } else if text.parse::<u32>().is_ok() {
        Some(text.into())
    } else {
        None
    }
}

pub fn read_sound_output() {
    if !ON_TV {
        return;
    }
    let (generation, epoch) = {
        let Ok(mut last) = LAST.lock() else { return };
        if last.sound_read_pending {
            return;
        }
        last.sound_read_pending = true;
        (last.generation, last.sound_epoch)
    };
    root::live_sound_output(false, move |reply| {
        let Ok(mut last) = LAST.lock() else { return };
        if last.generation != generation || last.sound_epoch != epoch {
            return;
        }
        last.sound_read_pending = false;
        let Ok(output) = reply else { return };
        let values = last.values.get_or_insert_with(before_any_read);
        if values.sound_output.as_deref() != Some(output.as_str()) {
            values.sound_output = Some(output);
            drop(last);
            crate::wake();
        }
    });
}

impl Controls {
    pub fn ready(&self, show_sleep: bool) -> bool {
        self.picture.is_some() && self.backlight.is_some() && self.eye_comfort.is_some()
            && self.sound_output.is_some()
            && (!show_sleep || self.sleep.is_some())
    }
}

pub fn open() -> Option<u64> {
    if !ON_TV {
        return None;
    }
    let generation = LAST.lock().ok()?.begin();
    crate::control_cache::read(move |snapshot| {
        if let Some(snapshot) = snapshot {
            if LAST.lock().is_ok_and(|mut last| last.seed(generation, snapshot)) {
                crate::wake();
            }
        } else if self::generation() == generation {
            read_all_for(generation);
        }
    });
    Some(generation)
}

static SOUND_FEED: Once = Once::new();

pub(crate) fn watch_sound_output() {
    if ON_TV {
        SOUND_FEED.call_once(|| root::observe_sound_output(sound_output_changed));
    }
}

fn sound_output_changed() {
    crate::control_cache::invalidate_sound_output();
    let showing = LAST.lock().is_ok_and(|mut last| {
        if !last.picture_visible {
            return false;
        }
        // Ignore in-flight readbacks from the route we just left.
        last.sound_epoch = last.sound_epoch.wrapping_add(1);
        last.sound_read_pending = false;
        true
    });
    if showing {
        crate::wake();
        read_sound_output();
    }
}

pub fn watch_picture(generation: u64) {
    if let Ok(mut last) = LAST.lock() {
        if last.generation != generation { return }
        last.picture_visible = true;
    }
    watch_sound_output();
    PICTURE_FEED.call_once(|| root::observe_picture(refresh_visible_picture));
    refresh_visible_picture();
}

pub fn stop_watching_picture(generation: u64) {
    if let Ok(mut last) = LAST.lock() {
        if last.generation == generation {
            last.picture_visible = false;
            last.picture_dirty = false;
        }
    }
}

pub fn refresh_visible_picture() {
    let id = LAST.lock().ok().and_then(|s| s.picture_visible.then_some(s.generation));
    if let Some(id) = id {
        read_picture_for(id);
    }
}

fn read_picture_for(generation: u64) {
    let read_edits = {
        let Ok(mut last) = LAST.lock() else { return };
        if last.generation != generation { return }
        if last.picture_reading {
            last.picture_dirty = true;
            return;
        }
        last.picture_reading = true;
        last.picture_edits
    };
    root::live_picture(move |sample| {
        let Ok(mut last) = LAST.lock() else { return };
        if last.generation != generation { return }
        last.picture_reading = false;
        let changed = sample.is_some_and(|sample| last.merge_picture(generation, sample, read_edits));
        let repeat = std::mem::take(&mut last.picture_dirty) && last.picture_visible;
        drop(last);
        if changed {
            crate::wake();
        }
        if repeat {
            read_picture_for(generation);
        }
    });
}

fn read_all_for(generation: u64) {
    if !ON_TV {
        return;
    }
    read_sound_output();
    read_picture_for(generation);
    root::get_setting("sleepTimer", move |minutes| {
        if let Some(minutes) = minutes.ok().as_deref().and_then(sleep_readback) {
            patch_for(generation, |c| c.sleep = Some(minutes));
        }
    });
}

pub fn invalidate_backlight(generation: u64) {
    if !ON_TV {
        return;
    }
    let Ok(mut last) = LAST.lock() else { return };
    if let Some(values) = last.current(generation) {
        values.backlight = None;
        last.backlight_read = last.backlight_read.wrapping_add(1);
        drop(last);
        crate::wake();
    }
}

pub fn read_backlight_for(generation: u64) {
    if !ON_TV {
        return;
    }
    let request = {
        let Ok(mut last) = LAST.lock() else { return };
        if last.generation != generation {
            return;
        }
        last.backlight_read = last.backlight_read.wrapping_add(1);
        (last.backlight_read, last.picture_edits[BACKLIGHT_EDIT])
    };
    root::get_setting("backlight", move |value| {
        let Some(level) = value.ok().as_deref().and_then(backlight_level) else { return };
        let Ok(mut last) = LAST.lock() else { return };
        if (last.backlight_read, last.picture_edits[BACKLIGHT_EDIT]) == request && request.1 % 2 == 0 {
            if let Some(values) = last.current(generation) {
                values.backlight = Some(level);
                drop(last);
                crate::wake();
            }
        }
    });
}

fn set(key: &str, value: &str, then: impl FnOnce(Result<(), String>) + Send + 'static) {
    if ON_TV {
        root::set_setting(key, value, then);
    } else {
        then(Ok(()));
    }
}

pub fn set_sound_output(output: &str, then: impl FnOnce(Result<(), String>) + Send + 'static) {
    if !ON_TV {
        patch(|values| values.sound_output = Some(output.into()));
        return then(Ok(()));
    }
    root::set_sound_output(output.to_owned(), move |result| {
        read_sound_output();
        then(result);
    });
}

pub fn set_sleep_timer(minutes: &str, then: impl FnOnce(Result<(), String>) + Send + 'static) {
    set("sleepTimer", minutes, then);
}

pub fn sleep_label(minutes: &str) -> String {
    match minutes.parse::<u32>() {
        Ok(m) if m >= 60 && m % 60 == 0 => format!("{} hr", m / 60),
        Ok(m) if m >= 60 => format!("{} hr {} min", m / 60, m % 60),
        Ok(m) => format!("{m} min"),
        Err(_) => "Off".to_string(),
    }
}

pub(crate) fn edit_backlight(level: i32) -> Option<PictureEdit> {
    let mut last = LAST.lock().ok()?;
    let edit = last.begin_edit(BACKLIGHT_EDIT);
    last.values.get_or_insert_with(before_any_read).backlight = Some(level);
    drop(last);
    crate::wake();
    Some(edit)
}

fn finish_edit(edit: PictureEdit, revert_eye: Option<bool>) -> bool {
    let Ok(mut last) = LAST.lock() else { return false };
    if !last.owns_edit(edit) { return false }
    last.picture_edits[edit.field] = edit.epoch.wrapping_add(1);
    if let Some(before) = revert_eye {
        last.values.get_or_insert_with(before_any_read).eye_comfort = Some(before);
    }
    drop(last);
    refresh_visible_picture();
    crate::wake();
    true
}

pub(crate) fn set_backlight(edit: PictureEdit, level: i32, then: impl FnOnce(Result<(), String>) + Send + 'static) {
    if !LAST.lock().is_ok_and(|last| last.owns_edit(edit)) {
        return; // a newer adjustment or picture bank superseded this queued write
    }
    set("backlight", &level.to_string(), move |result| {
        if finish_edit(edit, None) { then(result); }
    });
}

pub fn set_eye_comfort(on: bool, before: bool, then: impl FnOnce(Result<(), String>) + Send + 'static) {
    let edit = {
        let Ok(mut last) = LAST.lock() else { return };
        let edit = last.begin_edit(EYE_EDIT);
        last.values.get_or_insert_with(before_any_read).eye_comfort = Some(on);
        edit
    };
    crate::wake();
    set("eyeComfortMode", if on { "on" } else { "off" }, move |result| {
        if finish_edit(edit, result.is_err().then_some(before)) { then(result); }
    });
}

pub fn screen_off(then: impl FnOnce(Result<(), String>) + Send + 'static) {
    root::screen_off(then);
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_late_shared_snapshot_does_not_replace_a_confirmed_live_output() {
        let mut last = super::ReadState::new();
        let generation = last.begin();
        last.current(generation).unwrap().sound_output = Some("external_arc".into());
        assert!(last.seed(generation, super::Controls { sound_output: Some("tv_speaker".into()), ..Default::default() }));
        assert_eq!(last.current(generation).unwrap().sound_output.as_deref(), Some("external_arc"));
    }

    use super::*;

    #[test]
    fn an_open_panel_follows_a_new_picture_bank_without_replacing_other_controls() {
        let mut last = ReadState::new();
        let generation = last.begin();
        let sample = |range: &str, mode: &str, level: i32| root::LivePicture {
            signal: Some(root::PictureSignal { input: "default".into(), range: range.into() }),
            mode: mode.into(), backlight: Some(level), eye_comfort: Some(false),
        };
        assert!(last.merge_picture(generation, sample("sdr", "cinema", 55), [0; 2]));
        let edit = last.begin_edit(BACKLIGHT_EDIT);
        last.current(generation).unwrap().backlight = Some(60);
        assert!(!last.merge_picture(generation, sample("sdr", "cinema", 55), [0; 2]));
        assert_eq!(last.current(generation).unwrap().backlight, Some(60));
        assert!(last.merge_picture(generation, sample("hdr10", "hdrCinema", 85), [0; 2]));
        assert!(!last.owns_edit(edit));
        let v = last.current(generation).unwrap();
        assert_eq!(v.picture.as_deref(), Some("hdrCinema"));
        assert_eq!(v.backlight, Some(85));
        let cached = Controls { picture: Some("cinema".into()), backlight: Some(55), ..Controls::default() };
        assert!(last.seed(generation, cached));
        assert_eq!(last.current(generation).unwrap().picture.as_deref(), Some("hdrCinema"));
        let newer = last.begin();
        assert!(!last.merge_picture(generation, sample("sdr", "normal", 45), [0; 2]));
        assert!(last.current(newer).unwrap().picture.is_none());
    }

    #[test]
    fn same_bank_readback_updates_external_changes_without_reverting_local_edits() {
        let mut state = ReadState::new();
        let generation = state.begin();
        let sample = |backlight, eye_comfort| root::LivePicture {
            signal: Some(root::PictureSignal { input: "default".into(), range: "sdr".into() }),
            mode: "normal".into(), backlight, eye_comfort,
        };
        assert!(state.merge_picture(generation, sample(Some(40), Some(false)), [0; 2]));
        let before = state.picture_edits;
        assert!(state.merge_picture(generation, sample(Some(60), Some(true)), before));
        assert_eq!(state.current(generation).unwrap().backlight, Some(60));
        assert_eq!(state.current(generation).unwrap().eye_comfort, Some(true));
        let edit = state.begin_edit(BACKLIGHT_EDIT);
        state.current(generation).unwrap().backlight = Some(65);
        let during = state.picture_edits;
        assert!(state.merge_picture(generation, sample(Some(60), Some(false)), before));
        assert_eq!(state.current(generation).unwrap().backlight, Some(65));
        assert_eq!(state.current(generation).unwrap().eye_comfort, Some(false));
        assert!(!state.merge_picture(generation, sample(Some(60), None), during));
        state.picture_edits[BACKLIGHT_EDIT] = edit.epoch.wrapping_add(1);
        assert!(!state.merge_picture(generation, sample(Some(60), None), during));
        let fresh = state.picture_edits;
        assert!(state.merge_picture(generation, sample(Some(70), None), fresh));
        assert_eq!(state.current(generation).unwrap().backlight, Some(70));
        assert_eq!(state.current(generation).unwrap().eye_comfort, Some(false));
    }

    #[test]
    fn every_new_open_has_no_tv_defaults_and_rejects_replies_from_the_old_open() {
        let mut last = ReadState::new();
        let old = last.begin();
        last.current(old).unwrap().picture = Some("cinema".into());
        last.current(old).unwrap().backlight = Some(80);
        last.current(old).unwrap().sound_output = Some("bt_audio".into());
        last.current(old).unwrap().eye_comfort = Some(true);
        last.current(old).unwrap().sleep = Some("30".into());
        let now = last.begin();
        assert!(last.current(old).is_none());
        assert_eq!(*last.current(now).unwrap(), Controls::default());
        assert_eq!(sleep_readback("0").as_deref(), Some("off"));
        assert!(sleep_readback("").is_none());
    }

    #[test]
    fn the_sleep_timer_reads_in_minutes_then_hours_and_off_when_unset() {
        let shown: Vec<String> = crate::root::SLEEP_MINUTES.iter().map(|m| sleep_label(m)).collect();
        assert_eq!(shown, ["Off", "10 min", "20 min", "30 min", "1 hr", "1 hr 30 min", "2 hr", "3 hr", "4 hr"]);
    }
}
