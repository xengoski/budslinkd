use std::sync::Arc;

use tokio::sync::mpsc;
use zbus::Connection;

use crate::bluez::{BluezDeviceInfo, ProfileManager};
use crate::dbus::{ControlCmd, DeviceHandle, ManagerState};
use crate::protocol::{
    compute_dual_battery, query_audio_codec, set_audio_profile, AudioCodecInfo, DeviceConfig,
    DeviceState, ExpandedInfo,
};

pub const GFPS_UUID: &str = "df21fe2c-2515-4fdb-8886-f12c4d67927c";

const GROUP_DEVICE_INFO: u8 = 0x03;
const CODE_BATTERY_UPDATE: u8 = 0x03;

const GROUP_HEARABLE: u8 = 0x08;
const CODE_GET_ANC: u8 = 0x11;
const CODE_SET_ANC: u8 = 0x12;
const CODE_NOTIFY_ANC: u8 = 0x13;

const ANC_TRANSPARENCY: u8 = 0x80;
const ANC_ADAPTIVE: u8 = 0x40;
const ANC_OFF: u8 = 0x20;
const ANC_ON: u8 = 0x08;

pub async fn run_gfps_device(
    dev: BluezDeviceInfo,
    profile_mgr: Arc<ProfileManager>,
    session_bus: Connection,
    manager: Arc<ManagerState>,
    mut stop_rx: tokio::sync::watch::Receiver<bool>,
) {
    let Some(sock) = profile_mgr
        .acquire_socket("gfps", GFPS_UUID, &dev.path)
        .await
    else {
        return;
    };

    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<ControlCmd>();

    let mut rx_buf: Vec<u8> = Vec::with_capacity(256);
    let mut initialized = false;
    let mut config = DeviceConfig::default();
    let mut state = DeviceState::default();
    let mut expanded = ExpandedInfo::default();
    let mut handle: Option<DeviceHandle> = None;
    let mut codec_info: Option<AudioCodecInfo> = query_audio_codec(&dev.path).await;

    let mut last_ver: u8 = 0x01;
    let mut last_ui_toggles: u8 = 0xE8;
    let mut last_settable_toggles: u8 = 0xE8;
    let mut toggle1_modes: Vec<u8> = Vec::new();

    let mut read_buf = [0u8; 256];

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
                            if let Some(&mode_byte) = toggle1_modes.get(idx) {
                                state.toggle1_state = value;
                                let pkt = [
                                    GROUP_HEARABLE,
                                    CODE_SET_ANC,
                                    0x00,
                                    0x04,
                                    last_ver,
                                    last_ui_toggles,
                                    last_settable_toggles,
                                    mode_byte,
                                ];
                                let _ = sock.write_all(&pkt).await;
                                if let Some(h) = &handle {
                                    h.emit_state(state.clone()).await;
                                }
                            }
                        }
                        "toggle2State" => {
                            if let Some(ci) = &mut codec_info {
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
                                    state.toggle2_state = if ci.active_is_a2dp { 1 } else { 2 };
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
                rx_buf.extend_from_slice(&read_buf[..n]);

                while let Some((group, code, payload)) = extract_gfps_packet(&mut rx_buf) {
                    if group == GROUP_DEVICE_INFO && code == CODE_BATTERY_UPDATE {
                        if payload.len() != 1 && payload.len() != 3 {
                            continue;
                        }
                        let multi = payload.len() == 3;
                        let parse_byte = |b: u8| -> (i32, String) {
                            if (b & 0x7F) == 0x7F {
                                (0, "disconnected".into())
                            } else {
                                let lvl = (b & 0x7F) as i32;
                                let st = if (b & 0x80) != 0 { "charging" } else { "discharging" };
                                (lvl, st.into())
                            }
                        };

                        let (b1, s1) = parse_byte(payload[0]);
                        state.battery1_level = b1;
                        state.battery1_status = s1;
                        if multi {
                            let (b2, s2) = parse_byte(payload[1]);
                            let (b3, s3) = parse_byte(payload[2]);
                            state.battery2_level = b2;
                            state.battery2_status = s2;
                            state.battery3_level = b3;
                            state.battery3_status = s3;
                            state.computed_battery_level = compute_dual_battery(
                                state.battery1_level,
                                &state.battery1_status,
                                state.battery2_level,
                                &state.battery2_status,
                            );
                        } else {
                            state.computed_battery_level = b1;
                        }

                        if !initialized {
                            initialized = true;
                            let icon = if multi { "earbuds" } else { "headphone1" };
                            config.common_icon = icon.into();
                            config.album_art_icon = icon.into();
                            config.battery1_show_on_disconnect = true;
                            config.battery2_show_on_disconnect = multi;
                            config.show_settings_button = true;
                            expanded.model = "Google Fast Pair".into();
                            if multi {
                                config.battery1_icon = Some(format!("{icon}-left"));
                                config.battery2_icon = Some(format!("{icon}-right"));
                                config.battery3_icon = Some("case-normal".into());
                            } else {
                                config.battery1_icon = Some(icon.into());
                            }

                            if let Some(ci) = &codec_info {
                                config.toggle2_title = "Audio Profile".into();
                                config.toggle2_button1_icon = Some("bbm-mode-music-symbolic".into());
                                config.toggle2_button1_name = format!("High Fidelity ({})", ci.best_a2dp_label);
                                config.toggle2_button2_icon = Some("bbm-input-microphone-symbolic".into());
                                config.toggle2_button2_name = "Headset (Mic)".into();
                                state.toggle2_visible = true;
                                state.toggle2_state = if ci.active_is_a2dp { 1 } else { 2 };
                                expanded.audio_codecs = ci.available_profiles.iter().map(|(_, l)| l.clone()).collect();
                                expanded.active_codec = ci.active_label.clone();
                            }

                            let _ = sock.write_all(&[GROUP_HEARABLE, CODE_GET_ANC, 0x00, 0x00]).await;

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
                    } else if group == GROUP_HEARABLE && code == CODE_NOTIFY_ANC && payload.len() >= 4 {
                        last_ver = payload[0];
                        last_ui_toggles = payload[1];
                        last_settable_toggles = payload[2];
                        let cur_state = payload[3];

                        configure_gfps_anc(last_settable_toggles, &mut config, &mut toggle1_modes);
                        state.toggle1_visible = toggle1_modes.len() >= 2;
                        state.toggle1_state = toggle1_modes
                            .iter()
                            .position(|&m| m == cur_state)
                            .map(|i| (i + 1) as i32)
                            .unwrap_or(0);

                        if let Some(h) = &handle {
                            h.emit_config(config.clone()).await;
                            h.emit_state(state.clone()).await;
                        }
                    }
                }
            }
        }
    }

    if let Some(h) = handle {
        h.unpublish().await;
    }
    profile_mgr.disconnect_profile(&dev.path, GFPS_UUID).await;
}

fn extract_gfps_packet(buf: &mut Vec<u8>) -> Option<(u8, u8, Vec<u8>)> {
    if buf.len() < 4 {
        return None;
    }
    let len = (((buf[2] as usize) << 8) | (buf[3] as usize)) & 0xFFFF;
    if len > 256 {
        buf.clear();
        return None;
    }
    if buf.len() < 4 + len {
        return None;
    }
    let group = buf[0];
    let code = buf[1];
    let payload = buf[4..4 + len].to_vec();
    buf.drain(0..4 + len);
    Some((group, code, payload))
}

fn configure_gfps_anc(settable: u8, config: &mut DeviceConfig, modes: &mut Vec<u8>) {
    modes.clear();
    config.toggle1_title = "Noise Control".into();
    config.toggle1_button1_icon = None;
    config.toggle1_button1_name.clear();
    config.toggle1_button2_icon = None;
    config.toggle1_button2_name.clear();
    config.toggle1_button3_icon = None;
    config.toggle1_button3_name.clear();
    config.toggle1_button4_icon = None;
    config.toggle1_button4_name.clear();

    let candidates = [
        (ANC_OFF, "bbm-anc-off-symbolic", "Off"),
        (ANC_TRANSPARENCY, "bbm-transperancy-symbolic", "Transparency"),
        (ANC_ADAPTIVE, "bbm-adaptive-symbolic", "Adaptive"),
        (ANC_ON, "bbm-anc-on-symbolic", "Noise Cancellation"),
    ];

    for (bit, icon, name) in candidates {
        if (settable & bit) == 0 {
            continue;
        }
        modes.push(bit);
        match modes.len() {
            1 => {
                config.toggle1_button1_icon = Some(icon.into());
                config.toggle1_button1_name = name.into();
            }
            2 => {
                config.toggle1_button2_icon = Some(icon.into());
                config.toggle1_button2_name = name.into();
            }
            3 => {
                config.toggle1_button3_icon = Some(icon.into());
                config.toggle1_button3_name = name.into();
            }
            4 => {
                config.toggle1_button4_icon = Some(icon.into());
                config.toggle1_button4_name = name.into();
            }
            _ => break,
        }
    }
}
