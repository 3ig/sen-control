# Contributing to Sen Control

Thanks for helping. Sen Control is a small menu-bar app for Sennheiser headphones. It's tested on one model (MOMENTUM 4) and one OS (macOS). The most useful contributions take it beyond that:

1. **Device reports** for other Sennheiser models (no coding needed)
2. **New headphone models** in the code
3. **Windows and Linux** Bluetooth transports
4. Bug fixes and UI polish

AI coding agents: also read [AGENTS.md](AGENTS.md).

## Ground rules

- **Never send a command to real headphones unless a source shows it.** Commands come from published projects or from captured traffic. Don't guess IDs and see what happens: a wrong *set* command could change settings or worse. Use the read-only probes first (see [Device reports](#1-device-reports-no-coding-needed)).
- **Cite your source.** Put the project link or capture in the PR description, and next to new command IDs in `gaia.rs`.
- **Say what you tested on hardware**: model, firmware and OS. "Compiles" and "tested on my ACCENTUM Plus, fw 3.16.4" are both fine; just say which.
- Keep PRs focused: one model, one platform or one feature per PR.
- This project is not affiliated with Sennheiser. Don't add Sennheiser logos, product photos or copied app assets.

## Setup

You need Node 20+, Rust (stable, via [rustup](https://rustup.rs)), and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your OS.

```bash
npm install
npm run tauri dev       # app with hot reload; use demo mode (⋯ menu) unless on macOS with real headphones
npm run dev             # UI only, in a browser, with a fake headset
```

macOS with real headphones:

```bash
npm run app             # builds a debug .app and opens it
```

macOS only lets an app use Bluetooth if it was launched as a proper `.app`. A binary started from a terminal or editor gets killed. See the README.

Browser preview tricks: `http://localhost:1420/?state=headsetOff` shows any connection screen (`bluetoothOff`, `permissionDenied`, `notPaired`, `channelBusy`, …). `?model=M4AEBT%20Denim` previews a colour.

## Before you open a PR

```bash
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cd .. && npm run build   # type-check + bundle the UI
```

CI runs these on macOS, Windows and Linux.

## Project map

```
src-tauri/src/
  gaia.rs            GAIA v3 framing, decoder, command IDs        ← protocol constants live here
  headset.rs         typed settings (Status), payload codecs, setters
  transport/
    mod.rs           HeadphoneTransport trait + per-OS selection  ← new platforms plug in here
    stream.rs        GAIA request/reply + notifications over any ByteStream
    mock.rs          simulated headset (demo mode, tests)
    macos.rs         IOBluetooth RFCOMM (the only real transport today)
    windows.rs       stub
  state.rs           connection state machine (Searching / Connected / Problem)
  commands.rs        Tauri commands + the background connector tick
  tray.rs            menu-bar icon and popover window
src-tauri/examples/  live_probe (read-only status dump), notify_probe (prints pushed updates)
src/                 React UI (App.tsx, components/, styles.css)
docs/                multi-model.md, porting.md
```

How a setting flows:
1. The UI calls `api.setAnc(true)` (`src/api.ts`).
2. That runs the Tauri command `set_anc` (`commands.rs`).
3. Which calls `headset::set_anc`.
4. Which calls `transport.request(0x1A04, [1])`.
5. The transport sends the GAIA frame `FF 03 00 01 04 95 1A 04 01`.

The headset also **pushes** changes (`cmd | 0x0080`) once registered. The connector re-reads settings when one arrives, which keeps changes from the phone app in sync.

## 1. Device reports (no coding needed)

Do you own a Sennheiser model other than the MOMENTUM 4? A report tells us what it supports.

On macOS:

1. Build the read-only probe:
   ```bash
   cd src-tauri && cargo build --example live_probe
   ```
2. Wrap it in an `.app`. Copy `src-tauri/Info.plist`'s Bluetooth usage string into a minimal `Info.plist`, then ad-hoc sign it with `codesign -s - --force`.
3. Start it with:
   ```bash
   open -W -n --stdout out.txt Probe.app
   ```
   The probe only *reads*.

Then open a **Device report** issue with:
- the output
- the model and colour
- the firmware
- the Bluetooth name

Reports from other platforms help too, for example captures from [omarchy-momentumctl](https://github.com/timmo001/omarchy-momentumctl) on Linux.

## 2. Adding a headphone model

Start with [docs/multi-model.md](docs/multi-model.md). It lists which models share the MOMENTUM 4's protocol, and what differs per model. Those are mostly *capabilities*:
- EQ band count
- noise modes
- earbud and case batteries
- which switches exist

Suggested order of work:
1. **Discovery.** Make sure the device is found. Today the app matches names containing `MOMENTUM`. Matching on the GAIA SDP UUID is the planned fix.
2. **Model ID.** Read `0x1206` (e.g. `ACPAEBT Black`) and map the prefix to a model.
3. **Capabilities.** Describe what the model has. Keep the existing rule: a setting whose *get* is rejected is hidden. That covers anything a table misses.
4. **Codecs.** Add payload codecs to `headset.rs`, each with a **byte-exact unit test** (see the tests in `gaia.rs` and `headset.rs`).
5. **Mock.** Teach `mock.rs` the model, so demo mode and tests cover it.
6. **UI.** Render only what the model supports.

## 3. Windows and Linux

See [docs/porting.md](docs/porting.md). In short, a platform only has to provide a `ByteStream`: write bytes, and read with a timeout over an RFCOMM socket. Framing, request matching, notifications, settings and the whole UI are shared.

## 4. UI

- The panel is 400 px wide and sizes its height to the current tab.
- Check light and dark mode (⋯ → Appearance) and demo mode.
- Keep copy plain: the audience is "average Joe", not engineers.
- If the UI changes visibly, regenerate the README screenshots: run `npm run dev`, then `scripts/screenshots.sh` (needs Chrome).
- Don't use raw error strings in the UI. Map them to a friendly message instead (see `screenFor` in `App.tsx`).

## Releasing (maintainers)

1. Bump `version` in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `package.json`.
2. Commit, then tag and push:
   ```bash
   git tag v0.2.0 && git push origin v0.2.0
   ```
3. The Release workflow builds a universal, ad-hoc signed `Sen-Control.dmg` and publishes it. The install script always fetches the latest release.

The app is not notarized, because there's no Apple Developer ID yet. To switch later:
- set `bundle.macOS.signingIdentity` to the Developer ID
- add the `APPLE_*` signing and notarization secrets to the workflow

## Commits and licensing

- Write clear commit messages: an imperative subject, plus a body explaining the why when it isn't obvious.
- By contributing, you agree your contribution is licensed under the [Apache License 2.0](LICENSE).
- Don't copy code from GPL/AGPL projects such as Gadgetbridge. Reading them to understand a protocol is fine. Reimplement it from that understanding and credit the project.
