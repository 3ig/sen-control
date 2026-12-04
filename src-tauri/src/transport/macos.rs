//! Live Bluetooth on macOS: GAIA over an IOBluetooth RFCOMM channel.
//!
//! What matters on current macOS (found against a real MOMENTUM 4):
//! - IOBluetooth delivers RFCOMM callbacks (open-complete, data, closed) on the
//!   **main thread's run loop**, so every IOBluetooth call is dispatched to the
//!   main thread (Tauri's `run_on_main_thread`), while waiting happens on the
//!   caller's thread. Nothing blocks the main thread.
//! - The headset advertises a "GAIA" SDP service; it is tried first, before the
//!   blind probe list from `omarchy-momentumctl`. Its channel **changes between
//!   connections** (15 on one, 2 on the next) and macOS's cached SDP record can
//!   be stale. The headset refuses a stale channel (bluetoothd result 913), so
//!   on failure we run a fresh SDP query and retry the channel it reports.
//! - bluetoothd refuses an open with status 911 when another client (another
//!   app, a browser tab using Web Serial, or a crashed process) still holds the
//!   channel. The async open then never completes; reconnecting the headset
//!   clears a stale hold.

use std::cell::RefCell;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send};
use objc2_core_bluetooth::{CBManager, CBManagerAuthorization};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSRunLoop};
use objc2_io_bluetooth::{
    BluetoothHCIPowerState, IOBluetoothDevice, IOBluetoothHostController, IOBluetoothRFCOMMChannel,
    IOBluetoothRFCOMMChannelDelegate, IOBluetoothSDPServiceRecord,
};

use super::stream::{ByteStream, GaiaSession};
use super::{DeviceInfo, HeadphoneTransport, MainDispatcher, TransportError};
use crate::gaia::{CHANNELS, PROBE_COMMAND, Packet};

/// How long to wait for `rfcommChannelOpenComplete:status:`.
const OPEN_TIMEOUT: Duration = Duration::from_secs(5);
/// How long to wait for a fresh SDP query to complete.
const SDP_TIMEOUT: Duration = Duration::from_secs(4);
/// Don't re-query SDP more often than this while the channel keeps failing.
const SDP_REFRESH_EVERY: Duration = Duration::from_secs(20);
/// A channel that opens but doesn't speak GAIA gets this long to answer.
const PROBE_TIMEOUT: Duration = Duration::from_millis(1500);
/// Upper bound for a main-thread hop (the main thread should be idle).
const MAIN_TIMEOUT: Duration = Duration::from_secs(10);

// ---- delegate & inbox ----------------------------------------------------------

#[derive(Default)]
struct InboxState {
    bytes: Vec<u8>,
    closed: bool,
    open_status: Option<i32>,
}

/// Filled by the delegate on the main thread, drained by the caller's thread.
#[derive(Default)]
struct Inbox {
    state: Mutex<InboxState>,
    changed: Condvar,
}

impl Inbox {
    fn update(&self, f: impl FnOnce(&mut InboxState)) {
        f(&mut self.state.lock().unwrap());
        self.changed.notify_all();
    }

    /// Waits until `ready` returns Some or `timeout` passes.
    fn wait<T>(
        &self,
        timeout: Duration,
        mut ready: impl FnMut(&mut InboxState) -> Option<T>,
    ) -> Option<T> {
        let deadline = Instant::now() + timeout;
        let mut state = self.state.lock().unwrap();
        loop {
            if let Some(v) = ready(&mut state) {
                return Some(v);
            }
            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            state = self.changed.wait_timeout(state, deadline - now).unwrap().0;
        }
    }
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "SenControlRfcommDelegate"]
    #[ivars = Arc<Inbox>]
    struct RfcommDelegate;

    unsafe impl NSObjectProtocol for RfcommDelegate {}

    unsafe impl IOBluetoothRFCOMMChannelDelegate for RfcommDelegate {
        #[unsafe(method(rfcommChannelData:data:length:))]
        unsafe fn rfcomm_channel_data(
            &self,
            _channel: Option<&IOBluetoothRFCOMMChannel>,
            data: *mut c_void,
            length: usize,
        ) {
            if data.is_null() || length == 0 {
                return;
            }
            let slice = unsafe { std::slice::from_raw_parts(data as *const u8, length) };
            self.ivars().update(|s| s.bytes.extend_from_slice(slice));
        }

        #[unsafe(method(rfcommChannelOpenComplete:status:))]
        unsafe fn rfcomm_channel_open_complete(
            &self,
            _channel: Option<&IOBluetoothRFCOMMChannel>,
            status: i32,
        ) {
            self.ivars().update(|s| s.open_status = Some(status));
        }

        #[unsafe(method(rfcommChannelClosed:))]
        unsafe fn rfcomm_channel_closed(&self, _channel: Option<&IOBluetoothRFCOMMChannel>) {
            self.ivars().update(|s| s.closed = true);
        }
    }
);

impl RfcommDelegate {
    fn new(inbox: Arc<Inbox>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(inbox);
        unsafe { msg_send![super(this), init] }
    }
}

// ---- main-thread state ------------------------------------------------------------

/// IOBluetooth objects live only on the main thread.
#[derive(Default)]
struct MainState {
    device: Option<Retained<IOBluetoothDevice>>,
    channel: Option<Retained<IOBluetoothRFCOMMChannel>>,
    delegate: Option<Retained<RfcommDelegate>>,
}

thread_local! {
    static MAIN: RefCell<MainState> = RefCell::new(MainState::default());
}

fn with_main<T>(f: impl FnOnce(&mut MainState) -> T) -> T {
    MAIN.with(|m| f(&mut m.borrow_mut()))
}

/// Runs `f` on the main thread and waits for its result (inline when already
/// on the main thread).
fn on_main<T: Send + 'static>(
    dispatch: &MainDispatcher,
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, TransportError> {
    if objc2::MainThreadMarker::new().is_some() {
        return Ok(f());
    }
    let (tx, rx) = mpsc::channel();
    dispatch(Box::new(move || {
        let _ = tx.send(f());
    }));
    rx.recv_timeout(MAIN_TIMEOUT)
        .map_err(|_| TransportError::Io("the main thread didn't respond".into()))
}

/// Runs the current thread's run loop briefly (only for a CLI main thread;
/// Tauri runs the main loop itself).
pub fn pump(max: Duration) {
    let ran = unsafe {
        let date = NSDate::dateWithTimeIntervalSinceNow(max.as_secs_f64());
        NSRunLoop::currentRunLoop().runMode_beforeDate(NSDefaultRunLoopMode, &date)
    };
    if !ran {
        std::thread::sleep(max);
    }
}

// ---- main-thread operations ---------------------------------------------------------

struct Found {
    name: String,
    address: String,
    /// RFCOMM channel of the "GAIA" SDP record, if the headset advertises it.
    gaia_channel: Option<u8>,
}

fn authorization() -> CBManagerAuthorization {
    unsafe { CBManager::authorization_class() }
}

fn find_momentum_main() -> Result<Found, TransportError> {
    let auth = authorization();
    if auth == CBManagerAuthorization::Denied || auth == CBManagerAuthorization::Restricted {
        return Err(TransportError::PermissionDenied);
    }
    if unsafe { IOBluetoothHostController::defaultController() }
        .is_some_and(|host| unsafe { host.powerState() } != BluetoothHCIPowerState::ON)
    {
        return Err(TransportError::BluetoothOff);
    }
    // The first IOBluetooth call shows the permission prompt if needed.
    let devices = unsafe { IOBluetoothDevice::pairedDevices() };
    if authorization() == CBManagerAuthorization::NotDetermined {
        return Err(TransportError::PermissionPending);
    }
    let Some(devices) = devices else {
        return Err(TransportError::NotPaired);
    };

    let mut paired = None;
    let mut connected = None;
    for i in 0..devices.count() {
        let Ok(device) = devices.objectAtIndex(i).downcast::<IOBluetoothDevice>() else {
            continue;
        };
        if !unsafe { device.name() }
            .to_string()
            .to_uppercase()
            .contains("MOMENTUM")
        {
            continue;
        }
        if unsafe { device.isConnected() } {
            connected = Some(device);
            break;
        }
        paired.get_or_insert(device);
    }

    let device = match (connected, paired) {
        (Some(d), _) => d,
        (None, Some(d)) => return Err(TransportError::HeadsetOff(unsafe { d.name() }.to_string())),
        (None, None) => return Err(TransportError::NotPaired),
    };

    let found = Found {
        name: unsafe { device.name() }.to_string(),
        address: unsafe { device.addressString() }
            .map(|s| s.to_string())
            .unwrap_or_default(),
        gaia_channel: gaia_channel_of(&device),
    };
    with_main(|m| m.device = Some(device));
    Ok(found)
}

/// The RFCOMM channel of the "GAIA" record in macOS's *cached* SDP records.
///
/// The MOMENTUM 4 doesn't keep a fixed channel: it has been seen on 15 on one
/// connection and 2 on the next. macOS only refreshes the cache when it runs its
/// own SDP query (e.g. on a manual reconnect), so this can be stale.
fn gaia_channel_of(device: &IOBluetoothDevice) -> Option<u8> {
    let services = unsafe { device.services() }?;
    (0..services.count()).find_map(|i| {
        let rec = services
            .objectAtIndex(i)
            .downcast::<IOBluetoothSDPServiceRecord>()
            .ok()?;
        let name = unsafe { rec.getServiceName() }?.to_string();
        let mut ch = 0u8;
        (name.eq_ignore_ascii_case("GAIA") && unsafe { rec.getRFCOMMChannelID(&mut ch) } == 0)
            .then_some(ch)
    })
}

/// When macOS last updated the device's SDP records (seconds since 1970).
fn sdp_updated_main() -> Option<f64> {
    with_main(|m| {
        let device = m.device.clone()?;
        unsafe { device.getLastServicesUpdate() }.map(|d| d.timeIntervalSince1970())
    })
}

/// Starts a fresh SDP query; the cache updates when it completes.
fn start_sdp_query_main() -> i32 {
    with_main(|m| match &m.device {
        Some(device) => unsafe { device.performSDPQuery(None) },
        None => -1,
    })
}

fn sdp_channel_main() -> Option<u8> {
    with_main(|m| m.device.clone().and_then(|d| gaia_channel_of(&d)))
}

/// Starts an async open; the result arrives via the delegate.
fn open_main(channel_id: u8, inbox: Arc<Inbox>) -> i32 {
    with_main(|m| {
        close_main_inner(m);
        let Some(device) = m.device.clone() else {
            return -1;
        };
        let delegate = RfcommDelegate::new(inbox);
        let obj: &AnyObject = &delegate;
        let mut channel = None;
        let status = unsafe {
            device.openRFCOMMChannelAsync_withChannelID_delegate(
                Some(&mut channel),
                channel_id,
                Some(obj),
            )
        };
        m.channel = channel;
        m.delegate = Some(delegate);
        status
    })
}

fn close_main_inner(m: &mut MainState) {
    // Only the RFCOMM channel: closing the baseband would drop audio too.
    if let Some(ch) = m.channel.take() {
        unsafe {
            ch.closeChannel();
        }
    }
    m.delegate = None;
}

fn close_main() {
    with_main(close_main_inner);
}

fn write_main(mut bytes: Vec<u8>) -> i32 {
    with_main(|m| match &m.channel {
        None => -1,
        Some(ch) => unsafe { ch.writeSync_length(bytes.as_mut_ptr().cast(), bytes.len() as u16) },
    })
}

// ---- byte stream ------------------------------------------------------------------

pub struct MainThreadStream {
    dispatch: MainDispatcher,
    inbox: Arc<Inbox>,
}

impl ByteStream for MainThreadStream {
    fn write(&mut self, bytes: &[u8]) -> Result<(), TransportError> {
        if bytes.len() > u16::MAX as usize {
            return Err(TransportError::Io("frame too long".into()));
        }
        let bytes = bytes.to_vec();
        let status = on_main(&self.dispatch, move || write_main(bytes))?;
        if status != 0 {
            return Err(TransportError::Io(format!(
                "RFCOMM write failed (IOReturn 0x{status:08x})"
            )));
        }
        Ok(())
    }

    fn read(&mut self, timeout: Duration) -> Result<Vec<u8>, TransportError> {
        let got = self.inbox.wait(timeout, |s| {
            if !s.bytes.is_empty() {
                Some(Ok(std::mem::take(&mut s.bytes)))
            } else if s.closed {
                Some(Err(TransportError::Closed))
            } else {
                None
            }
        });
        got.unwrap_or(Ok(Vec::new()))
    }
}

// ---- transport ----------------------------------------------------------------------

pub struct MacRfcommTransport {
    dispatch: MainDispatcher,
    cache: Option<PathBuf>,
    session: Option<GaiaSession<MainThreadStream>>,
    info: Option<DeviceInfo>,
    /// Last time we asked the headset for fresh SDP records.
    last_sdp: Option<Instant>,
}

impl MacRfcommTransport {
    /// `dispatch` runs closures on the main thread; `cache` remembers which
    /// RFCOMM channel answered, to skip probing.
    pub fn new(dispatch: MainDispatcher, cache: Option<PathBuf>) -> Self {
        Self {
            dispatch,
            cache,
            session: None,
            info: None,
            last_sdp: None,
        }
    }

    /// Re-reads the headset's SDP records and returns the GAIA channel they
    /// advertise now. At most once per `SDP_REFRESH_EVERY`; waits off the main thread.
    fn refresh_gaia_channel(&mut self) -> Result<Option<u8>, TransportError> {
        if self
            .last_sdp
            .is_some_and(|t| t.elapsed() < SDP_REFRESH_EVERY)
        {
            return Ok(None);
        }
        self.last_sdp = Some(Instant::now());
        let before = on_main(&self.dispatch, sdp_updated_main)?;
        if on_main(&self.dispatch, start_sdp_query_main)? != 0 {
            return Ok(None);
        }
        let deadline = Instant::now() + SDP_TIMEOUT;
        while Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(200));
            if on_main(&self.dispatch, sdp_updated_main)? != before {
                return on_main(&self.dispatch, sdp_channel_main);
            }
        }
        Ok(None)
    }

    fn try_channel(&self, id: u8) -> Result<Option<GaiaSession<MainThreadStream>>, TransportError> {
        let inbox = Arc::new(Inbox::default());
        let started = on_main(&self.dispatch, {
            let inbox = inbox.clone();
            move || open_main(id, inbox)
        })?;
        if started != 0 {
            return Ok(None);
        }
        let opened = inbox.wait(OPEN_TIMEOUT, |s| s.open_status);
        if opened != Some(0) {
            on_main(&self.dispatch, close_main)?;
            return Ok(None);
        }
        let stream = MainThreadStream {
            dispatch: self.dispatch.clone(),
            inbox,
        };
        let mut session = GaiaSession::with_timeout(stream, PROBE_TIMEOUT);
        match session.request(PROBE_COMMAND, &[]) {
            Ok(_) => Ok(Some(GaiaSession::new(session.stream))),
            Err(_) => {
                on_main(&self.dispatch, close_main)?;
                Ok(None)
            }
        }
    }
}

impl HeadphoneTransport for MacRfcommTransport {
    fn connect(&mut self) -> Result<DeviceInfo, TransportError> {
        if let (Some(_), Some(info)) = (&self.session, &self.info) {
            return Ok(info.clone());
        }
        let found = on_main(&self.dispatch, find_momentum_main)??;

        let cached = self
            .cache
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| s.trim().parse::<u8>().ok());
        let mut order: Vec<u8> = Vec::new();
        for c in found.gaia_channel.into_iter().chain(cached).chain(CHANNELS) {
            if !order.contains(&c) {
                order.push(c);
            }
        }
        // With an advertised GAIA channel, blind probing is pointless (and slow).
        if found.gaia_channel.is_some() {
            order.truncate(1);
        }

        for id in order {
            if let Some(session) = self.try_channel(id)? {
                if let Some(p) = self.cache.as_ref().filter(|_| cached != Some(id)) {
                    let _ = std::fs::write(p, id.to_string());
                }
                let info = DeviceInfo {
                    name: found.name.clone(),
                    address: found.address.clone(),
                    channel: Some(id),
                };
                self.session = Some(session);
                self.info = Some(info.clone());
                return Ok(info);
            }
        }

        // The cached channel may be stale (the headset moves GAIA between
        // connections). Ask the headset again and try the channel it reports now.
        if let Some(fresh) = self.refresh_gaia_channel()?
            && Some(fresh) != found.gaia_channel
            && let Some(session) = self.try_channel(fresh)?
        {
            let info = DeviceInfo {
                name: found.name.clone(),
                address: found.address.clone(),
                channel: Some(fresh),
            };
            self.session = Some(session);
            self.info = Some(info.clone());
            return Ok(info);
        }

        // An advertised GAIA channel that won't open is held by another client
        // (bluetoothd status 911); otherwise nothing spoke GAIA.
        Err(match found.gaia_channel {
            Some(_) => TransportError::ChannelBusy(found.name),
            None => TransportError::NoControlChannel(found.name),
        })
    }

    fn disconnect(&mut self) {
        if self.session.take().is_some() {
            let _ = on_main(&self.dispatch, close_main);
        }
        self.info = None;
    }

    fn is_connected(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(|s| !s.stream.inbox.state.lock().unwrap().closed)
    }

    fn device(&self) -> Option<DeviceInfo> {
        self.info.clone()
    }

    fn request(&mut self, command: u16, payload: &[u8]) -> Result<Vec<u8>, TransportError> {
        if self.session.is_some() && !self.is_connected() {
            self.disconnect();
        }
        let session = self.session.as_mut().ok_or(TransportError::NotConnected)?;
        let result = session.request(command, payload);
        if matches!(result, Err(TransportError::Closed)) {
            self.disconnect();
        }
        result
    }

    fn notifications(&mut self, wait: Duration) -> Result<Vec<Packet>, TransportError> {
        let session = self.session.as_mut().ok_or(TransportError::NotConnected)?;
        let result = session.take_notifications(wait);
        if matches!(result, Err(TransportError::Closed)) {
            self.disconnect();
        }
        result
    }
}

impl Drop for MacRfcommTransport {
    fn drop(&mut self) {
        self.disconnect();
    }
}
