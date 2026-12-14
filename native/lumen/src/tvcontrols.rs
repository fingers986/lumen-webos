use crate::root;
use std::sync::Mutex;

const ON_TV: bool = cfg!(feature = "webos");
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Controls {
    pub picture: Option<String>,
    pub sound: Option<String>,
    pub sound_mode_available: Option<bool>,
    pub backlight: Option<i32>,
    pub eye_comfort: Option<bool>,
    pub sleep: Option<String>,
}

fn before_any_read() -> Controls {
    if ON_TV {
        Controls::default()
    } else {
        // Keep the existing desktop preview values without treating them as TV readback.
        Controls { picture: Some("normal".into()), sound: Some("standard".into()), sound_mode_available: Some(true),
            backlight: Some(100), eye_comfort: Some(false), sleep: Some("off".into()) }
    }
}

struct ReadState {
    values: Option<Controls>,
    generation: u64,
    sound_access_pending: bool,
    sound_read_pending: bool,
    sound_epoch: u64,
    backlight_read: u64,
}

impl ReadState {
    const fn new() -> Self {
        Self { values: None, generation: 0, sound_access_pending: false, sound_read_pending: false, sound_epoch: 0, backlight_read: 0 }
    }

    fn begin(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.values = Some(Controls::default());
        self.sound_access_pending = false;
        self.sound_read_pending = false;
        self.sound_epoch = 0;
        self.backlight_read = 0;
        self.generation
    }

    fn current(&mut self, generation: u64) -> Option<&mut Controls> {
        if self.generation != generation {
            return None;
        }
        Some(self.values.get_or_insert_with(before_any_read))
    }
}

static LAST: Mutex<ReadState> = Mutex::new(ReadState::new());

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

pub fn sound_label(mode: &str) -> &str {
    match mode {
        "standard" => "Standard",
        "news" => "Clear Voice",
        "movie" => "Cinema",
        "music" => "Music",
        "sports" => "Sports",
        "game" => "Game Optimizer",
        "aiSound" => "AI Sound",
        "aiSoundPlus" => "AI Sound Pro",
        "custom" => "Custom",
        other => other,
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

pub fn read_sound_mode_access() {
    if !ON_TV {
        return;
    }
    let generation = {
        let Ok(mut last) = LAST.lock() else { return };
        if last.sound_access_pending {
            return;
        }
        last.sound_access_pending = true;
        last.generation
    };
    root::sound_mode_access(move |result| {
        let request = {
            let Ok(mut last) = LAST.lock() else { return };
            if last.generation != generation {
                return;
            }
            last.sound_access_pending = false;
            let Ok(available) = result else { return };
            let (access_changed, needs_value) = {
                let values = last.values.get_or_insert_with(before_any_read);
                let changed = values.sound_mode_available != Some(available);
                values.sound_mode_available = Some(available);
                if changed || !available {
                    values.sound = None;
                }
                (changed, available && values.sound.is_none())
            };
            if access_changed {
                last.sound_epoch = last.sound_epoch.wrapping_add(1);
                last.sound_read_pending = false;
            }
            if needs_value && !last.sound_read_pending {
                last.sound_read_pending = true;
                Some(last.sound_epoch)
            } else {
                None
            }
        };
        crate::wake();
        if let Some(epoch) = request {
            root::get_setting("soundMode", move |mode| {
                let Ok(mut last) = LAST.lock() else { return };
                if last.generation != generation || last.sound_epoch != epoch {
                    return;
                }
                last.sound_read_pending = false;
                if let Some(mode) = mode.ok().filter(|mode| !mode.is_empty()) {
                    if let Some(values) = last.current(generation).filter(|v| v.sound_mode_available == Some(true)) {
                        values.sound = Some(mode);
                        drop(last);
                        crate::wake();
                    }
                }
            });
        }
    });
}

impl Controls {
    pub fn ready(&self, show_sleep: bool) -> bool {
        self.picture.is_some() && self.backlight.is_some() && self.eye_comfort.is_some()
            && (self.sound_mode_available == Some(false) || (self.sound_mode_available == Some(true) && self.sound.is_some()))
            && (!show_sleep || self.sleep.is_some())
    }
}

pub fn open() {
    if !ON_TV {
        return;
    }
    let generation = {
        let Ok(mut last) = LAST.lock() else { return };
        last.begin()
    };
    crate::control_cache::read(move |snapshot| {
        if let Some(snapshot) = snapshot {
            patch_for(generation, |c| *c = snapshot);
        } else if self::generation() == generation {
            read_all_for(generation);
        }
    });
}

fn read_all_for(generation: u64) {
    if !ON_TV {
        return;
    }
    read_sound_mode_access();
    root::get_setting("pictureMode", move |mode| {
        if let Some(mode) = mode.ok().filter(|mode| !mode.is_empty()) {
            patch_for(generation, |c| c.picture = Some(mode));
        }
    });
    root::get_setting("sleepTimer", move |minutes| {
        if let Some(minutes) = minutes.ok().as_deref().and_then(sleep_readback) {
            patch_for(generation, |c| c.sleep = Some(minutes));
        }
    });
    root::get_setting("eyeComfortMode", move |mode| {
        let on = match mode.as_deref() {
            Ok("on" | "true") => true,
            Ok("off" | "false") => false,
            _ => return,
        };
        patch_for(generation, |c| c.eye_comfort = Some(on));
    });
    read_backlight_for(generation);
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
        last.backlight_read
    };
    root::get_setting("backlight", move |value| {
        let Some(level) = value.ok().as_deref().and_then(backlight_level) else { return };
        let Ok(mut last) = LAST.lock() else { return };
        if last.backlight_read == request {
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

pub fn set_sound_mode(mode: &str, then: impl FnOnce(Result<(), String>) + Send + 'static) {
    if !ON_TV {
        return then(Ok(()));
    }
    let mode = mode.to_string();
    let generation = generation();
    // Check again before writing: the output can change while the choices are open.
    root::sound_mode_access(move |access| match access {
        Ok(true) => set("soundMode", &mode, then),
        Ok(false) => {
            if let Ok(mut last) = LAST.lock() {
                if let Some(values) = last.current(generation) {
                    values.sound_mode_available = Some(false);
                    values.sound = None;
                    last.sound_epoch = last.sound_epoch.wrapping_add(1);
                    last.sound_read_pending = false;
                    drop(last);
                    crate::wake();
                }
            }
            then(Err("Sound Mode is unavailable for the current sound output".into()));
        }
        Err(why) => then(Err(why)),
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

pub fn set_backlight(level: i32, then: impl FnOnce(Result<(), String>) + Send + 'static) {
    set("backlight", &level.to_string(), then);
}

pub fn set_eye_comfort(on: bool, then: impl FnOnce(Result<(), String>) + Send + 'static) {
    set("eyeComfortMode", if on { "on" } else { "off" }, then);
}

pub fn screen_off(then: impl FnOnce(Result<(), String>) + Send + 'static) {
    root::screen_off(then);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_new_open_has_no_tv_defaults_and_rejects_replies_from_the_old_open() {
        let mut last = ReadState::new();
        let old = last.begin();
        last.current(old).unwrap().picture = Some("cinema".into());
        last.current(old).unwrap().backlight = Some(80);
        last.current(old).unwrap().sound_mode_available = Some(true);
        last.current(old).unwrap().sound = Some("music".into());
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
