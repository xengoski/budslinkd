use std::sync::Arc;

use tokio::sync::mpsc;
use zbus::Connection;

use crate::bluez::{BluezDeviceInfo, ProfileManager};
use crate::dbus::{ControlCmd, DeviceHandle, ManagerState};
use crate::protocol::{
    compute_dual_battery, query_audio_codec, set_audio_profile, AudioCodecInfo, DeviceConfig,
    DeviceState, ExpandedInfo,
};

pub const SAMSUNG_MEP_UUID: &str = "f8620674-a1ed-41ab-a8b9-de9ad655729d";
pub const BUDS_LEGACY_UUID: &str = "00001102-0000-1000-8000-00805f9b34fd";
pub const SPP_UUID: &str = "00001101-0000-1000-8000-00805f9b34fb";
const DEVICE_ID_PREFIX: &str = "d908aab5-7a90-4cbe-8641-86a553db";

const MSG_STATUS_UPDATED: u8 = 0x60;
const MSG_EXTENDED_STATUS: u8 = 0x61;
const MSG_NOISE_CONTROLS: u8 = 0x78;
const MSG_NOISE_CONTROLS_UPDATE: u8 = 0x77;

const CRC16_TAB: [u16; 256] = [
    0x0000, 0x1021, 0x2042, 0x3063, 0x4084, 0x50A5, 0x60C6, 0x70E7, 0x8108, 0x9129,
    0xA14A, 0xB16B, 0xC18C, 0xD1AD, 0xE1CE, 0xF1EF, 0x1231, 0x0210, 0x3273, 0x2252,
    0x52B5, 0x4294, 0x72F7, 0x62D6, 0x9339, 0x8318, 0xB37B, 0xA35A, 0xD3BD, 0xC39C,
    0xF3FF, 0xE3DE, 0x2462, 0x3443, 0x0420, 0x1401, 0x64E6, 0x74C7, 0x44A4, 0x5485,
    0xA56A, 0xB54B, 0x8528, 0x9509, 0xE5EE, 0xF5CF, 0xC5AC, 0xD58D, 0x3653, 0x2672,
    0x1611, 0x0630, 0x76D7, 0x66F6, 0x5695, 0x46B4, 0xB75B, 0xA77A, 0x9719, 0x8738,
    0xF7DF, 0xE7FE, 0xD79D, 0xC7BC, 0x48C4, 0x58E5, 0x6886, 0x78A7, 0x0840, 0x1861,
    0x2802, 0x3823, 0xC9CC, 0xD9ED, 0xE98E, 0xF9AF, 0x8948, 0x9969, 0xA90A, 0xB92B,
    0x5AF5, 0x4AD4, 0x7AB7, 0x6A96, 0x1A71, 0x0A50, 0x3A33, 0x2A12, 0xDBFD, 0xCBDC,
    0xFBBF, 0xEB9E, 0x9B79, 0x8B58, 0xBB3B, 0xAB1A, 0x6CA6, 0x7C87, 0x4CE4, 0x5CC5,
    0x2C22, 0x3C03, 0x0C60, 0x1C41, 0xEDAE, 0xFD8F, 0xCDEC, 0xDDCD, 0xAD2A, 0xBD0B,
    0x8D68, 0x9D49, 0x7E97, 0x6EB6, 0x5ED5, 0x4EF4, 0x3E13, 0x2E32, 0x1E51, 0x0E70,
    0xFF9F, 0xEFBE, 0xDFDD, 0xCFFC, 0xBF1B, 0xAF3A, 0x9F59, 0x8F78, 0x9188, 0x81A9,
    0xB1CA, 0xA1EB, 0xD10C, 0xC12D, 0xF14E, 0xE16F, 0x1080, 0x00A1, 0x30C2, 0x20E3,
    0x5004, 0x4025, 0x7046, 0x6067, 0x83B9, 0x9398, 0xA3FB, 0xB3DA, 0xC33D, 0xD31C,
    0xE37F, 0xF35E, 0x02B1, 0x1290, 0x22F3, 0x32D2, 0x4235, 0x5214, 0x6277, 0x7256,
    0xB5EA, 0xA5CB, 0x95A8, 0x8589, 0xF56E, 0xE54F, 0xD52C, 0xC50D, 0x34E2, 0x24C3,
    0x14A0, 0x0481, 0x7466, 0x6447, 0x5424, 0x4405, 0xA7DB, 0xB7FA, 0x8799, 0x97B8,
    0xE75F, 0xF77E, 0xC71D, 0xD73C, 0x26D3, 0x36F2, 0x0691, 0x16B0, 0x6657, 0x7676,
    0x4615, 0x5634, 0xD94C, 0xC96D, 0xF90E, 0xE92F, 0x99C8, 0x89E9, 0xB98A, 0xA9AB,
    0x5844, 0x4865, 0x7806, 0x6827, 0x18C0, 0x08E1, 0x3882, 0x28A3, 0xCB7D, 0xDB5C,
    0xEB3F, 0xFB1E, 0x8BF9, 0x9BD8, 0xABBB, 0xBB9A, 0x4A75, 0x5A54, 0x6A37, 0x7A16,
    0x0AF1, 0x1AD0, 0x2AB3, 0x3A92, 0xFD2E, 0xED0F, 0xDD6C, 0xCD4D, 0xBDAA, 0xAD8B,
    0x9DE8, 0x8DC9, 0x7C26, 0x6C07, 0x5C64, 0x4C45, 0x3CA2, 0x2C83, 0x1CE0, 0x0CC1,
    0xEF1F, 0xFF3E, 0xCF5D, 0xDF7C, 0xAF9B, 0xBFBA, 0x8FD9, 0x9FF8, 0x6E17, 0x7E36,
    0x4E55, 0x5E74, 0x2E93, 0x3EB2, 0x0ED1, 0x1EF0,
];

fn crc16(data: &[u8]) -> u16 {
    let mut crc = 0u16;
    for &b in data {
        crc = CRC16_TAB[((crc >> 8) as u8 ^ b) as usize] ^ (crc << 8);
    }
    crc
}

#[derive(Clone, Copy)]
pub struct GalaxyModel {
    pub name: &'static str,
    pub legacy: bool,
    pub has_anc: bool,
    pub icon: &'static str,
}

pub fn match_galaxy_model(uuids: &[String], name: &str) -> Option<GalaxyModel> {
    if uuids.iter().any(|u| u.eq_ignore_ascii_case(BUDS_LEGACY_UUID))
        && uuids.iter().any(|u| u.eq_ignore_ascii_case(SAMSUNG_MEP_UUID))
    {
        return Some(GalaxyModel { name: "Galaxy Buds", legacy: true, has_anc: false, icon: "earbuds" });
    }
    if !uuids.iter().any(|u| u.eq_ignore_ascii_case(SAMSUNG_MEP_UUID))
        || !uuids.iter().any(|u| u.eq_ignore_ascii_case(SPP_UUID))
    {
        return None;
    }

    let has_prefix = uuids.iter().any(|u| u.to_ascii_lowercase().starts_with(DEVICE_ID_PREFIX));
    let lower = name.to_ascii_lowercase();
    if has_prefix || lower.contains("galaxy buds") || lower.contains("buds") {
        let has_anc = !lower.contains("buds+") && !lower.contains("buds plus");
        let icon = if lower.contains("buds3") || lower.contains("buds4") { "earbuds-stem" } else { "earbuds" };
        return Some(GalaxyModel {
            name: if lower.contains("buds3 pro") { "Galaxy Buds3 Pro" }
            else if lower.contains("buds2 pro") { "Galaxy Buds2 Pro" }
            else if lower.contains("buds pro") { "Galaxy Buds Pro" }
            else if lower.contains("buds2") { "Galaxy Buds2" }
            else if lower.contains("buds fe") { "Galaxy Buds FE" }
            else { "Galaxy Buds" },
            legacy: false,
            has_anc,
            icon,
        });
    }
    None
}

fn encode_galaxy(legacy: bool, msg_id: u8, payload: &[u8]) -> Vec<u8> {
    let (som, eom) = if legacy { (0xFEu8, 0xEEu8) } else { (0xFDu8, 0xDDu8) };
    let size = (1 + payload.len() + 2) as u16;
    let mut pkt = Vec::with_capacity(4 + payload.len() + 3);
    pkt.push(som);
    if legacy {
        pkt.push(0x00);
        pkt.push(size as u8);
    } else {
        pkt.push((size & 0xFF) as u8);
        pkt.push((size >> 8) as u8);
    }
    pkt.push(msg_id);
    pkt.extend_from_slice(payload);
    let mut crc_in = Vec::with_capacity(1 + payload.len());
    crc_in.push(msg_id);
    crc_in.extend_from_slice(payload);
    let c = crc16(&crc_in);
    pkt.push((c & 0xFF) as u8);
    pkt.push((c >> 8) as u8);
    pkt.push(eom);
    pkt
}

pub async fn run_galaxy_device(
    dev: BluezDeviceInfo,
    model: GalaxyModel,
    profile_mgr: Arc<ProfileManager>,
    session_bus: Connection,
    manager: Arc<ManagerState>,
    mut stop_rx: tokio::sync::watch::Receiver<bool>,
) {
    let uuid = if model.legacy { BUDS_LEGACY_UUID } else { SPP_UUID };
    let prof_name = if model.legacy { "galaxybudslegacy" } else { "galaxyBuds" };
    let Some(sock) = profile_mgr.acquire_socket(prof_name, uuid, &dev.path).await else {
        return;
    };

    let _ = sock.write_all(&encode_galaxy(model.legacy, MSG_EXTENDED_STATUS, &[])).await;

    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<ControlCmd>();
    let mut initialized = false;
    let mut config = DeviceConfig::default();
    let mut state = DeviceState::default();
    let mut expanded = ExpandedInfo::default();
    let mut handle: Option<DeviceHandle> = None;
    let mut codec_info: Option<AudioCodecInfo> = query_audio_codec(&dev.path).await;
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
                        "toggle1State" if model.has_anc => {
                            let mode = match value { 1 => 0u8, 2 => 2u8, 3 => 1u8, _ => continue };
                            state.toggle1_state = value;
                            let _ = sock.write_all(&encode_galaxy(model.legacy, MSG_NOISE_CONTROLS, &[mode])).await;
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
                let data = &read_buf[..n];
                let (som, eom) = if model.legacy { (0xFEu8, 0xEEu8) } else { (0xFDu8, 0xDDu8) };
                if data.len() < 7 || data[0] != som || data[data.len() - 1] != eom {
                    continue;
                }
                let size = if model.legacy { data[2] as usize } else { (((data[2] as usize) << 8) | (data[1] as usize)) & 0x3FF };
                let psize = size.saturating_sub(3);
                if 4 + psize + 3 > data.len() {
                    continue;
                }
                let msg_id = data[3];
                let payload = &data[4..4 + psize];

                if (msg_id == MSG_EXTENDED_STATUS || msg_id == MSG_STATUS_UPDATED) && payload.len() >= 8 {
                    let l = payload[1] as i32;
                    let r = payload[2] as i32;
                    let c = if msg_id == MSG_EXTENDED_STATUS { payload[7] } else { payload[6] };
                    let case_lvl = if c > 100 { 0 } else { c as i32 };
                    state.battery1_level = l.clamp(0, 100);
                    state.battery2_level = r.clamp(0, 100);
                    state.battery3_level = case_lvl;
                    state.battery1_status = if l == 0 { "disconnected" } else { "discharging" }.into();
                    state.battery2_status = if r == 0 { "disconnected" } else { "discharging" }.into();
                    state.battery3_status = if case_lvl == 0 { "disconnected" } else { "discharging" }.into();
                    state.computed_battery_level = compute_dual_battery(
                        state.battery1_level, &state.battery1_status,
                        state.battery2_level, &state.battery2_status,
                    );

                    if !initialized {
                        initialized = true;
                        config.common_icon = model.icon.into();
                        config.album_art_icon = model.icon.into();
                        config.battery1_icon = Some(format!("{}-left", model.icon));
                        config.battery2_icon = Some(format!("{}-right", model.icon));
                        config.battery3_icon = Some("case-normal".into());
                        config.battery1_show_on_disconnect = true;
                        config.battery2_show_on_disconnect = true;
                        config.show_settings_button = true;
                        expanded.model = model.name.into();

                        if model.has_anc {
                            config.toggle1_title = "Noise Control".into();
                            config.toggle1_button1_icon = Some("bbm-anc-off-symbolic".into());
                            config.toggle1_button1_name = "Off".into();
                            config.toggle1_button2_icon = Some("bbm-transperancy-symbolic".into());
                            config.toggle1_button2_name = "Ambient Sound".into();
                            config.toggle1_button3_icon = Some("bbm-anc-on-symbolic".into());
                            config.toggle1_button3_name = "Noise Cancellation".into();
                            state.toggle1_visible = true;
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

                        if let Ok(h) = DeviceHandle::publish(
                            &session_bus, &manager, &dev.path, dev.alias.clone(),
                            config.clone(), state.clone(), expanded.clone(), cmd_tx.clone(),
                        ).await {
                            handle = Some(h);
                        }
                    } else if let Some(h) = &handle {
                        h.emit_state(state.clone()).await;
                    }
                } else if msg_id == MSG_NOISE_CONTROLS_UPDATE && !payload.is_empty() && model.has_anc {
                    state.toggle1_state = match payload[0] { 0 => 1, 2 => 2, 1 => 3, _ => 0 };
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
    profile_mgr.disconnect_profile(&dev.path, uuid).await;
}
