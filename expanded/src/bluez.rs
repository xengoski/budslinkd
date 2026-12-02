use std::collections::HashMap;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::sync::Arc;

use tokio::io::unix::AsyncFd;
use tokio::sync::{mpsc, Mutex};
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};
use zbus::{interface, Connection};

const PROFILE_PREFIX: &str = "/io/github/maniacx/BudsLink/Profile";

#[derive(Debug, Clone)]
pub struct BluezDeviceInfo {
    pub path: String,
    pub alias: String,
    pub name: String,
    pub uuids: Vec<String>,
    pub modalias: String,
    pub connected: bool,
}

pub struct BtSocket {
    inner: AsyncFd<OwnedFd>,
}

impl BtSocket {
    pub fn from_owned_fd(fd: OwnedFd) -> io::Result<Self> {
        let raw = fd.as_raw_fd();
        unsafe {
            let flags = libc::fcntl(raw, libc::F_GETFL);
            if flags < 0 {
                return Err(io::Error::last_os_error());
            }
            if libc::fcntl(raw, libc::F_SETFL, flags | libc::O_NONBLOCK) < 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(Self {
            inner: unsafe { AsyncFd::register(fd)? },
        })
    }

    pub async fn read(&self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            let mut guard = self.inner.readable().await?;
            match guard.try_io(|inner| {
                let n = unsafe {
                    libc::read(
                        inner.get_ref().as_raw_fd(),
                        buf.as_mut_ptr() as *mut libc::c_void,
                        buf.len(),
                    )
                };
                if n < 0 {
                    Err(io::Error::last_os_error())
                } else {
                    Ok(n as usize)
                }
            }) {
                Ok(res) => return res,
                Err(_would_block) => continue,
            }
        }
    }

    pub async fn write_all(&self, data: &[u8]) -> io::Result<()> {
        let mut offset = 0;
        while offset < data.len() {
            let mut guard = self.inner.writable().await?;
            match guard.try_io(|inner| {
                let n = unsafe {
                    libc::write(
                        inner.get_ref().as_raw_fd(),
                        data[offset..].as_ptr() as *const libc::c_void,
                        data.len() - offset,
                    )
                };
                if n < 0 {
                    Err(io::Error::last_os_error())
                } else {
                    Ok(n as usize)
                }
            }) {
                Ok(Ok(0)) => return Err(io::Error::new(io::ErrorKind::WriteZero, "write zero")),
                Ok(Ok(n)) => offset += n,
                Ok(Err(e)) => return Err(e),
                Err(_would_block) => continue,
            }
        }
        Ok(())
    }
}

#[repr(C)]
struct SockAddrL2 {
    l2_family: u16,
    l2_psm: u16,
    l2_bdaddr: [u8; 6],
    l2_cid: u16,
    l2_bdaddr_type: u8,
}

fn parse_bdaddr(mac: &str) -> Option<[u8; 6]> {
    let parts: Vec<&str> = mac.split(':').collect();
    if parts.len() != 6 {
        return None;
    }
    let mut out = [0u8; 6];
    for (i, p) in parts.iter().enumerate() {
        out[5 - i] = u8::from_str_radix(p, 16).ok()?;
    }
    Some(out)
}

pub async fn l2cap_connect_fallback(mac: &str, psm: u16) -> io::Result<BtSocket> {
    let bdaddr = parse_bdaddr(mac)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "bad mac"))?;
    let fd = unsafe { libc::socket(libc::AF_BLUETOOTH, libc::SOCK_SEQPACKET, 0) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    let owned = unsafe { OwnedFd::from_raw_fd(fd) };
    let addr = SockAddrL2 {
        l2_family: libc::AF_BLUETOOTH as u16,
        l2_psm: psm.to_le(),
        l2_bdaddr: bdaddr,
        l2_cid: 0,
        l2_bdaddr_type: 0,
    };
    let res = tokio::task::spawn_blocking(move || {
        let rc = unsafe {
            libc::connect(
                owned.as_raw_fd(),
                &addr as *const SockAddrL2 as *const libc::sockaddr,
                std::mem::size_of::<SockAddrL2>() as libc::socklen_t,
            )
        };
        if rc < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(owned)
        }
    })
    .await
    .map_err(io::Error::other)??;

    BtSocket::from_owned_fd(res)
}

type PendingWaiters = Arc<Mutex<HashMap<(String, String), tokio::sync::oneshot::Sender<OwnedFd>>>>;

struct Profile1Handler {
    device_type: String,
    waiters: PendingWaiters,
    _disconnect_tx: mpsc::UnboundedSender<String>,
}

#[interface(name = "org.bluez.Profile1")]
impl Profile1Handler {
    async fn release(&self) {}

    async fn new_connection(
        &self,
        device: ObjectPath<'_>,
        fd: zbus::zvariant::OwnedFd,
        _props: HashMap<String, OwnedValue>,
    ) {
        let owned: OwnedFd = fd.into();
        let key = (device.as_str().to_string(), self.device_type.clone());
        let mut map = self.waiters.lock().await;
        if let Some(tx) = map.remove(&key) {
            let _ = tx.send(owned);
        }
    }

    async fn request_disconnection(&self, _device: ObjectPath<'_>) {}
}

pub struct ProfileManager {
    system_bus: Connection,
    registered: Mutex<HashMap<String, (String, String)>>,
    waiters: PendingWaiters,
    disconnect_tx: mpsc::UnboundedSender<String>,
}

impl ProfileManager {
    pub fn new(system_bus: Connection) -> Arc<Self> {
        let (tx, _rx) = mpsc::unbounded_channel();
        Arc::new(Self {
            system_bus,
            registered: Mutex::new(HashMap::new()),
            waiters: Arc::new(Mutex::new(HashMap::new())),
            disconnect_tx: tx,
        })
    }

    pub async fn ensure_profile(&self, device_type: &str, uuid: &str) -> zbus::Result<()> {
        {
            let reg = self.registered.lock().await;
            if reg.contains_key(device_type) {
                return Ok(());
            }
        }

        let obj_path = format!("{PROFILE_PREFIX}/{device_type}");
        let handler = Profile1Handler {
            device_type: device_type.to_string(),
            waiters: self.waiters.clone(),
            _disconnect_tx: self.disconnect_tx.clone(),
        };

        self.system_bus
            .object_server()
            .at(obj_path.as_str(), handler)
            .await?;

        let mut opts: HashMap<&str, Value<'_>> = HashMap::new();
        let name = format!("BudsLink-{device_type}");
        opts.insert("Name", Value::from(name));
        opts.insert("Role", Value::from("client"));
        opts.insert("AutoConnect", Value::from(true));

        let path_val = ObjectPath::try_from(obj_path.as_str())?;
        let res: zbus::Result<()> = self
            .system_bus
            .call_method(
                Some("org.bluez"),
                "/org/bluez",
                Some("org.bluez.ProfileManager1"),
                "RegisterProfile",
                &(path_val, uuid, opts),
            )
            .await
            .map(|_| ());

        if let Err(e) = res {
            let _ = self
                .system_bus
                .object_server()
                .remove::<Profile1Handler, _>(obj_path.as_str())
                .await;
            return Err(e);
        }

        self.registered
            .lock()
            .await
            .insert(device_type.to_string(), (obj_path, uuid.to_string()));
        Ok(())
    }

    pub async fn acquire_socket(
        &self,
        device_type: &str,
        uuid: &str,
        device_path: &str,
    ) -> Option<BtSocket> {
        if self.ensure_profile(device_type, uuid).await.is_err() {
            return None;
        }

        let (tx, mut rx) = tokio::sync::oneshot::channel();
        {
            let mut map = self.waiters.lock().await;
            map.insert((device_path.to_string(), device_type.to_string()), tx);
        }

        for attempt in 0..8 {
            let _ = self
                .system_bus
                .call_method(
                    Some("org.bluez"),
                    device_path,
                    Some("org.bluez.Device1"),
                    "ConnectProfile",
                    &(uuid,),
                )
                .await;

            match tokio::time::timeout(std::time::Duration::from_millis(700), &mut rx).await {
                Ok(Ok(fd)) => return BtSocket::from_owned_fd(fd).ok(),
                Ok(Err(_)) => break,
                Err(_) => {
                    if attempt == 7 {
                        break;
                    }
                }
            }
        }

        self.waiters
            .lock()
            .await
            .remove(&(device_path.to_string(), device_type.to_string()));
        None
    }

    pub async fn disconnect_profile(&self, device_path: &str, uuid: &str) {
        let _ = self
            .system_bus
            .call_method(
                Some("org.bluez"),
                device_path,
                Some("org.bluez.Device1"),
                "DisconnectProfile",
                &(uuid,),
            )
            .await;
    }
}

pub fn extract_device_info(
    path: &str,
    props: &HashMap<String, OwnedValue>,
) -> Option<BluezDeviceInfo> {
    let alias = props
        .get("Alias")
        .and_then(|v| v.downcast_ref::<&str>().ok())
        .unwrap_or("")
        .to_string();
    let name = props
        .get("Name")
        .and_then(|v| v.downcast_ref::<&str>().ok())
        .unwrap_or(&alias)
        .to_string();
    let modalias = props
        .get("Modalias")
        .and_then(|v| v.downcast_ref::<&str>().ok())
        .unwrap_or("")
        .to_string();
    let connected = props
        .get("Connected")
        .and_then(|v| v.downcast_ref::<bool>().ok())
        .unwrap_or(false);
    let uuids = props
        .get("UUIDs")
        .and_then(|v| Vec::<String>::try_from(v.clone()).ok())
        .unwrap_or_default();

    Some(BluezDeviceInfo {
        path: path.to_string(),
        alias,
        name,
        uuids,
        modalias,
        connected,
    })
}

pub async fn get_managed_bluez_devices(system_bus: &Connection) -> Vec<BluezDeviceInfo> {
    let reply = system_bus
        .call_method(
            Some("org.bluez"),
            "/",
            Some("org.freedesktop.DBus.ObjectManager"),
            "GetManagedObjects",
            &(),
        )
        .await;

    let Ok(msg) = reply else {
        return Vec::new();
    };

    let Ok(objects) = msg
        .body()
        .deserialize::<HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>>>()
    else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for (path, ifaces) in objects {
        if let Some(dev_props) = ifaces.get("org.bluez.Device1") {
            if let Some(info) = extract_device_info(path.as_str(), dev_props) {
                out.push(info);
            }
        }
    }
    out
}
