use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::sync::mpsc;
use tokio::time::sleep;
use zbus::Connection;

use crate::bluez::{BluezDeviceInfo, ProfileManager};
use crate::dbus::{ControlCmd, DeviceHandle, ManagerState};
use crate::protocol::{
    compute_dual_battery, query_audio_codec, set_audio_profile, AudioCodecInfo, DeviceConfig,
    DeviceState, ExpandedInfo,
};

pub const NOTHING_UUID: &str = "aeac4a03-dff5-498f-843a-34487cf133eb";

const HEADER_MAGIC: [u8; 3] = [0x55, 0x60, 0x01];
const HEADER_LEN: usize = 8;
const CRC_LEN: usize = 2;

const PROTOCOL_GET: u16 = 0xC001;
const PROTOCOL_SET: u16 = 0xF001;
const PROTOCOL_RET: u16 = 0x4001;
const SERIAL_GET: u16 = 0xC006;
const SERIAL_RET: u16 = 0x4006;
const FIRMWARE_GET: u16 = 0xC042;
const FIRMWARE_NTFY: u16 = 0x4042;
const DEVICE_MODEL_GET: u16 = 0xC01C;
const DEVICE_MODEL_RET: u16 = 0x401C;
const UTC_TIME_SET: u16 = 0xF00A;
const BATTERY_GET: u16 = 0xC007;
const BATTERY_PRIMARY_NTFY: u16 = 0xE001;
const BATTERY_SECONDARY_NTFY: u16 = 0x4007;
const ANC_CONFIGURATION_GET: u16 = 0xC01D;
const ANC_GET: u16 = 0xC01E;
const ANC_SET: u16 = 0xF00F;
const ANC_PRIMARY_NTFY: u16 = 0xE003;
const ANC_SECONDARY_NTFY: u16 = 0x401E;
const EQ_GET: u16 = 0xC01F;
const EQ_SET: u16 = 0xF010;
const EQ_NTFY: u16 = 0x401F;
const LISTENING_MODE_GET: u16 = 0xC050;
const LISTENING_MODE_SET: u16 = 0xF01D;
const LISTENING_MODE_NTFY: u16 = 0x4050;
const ENHANCED_BASS_GET: u16 = 0xC04E;
const ENHANCED_BASS_SET: u16 = 0xF051;
const ENHANCED_BASS_RET: u16 = 0x404E;
const ENHANCED_BASS_NTFY: u16 = 0x7051;
const SPATIAL_AUDIO_GET: u16 = 0xC04F;
const SPATIAL_AUDIO_SET: u16 = 0xF052;
const SPATIAL_AUDIO_NTFY: u16 = 0x404F;
const IN_EAR_GET: u16 = 0xC00E;
const IN_EAR_SET: u16 = 0xF004;
const IN_EAR_NTFY: u16 = 0x400E;
const LATENCY_GET: u16 = 0xC041;
const LATENCY_SET: u16 = 0xF040;
const LATENCY_RET: u16 = 0x4041;
const LATENCY_NTFY: u16 = 0x7040;
const RING_SET: u16 = 0xF002;
const DUAL_CONNECTION_GET: u16 = 0xC027;
const DUAL_CONNECTION_SET: u16 = 0xF01A;
const DUAL_CONNECTION_RET: u16 = 0x4027;
const DUAL_CONNECTION_NTFY: u16 = 0xE006;

const CRC16_TAB: [u16; 256] = [
    0x0000, 0xC0C1, 0xC181, 0x0140, 0xC301, 0x03C0, 0x0280, 0xC241,
    0xC601, 0x06C0, 0x0780, 0xC741, 0x0500, 0xC5C1, 0xC481, 0x0440,
    0xCC01, 0x0CC0, 0x0D80, 0xCD41, 0x0F00, 0xCFC1, 0xCE81, 0x0E40,
    0x0A00, 0xCAC1, 0xCB81, 0x0B40, 0xC901, 0x09C0, 0x0880, 0xC841,
    0xD801, 0x18C0, 0x1980, 0xD941, 0x1B00, 0xDBC1, 0xDA81, 0x1A40,
    0x1E00, 0xDEC1, 0xDF81, 0x1F40, 0xDD01, 0x1DC0, 0x1C80, 0xDC41,
    0x1400, 0xD4C1, 0xD581, 0x1540, 0xD701, 0x17C0, 0x1680, 0xD641,
    0xD201, 0x12C0, 0x1380, 0xD341, 0x1100, 0xD1C1, 0xD081, 0x1040,
    0xF001, 0x30C0, 0x3180, 0xF141, 0x3300, 0xF3C1, 0xF281, 0x3240,
    0x3600, 0xF6C1, 0xF781, 0x3740, 0xF501, 0x35C0, 0x3480, 0xF441,
    0x3C00, 0xFCC1, 0xFD81, 0x3D40, 0xFF01, 0x3FC0, 0x3E80, 0xFE41,
    0xFA01, 0x3AC0, 0x3B80, 0xFB41, 0x3900, 0xF9C1, 0xF881, 0x3840,
    0x2800, 0xE8C1, 0xE981, 0x2940, 0xEB01, 0x2BC0, 0x2A80, 0xEA41,
    0xEE01, 0x2EC0, 0x2F80, 0xEF41, 0x2D00, 0xEDC1, 0xEC81, 0x2C40,
    0xE401, 0x24C0, 0x2580, 0xE541, 0x2700, 0xE7C1, 0xE681, 0x2640,
    0x2200, 0xE2C1, 0xE381, 0x2340, 0xE101, 0x21C0, 0x2080, 0xE041,
    0xA001, 0x60C0, 0x6180, 0xA141, 0x6300, 0xA3C1, 0xA281, 0x6240,
    0x6600, 0xA6C1, 0xA781, 0x6740, 0xA501, 0x65C0, 0x6480, 0xA441,
    0x6C00, 0xACC1, 0xAD81, 0x6D40, 0xAF01, 0x6FC0, 0x6E80, 0xAE41,
    0xAA01, 0x6AC0, 0x6B80, 0xAB41, 0x6900, 0xA9C1, 0xA881, 0x6840,
    0x7800, 0xB8C1, 0xB981, 0x7940, 0xBB01, 0x7BC0, 0x7A80, 0xBA41,
    0xBE01, 0x7EC0, 0x7F80, 0xBF41, 0x7D00, 0xBDC1, 0xBC81, 0x7C40,
    0xB401, 0x74C0, 0x7580, 0xB541, 0x7700, 0xB7C1, 0xB681, 0x7640,
    0x7200, 0xB2C1, 0xB381, 0x7340, 0xB101, 0x71C0, 0x7080, 0xB041,
    0x5000, 0x90C1, 0x9181, 0x5140, 0x9301, 0x53C0, 0x5280, 0x9241,
    0x9601, 0x56C0, 0x5780, 0x9741, 0x5500, 0x95C1, 0x9481, 0x5440,
    0x9C01, 0x5CC0, 0x5D80, 0x9D41, 0x5F00, 0x9FC1, 0x9E81, 0x5E40,
    0x5A00, 0x9AC1, 0x9B81, 0x5B40, 0x9901, 0x59C0, 0x5880, 0x9841,
    0x8801, 0x48C0, 0x4980, 0x8941, 0x4B00, 0x8BC1, 0x8A81, 0x4A40,
    0x4E00, 0x8EC1, 0x8F81, 0x4F40, 0x8D01, 0x4DC0, 0x4C80, 0x8C41,
    0x4400, 0x84C1, 0x8581, 0x4540, 0x8701, 0x47C0, 0x4680, 0x8641,
    0x8201, 0x42C0, 0x4380, 0x8341, 0x4100, 0x81C1, 0x8081, 0x4040,
];

fn crc16_ansi(buf: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &b in buf {
        crc = CRC16_TAB[((crc ^ b as u16) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc
}

#[derive(Clone, Copy)]
enum NcType {
    None,
    Std4,
    Std3,
    Ear1,
    Simple4,
    EarStick,
}

#[derive(Clone, Copy)]
struct NothingModel {
    id: &'static str,
    name_suffix: &'static str,
    dual_battery: bool,
    icon: &'static str,
    case_icon: Option<&'static str>,
    nc: NcType,
    eq_listening_mode: bool,
    bass_max: i32,
    spatial: bool,
    low_latency: bool,
    in_ear: bool,
    dual_conn: bool,
    ring: bool,
    ring_legacy: bool,
}

const MODELS: &[NothingModel] = &[
    NothingModel { id: "B179", name_suffix: "CMF Buds 2", dual_battery: true, icon: "earbuds-stem", case_icon: Some("case-square"), nc: NcType::Std4, eq_listening_mode: true, bass_max: 5, spatial: true, low_latency: true, in_ear: false, dual_conn: true, ring: true, ring_legacy: false },
    NothingModel { id: "B184", name_suffix: "CMF Buds 2 Plus", dual_battery: true, icon: "earbuds-stem", case_icon: Some("case-square"), nc: NcType::Std4, eq_listening_mode: true, bass_max: 5, spatial: true, low_latency: true, in_ear: true, dual_conn: true, ring: true, ring_legacy: false },
    NothingModel { id: "B185", name_suffix: "CMF Buds 2a", dual_battery: true, icon: "earbuds-stem", case_icon: Some("case-square"), nc: NcType::Simple4, eq_listening_mode: true, bass_max: 5, spatial: false, low_latency: true, in_ear: false, dual_conn: true, ring: true, ring_legacy: false },
    NothingModel { id: "B172", name_suffix: "CMF Buds Pro 2", dual_battery: true, icon: "earbuds-stem", case_icon: Some("case-square"), nc: NcType::Std4, eq_listening_mode: true, bass_max: 5, spatial: true, low_latency: true, in_ear: true, dual_conn: true, ring: true, ring_legacy: false },
    NothingModel { id: "B187", name_suffix: "CMF Buds Pro 2", dual_battery: true, icon: "earbuds-stem", case_icon: Some("case-square"), nc: NcType::Std4, eq_listening_mode: true, bass_max: 5, spatial: true, low_latency: true, in_ear: true, dual_conn: true, ring: true, ring_legacy: false },
    NothingModel { id: "B163", name_suffix: "Buds Pro", dual_battery: true, icon: "earbuds-stem", case_icon: Some("case-round"), nc: NcType::Std3, eq_listening_mode: false, bass_max: 5, spatial: false, low_latency: true, in_ear: true, dual_conn: false, ring: true, ring_legacy: false },
    NothingModel { id: "B168", name_suffix: "CMF Buds", dual_battery: true, icon: "earbuds-stem", case_icon: Some("case-square"), nc: NcType::Simple4, eq_listening_mode: false, bass_max: 5, spatial: false, low_latency: true, in_ear: true, dual_conn: true, ring: true, ring_legacy: false },
    NothingModel { id: "B193", name_suffix: "CMF Buds Neo", dual_battery: true, icon: "earbuds-stem", case_icon: Some("case-square"), nc: NcType::Simple4, eq_listening_mode: true, bass_max: 5, spatial: false, low_latency: true, in_ear: false, dual_conn: true, ring: true, ring_legacy: false },
    NothingModel { id: "B175", name_suffix: "CMF Headphone Pro", dual_battery: false, icon: "headphone1", case_icon: None, nc: NcType::Std4, eq_listening_mode: true, bass_max: 5, spatial: true, low_latency: true, in_ear: true, dual_conn: true, ring: true, ring_legacy: false },
    NothingModel { id: "B164", name_suffix: "Neckband Pro", dual_battery: false, icon: "earbuds-neckband", case_icon: None, nc: NcType::Std4, eq_listening_mode: true, bass_max: 5, spatial: true, low_latency: true, in_ear: false, dual_conn: true, ring: true, ring_legacy: false },
    NothingModel { id: "B171", name_suffix: "Nothing Ear", dual_battery: true, icon: "earbuds-stem", case_icon: Some("case-square"), nc: NcType::Std4, eq_listening_mode: false, bass_max: 5, spatial: false, low_latency: true, in_ear: true, dual_conn: true, ring: true, ring_legacy: false },
    NothingModel { id: "B181", name_suffix: "Nothing ear (1)", dual_battery: true, icon: "earbuds-stem", case_icon: Some("case-square"), nc: NcType::Ear1, eq_listening_mode: false, bass_max: 0, spatial: false, low_latency: true, in_ear: true, dual_conn: false, ring: true, ring_legacy: true },
    NothingModel { id: "B155", name_suffix: "Ear (2)", dual_battery: true, icon: "earbuds-stem", case_icon: Some("case-square"), nc: NcType::Std4, eq_listening_mode: false, bass_max: 0, spatial: false, low_latency: true, in_ear: true, dual_conn: true, ring: true, ring_legacy: false },
    NothingModel { id: "B173", name_suffix: "Nothing Ear (3)", dual_battery: true, icon: "earbuds-stem", case_icon: Some("case-square"), nc: NcType::Std4, eq_listening_mode: true, bass_max: 5, spatial: true, low_latency: true, in_ear: true, dual_conn: true, ring: true, ring_legacy: false },
    NothingModel { id: "B190", name_suffix: "Nothing Ear (3a)", dual_battery: true, icon: "earbuds-stem", case_icon: Some("case-square"), nc: NcType::Std4, eq_listening_mode: true, bass_max: 5, spatial: true, low_latency: true, in_ear: true, dual_conn: true, ring: true, ring_legacy: false },
    NothingModel { id: "B162", name_suffix: "Nothing Ear (a)", dual_battery: true, icon: "earbuds-stem", case_icon: Some("case-square"), nc: NcType::Std4, eq_listening_mode: false, bass_max: 5, spatial: false, low_latency: true, in_ear: true, dual_conn: true, ring: true, ring_legacy: false },
    NothingModel { id: "B183", name_suffix: "Nothing Ear (a)", dual_battery: true, icon: "earbuds-stem", case_icon: Some("case-square"), nc: NcType::Std4, eq_listening_mode: false, bass_max: 5, spatial: false, low_latency: true, in_ear: true, dual_conn: true, ring: true, ring_legacy: false },
    NothingModel { id: "B174", name_suffix: "Nothing Ear (open)", dual_battery: true, icon: "earbuds-wingtip2", case_icon: Some("case-oval"), nc: NcType::None, eq_listening_mode: false, bass_max: 5, spatial: false, low_latency: true, in_ear: false, dual_conn: true, ring: true, ring_legacy: false },
    NothingModel { id: "B157", name_suffix: "Ear (Stick)", dual_battery: true, icon: "earbuds-stem2", case_icon: Some("case-oval-short"), nc: NcType::EarStick, eq_listening_mode: false, bass_max: 0, spatial: false, low_latency: true, in_ear: true, dual_conn: false, ring: true, ring_legacy: false },
    NothingModel { id: "B170", name_suffix: "Nothing Headphone (1)", dual_battery: false, icon: "headphone1", case_icon: None, nc: NcType::Std4, eq_listening_mode: true, bass_max: 5, spatial: true, low_latency: true, in_ear: true, dual_conn: true, ring: true, ring_legacy: false },
    NothingModel { id: "B186", name_suffix: "Nothing Headphone (a)", dual_battery: false, icon: "headphone1", case_icon: None, nc: NcType::Std4, eq_listening_mode: true, bass_max: 5, spatial: true, low_latency: true, in_ear: true, dual_conn: true, ring: true, ring_legacy: false },
    NothingModel { id: "B198", name_suffix: "Nothing Headphone (a)", dual_battery: false, icon: "headphone1", case_icon: None, nc: NcType::Std4, eq_listening_mode: true, bass_max: 5, spatial: true, low_latency: true, in_ear: true, dual_conn: true, ring: true, ring_legacy: false },
];

const EQ_LISTENING_PRESETS: &[(&str, u8)] = &[
    ("Dirac Opteo", 0x00),
    ("Rock", 0x01),
    ("Electronic", 0x02),
    ("Pop", 0x03),
    ("Enhance Vocals", 0x04),
    ("Classical", 0x05),
];

const EQ_STANDARD_PRESETS: &[(&str, u8)] = &[
    ("Balanced", 0x00),
    ("More Bass", 0x01),
    ("More Treble", 0x02),
    ("Voice", 0x03),
];

fn find_model_by_id(id: &str) -> Option<&'static NothingModel> {
    MODELS.iter().find(|m| m.id.eq_ignore_ascii_case(id))
}

fn find_model_by_name(name: &str) -> Option<&'static NothingModel> {
    MODELS.iter().find(|m| name.ends_with(m.name_suffix))
}

struct TxItem {
    ptype: u16,
    payload: Vec<u8>,
}

pub async fn run_nothing_device(
    dev: BluezDeviceInfo,
    profile_mgr: Arc<ProfileManager>,
    session_bus: Connection,
    manager: Arc<ManagerState>,
    mut stop_rx: tokio::sync::watch::Receiver<bool>,
) {
    let Some(sock) = profile_mgr
        .acquire_socket("nothingBuds", NOTHING_UUID, &dev.path)
        .await
    else {
        return;
    };

    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<ControlCmd>();

    let mut seq: u8 = 0;
    let mut tx_queue: VecDeque<TxItem> = VecDeque::new();
    let mut pending_seq: Option<u8> = None;
    let mut rx_buf: Vec<u8> = Vec::with_capacity(512);
    let mut model: Option<&'static NothingModel> = None;
    let mut config = DeviceConfig::default();
    let mut state = DeviceState::default();
    let mut expanded = ExpandedInfo::default();
    let mut handle: Option<DeviceHandle> = None;
    let mut codec_info: Option<AudioCodecInfo> = query_audio_codec(&dev.path).await;
    let mut toggle1_bytes: Vec<(u8, bool)> = Vec::new();
    let mut radio_bytes: Vec<u8> = Vec::new();

    tx_queue.push_back(TxItem { ptype: PROTOCOL_GET, payload: vec![] });
    tx_queue.push_back(TxItem { ptype: PROTOCOL_SET, payload: vec![] });
    tx_queue.push_back(TxItem { ptype: DEVICE_MODEL_GET, payload: vec![] });

    let mut read_buf = [0u8; 512];
    let fallback_sleep = sleep(Duration::from_secs(2));
    tokio::pin!(fallback_sleep);
    let mut fallback_armed = true;

    let tx_timeout = sleep(Duration::from_millis(100));
    tokio::pin!(tx_timeout);
    let mut tx_timer_armed = false;

    loop {
        if pending_seq.is_none() {
            if let Some(item) = tx_queue.pop_front() {
                seq = if seq >= 250 { 1 } else { seq + 1 };
                let mut pkt = Vec::with_capacity(HEADER_LEN + item.payload.len() + CRC_LEN);
                pkt.extend_from_slice(&HEADER_MAGIC);
                pkt.push((item.ptype & 0xFF) as u8);
                pkt.push((item.ptype >> 8) as u8);
                pkt.push(item.payload.len() as u8);
                pkt.push(0x00);
                pkt.push(seq);
                pkt.extend_from_slice(&item.payload);
                let crc = crc16_ansi(&pkt);
                pkt.push((crc & 0xFF) as u8);
                pkt.push((crc >> 8) as u8);

                if sock.write_all(&pkt).await.is_err() {
                    break;
                }
                pending_seq = Some(seq);
                tx_timeout.as_mut().reset(tokio::time::Instant::now() + Duration::from_millis(100));
                tx_timer_armed = true;
            }
        }

        tokio::select! {
            _ = stop_rx.changed() => {
                if *stop_rx.borrow() {
                    break;
                }
            }
            _ = &mut tx_timeout, if tx_timer_armed => {
                pending_seq = None;
                tx_timer_armed = false;
            }
            _ = &mut fallback_sleep, if fallback_armed => {
                fallback_armed = false;
                if model.is_none() {
                    if let Some(m) = find_model_by_name(&dev.name).or_else(|| find_model_by_name(&dev.alias)) {
                        model = Some(m);
                        init_model_session(
                            m,
                            &codec_info,
                            &mut config,
                            &mut state,
                            &mut expanded,
                            &mut toggle1_bytes,
                            &mut radio_bytes,
                            &mut tx_queue,
                        );
                    }
                }
            }
            Some(cmd) = cmd_rx.recv() => {
                match cmd {
                    ControlCmd::UiAction(action, value) => match action.as_str() {
                        "toggle1State" => {
                            let idx = (value - 1) as usize;
                            if let Some(&(byte, has_levels)) = toggle1_bytes.get(idx) {
                                state.toggle1_state = value;
                                state.options_box_visible = if has_levels { 1 } else { 0 };
                                let anc_byte = if has_levels && !radio_bytes.is_empty() {
                                    let r_idx = (state.box1_radio_button_state - 1).max(0) as usize;
                                    if r_idx < radio_bytes.len() {
                                        radio_bytes[r_idx]
                                    } else {
                                        let last = radio_bytes.len() - 1;
                                        state.box1_radio_button_state = (last + 1) as i32;
                                        radio_bytes[last]
                                    }
                                } else {
                                    byte
                                };
                                tx_queue.push_back(TxItem { ptype: ANC_SET, payload: vec![0x01, anc_byte, 0x00] });
                                if let Some(h) = &handle {
                                    h.emit_state(state.clone()).await;
                                }
                            }
                        }
                        "box1RadioButtonState" => {
                            let r_idx = (value - 1) as usize;
                            if let Some(&anc_byte) = radio_bytes.get(r_idx) {
                                state.box1_radio_button_state = value;
                                tx_queue.push_back(TxItem { ptype: ANC_SET, payload: vec![0x01, anc_byte, 0x00] });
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
                                    ci.active_label = if value == 1 {
                                        ci.best_a2dp_label.clone()
                                    } else {
                                        "Headset (mSBC)".into()
                                    };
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
                    ControlCmd::SetControl(key, value) => {
                        if let Some(m) = model {
                            match key.as_str() {
                                "eq-preset" => {
                                    let presets = if m.eq_listening_mode { EQ_LISTENING_PRESETS } else { EQ_STANDARD_PRESETS };
                                    if let Some(&(_, byte)) = presets.get(value.max(0) as usize) {
                                        let ptype = if m.eq_listening_mode { LISTENING_MODE_SET } else { EQ_SET };
                                        expanded.eq_preset = value;
                                        tx_queue.push_back(TxItem { ptype, payload: vec![byte, 0x00] });
                                    }
                                }
                                "bass-enable" => {
                                    expanded.bass_enabled = value != 0;
                                    let lvl = expanded.bass_level.clamp(1, m.bass_max.max(1)) as u8;
                                    tx_queue.push_back(TxItem { ptype: ENHANCED_BASS_SET, payload: vec![if expanded.bass_enabled { 0x01 } else { 0x00 }, lvl * 2] });
                                }
                                "bass-level" => {
                                    let lvl = value.clamp(1, m.bass_max.max(1));
                                    expanded.bass_level = lvl;
                                    tx_queue.push_back(TxItem { ptype: ENHANCED_BASS_SET, payload: vec![if expanded.bass_enabled { 0x01 } else { 0x00 }, (lvl as u8) * 2] });
                                }
                                "spatial" => {
                                    expanded.spatial_enabled = value != 0;
                                    tx_queue.push_back(TxItem { ptype: SPATIAL_AUDIO_SET, payload: vec![if expanded.spatial_enabled { 0x01 } else { 0x00 }] });
                                }
                                "low-latency" => {
                                    expanded.low_latency = value != 0;
                                    tx_queue.push_back(TxItem { ptype: LATENCY_SET, payload: vec![if expanded.low_latency { 0x01 } else { 0x02 }, 0x00] });
                                }
                                "in-ear" => {
                                    expanded.in_ear = value != 0;
                                    tx_queue.push_back(TxItem { ptype: IN_EAR_SET, payload: vec![0x01, 0x01, if expanded.in_ear { 0x01 } else { 0x00 }] });
                                }
                                "dual-conn" => {
                                    expanded.dual_conn = value != 0;
                                    tx_queue.push_back(TxItem { ptype: DUAL_CONNECTION_SET, payload: vec![if expanded.dual_conn { 0x01 } else { 0x00 }] });
                                }
                                "ring-left" => {
                                    expanded.ring_left = value != 0;
                                    let mut payload = Vec::new();
                                    if !m.ring_legacy {
                                        payload.push(if m.dual_battery { 0x02 } else { 0x06 });
                                    }
                                    payload.push(if expanded.ring_left { 0x01 } else { 0x00 });
                                    tx_queue.push_back(TxItem { ptype: RING_SET, payload });
                                }
                                "ring-right" => {
                                    expanded.ring_right = value != 0;
                                    let mut payload = Vec::new();
                                    if !m.ring_legacy {
                                        payload.push(0x03);
                                    }
                                    payload.push(if expanded.ring_right { 0x01 } else { 0x00 });
                                    tx_queue.push_back(TxItem { ptype: RING_SET, payload });
                                }
                                _ => {}
                            }
                            if let Some(h) = &handle {
                                h.emit_expanded(expanded.clone()).await;
                            }
                        }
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
                }
            }
            res = sock.read(&mut read_buf) => {
                let Ok(n) = res else { break; };
                if n == 0 {
                    break;
                }
                rx_buf.extend_from_slice(&read_buf[..n]);

                while let Some((ptype, resp_seq, payload)) = extract_packet(&mut rx_buf) {
                    if pending_seq == Some(resp_seq) {
                        pending_seq = None;
                        tx_timer_armed = false;
                    }

                    match ptype {
                        PROTOCOL_RET | DEVICE_MODEL_RET => {
                            if model.is_none() && payload.len() >= 2 {
                                let id_num = ((payload[1] as u16) << 8) | (payload[0] as u16);
                                let id_hex = format!("{id_num:X}");
                                if let Some(m) = find_model_by_id(&id_hex) {
                                    model = Some(m);
                                    fallback_armed = false;
                                    init_model_session(
                                        m,
                                        &codec_info,
                                        &mut config,
                                        &mut state,
                                        &mut expanded,
                                        &mut toggle1_bytes,
                                        &mut radio_bytes,
                                        &mut tx_queue,
                                    );
                                }
                            }
                        }
                        FIRMWARE_NTFY => {
                            if !payload.is_empty() {
                                expanded.firmware = String::from_utf8_lossy(&payload).trim_matches('\0').to_string();
                                if let Some(h) = &handle {
                                    h.emit_expanded(expanded.clone()).await;
                                }
                            }
                        }
                        SERIAL_RET => {
                            if payload.len() >= 2 {
                                let txt = String::from_utf8_lossy(&payload[1..]);
                                for line in txt.trim().lines() {
                                    let parts: Vec<&str> = line.split(',').collect();
                                    if parts.len() == 3 && parts[1] == "4" && !parts[2].is_empty() {
                                        expanded.serial = parts[2].to_string();
                                        if let Some(h) = &handle {
                                            h.emit_expanded(expanded.clone()).await;
                                        }
                                        break;
                                    }
                                }
                            }
                        }
                        BATTERY_PRIMARY_NTFY | BATTERY_SECONDARY_NTFY => {
                            if let Some(m) = model {
                                if parse_battery(&payload, m.dual_battery, &mut state) {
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
                            }
                        }
                        ANC_PRIMARY_NTFY | ANC_SECONDARY_NTFY => {
                            if payload.len() >= 2 {
                                update_anc_state(payload[1], &toggle1_bytes, &radio_bytes, &mut state);
                                if let Some(h) = &handle {
                                    h.emit_state(state.clone()).await;
                                }
                            }
                        }
                        EQ_NTFY | LISTENING_MODE_NTFY => {
                            if let Some(m) = model {
                                if !payload.is_empty() {
                                    let presets = if m.eq_listening_mode { EQ_LISTENING_PRESETS } else { EQ_STANDARD_PRESETS };
                                    if let Some(pos) = presets.iter().position(|&(_, b)| b == payload[0]) {
                                        expanded.eq_preset = pos as i32;
                                        if let Some(h) = &handle {
                                            h.emit_expanded(expanded.clone()).await;
                                        }
                                    }
                                }
                            }
                        }
                        ENHANCED_BASS_RET | ENHANCED_BASS_NTFY => {
                            if payload.len() >= 2 {
                                expanded.bass_enabled = payload[0] == 0x01;
                                expanded.bass_level = (payload[1] / 2) as i32;
                                if let Some(h) = &handle {
                                    h.emit_expanded(expanded.clone()).await;
                                }
                            }
                        }
                        SPATIAL_AUDIO_NTFY => {
                            if !payload.is_empty() {
                                expanded.spatial_enabled = payload[0] == 0x01;
                                if let Some(h) = &handle {
                                    h.emit_expanded(expanded.clone()).await;
                                }
                            }
                        }
                        LATENCY_RET | LATENCY_NTFY => {
                            if !payload.is_empty() {
                                expanded.low_latency = payload[0] == 0x01;
                                if let Some(h) = &handle {
                                    h.emit_expanded(expanded.clone()).await;
                                }
                            }
                        }
                        IN_EAR_NTFY => {
                            if payload.len() >= 3 {
                                expanded.in_ear = payload[2] == 0x01;
                                if let Some(h) = &handle {
                                    h.emit_expanded(expanded.clone()).await;
                                }
                            }
                        }
                        DUAL_CONNECTION_RET | DUAL_CONNECTION_NTFY => {
                            if !payload.is_empty() {
                                expanded.dual_conn = payload[0] == 0x01;
                                if let Some(h) = &handle {
                                    h.emit_expanded(expanded.clone()).await;
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    if let Some(h) = handle {
        h.unpublish().await;
    }
    profile_mgr.disconnect_profile(&dev.path, NOTHING_UUID).await;
}

fn extract_packet(buf: &mut Vec<u8>) -> Option<(u16, u8, Vec<u8>)> {
    let mut i = 0;
    while i < buf.len() {
        if buf[i] != HEADER_MAGIC[0] {
            i += 1;
            continue;
        }
        if buf.len() - i < HEADER_LEN {
            if i > 0 {
                buf.drain(0..i);
            }
            return None;
        }
        let control = (buf[i + 1] as u16) | ((buf[i + 2] as u16) << 8);
        let has_crc = (control & 0x20) != 0;
        let payload_len = ((buf[i + 5] as usize) | ((buf[i + 6] as usize) << 8)) & 0xFFFF;
        let total_len = HEADER_LEN + payload_len + if has_crc { CRC_LEN } else { 0 };
        if i + total_len > buf.len() {
            if i > 0 {
                buf.drain(0..i);
            }
            return None;
        }
        let ptype = (buf[i + 3] as u16) | ((buf[i + 4] as u16) << 8);
        let plen = buf[i + 5] as usize;
        let seq = buf[i + 7];
        let payload_end = (i + HEADER_LEN + plen).min(i + total_len);
        let payload = buf[i + HEADER_LEN..payload_end].to_vec();
        buf.drain(0..i + total_len);
        return Some((ptype, seq, payload));
    }
    if buf.len() > 1500 {
        buf.clear();
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn init_model_session(
    m: &NothingModel,
    codec_info: &Option<AudioCodecInfo>,
    config: &mut DeviceConfig,
    state: &mut DeviceState,
    expanded: &mut ExpandedInfo,
    toggle1_bytes: &mut Vec<(u8, bool)>,
    radio_bytes: &mut Vec<u8>,
    tx_queue: &mut VecDeque<TxItem>,
) {
    config.common_icon = m.icon.into();
    config.album_art_icon = m.icon.into();
    config.battery1_show_on_disconnect = true;
    config.show_settings_button = true;

    if m.dual_battery {
        config.battery1_icon = Some(format!("{}-left", m.icon));
        config.battery2_icon = Some(format!("{}-right", m.icon));
        config.battery2_show_on_disconnect = true;
        config.battery3_icon = m.case_icon.map(str::to_string);
    } else {
        config.battery1_icon = Some(m.icon.into());
    }

    expanded.model = m.name_suffix.into();
    expanded.supports_eq = true;
    expanded.eq_presets = if m.eq_listening_mode {
        EQ_LISTENING_PRESETS.iter().map(|(n, _)| (*n).into()).collect()
    } else {
        EQ_STANDARD_PRESETS.iter().map(|(n, _)| (*n).into()).collect()
    };
    expanded.supports_bass = m.bass_max > 0;
    expanded.bass_max = m.bass_max;
    expanded.supports_spatial = m.spatial;
    expanded.supports_low_latency = m.low_latency;
    expanded.supports_in_ear = m.in_ear;
    expanded.supports_dual_conn = m.dual_conn;
    expanded.supports_ring = m.ring;

    toggle1_bytes.clear();
    radio_bytes.clear();
    config.options_box1.clear();
    config.box1_radio_button.clear();

    match m.nc {
        NcType::None => state.toggle1_visible = false,
        NcType::EarStick => {
            config.toggle1_title = "Noise Control".into();
            config.toggle1_button1_icon = Some("bbm-anc-off-symbolic".into());
            config.toggle1_button1_name = "Off".into();
            config.toggle1_button2_icon = Some("bbm-anc-on-symbolic".into());
            config.toggle1_button2_name = "Noise Cancellation".into();
            toggle1_bytes.push((0x01, false));
            toggle1_bytes.push((0x04, false));
            state.toggle1_visible = true;
        }
        NcType::Simple4 => {
            config.toggle1_title = "Noise Control".into();
            config.toggle1_button1_icon = Some("bbm-anc-off-symbolic".into());
            config.toggle1_button1_name = "Off".into();
            config.toggle1_button2_icon = Some("bbm-transperancy-symbolic".into());
            config.toggle1_button2_name = "Transparency".into();
            config.toggle1_button3_icon = Some("bbm-anc-on-symbolic".into());
            config.toggle1_button3_name = "Noise Cancellation".into();
            toggle1_bytes.push((0x05, false));
            toggle1_bytes.push((0x07, false));
            toggle1_bytes.push((0x04, false));
            state.toggle1_visible = true;
        }
        NcType::Ear1 | NcType::Std3 | NcType::Std4 => {
            config.toggle1_title = "Noise Control".into();
            config.toggle1_button1_icon = Some("bbm-anc-off-symbolic".into());
            config.toggle1_button1_name = "Off".into();
            config.toggle1_button2_icon = Some("bbm-transperancy-symbolic".into());
            config.toggle1_button2_name = "Transparency".into();
            config.toggle1_button3_icon = Some("bbm-anc-on-symbolic".into());
            config.toggle1_button3_name = "Noise Cancellation".into();
            toggle1_bytes.push((0x05, false));
            toggle1_bytes.push((0x07, false));
            toggle1_bytes.push((0x01, true));

            config.options_box1.push("radio-button".into());
            config.box1_radio_title = "Noise Cancellation Level".into();
            match m.nc {
                NcType::Ear1 => {
                    config.box1_radio_button = vec!["Low".into(), "High".into()];
                    radio_bytes.extend_from_slice(&[0x03, 0x01]);
                }
                NcType::Std3 => {
                    config.box1_radio_button = vec!["Low".into(), "Mid".into(), "High".into()];
                    radio_bytes.extend_from_slice(&[0x03, 0x02, 0x01]);
                }
                _ => {
                    config.box1_radio_button =
                        vec!["Low".into(), "Mid".into(), "High".into(), "Adaptive".into()];
                    radio_bytes.extend_from_slice(&[0x03, 0x02, 0x01, 0x04]);
                }
            }
            state.toggle1_visible = true;
        }
    }

    if let Some(ci) = codec_info {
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

    tx_queue.push_back(TxItem { ptype: BATTERY_GET, payload: vec![] });
    tx_queue.push_back(TxItem { ptype: FIRMWARE_GET, payload: vec![] });
    tx_queue.push_back(TxItem { ptype: SERIAL_GET, payload: vec![] });
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as u32).unwrap_or(0);
    tx_queue.push_back(TxItem { ptype: UTC_TIME_SET, payload: secs.to_be_bytes().to_vec() });
    tx_queue.push_back(TxItem { ptype: if m.eq_listening_mode { LISTENING_MODE_GET } else { EQ_GET }, payload: vec![] });
    if m.bass_max > 0 {
        tx_queue.push_back(TxItem { ptype: ENHANCED_BASS_GET, payload: vec![] });
    }
    if m.spatial {
        tx_queue.push_back(TxItem { ptype: SPATIAL_AUDIO_GET, payload: vec![] });
    }
    if m.low_latency {
        tx_queue.push_back(TxItem { ptype: LATENCY_GET, payload: vec![] });
    }
    if m.in_ear {
        tx_queue.push_back(TxItem { ptype: IN_EAR_GET, payload: vec![] });
    }
    if m.dual_conn {
        tx_queue.push_back(TxItem { ptype: DUAL_CONNECTION_GET, payload: vec![] });
    }
    if !matches!(m.nc, NcType::None) {
        tx_queue.push_back(TxItem { ptype: ANC_CONFIGURATION_GET, payload: vec![] });
        tx_queue.push_back(TxItem { ptype: ANC_GET, payload: vec![] });
    }
}

fn parse_battery(payload: &[u8], dual: bool, state: &mut DeviceState) -> bool {
    if payload.is_empty() {
        return false;
    }
    let count = payload[0] as usize;
    let mut left = (0i32, "disconnected".to_string());
    let mut right = (0i32, "disconnected".to_string());
    let mut case_bat = (0i32, "disconnected".to_string());
    let mut single: Option<(i32, String)> = None;

    for i in 0..count {
        let idx = 1 + i * 2;
        if idx + 1 >= payload.len() {
            break;
        }
        let dev_id = payload[idx];
        let val = payload[idx + 1];
        let level = (val & 0x7F) as i32;
        let status = if (val & 0x80) != 0 { "charging".to_string() } else { "discharging".to_string() };
        match dev_id {
            0x02 => left = (level, status),
            0x03 => right = (level, status),
            0x04 => case_bat = (level, status),
            0x06 => single = Some((level, status)),
            _ => {}
        }
    }

    if let Some((lvl, st)) = single {
        state.battery1_level = lvl;
        state.battery1_status = st;
        state.computed_battery_level = lvl;
    } else if dual {
        state.battery1_level = left.0;
        state.battery1_status = left.1;
        state.battery2_level = right.0;
        state.battery2_status = right.1;
        state.battery3_level = case_bat.0;
        state.battery3_status = case_bat.1;
        state.computed_battery_level = compute_dual_battery(
            state.battery1_level,
            &state.battery1_status,
            state.battery2_level,
            &state.battery2_status,
        );
    }
    true
}

fn update_anc_state(
    mode_byte: u8,
    toggle1_bytes: &[(u8, bool)],
    radio_bytes: &[u8],
    state: &mut DeviceState,
) {
    if let Some(r_idx) = radio_bytes.iter().position(|&b| b == mode_byte) {
        if let Some(t_idx) = toggle1_bytes.iter().position(|&(_, has_lvl)| has_lvl) {
            state.toggle1_state = (t_idx + 1) as i32;
            state.box1_radio_button_state = (r_idx + 1) as i32;
            state.options_box_visible = 1;
            return;
        }
    }
    if let Some(t_idx) = toggle1_bytes.iter().position(|&(b, has_lvl)| !has_lvl && b == mode_byte) {
        state.toggle1_state = (t_idx + 1) as i32;
        state.options_box_visible = 0;
    }
}
