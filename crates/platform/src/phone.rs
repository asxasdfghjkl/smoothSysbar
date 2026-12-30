//! A paired Bluetooth phone, watched as the key for the dynamic lock.
//!
//! A phone that is near but idle does not keep a connection open, so a cached "disconnected" is
//! not trusted on its own: an uncached SDP query makes the stack ask the phone directly. The
//! public Windows API has no received signal strength for classic Bluetooth, so this reports
//! presence, not dBm.
use crate::Post;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Devices::Bluetooth::*;
use windows::Devices::Enumeration::*;
use windows::Devices::Radios::*;

/// How long to wait between looks at the phone.
const EVERY: Duration = Duration::from_secs(3);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub connected: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    NoDevice,
    RadioOff,
    Unavailable(String),
    Present,
    Absent,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub device: String,
    pub state: State,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cmd {
    /// Watch this paired device id; empty stops looking.
    Watch(String),
    /// Look now instead of waiting for the next turn.
    Probe,
}

fn radio_on() -> bool {
    Radio::GetRadiosAsync().and_then(|a| a.join()).map(|list| list.into_iter().any(|r| r.Kind().ok() == Some(RadioKind::Bluetooth) && r.State().ok() == Some(RadioState::On))).unwrap_or(false)
}

fn probe(id: &str) -> State {
    if !radio_on() {
        return State::RadioOff;
    }
    let device = match BluetoothDevice::FromIdAsync(&HSTRING::from(id)).and_then(|a| a.join()) {
        Ok(d) => d,
        Err(e) => {
            return if radio_on() { State::Unavailable(e.message().to_string()) } else { State::RadioOff };
        }
    };
    if device.ConnectionStatus().is_ok_and(|s| s == BluetoothConnectionStatus::Connected) {
        return State::Present;
    }
    let result = match device.GetRfcommServicesWithCacheModeAsync(BluetoothCacheMode::Uncached).and_then(|a| a.join()) {
        Ok(r) => r,
        Err(e) => {
            return if radio_on() { State::Unavailable(e.message().to_string()) } else { State::RadioOff };
        }
    };
    match result.Error() {
        Ok(BluetoothError::Success) => State::Present,
        Ok(BluetoothError::RadioNotAvailable | BluetoothError::DisabledByUser | BluetoothError::DisabledByPolicy) => State::RadioOff,
        Ok(BluetoothError::DeviceNotConnected | BluetoothError::OtherError | BluetoothError::ResourceInUse) => State::Absent,
        Ok(e) => State::Unavailable(format!("Bluetooth error {}", e.0)),
        Err(e) => State::Unavailable(e.message().to_string()),
    }
}

/// Classic Bluetooth devices paired with this computer, the usual kind a phone pairs as.
pub fn paired() -> Vec<Device> {
    const CONNECTED: &HSTRING = h!("System.Devices.Aep.IsConnected");
    let selector = match BluetoothDevice::GetDeviceSelectorFromPairingState(true) {
        Ok(s) => s,
        Err(_) => return vec![],
    };
    let props: windows_collections::IIterable<HSTRING> = vec![CONNECTED.clone()].into();
    let all = match DeviceInformation::FindAllAsyncAqsFilterAndAdditionalProperties(&selector, &props).and_then(|a| a.join()) {
        Ok(all) => all,
        Err(_) => return vec![],
    };
    let mut out: Vec<Device> = all
        .into_iter()
        .filter_map(|d| {
            let id = d.Id().ok()?.to_string();
            let name = d.Name().ok()?.to_string();
            if id.is_empty() || name.is_empty() {
                return None;
            }
            let connected = d.Properties().ok()?.Lookup(CONNECTED).ok().and_then(|v| v.cast::<windows::Foundation::IReference<bool>>().ok()?.Value().ok()).unwrap_or(false);
            Some(Device { id, name, connected })
        })
        .collect();
    out.sort_by_key(|d| (!d.connected, d.name.to_lowercase()));
    out
}

pub fn start(post: Post<Status>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    crate::util::thread("phone", move || {
        let mut target = String::new();
        let mut last: Option<Status> = None;
        let mut due: Option<Instant> = None;
        loop {
            if due.is_none_or(|t| Instant::now() >= t) {
                let state = if target.is_empty() { State::NoDevice } else { probe(&target) };
                let status = Status { device: target.clone(), state };
                if last.as_ref() != Some(&status) {
                    last = Some(status.clone());
                    post(status);
                }
                due = Some(Instant::now() + EVERY);
            }
            let wait = due.map_or(Duration::ZERO, |t| t.saturating_duration_since(Instant::now()));
            match rx.recv_timeout(wait) {
                Ok(Cmd::Watch(device)) => {
                    if device != target {
                        target = device;
                        last = None;
                    }
                    due = None;
                }
                Ok(Cmd::Probe) => due = None,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    });
    tx
}
