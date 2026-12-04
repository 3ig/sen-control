<img src="src-tauri/icons/128x128@2x.png" width="96" align="right" alt="Sen Control app icon">

# Sen Control

A small, open-source menu-bar app to control Sennheiser MOMENTUM headphones from your computer: noise cancelling, transparency, EQ and presets, and the headset's own settings. It does not need the phone app.

> **Status:** works on **macOS** with the **MOMENTUM 4** (tested on firmware 3.38.3). [Download](#install)
> Other Sennheiser models and Windows/Linux support are the next steps, and **help is very welcome**. See [Contributing](#contributing).
>
> Not affiliated with or endorsed by Sennheiser. The protocol is reverse-engineered.

<p align="center">
  <img src="docs/screenshots/noise-dark.png" width="270" alt="Noise tab in dark mode: Noise Cancelling selected, Adaptive and Transparency controls">
  <img src="docs/screenshots/sound-light.png" width="270" alt="Sound tab in light mode: 5-band EQ with a curve, the Dance preset, Bass Boost and Podcast Mode">
  <img src="docs/screenshots/controls-dark.png" width="270" alt="Controls tab in dark mode: Smart Pause, Touch Controls, On-head Detection, Comfort Call, Auto Power Off">
</p>

## Features

- **Lives in the menu bar.** Click the headphones icon for a compact panel; right-click for quick status, a noise-cancelling toggle and Quit.
<img src="docs/screenshots/connect-light.png" width="230" align="right" alt="Connection screen: Turn on your headphones, with an Open Bluetooth Settings button">

- **Connects by itself.** There's no Connect button. The app connects when your headphones are on and reconnects after they've been off or out of range. When something's in the way, it says so in plain words with one button to fix it: Bluetooth off, permission needed, not paired, headphones off, or in use by another app.
- **Noise:** Noise Cancelling on/off, Adaptive, and a Transparency level.
- **Sound:** a 5-band EQ (63 Hz – 8 kHz, ±6 dB) with a live curve, presets, Bass Boost, and Podcast Mode (Speech Clarity).
- **Controls:**
  - Smart Pause
  - Touch Controls
  - On-head Detection
  - Comfort Call
  - Auto Power Off
- **Shows charging** in the panel and as a bolt on the menu-bar icon.
- **Stays in sync with your phone.** The headphones push changes to the app, so a change made in Sennheiser's phone app shows up instantly. Using both at once works.
- **Looks like your pair.** It reads your headphones' colour and draws an illustration in that finish. Light and dark mode are supported.
- **Demo mode.** Try the app without headphones from the ⋯ menu. It uses a simulated headset that speaks the real protocol.

<br clear="right">

## Install

macOS 11 or later, Apple silicon or Intel.

**One command** (installs or updates to the latest release, then opens the app):

```bash
curl -fsSL https://raw.githubusercontent.com/3ig/sen-control/main/scripts/install.sh | bash
```

**Or download it yourself:**
1. Get `Sen-Control.dmg` from the [latest release](https://github.com/3ig/sen-control/releases/latest).
2. Open it and drag **Sen Control** to Applications.
3. Open the app. The first time, macOS says it can't verify the developer, because the app isn't notarized by Apple yet.
   - Click **Done**.
   - Go to System Settings › Privacy & Security and click **Open Anyway** next to Sen Control.
   - On macOS 14 or earlier, right-click the app and choose **Open** instead.

Then:
- Look for the headphones icon in the menu bar.
- When macOS asks, allow Bluetooth access. After an update it may ask again.
- Make sure your MOMENTUM 4 is paired and connected in System Settings › Bluetooth.

**From source.** You need Node 20+, Rust (via [rustup](https://rustup.rs)) and Xcode Command Line Tools.

```bash
git clone https://github.com/3ig/sen-control.git
cd sen-control
npm install
npm run app            # debug build, opens it
npm run release:mac    # universal release .app and .dmg (needs: rustup target add x86_64-apple-darwin)
```

> Talking to headphones requires a real `.app` started with `open` (as `npm run app` does). macOS stops Bluetooth access for a binary started from a terminal or editor. `npm run tauri dev` is fine for UI work in demo mode.

## How it works

The MOMENTUM 4 speaks **GAIA v3** (a Qualcomm protocol) with Sennheiser's vendor ID `0x0495`, over **Bluetooth Classic RFCOMM**. It does not use BLE.

```
frame:  FF 03 | length u16 | vendor 0x0495 | command u16 | payload      (big-endian)
reply:  command | 0x0100        error: command | 0x0180        pushed: command | 0x0080
```

**Connecting**
- The app finds the paired headset and opens the RFCOMM channel of its SDP "GAIA" service (channel 15 on the M4).
- It reads every setting, then registers for notifications (`0x0007`, one per feature). From then on the headset pushes changes, including ones made on the phone.
- If a headset doesn't accept notifications, the app polls instead.
- If the phone's Sennheiser app is connected at the same time, both stay connected.

**Settings that aren't what they seem**
- **Noise cancelling** is only on/off. The 0–100 slider sets transparency.
- **Podcast Mode** is the headset's Speech Clarity sound mode.
- **The control channel moves.** The headset's GAIA channel changes between connections (15 on one, 2 on the next), and macOS's cached record can be stale. When the cached channel is refused, the app asks the headset again.

All command IDs are in [`src-tauri/src/gaia.rs`](src-tauri/src/gaia.rs).

**macOS details**
- IOBluetooth delivers RFCOMM callbacks on the main thread's run loop, so all Bluetooth calls are dispatched there.
- If `bluetoothd` logs `OI_RFCOMM_Connect failed (status=911)`, another process on the Mac holds the channel. Turning the headphones off and on clears it.

## Contributing

- **Own a different Sennheiser model?** Send a [device report](CONTRIBUTING.md#1-device-reports-no-coding-needed), even if you don't code.
- **Want to add a model?** Start with [docs/multi-model.md](docs/multi-model.md). The ACCENTUM, MOMENTUM 5 and True Wireless models use the same protocol.
- **Windows or Linux?** See [docs/porting.md](docs/porting.md). A platform only needs to provide an RFCOMM byte stream; everything else is shared.
- **Using an AI coding agent?** It should read [AGENTS.md](AGENTS.md).

Full guide: [CONTRIBUTING.md](CONTRIBUTING.md).

## Project layout

| Path | What's there |
|---|---|
| `src-tauri/src/gaia.rs` | framing, decoder, command IDs |
| `src-tauri/src/headset.rs` | typed settings (`Status`) and codecs |
| `src-tauri/src/transport/` | `HeadphoneTransport` trait, plus `macos.rs` (IOBluetooth), `mock.rs` (demo), `stream.rs` (GAIA over any byte stream), `windows.rs` (stub) |
| `src-tauri/src/commands.rs`, `state.rs` | Tauri commands and the background connector |
| `src-tauri/src/tray.rs` | menu-bar icon and popover window |
| `src-tauri/examples/` | read-only probes for hardware testing |
| `src/` | React UI |

## Credits

The protocol work comes from [timmo001/omarchy-momentumctl](https://github.com/timmo001/omarchy-momentumctl) (Apache-2.0) and the projects it credits. Per-model notes draw on [xndbogdan/sennheiser-control](https://github.com/xndbogdan/sennheiser-control), [Ariazonaa/momentum-control](https://github.com/Ariazonaa/momentum-control) and [hatemosphere/hdb630-control-macos](https://github.com/hatemosphere/hdb630-control-macos).

## License

[Apache License 2.0](LICENSE). Sennheiser, MOMENTUM and ACCENTUM are trademarks of their respective owners.
