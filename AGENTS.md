# Notes for AI coding agents

Read [CONTRIBUTING.md](CONTRIBUTING.md) first. This file adds the things that trip agents up in this repo.

## Hard rules

- **Never invent GAIA command IDs or payload layouts.** Every command in `src-tauri/src/gaia.rs` needs a source: a linked project, a capture, or a hardware test. If you can't cite one, stop and say so. Don't "try" a set command against real headphones.
- **Don't send writes to real hardware to explore.** Use `examples/live_probe.rs` (read-only) or `examples/notify_probe.rs` (registers notifications, then only listens).
- **Every new codec gets a byte-exact test**, in the style of the existing tests in `gaia.rs` and `headset.rs`: build the frame, then compare it to a hex string.
- **Only report hardware results you actually got.** "Compiles and unit tests pass" is not "works on an ACCENTUM".
- No Sennheiser logos, product photos or app assets. The headphone art is an original SVG (`src/components/HeadphonesArt.tsx`).
- Don't copy code from GPL/AGPL projects (e.g. Gadgetbridge) into this Apache-2.0 repo.

## Verify your change

```bash
cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
cd .. && npm run build
```

For UI changes:
1. Run `npm run dev` and open `http://localhost:1420` at **400×640**. Without Tauri the browser uses `src/devMock.ts`.
2. Check dark and light mode.
3. Check all three tabs: Noise, Sound, Controls.
4. Check the connection screens with `?state=<kind>`. The kinds are listed in `ProblemKind` in `src/api.ts`.

## macOS gotchas (they cost hours)

- **Bluetooth needs a real `.app` launched with `open`.** macOS TCC blames a Bluetooth-using process on the app that launched it. Started from your shell, terminal or IDE, it gets killed ("attempted to access privacy-sensitive data without a usage description"). Use `npm run app`. For the probes, wrap the example binary in a minimal `.app` with `NSBluetoothAlwaysUsageDescription`, ad-hoc sign it, and run `open -W -n --stdout out.txt X.app`.
- **IOBluetooth delivers RFCOMM callbacks on the main thread's run loop.** All IOBluetooth calls go through `MainDispatcher` (`transport/mod.rs`). Blocking waits happen off the main thread. Never block the main thread waiting for Bluetooth data: it deadlocks.
- In zsh, `log` is a shell builtin. Use `/usr/bin/log show --predicate 'process == "bluetoothd"'` to read Bluetooth logs.
- `OI_RFCOMM_Connect failed (status=911)` in the bluetoothd log means another client on *this Mac* holds the RFCOMM channel. That could be a second app instance, a crashed process, or a browser using Web Serial. Only one local process can open it. Quit the app before running a probe.
- `requestAnimationFrame` (and sometimes `ResizeObserver`) is paused while the popover is hidden. Don't rely on it for work that must happen while the panel is closed.

## Architecture in one paragraph

- `HeadphoneTransport` (per OS) moves GAIA frames.
- `headset.rs` turns them into a typed `Status` and setters.
- `state.rs` + `commands.rs::tick` run a background connector on a 250 ms tick:
  - It connects and retries with friendly `Link::Problem` kinds.
  - It registers for pushed notifications and re-reads settings when one arrives.
  - It falls back to polling if the headset won't push.
- Every change is broadcast to the UI as a `Snapshot` (`headset://snapshot`) and mirrored in the tray menu.
- The React UI applies changes optimistically and rolls them back if the command fails.
- The window is a borderless popover anchored under the menu-bar icon. Its height follows the active tab (`useFitWindow` in `App.tsx`).

## Where work is wanted

- Other models: [docs/multi-model.md](docs/multi-model.md)
- Windows and Linux transports: [docs/porting.md](docs/porting.md)
