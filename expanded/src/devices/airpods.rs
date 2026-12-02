use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc;
use tokio::time::sleep;
use zbus::Connection;

use crate::bluez::{l2cap_connect_fallback, BluezDeviceInfo, ProfileManager};
use crate::dbus::{ControlCmd, DeviceHandle, ManagerState};
use crate::protocol::{
    compute_dual_battery, mac_from_bluez_path, query_audio_codec, set_audio_profile,
    DeviceConfig, DeviceState, ExpandedInfo,
};

pub const AIRPODS_UUID: &str = "74ec2172-0bad-4d01-8f77-997b2be0722a";
const L2CAP_PSM: u16 = 0x1001;

const HANDSHAKE: [u8; 16] = [
    0x00, 0x00, 0x04, 0x00, 0x01, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];
const SET_SPECIFIC_FEATURES: [u8; 14] = [
    0x04, 0x00, 0x04, 0x00, 0x4d, 0x00, 0xff, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];
const REQUEST_NOTIFICATIONS: [u8; 10] = [
    0x04, 0x00, 0x04, 0x00, 0x0f, 0x00, 0xff, 0xff, 0xff, 0xff,
];

const BATTERY_PREFIX: [u8; 6] = [0x04, 0x00, 0x04, 0x00, 0x04, 0x00];
const ANC_HEADER: [u8; 7] = [0x04, 0x00, 0x04, 0x00, 0x09, 0x00, 0x0d];
const AWARENESS_HEADER: [u8; 7] = [0x04, 0x00, 0x04, 0x00, 0x09, 0x00, 0x28];

#[derive(Clone, Copy)]
pub struct AirpodsModel {
    pub key: &'static str,
    pub dual_battery: bool,
    pub anc: bool,
    pub adaptive: bool,
    pub awareness: bool,
    pub icon: &'static str,
    pub case_icon: Option<&'static str>,
}

const AIRPODS_MODELS: &[AirpodsModel] = &[
    AirpodsModel { key: "2002", dual_battery: true, anc: false, adaptive: false, awareness: false, icon: "earbuds-stem3", case_icon: Some("case-narrow") },
    AirpodsModel { key: "200F", dual_battery: true, anc: false, adaptive: false, awareness: false, icon: "earbuds-stem3", case_icon: Some("case-narrow") },
    AirpodsModel { key: "2013", dual_battery: true, anc: false, adaptive: false, awareness: false, icon: "earbuds-stem2", case_icon: Some("case-normal") },
    AirpodsModel { key: "2019", dual_battery: true, anc: false, adaptive: false, awareness: false, icon: "earbuds-stem2", case_icon: Some("case-normal") },
    AirpodsModel { key: "201B", dual_battery: true, anc: true, adaptive: true, awareness: true, icon: "earbuds-stem2", case_icon: Some("case-normal") },
    AirpodsModel { key: "202D", dual_battery: false, anc: true, adaptive: false, awareness: false, icon: "headphone1", case_icon: None },
    AirpodsModel { key: "200A", dual_battery: false, anc: true, adaptive: false, awareness: false, icon: "headphone1", case_icon: None },
    AirpodsModel { key: "201F", dual_battery: false, anc: true, adaptive: false, awareness: false, icon: "headphone1", case_icon: None },
    AirpodsModel { key: "200E", dual_battery: true, anc: true, adaptive: false, awareness: false, icon: "earbuds-stem", case_icon: Some("case-normal") },
    AirpodsModel { key: "2014", dual_battery: true, anc: true, adaptive: true, awareness: true, icon: "earbuds-stem", case_icon: Some("case-normal") },
    AirpodsModel { key: "2024", dual_battery: true, anc: true, adaptive: true, awareness: true, icon: "earbuds-stem", case_icon: Some("case-normal") },
    AirpodsModel { key: "2027", dual_battery: true, anc: true, adaptive: true, awareness: true, icon: "earbuds-stem", case_icon: Some("case-normal") },
    AirpodsModel { key: "2012", dual_battery: true, anc: true, adaptive: false, awareness: false, icon: "earbuds-wingtip", case_icon: Some("case-oval") },
    AirpodsModel { key: "2010", dual_battery: false, anc: false, adaptive: false, awareness: false, icon: "earbuds-neckband", case_icon: None },
    AirpodsModel { key: "2006", dual_battery: false, anc: false, adaptive: false, awareness: false, icon: "headphone1", case_icon: None },
    AirpodsModel { key: "2025", dual_battery: false, anc: false, adaptive: false, awareness: false, icon: "headphone1", case_icon: None },
    AirpodsModel { key: "2026", dual_battery: true, anc: false, adaptive: false, awareness: false, icon: "earbuds", case_icon: Some("case-oval") },
    AirpodsModel { key: "200C", dual_battery: false, anc: false, adaptive: false, awareness: false, icon: "headphone1", case_icon: None },
    AirpodsModel { key: "2009", dual_battery: false, anc: false, adaptive: false, awareness: false, icon: "headphone1", case_icon: None },
    AirpodsModel { key: "2011", dual_battery: true, anc: false, adaptive: false, awareness: false, icon: "earbuds", case_icon: Some("case-oval") },
    AirpodsModel { key: "2016", dual_battery: true, anc: true, adaptive: false, awareness: false, icon: "earbuds", case_icon: Some("case-oval") },
    AirpodsModel { key: "2017", dual_battery: false, anc: true, adaptive: false, awareness: false, icon: "headphone1", case_icon: None },
    AirpodsModel { key: "2005", dual_battery: false, anc: false, adaptive: false, awareness: false, icon: "earbuds-neckband", case_icon: None },
    AirpodsModel { key: "2003", dual_battery: false, anc: false, adaptive: false, awareness: false, icon: "earbuds-wingtip2", case_icon: None },
    AirpodsModel { key: "200D", dual_battery: false, anc: false, adaptive: false, awareness: false, icon: "earbuds-wingtip2", case_icon: None },
    AirpodsModel { key: "200B", dual_battery: true, anc: false, adaptive: false, awareness: false, icon: "earbuds-wingtip2", case_icon: Some("case-oval-short") },
    AirpodsModel { key: "201D", dual_battery: true, anc: false, adaptive: false, awareness: false, icon: "earbuds-wingtip2", case_icon: Some("case-oval-short") },
    AirpodsModel { key: "202F", dual_battery: true, anc: true, adaptive: false, awareness: false, icon: "earbuds-wingtip", case_icon: Some("case-oval-short") },
];

pub fn match_airpods_model(modalias: &str) -> Option<&'static AirpodsModel> {
    let idx = modalias.find("v004Cp")?;
    let rest = modalias.get(idx + 6..idx + 10)?;
    AIRPODS_MODELS.iter().find(|m| m.key.eq_ignore_ascii_case(rest))
}

pub async fn run_airpods_device(
    dev: BluezDeviceInfo,
    model: &'static AirpodsModel,
    profile_mgr: Arc<ProfileManager>,
    session_bus: Connection,
    manager: Arc<ManagerState>,
    mut stop_rx: tokio::sync::watch::Receiver<bool>,
) {
    let sock = match profile_mgr
        .acquire_socket("airpods", AIRPODS_UUID, &dev.path)
        .await
    {
        Some(s) => s,
        None => {
            let mac = mac_from_bluez_path(&dev.path);
            let Ok(s) = l2cap_connect_fallback(&mac, L2CAP_PSM).await else {
                return;
            };
            s
        }
    };

    if sock.write_all(&HANDSHAKE).await.is_err() {
        return;
    }
    if model.awareness {
        let _ = sock.write_all(&SET_SPECIFIC_FEATURES).await;
    }
    sleep(Duration::from_millis(250)).await;
    if sock.write_all(&REQUEST_NOTIFICATIONS).await.is_err() {
        return;
    }

    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<ControlCmd>();

    let mut config = DeviceConfig::default();
    config.common_icon = model.icon.into();
    config.album_art_icon = model.icon.into();
    config.battery1_show_on_disconnect = true;
    config.battery2_show_on_disconnect = model.dual_battery;
    config.show_settings_button = true;
    if model.dual_battery {
        config.battery1_icon = Some(format!("{}-left", model.icon));
        config.battery2_icon = Some(format!("{}-right", model.icon));
        config.battery3_icon = model.case_icon.map(str::to_string);
    } else {
        config.battery1_icon = Some(model.icon.into());
    }

    let mut state = DeviceState::default();
    let mut expanded = ExpandedInfo::default();
    expanded.model = format!("Apple ({})", model.key);

    let mut anc_modes: Vec<u8> = Vec::new();
    if model.anc {
        config.toggle1_title = "Noise Control".into();
        anc_modes.push(0x01);
        anc_modes.push(0x03);
        if model.adaptive {
            anc_modes.push(0x04);
        }
        anc_modes.push(0x02);

        let meta = |m: u8| match m {
            0x01 => ("bbm-anc-off-symbolic", "Off"),
            0x03 => ("bbm-transperancy-symbolic", "Transparency"),
            0x04 => ("bbm-adaptive-symbolic", "Adaptive"),
            _ => ("bbm-anc-on-symbolic", "Noise Cancellation"),
        };
        for (idx, &mode) in anc_modes.iter().enumerate() {
            let (ic, nm) = meta(mode);
            match idx {
                0 => {
                    config.toggle1_button1_icon = Some(ic.into());
                    config.toggle1_button1_name = nm.into();
                }
                1 => {
                    config.toggle1_button2_icon = Some(ic.into());
                    config.toggle1_button2_name = nm.into();
                }
                2 => {
                    config.toggle1_button3_icon = Some(ic.into());
                    config.toggle1_button3_name = nm.into();
                }
                3 => {
                    config.toggle1_button4_icon = Some(ic.into());
                    config.toggle1_button4_name = nm.into();
                }
                _ => {}
            }
        }
        state.toggle1_visible = true;
    }

    let mut codec_info = query_audio_codec(&dev.path).await;
    if let Some(c) = &codec_info {
        expanded.audio_codecs = c.available_profiles.iter().map(|(_, l)| l.clone()).collect();
        expanded.active_codec = c.active_label.clone();
    }

    if model.awareness {
        config.toggle2_title = "Conversation Awareness".into();
        config.toggle2_button1_icon = Some("bbm-ca-off-symbolic".into());
        config.toggle2_button1_name = "Off".into();
        config.toggle2_button2_icon = Some("bbm-ca-on-symbolic".into());
        config.toggle2_button2_name = "On".into();
        state.toggle2_visible = true;
    } else if let Some(c) = &codec_info {
        config.toggle2_title = "Audio Profile".into();
        config.toggle2_button1_icon = Some("bbm-mode-music-symbolic".into());
        config.toggle2_button1_name = format!("High Fidelity ({})", c.best_a2dp_label);
        config.toggle2_button2_icon = Some("bbm-input-microphone-symbolic".into());
        config.toggle2_button2_name = "Headset (Mic)".into();
        state.toggle2_visible = true;
        state.toggle2_state = if c.active_is_a2dp { 1 } else { 2 };
    }

    let mut handle: Option<DeviceHandle> = None;
    let mut read_buf = [0u8; 512];

    loop {
        tokio::select! {
            _ = stop_rx.changed() => {
                if *stop_rx.borrow() {
                    break;
                }
            }
            Some(cmd) = cmd_rx.recv() => {
                match cmd {
                    ControlCmd::UiAction(action, value) => match action.as_str() {
                        "toggle1State" => {
                            let idx = (value - 1) as usize;
                            if let Some(&mode_byte) = anc_modes.get(idx) {
                                state.toggle1_state = value;
                                let mut pkt = [0u8; 11];
                                pkt[..7].copy_from_slice(&ANC_HEADER);
                                pkt[7] = mode_byte;
                                let _ = sock.write_all(&pkt).await;
                                if let Some(h) = &handle {
                                    h.emit_state(state.clone()).await;
                                }
                            }
                        }
                        "toggle2State" => {
                            if model.awareness {
                                let mode_byte = if value == 2 { 0x01 } else { 0x02 };
                                state.toggle2_state = value;
                                let mut pkt = [0u8; 11];
                                pkt[..7].copy_from_slice(&AWARENESS_HEADER);
                                pkt[7] = mode_byte;
                                let _ = sock.write_all(&pkt).await;
                                if let Some(h) = &handle {
                                    h.emit_state(state.clone()).await;
                                }
                            } else if let Some(ci) = &mut codec_info {
                                let target = if value == 1 {
                                    ci.best_a2dp_profile.clone()
                                } else {
                                    ci.hfp_profile.clone()
                                };
                                if set_audio_profile(&dev.path, &target).await {
                                    ci.active_is_a2dp = value == 1;
                                    ci.active_label = if value == 1 { ci.best_a2dp_label.clone() } else { "Headset (mSBC)".into() };
                                    state.toggle2_state = value;
                                    expanded.active_codec = ci.active_label.clone();
                                    if let Some(h) = &handle {
                                        h.emit_state(state.clone()).await;
                                        h.emit_expanded(expanded.clone()).await;
                                    }
                                }
                            }
                        }
                        _ => {}
                    },
                    ControlCmd::SetCodec(label) => {
                        if let Some(ci) = &mut codec_info {
                            if let Some((prof, matched_label)) = ci.available_profiles.iter().find(|(p, l)| l.eq_ignore_ascii_case(&label) || p == &label).cloned() {
                                if set_audio_profile(&dev.path, &prof).await {
                                    ci.active_is_a2dp = prof.starts_with("a2dp-sink");
                                    ci.active_label = matched_label.clone();
                                    if !model.awareness {
                                        state.toggle2_state = if ci.active_is_a2dp { 1 } else { 2 };
                                    }
                                    expanded.active_codec = matched_label;
                                    if let Some(h) = &handle {
                                        h.emit_state(state.clone()).await;
                                        h.emit_expanded(expanded.clone()).await;
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            res = sock.read(&mut read_buf) => {
                let Ok(n) = res else { break; };
                if n == 0 {
                    break;
                }
                let data = &read_buf[..n];

                if data.len() > 11 && data.starts_with(&BATTERY_PREFIX) {
                    let count = data[6] as usize;
                    if (1..=3).contains(&count) {
                        let mut start = 7;
                        for _ in 0..count {
                            if start + 4 >= data.len() {
                                break;
                            }
                            let btype = data[start];
                            let val = data[start + 2];
                            let (lvl, status) = if val == 0xFF {
                                (0, "disconnected".to_string())
                            } else {
                                let chg = (data[start + 3] & 0x01) != 0;
                                ((val as i32).clamp(0, 100), if chg { "charging" } else { "discharging" }.into())
                            };
                            match btype {
                                0x01 | 0x04 => {
                                    state.battery1_level = lvl;
                                    state.battery1_status = status;
                                }
                                0x02 => {
                                    state.battery2_level = lvl;
                                    state.battery2_status = status;
                                }
                                0x08 => {
                                    state.battery3_level = lvl;
                                    state.battery3_status = status;
                                }
                                _ => {}
                            }
                            start += 5;
                        }

                        if model.dual_battery {
                            state.computed_battery_level = compute_dual_battery(
                                state.battery1_level,
                                &state.battery1_status,
                                state.battery2_level,
                                &state.battery2_status,
                            );
                        } else {
                            state.computed_battery_level = state.battery1_level;
                        }

                        if handle.is_none()
                            && (state.battery1_level > 0 || state.battery2_level > 0 || state.battery3_level > 0)
                        {
                            if let Ok(h) = DeviceHandle::publish(
                                &session_bus,
                                &manager,
                                &dev.path,
                                dev.alias.clone(),
                                config.clone(),
                                state.clone(),
                                expanded.clone(),
                                cmd_tx.clone(),
                            ).await {
                                handle = Some(h);
                            }
                        } else if let Some(h) = &handle {
                            h.emit_state(state.clone()).await;
                        }
                    }
                } else if model.anc && data.len() == 11 && data.starts_with(&ANC_HEADER) {
                    let mode_byte = data[7];
                    if let Some(pos) = anc_modes.iter().position(|&m| m == mode_byte) {
                        state.toggle1_state = (pos + 1) as i32;
                        if let Some(h) = &handle {
                            h.emit_state(state.clone()).await;
                        }
                    }
                } else if model.awareness && data.len() == 11 && data.starts_with(&AWARENESS_HEADER) {
                    state.toggle2_state = if data[7] == 0x01 { 2 } else { 1 };
                    if let Some(h) = &handle {
                        h.emit_state(state.clone()).await;
                    }
                }
            }
        }
    }

    if let Some(h) = handle {
        h.unpublish().await;
    }
    profile_mgr.disconnect_profile(&dev.path, AIRPODS_UUID).await;
}
