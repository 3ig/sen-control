//! Tauri commands. Each one runs its Bluetooth I/O on a blocking thread,
//! holds the single transport lock (one request in flight, like upstream's
//! lock file), and returns the fresh [`Snapshot`], which is also broadcast.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::gaia;
use crate::headset::{self, EQ_BANDS, HeadsetError, SoundMode, Switch};
use std::time::{Duration, Instant};

use crate::state::{AppState, Inner, Link, Mode, Snapshot};
use crate::transport::TransportError;
use crate::tray;

pub const SNAPSHOT_EVENT: &str = "headset://snapshot";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub kind: &'static str,
    pub message: String,
}

impl From<HeadsetError> for CommandError {
    fn from(e: HeadsetError) -> Self {
        let kind = match &e {
            HeadsetError::Transport(t) => match t {
                TransportError::NotConnected => "notConnected",
                TransportError::BluetoothOff => "bluetoothOff",
                TransportError::PermissionPending => "permissionPending",
                TransportError::PermissionDenied => "permissionDenied",
                TransportError::NotPaired => "notPaired",
                TransportError::HeadsetOff(_) => "headsetOff",
                TransportError::ChannelBusy(_) => "channelBusy",
                TransportError::NoControlChannel(_) => "noControlChannel",
                TransportError::Rejected(_) => "unsupported",
                TransportError::Timeout => "timeout",
                TransportError::Closed => "closed",
                TransportError::Io(_) => "io",
                TransportError::Unsupported(_) => "platform",
            },
            HeadsetError::ShortReply(_) => "protocol",
            HeadsetError::InvalidValue(_) => "invalid",
        };
        Self {
            kind,
            message: e.to_string(),
        }
    }
}

type CmdResult = Result<Snapshot, CommandError>;

pub fn broadcast(app: &AppHandle, snapshot: &Snapshot) {
    let _ = app.emit(SNAPSHOT_EVENT, snapshot);
    tray::update(app, snapshot);
}

/// Runs `f` with the transport locked, on a blocking thread.
pub async fn with_headset<F>(app: AppHandle, f: F) -> CmdResult
where
    F: FnOnce(&mut Inner) -> Result<(), HeadsetError> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut inner = state.inner.lock();
        let result = f(&mut inner);
        if !inner.transport.is_connected() {
            inner.status = None;
        }
        let snapshot = inner.snapshot();
        drop(inner);
        broadcast(&app, &snapshot);
        result.map(|_| snapshot).map_err(Into::into)
    })
    .await
    .map_err(|e| CommandError {
        kind: "internal",
        message: e.to_string(),
    })?
}

fn patch(inner: &mut Inner, f: impl FnOnce(&mut headset::Status)) {
    if let Some(s) = inner.status.as_mut() {
        f(s);
    }
}

#[tauri::command]
pub async fn get_snapshot(app: AppHandle) -> CmdResult {
    with_headset(app, |_| Ok(())).await
}

#[tauri::command]
pub async fn set_mode(app: AppHandle, mode: Mode) -> CmdResult {
    let fresh = app.state::<AppState>().make_transport(mode);
    with_headset(app, move |i| {
        if i.mode != mode {
            i.transport.disconnect();
            i.transport = fresh;
            i.mode = mode;
            i.status = None;
            i.link = Link::Searching;
            i.next_attempt = Instant::now();
            i.push = false;
        }
        Ok(())
    })
    .await
}

/// Asks the headset to push changes for every feature we show. Returns
/// whether it accepted any (older firmware may reject them all).
fn register_notifications(t: &mut dyn crate::transport::HeadphoneTransport) -> bool {
    let mut any = false;
    for feature in gaia::NOTIFY_FEATURES {
        any |= t
            .request(gaia::cmd::REGISTER_NOTIFICATION, &[feature])
            .is_ok();
    }
    any
}

/// One connection attempt; updates `link` and schedules the next retry.
fn attempt(i: &mut Inner) {
    let result = i
        .transport
        .connect()
        .map_err(HeadsetError::from)
        .and_then(|_| {
            let push = register_notifications(&mut *i.transport);
            let status = headset::status(&mut *i.transport)?;
            // Registering makes the headset push every current value once; the
            // full read above already has them.
            let _ = i.transport.notifications(Duration::ZERO);
            Ok((status, push))
        });
    match result {
        Ok((status, push)) => {
            i.status = Some(status);
            i.link = Link::Connected;
            i.push = push;
        }
        Err(e) => {
            i.status = None;
            let err = CommandError::from(e);
            let device = i.transport.device().map(|d| d.name);
            let (kind, retry) = match err.kind {
                "permissionPending" => ("permissionPending", 1),
                "bluetoothOff" | "headsetOff" => (err.kind, 2),
                "notPaired" | "permissionDenied" => (err.kind, 3),
                "channelBusy" => ("channelBusy", 4),
                "noControlChannel" => ("noControlChannel", 8),
                "platform" => ("platform", 3600),
                _ => ("error", 4),
            };
            i.link = Link::Problem {
                kind,
                device,
                detail: err.message,
            };
            i.next_attempt = Instant::now() + Duration::from_secs(retry);
        }
    }
}

/// "Try again": connect now instead of waiting for the next retry.
#[tauri::command]
pub async fn reconnect(app: AppHandle) -> CmdResult {
    with_headset(app, |i| {
        if !i.transport.is_connected() {
            i.link = Link::Searching;
            attempt(i);
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn disconnect(app: AppHandle) -> CmdResult {
    with_headset(app, |i| {
        i.transport.disconnect();
        i.status = None;
        i.link = Link::Searching;
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}

/// Opens the OS Bluetooth (or Bluetooth privacy) settings. Only these fixed
/// destinations are allowed.
#[tauri::command]
pub fn open_settings(pane: String) -> Result<(), CommandError> {
    use std::process::Command;
    let invalid = || CommandError {
        kind: "invalid",
        message: format!("unknown pane {pane}"),
    };

    #[cfg(target_os = "macos")]
    let mut cmd = {
        let url = match pane.as_str() {
            "bluetooth" => "x-apple.systempreferences:com.apple.BluetoothSettings",
            "privacy" => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_Bluetooth"
            }
            _ => return Err(invalid()),
        };
        let mut c = Command::new("open");
        c.arg(url);
        c
    };
    #[cfg(windows)]
    let mut cmd = {
        if !matches!(pane.as_str(), "bluetooth" | "privacy") {
            return Err(invalid());
        }
        let mut c = Command::new("cmd");
        c.args(["/C", "start", "", "ms-settings:bluetooth"]);
        c
    };
    // Linux has no standard deep link; GNOME's Bluetooth panel is the most
    // common. Ports to other desktops are welcome (see docs/porting.md).
    #[cfg(not(any(target_os = "macos", windows)))]
    let mut cmd = {
        if !matches!(pane.as_str(), "bluetooth" | "privacy") {
            return Err(invalid());
        }
        let mut c = Command::new("gnome-control-center");
        c.arg("bluetooth");
        c
    };

    cmd.spawn().map(|_| ()).map_err(|e| CommandError {
        kind: "io",
        message: e.to_string(),
    })
}

#[tauri::command]
pub async fn refresh(app: AppHandle) -> CmdResult {
    with_headset(app, |i| {
        i.status = Some(headset::status(&mut *i.transport)?);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn set_anc(app: AppHandle, on: bool) -> CmdResult {
    with_headset(app, move |i| {
        headset::set_anc(&mut *i.transport, on)?;
        patch(i, |s| s.anc = on);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn set_adaptive(app: AppHandle, on: bool) -> CmdResult {
    with_headset(app, move |i| {
        headset::set_adaptive(&mut *i.transport, on)?;
        patch(i, |s| s.adaptive = Some(on));
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn set_transparency(app: AppHandle, level: u8) -> CmdResult {
    with_headset(app, move |i| {
        headset::set_transparency(&mut *i.transport, level)?;
        patch(i, |s| s.transparency = Some(level));
        Ok(())
    })
    .await
}

fn patch_eq(s: &mut headset::Status, gains: [f32; EQ_BANDS]) {
    s.eq_preset = headset::matching_preset(&gains);
    s.eq = Some(gains);
}

#[tauri::command]
pub async fn set_eq_band(app: AppHandle, band: usize, gain: f32) -> CmdResult {
    with_headset(app, move |i| {
        headset::set_eq_band(&mut *i.transport, band, gain)?;
        patch(i, |s| {
            let mut gains = s.eq.unwrap_or_default();
            gains[band] = gain;
            patch_eq(s, gains);
        });
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn set_eq(app: AppHandle, gains: [f32; EQ_BANDS]) -> CmdResult {
    with_headset(app, move |i| {
        headset::set_eq(&mut *i.transport, &gains)?;
        patch(i, |s| patch_eq(s, gains));
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn apply_preset(app: AppHandle, name: String) -> CmdResult {
    let gains = headset::preset(&name).ok_or_else(|| CommandError {
        kind: "invalid",
        message: format!("unknown preset {name}"),
    })?;
    set_eq(app, gains).await
}

#[tauri::command]
pub async fn set_switch(app: AppHandle, name: Switch, on: bool) -> CmdResult {
    with_headset(app, move |i| {
        headset::set_switch(&mut *i.transport, name, on)?;
        patch(i, |s| {
            let field = match name {
                Switch::BassBoost => &mut s.bass_boost,
                Switch::SmartPause => &mut s.smart_pause,
                Switch::OnHeadDetection => &mut s.on_head_detection,
                Switch::AutoAnswer => &mut s.auto_answer,
                Switch::ComfortCall => &mut s.comfort_call,
            };
            *field = Some(on);
        });
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn set_touch_controls(app: AppHandle, on: bool) -> CmdResult {
    with_headset(app, move |i| {
        headset::set_touch_controls(&mut *i.transport, on)?;
        patch(i, |s| s.touch_controls = Some(on));
        Ok(())
    })
    .await
}

/// `speech` = Speech Clarity, shown as "Podcast mode" in the UI.
#[tauri::command]
pub async fn set_sound_mode(app: AppHandle, mode: SoundMode) -> CmdResult {
    with_headset(app, move |i| {
        headset::set_sound_mode(&mut *i.transport, mode)?;
        patch(i, |s| s.sound_mode = Some(mode));
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn set_auto_power_off(app: AppHandle, minutes: u16) -> CmdResult {
    with_headset(app, move |i| {
        headset::set_auto_power_off(&mut *i.transport, minutes)?;
        patch(i, |s| s.auto_power_off = Some(minutes));
        Ok(())
    })
    .await
}

/// Background connector, called about once a second: connects when needed,
/// notices a dropped link, and refreshes the battery while connected.
/// How often the connector runs.
pub const TICK: Duration = Duration::from_millis(250);
/// Battery poll when the headset doesn't push changes.
const BATTERY_POLL: Duration = Duration::from_secs(15);
/// Safety-net battery poll when it does.
const BATTERY_POLL_PUSH: Duration = Duration::from_secs(60);
/// Without push: re-read every setting this often while the panel is open, so
/// changes made elsewhere (e.g. the phone app) show up.
const SYNC_POLL: Duration = Duration::from_secs(3);

/// One connector step (`n` counts ticks). Applies pushed notifications, polls
/// as a fallback, notices disconnects and reconnects when due.
pub fn tick(app: &AppHandle, n: u32, panel_open: bool) {
    let every = |d: Duration| n.is_multiple_of((d.as_millis() / TICK.as_millis()).max(1) as u32);
    let state = app.state::<AppState>();
    let Some(mut inner) = state.inner.try_lock() else {
        return;
    };
    let before = inner.snapshot();
    let live = inner.transport.is_connected() && inner.status.is_some();

    let (mut poll_all, mut poll_battery) = (false, false);
    if live && inner.push {
        // Something changed on the headset (from the phone, its buttons, or
        // our own write echoed back): re-read what that feature covers.
        match inner.transport.notifications(Duration::ZERO) {
            Ok(pushed) if pushed.is_empty() => {}
            Ok(pushed) if pushed.iter().all(|p| gaia::feature_of(p.command) == 3) => {
                poll_battery = true;
            }
            Ok(_) => poll_all = true,
            Err(_) => {}
        }
        poll_battery |= every(BATTERY_POLL_PUSH);
    } else if live {
        poll_all = panel_open && every(SYNC_POLL);
        poll_battery = every(BATTERY_POLL);
    }

    if poll_all && live {
        match headset::status(&mut *inner.transport) {
            Ok(status) => inner.status = Some(status),
            Err(_) if !inner.transport.is_connected() => {}
            Err(_) => return,
        }
    } else if poll_battery && live {
        match headset::battery(&mut *inner.transport) {
            Ok(level) => {
                let charging = headset::charging(&mut *inner.transport).ok().flatten();
                patch(&mut inner, |s| {
                    s.battery = level;
                    s.charging = charging;
                });
            }
            Err(_) if !inner.transport.is_connected() => {}
            Err(_) => return,
        }
    }

    if !inner.transport.is_connected() {
        if inner.link == Link::Connected {
            // Headphones went away (turned off, out of range…).
            inner.status = None;
            inner.push = false;
            inner.link = Link::Searching;
            inner.next_attempt = Instant::now() + Duration::from_secs(1);
        } else if Instant::now() >= inner.next_attempt {
            attempt(&mut inner);
        }
    }

    let after = inner.snapshot();
    drop(inner);
    if serde_json::to_value(&before).ok() != serde_json::to_value(&after).ok() {
        broadcast(app, &after);
    }
}
