//! Live Bluetooth on Windows — not implemented yet.
//!
//! Plan: open a Winsock RFCOMM socket (`AF_BTH`, `SOCK_STREAM`,
//! `BTHPROTO_RFCOMM`) to the paired MOMENTUM device found via
//! `BluetoothFindFirstDevice`, probing `gaia::CHANNELS` in order like the
//! macOS transport. Wrap the socket in a `stream::ByteStream` and reuse
//! `stream::GaiaSession` — framing and request matching are already shared.

use super::{DeviceInfo, HeadphoneTransport, TransportError};

#[derive(Default)]
pub struct WindowsRfcommTransport;

impl WindowsRfcommTransport {
    pub fn new() -> Self {
        Self
    }
}

impl HeadphoneTransport for WindowsRfcommTransport {
    fn connect(&mut self) -> Result<DeviceInfo, TransportError> {
        Err(TransportError::Unsupported(
            "Live Bluetooth on Windows isn't implemented yet. Try demo mode, or help add it: see docs/porting.md.".into(),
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
