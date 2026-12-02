pub mod airpods;
pub mod gfps;
pub mod nothing;

use std::sync::Arc;

use zbus::Connection;

use crate::bluez::{BluezDeviceInfo, ProfileManager};
use crate::dbus::ManagerState;

const PIXEL_BUDS_UUID: &str = "25e97ff7-24ce-4c4c-8951-f764a708f7b5";

#[derive(Clone, Copy)]
pub enum DeviceKind {
    Nothing,
    Airpods(&'static airpods::AirpodsModel),
    Gfps,
}

pub fn detect_device(dev: &BluezDeviceInfo) -> Option<DeviceKind> {
    if dev.uuids.iter().any(|u| u.eq_ignore_ascii_case(nothing::NOTHING_UUID)) {
        return Some(DeviceKind::Nothing);
    }
    if dev.uuids.iter().any(|u| u.eq_ignore_ascii_case(airpods::AIRPODS_UUID)) {
        if let Some(model) = airpods::match_airpods_model(&dev.modalias) {
            return Some(DeviceKind::Airpods(model));
        }
    }
    if dev.uuids.iter().any(|u| u.eq_ignore_ascii_case(gfps::GFPS_UUID))
        && !dev.uuids.iter().any(|u| u.eq_ignore_ascii_case(PIXEL_BUDS_UUID))
    {
        return Some(DeviceKind::Gfps);
    }
    None
}

pub fn spawn_device(
    kind: DeviceKind,
    dev: BluezDeviceInfo,
    profile_mgr: Arc<ProfileManager>,
    session_bus: Connection,
    manager: Arc<ManagerState>,
    stop_rx: tokio::sync::watch::Receiver<bool>,
) {
    tokio::spawn(async move {
        match kind {
            DeviceKind::Nothing => {
                nothing::run_nothing_device(dev, profile_mgr, session_bus, manager, stop_rx).await;
            }
            DeviceKind::Airpods(model) => {
                airpods::run_airpods_device(dev, model, profile_mgr, session_bus, manager, stop_rx).await;
            }
            DeviceKind::Gfps => {
                gfps::run_gfps_device(dev, profile_mgr, session_bus, manager, stop_rx).await;
            }
        }
    });
}
