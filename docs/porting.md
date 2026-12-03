# Porting to Windows and Linux

The headphones speak GAIA v3 over **Bluetooth Classic RFCOMM**, not BLE. Everything above the socket is shared and already cross-platform:
- framing
- request/reply matching
- pushed notifications
- settings and codecs
- the connection state machine
- the UI

A new platform has to provide one thing: a `ByteStream` over an RFCOMM socket to the headset.

```rust
// src-tauri/src/transport/stream.rs
pub trait ByteStream {
    fn write(&mut self, bytes: &[u8]) -> Result<(), TransportError>;
    /// Waits up to `timeout` for bytes; Ok(empty) means nothing arrived yet.
    fn read(&mut self, timeout: Duration) -> Result<Vec<u8>, TransportError>;
}
```

Wrap it in `GaiaSession::new(stream)` and implement `HeadphoneTransport` (`transport/mod.rs`) the way `macos.rs` does:

| Method | Must do |
|---|---|
| `connect()` | Find the paired headset, open RFCOMM, probe with `0x1A05` (`gaia::PROBE_COMMAND`), and return `DeviceInfo`. It's called again while connected, so return early. |
| `disconnect()` | Close the socket. |
| `is_connected()` | Return false once the socket is closed or reset. This is how the app notices the headphones were turned off. |
| `request()` | `session.request(cmd, payload)`. On `TransportError::Closed`, call `disconnect()`. |
| `notifications(wait)` | `session.take_notifications(wait)`. |

Then select it in `transport::live()`, which is `cfg`-gated per OS.

## Map failures to the right error

The UI shows one friendly screen per error kind, so map OS errors carefully:

| Situation | `TransportError` | Screen the user sees |
|---|---|---|
| Adapter missing or powered off | `BluetoothOff` | "Bluetooth is off" + settings button |
| No paired device matches | `NotPaired` | "Connect your headphones" |
| Paired but not connected | `HeadsetOff(name)` | "Turn on your headphones" (auto-retries) |
| OS refused Bluetooth access | `PermissionDenied` / `PermissionPending` | permission screens |
| Socket busy (another app holds the channel) | `ChannelBusy(detail)` | "Headphones are busy" |
| Connected but GAIA never answered | `NoControlChannel(detail)` | "Can't reach the controls" |

The connector retries on its own. `connect()` must be quick to fail (a few seconds at most) and must not block forever.

## Finding the channel

- The GAIA service is in the headset's SDP record with UUID `a2129ff3-081b-4c45-8afe-469d9c4842ec` (the M4 advertises it as "GAIA").
- On the M4 it's RFCOMM channel 15, but it can change after re-pairing on some models, so look it up instead of hardcoding it.
- Fallback: probe `gaia::CHANNELS` in order with `0x1A05`. This is what `omarchy-momentumctl` does on Linux.

## Windows

**Socket: Winsock RFCOMM**, using the [`windows`](https://crates.io/crates/windows) crate with the `Win32_Networking_WinSock` and `Win32_Devices_Bluetooth` features:
- `socket(AF_BTH, SOCK_STREAM, BTHPROTO_RFCOMM)`.
- Connect with `SOCKADDR_BTH { btAddr, serviceClassId: GAIA_UUID, port: 0 }`. With `port = 0` and a service class ID, Windows does the SDP lookup for you.
- Timeouts: use `setsockopt(SO_RCVTIMEO)`, or `select`/`WSAPoll` for `read(timeout)`.
- No main-thread rule, unlike IOBluetooth on macOS. A plain blocking socket on the caller's thread is fine.

**Finding the device:**
- `BluetoothFindFirstDevice` / `BluetoothFindNextDevice`, with `fReturnRemembered` and `fReturnConnected` to tell "paired" from "connected".
- Or WinRT: `Windows.Devices.Bluetooth.BluetoothDevice` plus `GetRfcommServicesForIdAsync(RfcommServiceId::FromUuid(GAIA_UUID))`. That gives you a `StreamSocket` directly.

**Bluetooth off:** `BluetoothFindFirstRadio` returns nothing, or the radio is disabled.

**App shell:**
- The taskbar is usually at the **bottom**, so `tray::show_popover` must open the panel *above* the icon. Today it always opens below.
- `windowEffects: popover` is macOS-only. Use `mica` or `acrylic` on Windows, or none.
- `open_settings` already maps `bluetooth` to `ms-settings:bluetooth`.

## Linux

**Socket: BlueZ RFCOMM.** The easiest route is the [`bluer`](https://crates.io/crates/bluer) crate with the `rfcomm` feature (Tokio based, needs `libdbus-1-dev`):
- Devices: `Session::new()`, then `default_adapter()`, `device_addresses()`, and `Device::{name, is_paired, is_connected}`.
- Adapter power: `Adapter::is_powered()` maps to `BluetoothOff`.
- Socket: `bluer::rfcomm::Stream::connect(SocketAddr::new(addr, channel))`.
- SDP: BlueZ exposes service UUIDs over D-Bus, but not channel numbers. Probe `gaia::CHANNELS`, or register a profile for the GAIA UUID with `ProfileManager1`.
- Without bluer: raw `libc::socket(AF_BLUETOOTH, SOCK_STREAM, BTPROTO_RFCOMM)` with a hand-written `sockaddr_rc { rc_family, rc_bdaddr (byte-reversed), rc_channel }`. This is what [omarchy-momentumctl](https://github.com/timmo001/omarchy-momentumctl) does (TypeScript), and it's the best working reference.

`ByteStream::read(timeout)` can wrap the async stream with `tokio::time::timeout` on a small runtime, or use a blocking socket with `poll`.

**App shell:**
- Tauri's tray uses AppIndicator, which **doesn't deliver left-click events**. Open the panel from the tray *menu* ("Open Sen Control" already exists) and position it near the top-right.
- No window vibrancy, and `transparent` windows depend on the compositor. Expect to use an opaque background.
- `open_settings`: there's no universal deep link. Try `gnome-control-center bluetooth` or `blueman-manager`, or hide the button.

## Testing a port

1. `cargo test` covers framing, decoder, codecs, notifications and a full mock round-trip. It must pass on your OS (CI runs Windows and Linux).
2. Run demo mode (⋯ menu) to check the app shell: tray, panel position, resizing.
3. With headphones:
   - connect
   - read status
   - toggle noise cancelling
   - change a setting from the phone app (it should appear instantly)
   - turn the headphones off and on (the app should notice and reconnect)
4. In the PR, list the OS version, the headset model and firmware, and what you tried.
