use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc;
use tokio::time::sleep;
use zbus::Connection;

use crate::bluez::{BluezDeviceInfo, ProfileManager};
use crate::dbus::{ControlCmd, DeviceHandle, ManagerState};
use crate::protocol::{
    compute_dual_battery, query_audio_codec, set_audio_profile, AudioCodecInfo, DeviceConfig,
    DeviceState, ExpandedInfo,
};

pub const SPP_UUID: &str = "00001101-0000-1000-8000-00805f9b34fb";
const VENDOR_PREFIX: &str = "0cf12d31-fac3-4553-bd80-d6832e7b";

const DIR_H2D: [u8; 5] = [0x08, 0xEE, 0x00, 0x00, 0x00];
const DIR_D2H: [u8; 5] = [0x09, 0xFF, 0x00, 0x00, 0x01];
const HEADER_LEN: usize = 9;

const CMD_GET_STATE: [u8; 2] = [0x01, 0x01];
const CMD_SET_SOUND_MODES: [u8; 2] = [0x06, 0x81];
const CMD_GET_LDAC: [u8; 2] = [0x01, 0x7F];
const CMD_SET_LDAC: [u8; 2] = [0x01, 0xFF];

const RSP_STATE: u16 = 0x0101;
const RSP_LDAC: u16 = 0x017F;
const RSP_SOUND_MODES: u16 = 0x0601;

#[derive(Clone, Copy)]
pub struct SoundcoreModel {
    pub code: &'static str,
    pub name: &'static str,
    pub state_len: usize,
    pub battery_offset: usize,
    pub case_offset: usize,
    pub sound_modes_offset: usize,
    pub ldac: bool,
}

const MODELS: &[SoundcoreModel] = &[
    SoundcoreModel { code: "3947", name: "Soundcore Liberty 4 NC", state_len: 159, battery_offset: 2, case_offset: 139, sound_modes_offset: 126, ldac: true },
    SoundcoreModel { code: "3956", name: "Soundcore Liberty 5 Pro", state_len: 159, battery_offset: 2, case_offset: 139, sound_modes_offset: 126, ldac: true },
];

pub fn match_soundcore_model(uuids: &[String]) -> Option<&'static SoundcoreModel> {
    if !uuids.iter().any(|u| u.eq_ignore_ascii_case(SPP_UUID)) {
        return None;
    }
    MODELS.iter().find(|m| {
        let target = format!("{VENDOR_PREFIX}{}", m.code);
        uuids.iter().any(|u| u.eq_ignore_ascii_case(&target))
    })
}

fn build_packet(cmd: [u8; 2], body: &[u8]) -> Vec<u8> {
    let total = HEADER_LEN + body.len() + 1;
    let mut pkt = Vec::with_capacity(total);
    pkt.extend_from_slice(&DIR_H2D);
    pkt.extend_from_slice(&cmd);
    pkt.push((total & 0xFF) as u8);
    pkt.push((total >> 8) as u8);
    pkt.extend_from_slice(body);
    let cksum = pkt.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
    pkt.push(cksum);
    pkt
}

pub async fn run_soundcore_device(
    dev: BluezDeviceInfo,
    model: &'static SoundcoreModel,
    profile_mgr: Arc<ProfileManager>,
    session_bus: Connection,
    manager: Arc<ManagerState>,
    mut stop_rx: tokio::sync::watch::Receiver<bool>,
) {
    let Some(sock) = profile_mgr.acquire_socket("soundcore", SPP_UUID, &dev.path).await else {
        return;
    };

    sleep(Duration::from_millis(100)).await;
    if sock.write_all(&build_packet(CMD_GET_STATE, &[])).await.is_err() {
        return;
    }

    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<ControlCmd>();
    let mut rx_buf: Vec<u8> = Vec::with_capacity(512);
    let mut initialized = false;
    let mut config = DeviceConfig::default();
    let mut state = DeviceState::default();
    let mut expanded = ExpandedInfo::default();
    let mut handle: Option<DeviceHandle> = None;
    let mut codec_info: Option<AudioCodecInfo> = query_audio_codec(&dev.path).await;
    let mut modes_bytes = [0u8; 7];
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
                            let ambient = match value {
                                1 => 0u8, // ANC
                                2 => 2u8, // Normal
                                3 => 1u8, // Transparency
                                _ => continue,
                            };
                            modes_bytes[0] = ambient;
                            state.toggle1_state = value;
                            let _ = sock.write_all(&build_packet(CMD_SET_SOUND_MODES, &modes_bytes)).await;
                            if let Some(h) = &handle {
                                h.emit_state(state.clone()).await;
                            }
                        }
                        "toggle2State" => {
                            if let Some(ci) = &mut codec_info {
                                let target = if value == 1 { ci.best_a2dp_profile.clone() } else { ci.hfp_profile.clone() };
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
                    ControlCmd::SetControl(key, value) if key == "ldac" && model.ldac => {
                        let _ = sock.write_all(&build_packet(CMD_SET_LDAC, &[if value != 0 { 1 } else { 0 }])).await;
                    }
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

                while let Some((cmd_id, body)) = extract_soundcore_frame(&mut rx_buf) {
                    if cmd_id == RSP_STATE && body.len() == model.state_len {
                        let pct = |val: u8| ((val as i32) * 100 / 5).clamp(0, 100);
                        let st = |c: u8| if c == 1 { "charging".into() } else { "discharging".into() };
                        let off = model.battery_offset;
                        state.battery1_level = pct(body[off]);
                        state.battery1_status = st(body[off + 2]);
                        state.battery2_level = pct(body[off + 1]);
                        state.battery2_status = st(body[off + 3]);
                        state.battery3_level = pct(body[model.case_offset]);
                        state.battery3_status = "discharging".into();
                        state.computed_battery_level = compute_dual_battery(
                            state.battery1_level, &state.battery1_status,
                            state.battery2_level, &state.battery2_status,
                        );
                        modes_bytes.copy_from_slice(&body[model.sound_modes_offset..model.sound_modes_offset + 7]);
                        state.toggle1_state = match modes_bytes[0] { 0 => 1, 2 => 2, 1 => 3, _ => 0 };

                        if !initialized {
                            initialized = true;
                            config.common_icon = "earbuds-stem".into();
                            config.album_art_icon = "earbuds-stem".into();
                            config.battery1_icon = Some("earbuds-stem-left".into());
                            config.battery2_icon = Some("earbuds-stem-right".into());
                            config.battery3_icon = Some("case-square".into());
                            config.battery1_show_on_disconnect = true;
                            config.battery2_show_on_disconnect = true;
                            config.show_settings_button = true;

                            config.toggle1_title = "Noise Control".into();
                            config.toggle1_button1_icon = Some("bbm-anc-on-symbolic".into());
                            config.toggle1_button1_name = "Noise Cancellation".into();
                            config.toggle1_button2_icon = Some("bbm-anc-off-symbolic".into());
                            config.toggle1_button2_name = "Normal".into();
                            config.toggle1_button3_icon = Some("bbm-transperancy-symbolic".into());
                            config.toggle1_button3_name = "Transparency".into();
                            state.toggle1_visible = true;

                            expanded.model = model.name.into();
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

                            if model.ldac {
                                let _ = sock.write_all(&build_packet(CMD_GET_LDAC, &[])).await;
                            }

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
                    } else if cmd_id == RSP_SOUND_MODES && body.len() >= 7 {
                        modes_bytes.copy_from_slice(&body[..7]);
                        state.toggle1_state = match modes_bytes[0] { 0 => 1, 2 => 2, 1 => 3, _ => 0 };
                        if let Some(h) = &handle {
                            h.emit_state(state.clone()).await;
                        }
                    } else if cmd_id == RSP_LDAC && !body.is_empty() {
                        // tracked for future UI extensions
                    }
                }
            }
        }
    }

    if let Some(h) = handle {
        h.unpublish().await;
    }
    profile_mgr.disconnect_profile(&dev.path, SPP_UUID).await;
}

fn extract_soundcore_frame(buf: &mut Vec<u8>) -> Option<(u16, Vec<u8>)> {
    while buf.len() >= HEADER_LEN + 1 {
        let Some(pos) = buf.iter().position(|&b| b == DIR_D2H[0]) else {
            buf.clear();
            return None;
        };
        if pos > 0 {
            buf.drain(0..pos);
        }
        if buf.len() < HEADER_LEN {
            return None;
        }
        let len = (buf[7] as usize) | ((buf[8] as usize) << 8);
        if !buf.starts_with(&DIR_D2H) || len < HEADER_LEN + 1 || len > 512 {
            buf.remove(0);
            continue;
        }
        if buf.len() < len {
            return None;
        }
        let frame: Vec<u8> = buf.drain(0..len).collect();
        let expected = frame[..len - 1].iter().fold(0u8, |a, &b| a.wrapping_add(b));
        if expected != frame[len - 1] {
            continue;
        }
        let cmd = ((frame[5] as u16) << 8) | (frame[6] as u16);
        return Some((cmd, frame[HEADER_LEN..len - 1].to_vec()));
    }
    None
}
