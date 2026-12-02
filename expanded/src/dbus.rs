use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::{mpsc, Mutex, RwLock};
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{ObjectPath, OwnedObjectPath};
use zbus::{interface, Connection};

use crate::protocol::{DeviceConfig, DeviceState, ExpandedInfo};

pub const BUS_NAME: &str = "io.github.maniacx.BudsLink";
pub const MANAGER_PATH: &str = "/io/github/maniacx/BudsLink";
pub const DEVICE_PATH_PREFIX: &str = "/io/github/maniacx/BudsLink/Devices/";
pub const SERVICE_VERSION: &str = "0.0.1";
const HEARTBEAT_TIMEOUT: Duration = Duration::from_secs(135);

#[derive(Debug, Clone)]
pub enum ControlCmd {
    UiAction(String, i32),
    SetControl(String, i32),
    SetCodec(String),
    SetCustomEq([f64; 3]),
    SetDualDevice(String, bool),
    SetGesture(u8, u8, u8, u8),
}

pub type ControlSender = mpsc::UnboundedSender<ControlCmd>;

pub struct DeviceSnapshot {
    pub alias: String,
    pub config: DeviceConfig,
    pub state: DeviceState,
    pub expanded: ExpandedInfo,
    pub cmd_tx: ControlSender,
}

pub struct DeviceDbus {
    snapshot: Arc<RwLock<DeviceSnapshot>>,
}

impl DeviceDbus {
    pub fn new(snapshot: Arc<RwLock<DeviceSnapshot>>) -> Self {
        Self { snapshot }
    }
}

#[interface(name = "io.github.maniacx.BudsLink.Device")]
impl DeviceDbus {
    #[zbus(property)]
    async fn alias(&self) -> String {
        self.snapshot.read().await.alias.clone()
    }

    #[zbus(property)]
    async fn config(&self) -> String {
        let snap = self.snapshot.read().await;
        serde_json::to_string(&snap.config).unwrap_or_else(|_| "{}".into())
    }

    #[zbus(property)]
    async fn state(&self) -> String {
        let snap = self.snapshot.read().await;
        serde_json::to_string(&snap.state).unwrap_or_else(|_| "{}".into())
    }

    async fn ui_action(&self, action_name: &str, value: i32) {
        if action_name == "settingsButtonClicked" {
            let path = self.snapshot.read().await.expanded.path.clone();
            spawn_prefs_ui(&path);
            return;
        }
        let snap = self.snapshot.read().await;
        let _ = snap
            .cmd_tx
            .send(ControlCmd::UiAction(action_name.to_string(), value));
    }
}

fn spawn_prefs_ui(dbus_path: &str) {
    let path_arg = dbus_path.to_string();
    tokio::spawn(async move {
        let exe = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("budslinkd-prefs")));
        let cmd_name = exe
            .filter(|p| p.exists())
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "budslinkd-prefs".to_string());

        if let Ok(mut child) = tokio::process::Command::new(cmd_name)
            .arg(&path_arg)
            .spawn()
        {
            let _ = child.wait().await;
        }
    });
}

pub struct DeviceHandle {
    pub dbus_path: String,
    pub snapshot: Arc<RwLock<DeviceSnapshot>>,
    session_bus: Connection,
    manager: Arc<ManagerState>,
}

impl DeviceHandle {
    pub async fn publish(
        session_bus: &Connection,
        manager: &Arc<ManagerState>,
        bluez_path: &str,
        alias: String,
        config: DeviceConfig,
        state: DeviceState,
        expanded: ExpandedInfo,
        cmd_tx: ControlSender,
    ) -> zbus::Result<Self> {
        let suffix = bluez_path
            .strip_prefix("/org/bluez/")
            .unwrap_or(bluez_path.trim_start_matches('/'));
        let dbus_path = format!("{DEVICE_PATH_PREFIX}{suffix}");

        let mut snap = DeviceSnapshot {
            alias,
            config,
            state,
            expanded,
            cmd_tx,
        };
        sync_header_fields(&dbus_path, &mut snap);
        let snapshot = Arc::new(RwLock::new(snap));

        let iface = DeviceDbus::new(snapshot.clone());
        session_bus.object_server().at(dbus_path.as_str(), iface).await?;

        {
            let mut devs = manager.devices.lock().await;
            if !devs.contains(&dbus_path) {
                devs.push(dbus_path.clone());
            }
            manager.snapshots.lock().await.insert(dbus_path.clone(), snapshot.clone());
        }

        if let Ok(emitter) = SignalEmitter::new(session_bus, MANAGER_PATH) {
            if let Ok(op) = ObjectPath::try_from(dbus_path.as_str()) {
                let _ = DeviceManagerDbus::device_added(&emitter, op).await;
            }
        }

        Ok(Self {
            dbus_path,
            snapshot,
            session_bus: session_bus.clone(),
            manager: manager.clone(),
        })
    }

    pub async fn emit_config(&self, config: DeviceConfig) {
        {
            let mut snap = self.snapshot.write().await;
            snap.config = config;
            sync_header_fields(&self.dbus_path, &mut snap);
        }
        if let Ok(iface_ref) = self
            .session_bus
            .object_server()
            .interface::<_, DeviceDbus>(self.dbus_path.as_str())
            .await
        {
            let _ = iface_ref
                .get()
                .await
                .config_changed(iface_ref.signal_emitter())
                .await;
        }
    }

    pub async fn emit_state(&self, state: DeviceState) {
        {
            let mut snap = self.snapshot.write().await;
            snap.state = state;
            sync_header_fields(&self.dbus_path, &mut snap);
        }
        if let Ok(iface_ref) = self
            .session_bus
            .object_server()
            .interface::<_, DeviceDbus>(self.dbus_path.as_str())
            .await
        {
            let _ = iface_ref
                .get()
                .await
                .state_changed(iface_ref.signal_emitter())
                .await;
        }
        if let Ok(emitter) = SignalEmitter::new(&self.session_bus, MANAGER_PATH) {
            let _ = ExpandedDbus::expanded_changed(&emitter, &self.dbus_path).await;
        }
    }

    pub async fn emit_expanded(&self, mut expanded: ExpandedInfo) {
        {
            let mut snap = self.snapshot.write().await;
            expanded.path = self.dbus_path.clone();
            expanded.alias = snap.alias.clone();
            snap.expanded = expanded;
            sync_header_fields(&self.dbus_path, &mut snap);
        }
        if let Ok(emitter) = SignalEmitter::new(&self.session_bus, MANAGER_PATH) {
            let _ = ExpandedDbus::expanded_changed(&emitter, &self.dbus_path).await;
        }
    }

    pub async fn unpublish(self) {
        {
            let mut devs = self.manager.devices.lock().await;
            devs.retain(|p| p != &self.dbus_path);
            self.manager.snapshots.lock().await.remove(&self.dbus_path);
        }
        let _ = self
            .session_bus
            .object_server()
            .remove::<DeviceDbus, _>(self.dbus_path.as_str())
            .await;

        if let Ok(emitter) = SignalEmitter::new(&self.session_bus, MANAGER_PATH) {
            if let Ok(op) = ObjectPath::try_from(self.dbus_path.as_str()) {
                let _ = DeviceManagerDbus::device_removed(&emitter, op).await;
            }
        }
    }
}

pub struct ManagerState {
    pub devices: Mutex<Vec<String>>,
    pub snapshots: Mutex<HashMap<String, Arc<RwLock<DeviceSnapshot>>>>,
    pub holders: Mutex<HashMap<String, Instant>>,
    pub shutdown_notify: tokio::sync::Notify,
}

impl ManagerState {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            devices: Mutex::new(Vec::new()),
            snapshots: Mutex::new(HashMap::new()),
            holders: Mutex::new(HashMap::new()),
            shutdown_notify: tokio::sync::Notify::new(),
        })
    }

    pub async fn prune_expired_holders(&self) -> bool {
        let now = Instant::now();
        let mut holders = self.holders.lock().await;
        if holders.is_empty() {
            return false;
        }
        holders.retain(|_, deadline| *deadline > now);
        holders.is_empty()
    }
}

pub struct DeviceManagerDbus {
    state: Arc<ManagerState>,
}

impl DeviceManagerDbus {
    pub fn new(state: Arc<ManagerState>) -> Self {
        Self { state }
    }
}

#[interface(name = "io.github.maniacx.BudsLink.DeviceManager")]
impl DeviceManagerDbus {
    async fn hold_service(&self, client_id: &str) {
        if client_id.is_empty() {
            return;
        }
        let mut holders = self.state.holders.lock().await;
        holders.insert(client_id.to_string(), Instant::now() + HEARTBEAT_TIMEOUT);
    }

    async fn release_service(&self, client_id: &str) {
        if client_id.is_empty() {
            return;
        }
        let mut holders = self.state.holders.lock().await;
        holders.remove(client_id);
        if holders.is_empty() {
            self.state.shutdown_notify.notify_one();
        }
    }

    async fn service_version(&self) -> &'static str {
        SERVICE_VERSION
    }

    async fn list_devices(&self) -> Vec<OwnedObjectPath> {
        let devs = self.state.devices.lock().await;
        devs.iter()
            .filter_map(|p| ObjectPath::try_from(p.as_str()).ok().map(OwnedObjectPath::from))
            .collect()
    }

    #[zbus(signal)]
    async fn device_added(emitter: &SignalEmitter<'_>, device_path: ObjectPath<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn device_removed(emitter: &SignalEmitter<'_>, device_path: ObjectPath<'_>) -> zbus::Result<()>;
}

pub struct ExpandedDbus {
    state: Arc<ManagerState>,
}

impl ExpandedDbus {
    pub fn new(state: Arc<ManagerState>) -> Self {
        Self { state }
    }
}

#[interface(name = "io.github.maniacx.BudsLink.Expanded")]
impl ExpandedDbus {
    async fn get_expanded_info(&self, device_path: &str) -> String {
        let snaps = self.state.snapshots.lock().await;
        if let Some(snap) = snaps.get(device_path) {
            let s = snap.read().await;
            serde_json::to_string(&s.expanded).unwrap_or_else(|_| "{}".into())
        } else {
            "{}".into()
        }
    }

    async fn set_control(&self, device_path: &str, key: &str, value: i32) {
        let snaps = self.state.snapshots.lock().await;
        if let Some(snap) = snaps.get(device_path) {
            let s = snap.read().await;
            let _ = s.cmd_tx.send(ControlCmd::SetControl(key.to_string(), value));
        }
    }

    async fn set_codec(&self, device_path: &str, codec_label: &str) {
        let snaps = self.state.snapshots.lock().await;
        if let Some(snap) = snaps.get(device_path) {
            let s = snap.read().await;
            let _ = s.cmd_tx.send(ControlCmd::SetCodec(codec_label.to_string()));
        }
    }

    async fn set_custom_eq(&self, device_path: &str, bass: f64, mid: f64, treble: f64) {
        let snaps = self.state.snapshots.lock().await;
        if let Some(snap) = snaps.get(device_path) {
            let s = snap.read().await;
            let _ = s.cmd_tx.send(ControlCmd::SetCustomEq([bass, mid, treble]));
        }
    }

    async fn set_dual_device(&self, device_path: &str, mac: &str, connect: bool) {
        let snaps = self.state.snapshots.lock().await;
        if let Some(snap) = snaps.get(device_path) {
            let s = snap.read().await;
            let _ = s
                .cmd_tx
                .send(ControlCmd::SetDualDevice(mac.to_string(), connect));
        }
    }

    async fn set_gesture(
        &self,
        device_path: &str,
        device: u8,
        button_id: u8,
        gtype: u8,
        action: u8,
    ) {
        let snaps = self.state.snapshots.lock().await;
        if let Some(snap) = snaps.get(device_path) {
            let s = snap.read().await;
            let _ = s
                .cmd_tx
                .send(ControlCmd::SetGesture(device, button_id, gtype, action));
        }
    }

    #[zbus(signal)]
    async fn expanded_changed(emitter: &SignalEmitter<'_>, device_path: &str) -> zbus::Result<()>;
}

fn sync_header_fields(dbus_path: &str, snap: &mut DeviceSnapshot) {
    snap.expanded.path = dbus_path.to_string();
    snap.expanded.alias = snap.alias.clone();
    snap.expanded.mac = crate::protocol::mac_from_bluez_path(dbus_path);
    snap.expanded.icon = snap.config.common_icon.clone();
    snap.expanded.case_icon = snap.config.battery3_icon.clone().unwrap_or_default();
    snap.expanded.dual_battery = snap.config.battery2_icon.is_some();
    snap.expanded.battery1 = snap.state.battery1_level;
    snap.expanded.battery1_status = snap.state.battery1_status.clone();
    snap.expanded.battery2 = snap.state.battery2_level;
    snap.expanded.battery2_status = snap.state.battery2_status.clone();
    snap.expanded.battery3 = snap.state.battery3_level;
    snap.expanded.battery3_status = snap.state.battery3_status.clone();
}
