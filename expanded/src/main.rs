mod bluez;
mod dbus;
mod devices;
mod protocol;

use std::collections::HashMap;
use std::time::Duration;

use futures_lite::StreamExt;
use tokio::sync::watch;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};
use zbus::{Connection, MatchRule, MessageStream};

use crate::bluez::{extract_device_info, get_managed_bluez_devices, BluezDeviceInfo, ProfileManager};
use crate::dbus::{DeviceManagerDbus, ExpandedDbus, ManagerState, BUS_NAME, MANAGER_PATH};
use crate::devices::{detect_device, spawn_device};

struct ActiveTask {
    stop_tx: watch::Sender<bool>,
}

async fn run_ctl(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let bus = Connection::session().await?;
    let reply = bus
        .call_method(
            Some(BUS_NAME),
            MANAGER_PATH,
            Some("io.github.maniacx.BudsLink.DeviceManager"),
            "ListDevices",
            &(),
        )
        .await?;
    let devs: Vec<OwnedObjectPath> = reply.body().deserialize()?;
    if devs.is_empty() {
        println!("no active devices");
        return Ok(());
    }
    let dev_path = devs[0].as_str();
    let cmd = args.first().map(String::as_str).unwrap_or("status");

    match cmd {
        "status" => {
            for d in &devs {
                let info: String = bus
                    .call_method(
                        Some(BUS_NAME),
                        MANAGER_PATH,
                        Some("io.github.maniacx.BudsLink.Expanded"),
                        "GetExpandedInfo",
                        &(d.as_str(),),
                    )
                    .await?
                    .body()
                    .deserialize()?;
                println!("{info}");
            }
        }
        "codec" => {
            let val = args.get(1).map(String::as_str).unwrap_or("AAC");
            bus.call_method(
                Some(BUS_NAME),
                MANAGER_PATH,
                Some("io.github.maniacx.BudsLink.Expanded"),
                "SetCodec",
                &(dev_path, val),
            )
            .await?;
        }
        key => {
            let val: i32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
            bus.call_method(
                Some(BUS_NAME),
                MANAGER_PATH,
                Some("io.github.maniacx.BudsLink.Expanded"),
                "SetControl",
                &(dev_path, key, val),
            )
            .await?;
        }
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("ctl") {
        return run_ctl(&args[1..]).await;
    }

    let stay_alive = args.iter().any(|a| a == "--daemon");

    let manager_state = ManagerState::new();
    let session_bus = Connection::session().await?;
    session_bus
        .object_server()
        .at(MANAGER_PATH, DeviceManagerDbus::new(manager_state.clone()))
        .await?;
    session_bus
        .object_server()
        .at(MANAGER_PATH, ExpandedDbus::new(manager_state.clone()))
        .await?;
    session_bus.request_name(BUS_NAME).await?;

    let system_bus = Connection::system().await?;
    let profile_mgr = ProfileManager::new(system_bus.clone());

    let props_rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender("org.bluez")?
        .interface("org.freedesktop.DBus.Properties")?
        .member("PropertiesChanged")?
        .build();

    let added_rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender("org.bluez")?
        .interface("org.freedesktop.DBus.ObjectManager")?
        .member("InterfacesAdded")?
        .build();

    let removed_rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender("org.bluez")?
        .interface("org.freedesktop.DBus.ObjectManager")?
        .member("InterfacesRemoved")?
        .build();

    let proxy = zbus::fdo::DBusProxy::new(&system_bus).await?;
    proxy.add_match_rule(props_rule).await?;
    proxy.add_match_rule(added_rule).await?;
    proxy.add_match_rule(removed_rule).await?;

    let mut stream = MessageStream::from(&system_bus);
    let mut known: HashMap<String, BluezDeviceInfo> = HashMap::new();
    let mut active: HashMap<String, ActiveTask> = HashMap::new();

    for dev in get_managed_bluez_devices(&system_bus).await {
        let path = dev.path.clone();
        let connected = dev.connected;
        known.insert(path.clone(), dev.clone());
        if connected {
            if let Some(kind) = detect_device(&dev) {
                let (stop_tx, stop_rx) = watch::channel(false);
                active.insert(path, ActiveTask { stop_tx });
                spawn_device(
                    kind,
                    dev,
                    profile_mgr.clone(),
                    session_bus.clone(),
                    manager_state.clone(),
                    stop_rx,
                );
            }
        }
    }

    let mut prune_tick = tokio::time::interval(Duration::from_secs(30));
    prune_tick.tick().await;
    let mut had_holder = false;

    let mut sigterm = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let mut sigint = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())?;

    loop {
        tokio::select! {
            _ = sigterm.recv() => break,
            _ = sigint.recv() => break,
            _ = manager_state.shutdown_notify.notified() => {
                if !stay_alive && active.is_empty() {
                    break;
                }
            }
            _ = prune_tick.tick() => {
                if !manager_state.holders.lock().await.is_empty() {
                    had_holder = true;
                }
                let all_expired = manager_state.prune_expired_holders().await;
                if !stay_alive && had_holder && all_expired && active.is_empty() {
                    break;
                }
            }
            Some(Ok(msg)) = stream.next() => {
                let header = msg.header();
                let Some(member) = header.member() else { continue; };
                let Some(path) = header.path() else { continue; };
                let path_str = path.as_str().to_string();

                match member.as_str() {
                    "InterfacesAdded" => {
                        if let Ok((obj_path, ifaces)) = msg.body().deserialize::<(
                            OwnedObjectPath,
                            HashMap<String, HashMap<String, OwnedValue>>,
                        )>() {
                            if let Some(dev_props) = ifaces.get("org.bluez.Device1") {
                                let p = obj_path.as_str().to_string();
                                if let Some(dev) = extract_device_info(&p, dev_props) {
                                    let conn = dev.connected;
                                    known.insert(p.clone(), dev.clone());
                                    if conn && !active.contains_key(&p) {
                                        if let Some(kind) = detect_device(&dev) {
                                            let (stop_tx, stop_rx) = watch::channel(false);
                                            active.insert(p, ActiveTask { stop_tx });
                                            spawn_device(
                                                kind,
                                                dev,
                                                profile_mgr.clone(),
                                                session_bus.clone(),
                                                manager_state.clone(),
                                                stop_rx,
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                    "InterfacesRemoved" => {
                        if let Ok((obj_path, ifaces)) = msg.body().deserialize::<(OwnedObjectPath, Vec<String>)>() {
                            if ifaces.iter().any(|i| i == "org.bluez.Device1") {
                                let p = obj_path.as_str();
                                known.remove(p);
                                if let Some(task) = active.remove(p) {
                                    let _ = task.stop_tx.send(true);
                                }
                            }
                        }
                    }
                    "PropertiesChanged" => {
                        if !path_str.starts_with("/org/bluez/") {
                            continue;
                        }
                        if let Ok((iface, changed, _)) = msg.body().deserialize::<(
                            String,
                            HashMap<String, OwnedValue>,
                            Vec<String>,
                        )>() {
                            if iface != "org.bluez.Device1" {
                                continue;
                            }
                            if let Some(entry) = known.get_mut(&path_str) {
                                if let Some(v) = changed.get("Alias").and_then(|v| v.downcast_ref::<&str>().ok()) {
                                    entry.alias = v.to_string();
                                }
                                if let Some(v) = changed.get("Name").and_then(|v| v.downcast_ref::<&str>().ok()) {
                                    entry.name = v.to_string();
                                }
                                if let Some(v) = changed.get("Modalias").and_then(|v| v.downcast_ref::<&str>().ok()) {
                                    entry.modalias = v.to_string();
                                }
                                if let Some(v) = changed.get("UUIDs").and_then(|v| Vec::<String>::try_from(v.clone()).ok()) {
                                    entry.uuids = v;
                                }
                                if let Some(conn) = changed.get("Connected").and_then(|v| v.downcast_ref::<bool>().ok()) {
                                    entry.connected = conn;
                                    if conn && !active.contains_key(&path_str) {
                                        if let Some(kind) = detect_device(entry) {
                                            let (stop_tx, stop_rx) = watch::channel(false);
                                            active.insert(path_str.clone(), ActiveTask { stop_tx });
                                            spawn_device(
                                                kind,
                                                entry.clone(),
                                                profile_mgr.clone(),
                                                session_bus.clone(),
                                                manager_state.clone(),
                                                stop_rx,
                                            );
                                        }
                                    } else if !conn {
                                        if let Some(task) = active.remove(&path_str) {
                                            let _ = task.stop_tx.send(true);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    for (_, task) in active {
        let _ = task.stop_tx.send(true);
    }

    Ok(())
}
