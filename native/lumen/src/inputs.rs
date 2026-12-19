use crate::bus;
use serde_json::{json, Value};
use std::sync::Mutex;

const INPUT_STATUS: &str = "luna://com.webos.service.eim/getAllInputStatus";
const APP_LOAD_STATUS: &str = "luna://com.webos.applicationManager/getAppLoadStatus";
const LIVE_TV_APP: &str = "com.webos.app.livetv";
const LIVE_TV_ICON: &str = "tv.png";
pub(crate) const HDMI_ICON: &str = "hdmigeneric.png";

fn source_icon(name: &str) -> &str {
    // Only replace numbered HDMI artwork. Keep custom device, TV and hub icons.
    let numbered_hdmi = name.strip_prefix("HDMI_")
        .and_then(|name| name.strip_suffix(".png"))
        .is_some_and(|port| !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()));
    if numbered_hdmi || !plain_icon_name(name) { HDMI_ICON } else { name }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Input {
    pub app_id: String,
    pub label: String,
    pub icon: String,
}

static LAST: Mutex<Option<Vec<Input>>> = Mutex::new(None);

fn plain_icon_name(name: &str) -> bool {
    name.ends_with(".png") && !name.starts_with('.') && name.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

pub fn from_tv(input_status: &Value, has_tuner: bool) -> Vec<Input> {
    let mut devices: Vec<&Value> = input_status["devices"].as_array().map(|d| d.iter().collect()).unwrap_or_default();
    devices.retain(|d| d["appId"].as_str().is_some_and(|s| !s.is_empty()) && d["label"].as_str().is_some_and(|s| !s.is_empty()));
    devices.sort_by_key(|d| d["port"].as_i64().unwrap_or(0));
    let live_tv = has_tuner.then(|| Input { app_id: LIVE_TV_APP.into(), label: "Live TV".into(), icon: LIVE_TV_ICON.into() });
    live_tv
        .into_iter()
        .chain(devices.into_iter().map(|d| {
            let app_id = d["appId"].as_str().unwrap_or("");
            let icon = if app_id == crate::APP_ID || app_id == crate::LEGACY_APP_ID {
                LIVE_TV_ICON
            } else {
                d["icon"].as_str().map(source_icon).unwrap_or(HDMI_ICON)
            };
            Input {
                app_id: app_id.to_string(),
                label: d["label"].as_str().unwrap_or("").to_string(),
                icon: icon.to_string(),
            }
        }))
        .collect()
}

pub fn chosen(all: &[Input], ids: &[String]) -> Vec<Input> {
    if ids.is_empty() {
        return all.to_vec();
    }
    let mut seen = std::collections::HashSet::new();
    let new_lumen = all.iter().any(|input| input.app_id == crate::APP_ID);
    ids.iter().filter_map(|id| {
        let id = if new_lumen && id == crate::LEGACY_APP_ID { crate::APP_ID } else { id.as_str() };
        let input = all.iter().find(|input| input.app_id == id)?;
        seen.insert(id).then(|| input.clone())
    }).collect()
}

pub(crate) enum Shortcut {
    Open(String),
    Menu(Vec<Input>),
}

pub(crate) fn shortcut(all: &[Input], ids: &[String]) -> Shortcut {
    let mut list = chosen(all, ids);
    if list.len() == 1 {
        Shortcut::Open(list.pop().expect("one source").app_id)
    } else {
        Shortcut::Menu(list)
    }
}

pub fn last_read() -> Option<Vec<Input>> {
    LAST.lock().ok().and_then(|last| last.clone())
}

pub fn read(then: impl FnOnce(Result<Vec<Input>, String>) + Send + 'static) {
    bus::call(APP_LOAD_STATUS, json!({"appId": LIVE_TV_APP}), 4000, move |tuner| {
        let has_tuner = tuner.is_ok_and(|r| r["exist"].as_bool() == Some(true));
        bus::call(INPUT_STATUS, json!({}), 4000, move |reply| {
            let read = reply.map(|status| from_tv(&status, has_tuner));
            if let (Ok(list), Ok(mut last)) = (&read, LAST.lock()) {
                *last = Some(list.clone());
            }
            then(read);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_shortcut_opens_one_filtered_source_and_keeps_the_existing_menu_order() {
        let source = |id: &str| Input { app_id: id.into(), label: id.into(), icon: HDMI_ICON.into() };
        let all = [source("hdmi1"), source("hdmi2"), source("hdmi3")];
        assert!(matches!(shortcut(&all, &["hdmi2".into(), "missing".into()]), Shortcut::Open(id) if id == "hdmi2"));
        assert!(matches!(shortcut(&all, &["hdmi3".into(), "hdmi1".into()]), Shortcut::Menu(list) if list == [source("hdmi3"), source("hdmi1")]));
        assert!(matches!(shortcut(&all, &["missing".into()]), Shortcut::Menu(list) if list.is_empty()));
        assert!(matches!(shortcut(&all[..1], &[]), Shortcut::Open(id) if id == "hdmi1"));
        assert!(matches!(shortcut(&all, &[]), Shortcut::Menu(list) if list == all));
    }

    #[test]
    fn a_saved_source_order_follows_the_new_lumen_input() {
        let lumen = |id: &str| Input { app_id: id.into(), label: "Home".into(), icon: "tv.png".into() };
        let old = lumen(crate::LEGACY_APP_ID);
        let new = lumen(crate::APP_ID);
        let hdmi = Input { app_id: "com.webos.app.hdmi1".into(), label: "HDMI 1".into(), icon: HDMI_ICON.into() };
        let saved = vec![hdmi.app_id.clone(), old.app_id.clone(), new.app_id.clone()];
        assert_eq!(chosen(&[old.clone(), hdmi.clone()], &saved), [hdmi.clone(), old.clone()]);
        assert_eq!(chosen(&[new.clone(), hdmi.clone(), old], &saved), [hdmi, new]);
    }

    #[test]
    fn live_tv_comes_first_then_the_inputs_by_port_with_a_stand_in_icon_for_an_odd_one() {
        let status = json!({"returnValue": true, "devices": [
            {"id": "HDMI_3", "label": "HDMI 3", "port": 3, "appId": "com.webos.app.hdmi3", "icon": "HDMI_3.png"},
            {"id": "HDMI_1", "label": "Chromecast", "port": 1, "appId": "com.webos.app.hdmi1", "icon": "HDMI_1.png"},
            {"id": "HDMI_2", "label": "Odd", "port": 2, "appId": "com.webos.app.hdmi2", "icon": "../../x.png"},
            {"id": "AV_1", "label": "", "port": 4, "appId": "com.webos.app.av1"}
        ]});
        let read = from_tv(&status, true);
        let names: Vec<(&str, &str)> = read.iter().map(|i| (i.label.as_str(), i.icon.as_str())).collect();
        assert_eq!(names, [("Live TV", "tv.png"), ("Chromecast", "hdmigeneric.png"), ("Odd", "hdmigeneric.png"), ("HDMI 3", "hdmigeneric.png")]);
        assert_eq!(from_tv(&status, false)[0].label, "Chromecast");
    }

    #[test]
    fn numbered_hdmi_assets_use_the_dotless_icon_without_overwriting_custom_sources() {
        for port in 1..=4 {
            assert_eq!(source_icon(&format!("HDMI_{port}.png")), HDMI_ICON);
        }
        assert_eq!(source_icon("HDMI_sub.png"), "HDMI_sub.png");
        assert_eq!(source_icon("tv.png"), "tv.png");
        assert_eq!(source_icon("gameconsole.png"), "gameconsole.png");
    }

    #[test]
    fn lumen_home_input_reuses_the_tv_icon_without_renaming_or_changing_other_inputs() {
        let input = json!({"devices": [
            {"appId": crate::APP_ID, "id": "MVPD_IP-com.fingers986.lumen.native", "label": "Home", "port": 1,
             "icon": "/media/developer/apps/usr/palm/applications/com.fingers986.lumen.native/icon.png"},
            {"appId": "com.webos.app.hdmi3", "id": "HDMI_3", "label": "PC", "port": 3, "icon": "pc.png"},
            {"appId": "example.app", "id": "MVPD_IP-example.app", "label": "Other", "port": 4, "icon": "hdmigeneric.png"}
        ]});
        let inputs = from_tv(&input, true);
        assert_eq!(inputs[0].icon, "tv.png");
        assert_eq!((&*inputs[1].app_id, &*inputs[1].label, &*inputs[1].icon), (crate::APP_ID, "Home", "tv.png"));
        assert_eq!((&*inputs[2].label, &*inputs[2].icon), ("PC", "pc.png"));
        assert_eq!((&*inputs[3].label, &*inputs[3].icon), ("Other", "hdmigeneric.png"));
    }

    #[test]
    fn the_inputs_chosen_in_settings_show_in_their_order_and_all_show_when_none_are_chosen() {
        let all = from_tv(&json!({"devices": [
            {"label": "One", "port": 1, "appId": "com.webos.app.hdmi1"},
            {"label": "Two", "port": 2, "appId": "com.webos.app.hdmi2"}
        ]}), true);
        let ids = |list: Vec<Input>| list.into_iter().map(|i| i.app_id).collect::<Vec<_>>();
        assert_eq!(ids(chosen(&all, &[])), ["com.webos.app.livetv", "com.webos.app.hdmi1", "com.webos.app.hdmi2"]);
        assert_eq!(ids(chosen(&all, &["com.webos.app.hdmi2".into(), "gone".into(), "com.webos.app.livetv".into()])), ["com.webos.app.hdmi2", "com.webos.app.livetv"]);
    }
}
