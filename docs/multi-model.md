# Supporting other Sennheiser models

Status: evaluation. Only the MOMENTUM 4 has been tested on hardware.

Sources:
- [xndbogdan/sennheiser-control](https://github.com/xndbogdan/sennheiser-control): per-model capability tables built from the Smart Control 4.9.4 app. Tested only on an M4.
- [Ariazonaa/momentum-control](https://github.com/Ariazonaa/momentum-control): MOMENTUM 5, tested on hardware.
- [hatemosphere/hdb630-control-macos](https://github.com/hatemosphere/hdb630-control-macos): HDB 630, native macOS. Its SDP and notification docs are worth reading.
- [Gadgetbridge](https://codeberg.org/Freeyourgadget/Gadgetbridge): MOMENTUM 3 and older models. It is AGPL, so read it for reference only and don't copy code.

## Which models fit

| Model | Transport | Fit | Main differences from the M4 |
|---|---|---|---|
| ACCENTUM Plus | RFCOMM GAIA v3, 0x0495 | Easy | No "ANC off". Touch lock needs fw ≥ 3.14.6, EQ Gen2 needs fw ≥ 3.16.4. |
| ACCENTUM Wireless | same | Easy | ANC is always on. No adaptive mode and no transparency slider: transparency is an on/off switch (0x1804). No on-head detection, touch lock or Comfort Call. EQ bands are 50/250/800/3k/8k. |
| MOMENTUM 5 | same | Medium | **8-band EQ** (90/325/1.5k/2.5k/4.5k/8k/13k/16k). Anti-wind is Off/Max only. Adds immersive audio and head tracking. |
| MOMENTUM True Wireless 3 / 4, ACCENTUM True Wireless | same | Medium | Battery comes back as `[left, right, case]` (0 or 255 means not reporting), with charging per bud. Noise control is Off / ANC / Outdoor plus a transparency switch. No on-head detection. MTW3: fw ≥ 2.11.26, and EQ Gen1 only. |
| MOMENTUM Sport | same | Medium | Noise control is ANC / Outdoor / Transparency, with no "off". Touch lock uses a different property. Heart-rate and other sport features are out of scope. |
| HDB 630 | same | Medium | Same frames. The RFCOMM channel can change after re-pairing, so it must be read from SDP. |
| MOMENTUM 3 | Proprietary "Nautilus" (`EB FE`, CRC-8) | Hard | A second protocol implementation. |
| CX / CX Plus / Sport True Wireless | BLE only | Hard | A BLE transport (CoreBluetooth) is needed on top of the same GAIA framing. |
| MTW 1/2, PXC 550, HD 450BT | Legacy GAIA / unknown | Skip | No open implementation to work from. |

The models in the "Easy" and "Medium" rows use the M4's frame format and command IDs. Supporting them is mainly about **capabilities**, not protocol.

## What would change in the app

1. **Device discovery** (`transport/macos.rs`)
   - Today: matches a paired device whose name contains `MOMENTUM`.
   - Change: match any paired device whose SDP record has the GAIA UUID (`a2129ff3-081b-4c45-8afe-469d9c4842ec`), with names as a fallback. Users rename headphones, and ACCENTUM and HDB names don't contain "MOMENTUM".
   - When more than one is connected, prefer the most recently connected one, and add a device picker to the ⋯ menu.
2. **Model identification** (already started)
   - `0x1206` returns e.g. `M4AEBT Black`, where the prefix is the model and the rest is the colour. The app now reads it and uses the colour for the illustration.
   - Next: parse the prefix into a `Model` enum (`M4AEBT`, `M5AEBT`, `ACPAEBT`, `ACAEBT`, `MTW3`, `MTW4`, `ATW1`, `MSPORT1`, …), with an `Unknown` fallback.
3. **Capabilities** (`headset.rs`)
   - Add a `Capabilities` struct per model and firmware: EQ band count and labels, noise modes, whether a transparency slider exists, battery layout (single, or buds plus case), and which switches exist.
   - Keep today's rule that a rejected get means the setting is hidden. It handles anything a table misses.
   - Gate the firmware-dependent commands by `0x1201`.
4. **Status model**
   - `eq: Vec<f32>` sized to the band count, instead of 5 bands.
   - `battery` becomes an enum: `Single(u8)` or `Buds { left, right, case }`.
   - `noise` becomes a mode enum (`Off | Anc | Adaptive | Outdoor | Transparency`), instead of `anc: bool` plus flags.
   - EQ presets become per-model data (the ACCENTUM bands differ).
5. **UI**
   - The noise tiles render whatever modes the model has (2–3 tiles).
   - The EQ draws N bands. The curve already scales to any count.
   - True Wireless models get a battery row for each bud and the case.
   - Hero art: earbuds models need their own illustration. The rest only need a colour palette. The per-model rated hours replace the M4's hard-coded 60 h.
6. **Push updates instead of polling** (applies to all models)
   - Send `0x0495:0x0007 [featureId]` once per feature after connecting. Features: 2 device, 3 battery, 4 audio, 10 device mgmt, 11 MMI, 12 transparent hearing, 13 ANC, and 8 user EQ.
   - After that the headset pushes changes as `cmd | 0x0080`. Then:
     - Changes made in the phone app appear at once, without the 3 s poll while the panel is open.
     - Battery updates arrive without the 15 s poll.
   - This needs a reader that applies unsolicited packets to `Status`. Today `GaiaSession` only queues them.
   - **Done for the M4** (fw 3.38.3): all 8 features accept registration, and the headset pushes `GET | 0x0080` packets. It hasn't been tested on other models yet.
7. **Windows**: unaffected. All of this sits above the `HeadphoneTransport` trait.

## Suggested order

1. ~~Notifications (point 6).~~ Done.
2. Discovery by SDP UUID, plus the model enum and capabilities, starting with ACCENTUM Plus and ACCENTUM Wireless. These are the smallest change from the M4.
3. MOMENTUM 5 (N-band EQ).
4. True Wireless family (battery layout, earbud art).
5. MOMENTUM 3 and BLE-only models only if there's demand, since each needs a new transport or protocol.

Each model needs someone with the hardware to confirm it. The capability tables come from a decompiled app, not from tests.
