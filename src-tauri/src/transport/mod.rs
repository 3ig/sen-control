//! Swappable links to the headset.
//!
//! The Momentum 4 speaks GAIA over **Bluetooth Classic RFCOMM** (SPP), not
//! BLE — that is what `omarchy-momentumctl` uses (`src/Rfcomm.ts`). Each
//! platform only has to provide a byte stream ([`stream::ByteStream`]);
//! framing and request/reply matching live in [`stream::GaiaSession`].

use serde::Serialize;
use std::time::Duration;

use crate::gaia::Packet;

pub mod mock;
pub mod stream;

#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(windows)]
pub mod windows;

/// Runs a closure on the app's main thread (macOS IOBluetooth delivers its
/// callbacks there). In Tauri this wraps `AppHandle::run_on_main_thread`.
pub type MainDispatcher = std::sync::Arc<dyn Fn(Box<dyn FnOnce() + Send>) + Send + Sync>;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub name: String,
    pub address: String,
    /// RFCOMM channel GAIA answered on (None for the mock).
    pub channel: Option<u8>,
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum TransportError {
    #[error("not connected to the headset")]
    NotConnected,
    // ---- why a connection can't be made (each maps to a friendly UI state) ----
    #[error("Bluetooth is turned off")]
    BluetoothOff,
    #[error("Sen Control is waiting for Bluetooth permission")]
    PermissionPending,
    #[error("Sen Control isn't allowed to use Bluetooth")]
    PermissionDenied,
    #[error("no MOMENTUM headphones are paired with this Mac")]
    NotPaired,
    #[error("{0} is paired but not connected")]
    HeadsetOff(String),
    #[error("another app is using the controls of {0}")]
    ChannelBusy(String),
    #[error("{0} didn't answer on any control channel")]
    NoControlChannel(String),
    // ---- request-level ----
    #[error("the headset rejected command 0x{0:04x}")]
    Rejected(u16),
    #[error("the headset did not answer in time")]
    Timeout,
    #[error("the headset closed the connection")]
    Closed,
    #[error("Bluetooth error: {0}")]
    Io(String),
    #[error("{0}")]
    Unsupported(String),
}

pub trait HeadphoneTransport: Send {
    /// Opens the link; safe to call when already connected.
    fn connect(&mut self) -> Result<DeviceInfo, TransportError>;
    fn disconnect(&mut self);
    fn is_connected(&self) -> bool;
    fn device(&self) -> Option<DeviceInfo>;
    /// Sends `command` and returns the payload of its reply.
    fn request(&mut self, command: u16, payload: &[u8]) -> Result<Vec<u8>, TransportError>;
    /// Packets the headset pushed on its own since the last call, waiting up
    /// to `wait` for more. Transports without push return nothing.
    fn notifications(&mut self, _wait: Duration) -> Result<Vec<Packet>, TransportError> {
        Ok(Vec::new())
    }
    /// Charging state, when the transport knows it (GAIA has no command).
    fn charging(&self) -> Option<bool> {
        None
    }
}

/// The real Bluetooth transport for this platform. `channel_cache` is a file
/// remembering which RFCOMM channel answered GAIA last time.
#[allow(unused_variables)]
pub fn live(
    channel_cache: Option<std::path::PathBuf>,
    main: MainDispatcher,
) -> Box<dyn HeadphoneTransport> {
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::MacRfcommTransport::new(main, channel_cache))
    }
    #[cfg(windows)]
    {
        Box::new(windows::WindowsRfcommTransport::new())
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        Box::new(Unsupported)
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
struct Unsupported;

#[cfg(not(any(target_os = "macos", windows)))]
impl HeadphoneTransport for Unsupported {
    fn connect(&mut self) -> Result<DeviceInfo, TransportError> {
        Err(TransportError::Unsupported(
            "Live Bluetooth isn't implemented on this platform yet. See docs/porting.md.".into(),
        ))
    }
    fn disconnect(&mut self) {}
    fn is_connected(&self) -> bool {
        false
    }
    fn device(&self) -> Option<DeviceInfo> {
        None
    }
    fn request(&mut self, _: u16, _: &[u8]) -> Result<Vec<u8>, TransportError> {
        Err(TransportError::NotConnected)
    }
}
