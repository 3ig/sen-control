//! Sennheiser's GAIA framing for the Momentum 4, as used over RFCOMM.
//!
//! Ported from `timmo001/omarchy-momentumctl` (`src/Gaia.ts`, Apache-2.0).
//! Every frame is big-endian:
//!
//! ```text
//! FF 03 | len: u16 (payload only) | vendor: u16 (0x0495) | command: u16 | payload
//! ```
//!
//! A reply to `command` comes back as `command | 0x0100` (0x1A05 → 0x1B05); a rejection (usually
//! an unsupported command on this firmware) as `command | 0x0180` (→ 0x1B85).

pub const MAGIC: [u8; 2] = [0xFF, 0x03];
pub const VENDOR_SENNHEISER: u16 = 0x0495;
pub const HEADER_LEN: usize = 8;

/// Bit set on the command ID of a successful reply.
pub const REPLY_BIT: u16 = 0x0100;
/// Bits set on the command ID of an error reply.
pub const ERROR_BITS: u16 = 0x0180;
/// Set on packets the headset pushes on its own (after registration).
pub const NOTIFY_BIT: u16 = 0x0080;

/// GAIA v3 command id layout: feature (7 bits) | type (2 bits) | command (7 bits).
pub fn feature_of(command: u16) -> u8 {
    (command >> 9) as u8
}

pub fn is_notification(command: u16) -> bool {
    command & ERROR_BITS == NOTIFY_BIT
}

/// Features to register for pushed updates: device, battery, audio, user EQ,
/// device management, MMI (touch), transparent hearing, ANC.
pub const NOTIFY_FEATURES: [u8; 8] = [2, 3, 4, 8, 10, 11, 12, 13];

/// GAIA is not always advertised over SDP, so these RFCOMM channels are probed
/// in this order (a cached channel is tried first).
pub const CHANNELS: [u8; 14] = [1, 15, 2, 14, 12, 3, 4, 5, 6, 7, 8, 9, 10, 11];

/// Sent after opening a channel to check that it speaks GAIA.
pub const PROBE_COMMAND: u16 = cmd::GET_ANC;

/// Command IDs, from `src/Headset.ts`.
pub mod cmd {
    /// Payload `[feature]`: start pushing that feature's changes.
    pub const REGISTER_NOTIFICATION: u16 = 0x0007;
    pub const BATTERY: u16 = 0x0603;
    /// `Battery_ChargingStatus`: one byte per battery, 0 not charging, 1 charging,
    /// 2 full. Pushed as 0x0682. Source: xndbogdan/sennheiser-control PROTOCOL.md §4.3.
    pub const CHARGING: u16 = 0x0602;

    pub const GET_ANC: u16 = 0x1A05;
    pub const SET_ANC: u16 = 0x1A04;
    pub const GET_TRANSPARENCY: u16 = 0x1A03;
    pub const SET_TRANSPARENCY: u16 = 0x1A02;
    /// (id, value) table; index 1 = anti-wind, index 5 = adaptive.
    pub const GET_NOISE_TABLE: u16 = 0x1A01;
    pub const SET_NOISE_TABLE: u16 = 0x1A00;

    /// A "disabled" flag: 0 means the touch controls are on.
    pub const GET_TOUCH_CONTROLS: u16 = 0x1607;
    pub const SET_TOUCH_CONTROLS: u16 = 0x1606;

    /// Payload `[0, secs: u16]`; the getter takes a `0` index byte.
    pub const GET_AUTO_POWER_OFF: u16 = 0x0601;
    pub const SET_AUTO_POWER_OFF: u16 = 0x0600;

    /// Reply: three u16s (major, minor, patch).
    pub const FIRMWARE: u16 = 0x1201;
    /// Model id string, e.g. `M4AEBT Denim` (model code, then colour).
    pub const MODEL_ID: u16 = 0x1206;

    /// Set one band: `[band, i8 tenths of a dB]`.
    pub const SET_EQ_BAND: u16 = 0x1001;
    /// Getter needs a (any) payload byte; reply is 5 × i8 tenths of a dB.
    pub const GET_EQ: u16 = 0x1003;

    /// u16: 1 = graphic EQ, 2 = Speech Clarity.
    pub const GET_SOUND_MODE: u16 = 0x0804;
    pub const SET_SOUND_MODE: u16 = 0x0803;

    pub const GET_AUTO_ANSWER: u16 = 0x080B;
    pub const SET_AUTO_ANSWER: u16 = 0x080A;
    pub const GET_BASS_BOOST: u16 = 0x1009;
    pub const SET_BASS_BOOST: u16 = 0x1008;
    pub const GET_COMFORT_CALL: u16 = 0x0815;
    pub const SET_COMFORT_CALL: u16 = 0x0814;
    pub const GET_ON_HEAD_DETECTION: u16 = 0x0401;
    pub const SET_ON_HEAD_DETECTION: u16 = 0x0400;
    pub const GET_SMART_PAUSE: u16 = 0x080D;
    pub const SET_SMART_PAUSE: u16 = 0x080C;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    pub vendor: u16,
    pub command: u16,
    pub payload: Vec<u8>,
}

/// Frames `command` and `payload` for the Sennheiser vendor.
pub fn encode(command: u16, payload: &[u8]) -> Vec<u8> {
    let len = u16::try_from(payload.len()).expect("GAIA payload longer than 65535 bytes");
    let mut frame = Vec::with_capacity(HEADER_LEN + payload.len());
    frame.extend_from_slice(&MAGIC);
    frame.extend_from_slice(&len.to_be_bytes());
    frame.extend_from_slice(&VENDOR_SENNHEISER.to_be_bytes());
    frame.extend_from_slice(&command.to_be_bytes());
    frame.extend_from_slice(payload);
    frame
}

/// Incremental decoder: feed it bytes as they arrive, get whole packets out.
#[derive(Debug, Default)]
pub struct Decoder {
    buf: Vec<u8>,
}

impl Decoder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Bytes held back waiting for the rest of a frame.
    pub fn pending(&self) -> &[u8] {
        &self.buf
    }

    pub fn clear(&mut self) {
        self.buf.clear();
    }

    /// Appends `bytes` and splits off every complete packet. Junk before a
    /// frame's magic is skipped one byte at a time, as upstream does.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Packet> {
        self.buf.extend_from_slice(bytes);
        let mut packets = Vec::new();
        let mut offset = 0;

        while self.buf.len() - offset >= HEADER_LEN {
            let b = &self.buf[offset..];
            if b[0] != MAGIC[0] || b[1] != MAGIC[1] {
                offset += 1;
                continue;
            }
            let total = HEADER_LEN + u16::from_be_bytes([b[2], b[3]]) as usize;
            if b.len() < total {
                break;
            }
            packets.push(Packet {
                vendor: u16::from_be_bytes([b[4], b[5]]),
                command: u16::from_be_bytes([b[6], b[7]]),
                payload: b[HEADER_LEN..total].to_vec(),
            });
            offset += total;
        }

        self.buf.drain(..offset);
        packets
    }
}

/// Whether `packet` answers a request for `command`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Ok(Vec<u8>),
    Rejected,
}

pub fn match_reply(command: u16, packet: &Packet) -> Option<Answer> {
    if packet.command == command | ERROR_BITS {
        Some(Answer::Rejected)
    } else if packet.command == command | REPLY_BIT {
        Some(Answer::Ok(packet.payload.clone()))
    } else {
        None
    }
}

/// Builds the reply frame a headset would send (used by the mock and tests).
pub fn encode_reply(command: u16, payload: &[u8]) -> Vec<u8> {
    encode(command | REPLY_BIT, payload)
}

pub fn encode_rejection(command: u16) -> Vec<u8> {
    encode(command | ERROR_BITS, &[])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace()
            .map(|b| u8::from_str_radix(b, 16).unwrap())
            .collect()
    }

    #[test]
    fn encodes_battery_request() {
        assert_eq!(encode(cmd::BATTERY, &[]), hex("FF 03 00 00 04 95 06 03"));
    }

    #[test]
    fn encodes_charging_request() {
        assert_eq!(encode(cmd::CHARGING, &[]), hex("FF 03 00 00 04 95 06 02"));
    }

    #[test]
    fn encodes_probe() {
        assert_eq!(encode(PROBE_COMMAND, &[]), hex("FF 03 00 00 04 95 1A 05"));
    }

    #[test]
    fn encodes_anc_on() {
        assert_eq!(
            encode(cmd::SET_ANC, &[1]),
            hex("FF 03 00 01 04 95 1A 04 01")
        );
    }

    #[test]
    fn encodes_transparency_40() {
        assert_eq!(
            encode(cmd::SET_TRANSPARENCY, &[40]),
            hex("FF 03 00 01 04 95 1A 02 28")
        );
    }

    #[test]
    fn encodes_eq_band() {
        // Band 2 (1 kHz) at -1.5 dB = -15 tenths = 0xF1.
        assert_eq!(
            encode(cmd::SET_EQ_BAND, &[2, (-15i8) as u8]),
            hex("FF 03 00 02 04 95 10 01 02 F1")
        );
    }

    #[test]
    fn encodes_get_eq_with_dummy_byte() {
        assert_eq!(encode(cmd::GET_EQ, &[0]), hex("FF 03 00 01 04 95 10 03 00"));
    }

    #[test]
    fn encodes_sound_mode_speech() {
        assert_eq!(
            encode(cmd::SET_SOUND_MODE, &2u16.to_be_bytes()),
            hex("FF 03 00 02 04 95 08 03 00 02")
        );
    }

    #[test]
    fn encodes_auto_power_off_30_minutes() {
        let secs = (30u16 * 60).to_be_bytes();
        assert_eq!(
            encode(cmd::SET_AUTO_POWER_OFF, &[0, secs[0], secs[1]]),
            hex("FF 03 00 03 04 95 06 00 00 07 08")
        );
    }

    #[test]
    fn encodes_touch_controls_disabled_flag() {
        // Turning touch controls *off* writes 1.
        assert_eq!(
            encode(cmd::SET_TOUCH_CONTROLS, &[1]),
            hex("FF 03 00 01 04 95 16 06 01")
        );
    }

    #[test]
    fn decodes_single_reply() {
        let mut d = Decoder::new();
        let packets = d.push(&hex("FF 03 00 01 04 95 07 03 52"));
        assert_eq!(
            packets,
            vec![Packet {
                vendor: 0x0495,
                command: 0x0703,
                payload: vec![0x52]
            }]
        );
        assert!(d.pending().is_empty());
        assert_eq!(
            match_reply(cmd::BATTERY, &packets[0]),
            Some(Answer::Ok(vec![82]))
        );
    }

    #[test]
    fn skips_junk_before_magic() {
        let mut d = Decoder::new();
        let mut bytes = hex("00 13 FF 37");
        bytes.extend(hex("FF 03 00 00 04 95 1B 04"));
        let packets = d.push(&bytes);
        assert_eq!(packets.len(), 1);
        assert_eq!(packets[0].command, 0x1B04);
    }

    #[test]
    fn buffers_split_frames() {
        let mut d = Decoder::new();
        let frame = encode_reply(cmd::GET_EQ, &[0, 20, 0xF1, 0, 0]);
        assert!(d.push(&frame[..5]).is_empty());
        assert!(d.push(&frame[5..9]).is_empty());
        let packets = d.push(&frame[9..]);
        assert_eq!(packets.len(), 1);
        assert_eq!(packets[0].payload, vec![0, 20, 0xF1, 0, 0]);
    }

    #[test]
    fn decodes_two_frames_in_one_chunk_and_keeps_rest() {
        let mut d = Decoder::new();
        let mut bytes = encode_reply(cmd::GET_ANC, &[1]);
        bytes.extend(encode_reply(cmd::GET_TRANSPARENCY, &[40]));
        bytes.extend(&MAGIC);
        let packets = d.push(&bytes);
        assert_eq!(packets.len(), 2);
        assert_eq!(packets[1].command, 0x1B03);
        assert_eq!(d.pending(), &MAGIC);
    }

    #[test]
    fn recognises_rejection() {
        let mut d = Decoder::new();
        let packets = d.push(&hex("FF 03 00 00 04 95 1B 85"));
        assert_eq!(
            match_reply(cmd::GET_ANC, &packets[0]),
            Some(Answer::Rejected)
        );
        assert_eq!(
            encode_rejection(cmd::GET_ANC),
            hex("FF 03 00 00 04 95 1B 85")
        );
    }

    #[test]
    fn ignores_unrelated_reply() {
        let p = Packet {
            vendor: 0x0495,
            command: 0x0703,
            payload: vec![1],
        };
        assert_eq!(match_reply(cmd::GET_ANC, &p), None);
    }
}
