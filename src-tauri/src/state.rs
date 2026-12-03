use std::path::PathBuf;
use std::time::Instant;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::headset::Status;
use crate::transport::{self, DeviceInfo, HeadphoneTransport, MainDispatcher, mock::MockTransport};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Mock,
    Live,
}

/// Where the connection stands, in terms the UI can explain to anyone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "phase", rename_all = "camelCase")]
pub enum Link {
    Searching,
    Connected,
    /// `kind` is one of: bluetoothOff, permissionPending, permissionDenied,
    /// notPaired, headsetOff, channelBusy, noControlChannel, platform, error.
    #[serde(rename_all = "camelCase")]
    Problem {
        kind: &'static str,
        device: Option<String>,
        detail: String,
    },
}

pub struct Inner {
    pub mode: Mode,
    pub transport: Box<dyn HeadphoneTransport>,
    /// Last full read, patched after each successful write.
    pub status: Option<Status>,
    pub link: Link,
    /// When the background connector may try again.
    pub next_attempt: Instant,
    /// The headset accepted notification registration and pushes changes,
    /// so settings don't need polling.
    pub push: bool,
}

/// What the UI and tray render; sent with every command and event.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub mode: Mode,
    pub link: Link,
    pub connected: bool,
    pub device: Option<DeviceInfo>,
    pub status: Option<Status>,
}

impl Inner {
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            mode: self.mode,
            link: self.link.clone(),
            connected: self.transport.is_connected(),
            device: self.transport.device(),
            status: self.status.clone(),
        }
    }
}

pub struct AppState {
    pub inner: Mutex<Inner>,
    channel_cache: Option<PathBuf>,
    main: MainDispatcher,
}

impl AppState {
    pub fn new(channel_cache: Option<PathBuf>, main: MainDispatcher) -> Self {
        Self {
            inner: Mutex::new(Inner {
                mode: Mode::Live,
                transport: transport::live(channel_cache.clone(), main.clone()),
                status: None,
                link: Link::Searching,
                next_attempt: Instant::now(),
                push: false,
            }),
            channel_cache,
            main,
        }
    }

    pub fn make_transport(&self, mode: Mode) -> Box<dyn HeadphoneTransport> {
        match mode {
            Mode::Mock => Box::new(MockTransport::new()),
            Mode::Live => transport::live(self.channel_cache.clone(), self.main.clone()),
        }
    }
}
