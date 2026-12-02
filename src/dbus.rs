use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::{mpsc, Mutex, RwLock};
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{ObjectPath, OwnedObjectPath};
use zbus::{interface, Connection};

use crate::protocol::{DeviceConfig, DeviceState};

pub const BUS_NAME: &str = "io.github.maniacx.BudsLink";
pub const MANAGER_PATH: &str = "/io/github/maniacx/BudsLink";
pub const DEVICE_PATH_PREFIX: &str = "/io/github/maniacx/BudsLink/Devices/";
pub const SERVICE_VERSION: &str = "0.0.1";
const HEARTBEAT_TIMEOUT: Duration = Duration::from_secs(135);

pub type UiActionSender = mpsc::UnboundedSender<(String, i32)>;

pub struct DeviceSnapshot {
    pub alias: String,
    pub config: DeviceConfig,
    pub state: DeviceState,
    pub action_tx: UiActionSender,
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
        let snap = self.snapshot.read().await;
        let _ = snap.action_tx.send((action_name.to_string(), value));
    }
}

pub struct DeviceHandle {
    pub dbus_path: String,
    pub snapshot: Arc<RwLock<DeviceSnapshot>>,
    session_bus: Connection,
}

impl DeviceHandle {
    pub async fn publish(
        session_bus: &Connection,
        manager: &Arc<ManagerState>,
        bluez_path: &str,
        alias: String,
        config: DeviceConfig,
        state: DeviceState,
        action_tx: UiActionSender,
    ) -> zbus::Result<Self> {
        let suffix = bluez_path
            .strip_prefix("/org/bluez/")
            .unwrap_or(bluez_path.trim_start_matches('/'));
        let dbus_path = format!("{DEVICE_PATH_PREFIX}{suffix}");

        let snapshot = Arc::new(RwLock::new(DeviceSnapshot {
            alias,
            config,
            state,
            action_tx,
        }));

        let iface = DeviceDbus::new(snapshot.clone());
        session_bus.object_server().at(dbus_path.as_str(), iface).await?;

        {
            let mut devs = manager.devices.lock().await;
            if !devs.contains(&dbus_path) {
                devs.push(dbus_path.clone());
            }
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
        })
    }

    pub async fn emit_config(&self, config: DeviceConfig) {
        {
            let mut snap = self.snapshot.write().await;
            snap.config = config;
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
    }

    #[allow(dead_code)]
    pub async fn emit_alias(&self, alias: String) {
        {
            let mut snap = self.snapshot.write().await;
            if snap.alias == alias {
                return;
            }
            snap.alias = alias;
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
                .alias_changed(iface_ref.signal_emitter())
                .await;
        }
    }

    pub async fn unpublish(self, manager: &Arc<ManagerState>) {
        {
            let mut devs = manager.devices.lock().await;
            devs.retain(|p| p != &self.dbus_path);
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
    pub holders: Mutex<HashMap<String, Instant>>,
    pub shutdown_notify: tokio::sync::Notify,
}

impl ManagerState {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            devices: Mutex::new(Vec::new()),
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
