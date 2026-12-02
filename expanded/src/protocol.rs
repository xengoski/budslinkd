use serde::Serialize;
use tokio::process::Command;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceConfig {
    pub common_icon: String,
    pub album_art_icon: String,
    pub battery1_icon: Option<String>,
    pub battery2_icon: Option<String>,
    pub battery3_icon: Option<String>,
    pub battery1_show_on_disconnect: bool,
    pub battery2_show_on_disconnect: bool,
    pub battery3_show_on_disconnect: bool,

    pub toggle1_title: String,
    pub toggle1_button1_icon: Option<String>,
    pub toggle1_button1_name: String,
    pub toggle1_button2_icon: Option<String>,
    pub toggle1_button2_name: String,
    pub toggle1_button3_icon: Option<String>,
    pub toggle1_button3_name: String,
    pub toggle1_button4_icon: Option<String>,
    pub toggle1_button4_name: String,

    pub options_box1: Vec<String>,
    pub options_box2: Vec<String>,
    pub options_box3: Vec<String>,
    pub options_box4: Vec<String>,
    pub box1_slider_title: String,
    pub box2_slider_title: String,
    pub box3_slider_title: String,
    pub box4_slider_title: String,
    pub box1_check_button: Vec<String>,
    pub box2_check_button: Vec<String>,
    pub box3_check_button: Vec<String>,
    pub box4_check_button: Vec<String>,
    pub box1_radio_button: Vec<String>,
    pub box1_radio_title: String,
    pub box2_radio_button: Vec<String>,
    pub box2_radio_title: String,
    pub box3_radio_button: Vec<String>,
    pub box3_radio_title: String,
    pub box4_radio_button: Vec<String>,
    pub box4_radio_title: String,

    pub toggle2_title: String,
    pub toggle2_button1_icon: Option<String>,
    pub toggle2_button1_name: String,
    pub toggle2_button2_icon: Option<String>,
    pub toggle2_button2_name: String,
    pub toggle2_button3_icon: Option<String>,
    pub toggle2_button3_name: String,
    pub toggle2_button4_icon: Option<String>,
    pub toggle2_button4_name: String,

    pub label_width: i32,
    pub label_indicator_enabled: i32,

    pub panel_button_label_fixed: bool,
    pub show_settings_button: bool,
}

impl Default for DeviceConfig {
    fn default() -> Self {
        Self {
            common_icon: String::new(),
            album_art_icon: String::new(),
            battery1_icon: None,
            battery2_icon: None,
            battery3_icon: None,
            battery1_show_on_disconnect: false,
            battery2_show_on_disconnect: false,
            battery3_show_on_disconnect: false,
            toggle1_title: String::new(),
            toggle1_button1_icon: None,
            toggle1_button1_name: String::new(),
            toggle1_button2_icon: None,
            toggle1_button2_name: String::new(),
            toggle1_button3_icon: None,
            toggle1_button3_name: String::new(),
            toggle1_button4_icon: None,
            toggle1_button4_name: String::new(),
            options_box1: Vec::new(),
            options_box2: Vec::new(),
            options_box3: Vec::new(),
            options_box4: Vec::new(),
            box1_slider_title: String::new(),
            box2_slider_title: String::new(),
            box3_slider_title: String::new(),
            box4_slider_title: String::new(),
            box1_check_button: Vec::new(),
            box2_check_button: Vec::new(),
            box3_check_button: Vec::new(),
            box4_check_button: Vec::new(),
            box1_radio_button: Vec::new(),
            box1_radio_title: String::new(),
            box2_radio_button: Vec::new(),
            box2_radio_title: String::new(),
            box3_radio_button: Vec::new(),
            box3_radio_title: String::new(),
            box4_radio_button: Vec::new(),
            box4_radio_title: String::new(),
            toggle2_title: String::new(),
            toggle2_button1_icon: None,
            toggle2_button1_name: String::new(),
            toggle2_button2_icon: None,
            toggle2_button2_name: String::new(),
            toggle2_button3_icon: None,
            toggle2_button3_name: String::new(),
            toggle2_button4_icon: None,
            toggle2_button4_name: String::new(),
            label_width: 4,
            label_indicator_enabled: 0,
            panel_button_label_fixed: true,
            show_settings_button: false,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceState {
    pub computed_battery_level: i32,
    pub battery1_level: i32,
    pub battery2_level: i32,
    pub battery3_level: i32,
    pub battery1_status: String,
    pub battery2_status: String,
    pub battery3_status: String,

    pub toggle1_state: i32,
    pub toggle1_visible: bool,

    pub options_box_visible: i32,
    pub box1_slider_value: i32,
    pub box2_slider_value: i32,
    pub box3_slider_value: i32,
    pub box4_slider_value: i32,
    pub box1_check_button1_state: i32,
    pub box1_check_button2_state: i32,
    pub box2_check_button1_state: i32,
    pub box2_check_button2_state: i32,
    pub box3_check_button1_state: i32,
    pub box3_check_button2_state: i32,
    pub box4_check_button1_state: i32,
    pub box4_check_button2_state: i32,
    pub box1_radio_button_state: i32,
    pub box2_radio_button_state: i32,
    pub box3_radio_button_state: i32,
    pub box4_radio_button_state: i32,

    pub label_indicator1: String,
    pub label_indicator2: String,
    pub label_indicator3: String,

    pub toggle2_state: i32,
    pub toggle2_visible: bool,
}

impl Default for DeviceState {
    fn default() -> Self {
        Self {
            computed_battery_level: 0,
            battery1_level: 0,
            battery2_level: 0,
            battery3_level: 0,
            battery1_status: "not-reported".into(),
            battery2_status: "not-reported".into(),
            battery3_status: "not-reported".into(),
            toggle1_state: 0,
            toggle1_visible: false,
            options_box_visible: 0,
            box1_slider_value: 0,
            box2_slider_value: 0,
            box3_slider_value: 0,
            box4_slider_value: 0,
            box1_check_button1_state: 0,
            box1_check_button2_state: 0,
            box2_check_button1_state: 0,
            box2_check_button2_state: 0,
            box3_check_button1_state: 0,
            box3_check_button2_state: 0,
            box4_check_button1_state: 0,
            box4_check_button2_state: 0,
            box1_radio_button_state: 0,
            box2_radio_button_state: 0,
            box3_radio_button_state: 0,
            box4_radio_button_state: 0,
            label_indicator1: String::new(),
            label_indicator2: String::new(),
            label_indicator3: String::new(),
            toggle2_state: 0,
            toggle2_visible: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DualConnDevice {
    pub mac: String,
    pub name: String,
    pub connected: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GestureActionOption {
    pub id: u8,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GestureSlot {
    pub group: String,
    pub title: String,
    pub device: u8,
    pub button_id: u8,
    pub gtype: u8,
    pub action: u8,
    pub actions: Vec<GestureActionOption>,
    pub has_nc_cycle: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ExpandedInfo {
    pub path: String,
    pub alias: String,
    pub mac: String,
    pub icon: String,
    pub case_icon: String,
    pub dual_battery: bool,
    pub battery1: i32,
    pub battery1_status: String,
    pub battery2: i32,
    pub battery2_status: String,
    pub battery3: i32,
    pub battery3_status: String,
    pub model: String,
    pub firmware: String,
    pub serial: String,
    pub supports_eq: bool,
    pub eq_presets: Vec<String>,
    pub eq_preset: i32,
    pub supports_custom_eq: bool,
    pub custom_eq: [f32; 3],
    pub supports_bass: bool,
    pub bass_enabled: bool,
    pub bass_level: i32,
    pub bass_max: i32,
    pub supports_spatial: bool,
    pub spatial_enabled: bool,
    pub supports_low_latency: bool,
    pub low_latency: bool,
    pub supports_in_ear: bool,
    pub in_ear: bool,
    pub supports_fit_test: bool,
    pub fit_test_state: String,
    pub fit_test_result: [i32; 2],
    pub supports_dual_conn: bool,
    pub dual_conn: bool,
    pub dual_devices: Vec<DualConnDevice>,
    pub supports_ring: bool,
    pub dual_ring: bool,
    pub ring_left: bool,
    pub ring_right: bool,
    pub supports_gestures: bool,
    pub gestures: Vec<GestureSlot>,
    pub audio_codecs: Vec<String>,
    pub active_codec: String,
}

pub fn compute_dual_battery(b1: i32, s1: &str, b2: i32, s2: &str) -> i32 {
    let inv1 = b1 <= 0;
    let inv2 = b2 <= 0;
    let c1 = s1 == "charging";
    let c2 = s2 == "charging";

    if c1 && !inv1 && inv2 {
        return b1;
    }
    if c2 && !inv2 && inv1 {
        return b2;
    }
    if c1 && !c2 {
        return if inv2 { 0 } else { b2 };
    }
    if c2 && !c1 {
        return if inv1 { 0 } else { b1 };
    }
    if inv1 && inv2 {
        return 0;
    }
    if inv1 {
        return b2;
    }
    if inv2 {
        return b1;
    }
    b1.min(b2)
}

#[derive(Debug, Clone)]
pub struct AudioCodecInfo {
    pub best_a2dp_profile: String,
    pub best_a2dp_label: String,
    pub hfp_profile: String,
    pub active_is_a2dp: bool,
    pub active_label: String,
    pub available_profiles: Vec<(String, String)>,
}

pub fn mac_from_bluez_path(path: &str) -> String {
    if let Some(idx) = path.find("dev_") {
        path[idx + 4..].replace('_', ":")
    } else {
        String::new()
    }
}

pub fn card_name_from_bluez_path(path: &str) -> String {
    if let Some(idx) = path.find("dev_") {
        format!("bluez_card.{}", &path[idx + 4..])
    } else {
        String::new()
    }
}

pub async fn query_audio_codec(bluez_path: &str) -> Option<AudioCodecInfo> {
    let card = card_name_from_bluez_path(bluez_path);
    if card.is_empty() {
        return None;
    }

    let out = Command::new("pactl")
        .args(["-f", "json", "list", "cards"])
        .output()
        .await
        .ok()?;

    if !out.status.success() {
        return None;
    }

    let cards: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let arr = cards.as_array()?;
    let card_obj = arr
        .iter()
        .find(|c| c.get("name").and_then(|v| v.as_str()) == Some(card.as_str()))?;

    let profiles = card_obj.get("profiles")?.as_object()?;
    let active_profile = card_obj
        .get("active_profile")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    let preferred_a2dp = [
        ("a2dp-sink-ldac", "LDAC"),
        ("a2dp-sink-aptx_hd", "aptX HD"),
        ("a2dp-sink-aptx", "aptX"),
        ("a2dp-sink", "AAC"),
        ("a2dp-sink-sbc_xq", "SBC-XQ"),
        ("a2dp-sink-sbc", "SBC"),
    ];

    let mut available_profiles = Vec::new();
    let mut best_a2dp = None;
    let mut active_label = String::new();

    for (prof, label) in preferred_a2dp {
        if let Some(info) = profiles.get(prof) {
            let avail = info.get("available").and_then(|v| v.as_bool()).unwrap_or(true);
            if avail {
                available_profiles.push((prof.to_string(), label.to_string()));
                if best_a2dp.is_none() {
                    best_a2dp = Some((prof.to_string(), label.to_string()));
                }
                if active_profile == prof {
                    active_label = label.to_string();
                }
            }
        }
    }

    let (best_a2dp_profile, best_a2dp_label) = best_a2dp?;

    let hfp_profile = if profiles.contains_key("headset-head-unit") {
        available_profiles.push(("headset-head-unit".into(), "Headset (mSBC)".into()));
        if active_profile == "headset-head-unit" {
            active_label = "Headset (mSBC)".into();
        }
        "headset-head-unit".to_string()
    } else if profiles.contains_key("headset-head-unit-cvsd") {
        available_profiles.push(("headset-head-unit-cvsd".into(), "Headset (CVSD)".into()));
        if active_profile == "headset-head-unit-cvsd" {
            active_label = "Headset (CVSD)".into();
        }
        "headset-head-unit-cvsd".to_string()
    } else {
        return None;
    };

    let active_is_a2dp = active_profile.starts_with("a2dp-sink");
    if active_label.is_empty() {
        active_label = active_profile.to_string();
    }

    Some(AudioCodecInfo {
        best_a2dp_profile,
        best_a2dp_label,
        hfp_profile,
        active_is_a2dp,
        active_label,
        available_profiles,
    })
}

pub async fn set_audio_profile(bluez_path: &str, profile: &str) -> bool {
    let card = card_name_from_bluez_path(bluez_path);
    if card.is_empty() {
        return false;
    }
    Command::new("pactl")
        .args(["set-card-profile", &card, profile])
        .status()
        .await
        .map(|s| s.success())
        .unwrap_or(false)
}
