//! A simulated Momentum 4 that answers real GAIA frames, so Mock Mode
//! exercises the same encoder/decoder as the Bluetooth transport.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use super::{DeviceInfo, HeadphoneTransport, TransportError};
use crate::gaia::{self, Answer, Decoder, cmd};

/// Simulated time: one battery percent every this many real seconds.
const PERCENT_EVERY: Duration = Duration::from_secs(6);

struct Registers {
    anc: u8,
    transparency: u8,
    noise_table: [u8; 6],
    touch_disabled: u8,
    auto_power_off_secs: u16,
    eq: [i8; 5],
    sound_mode: u16,
    bass_boost: u8,
    smart_pause: u8,
    on_head: u8,
    auto_answer: u8,
    comfort_call: u8,
}

impl Default for Registers {
    fn default() -> Self {
        Self {
            anc: 1,
            transparency: 35,
            // (id, value) pairs as seen on hardware: anti-wind auto, adaptive on.
            noise_table: [0x01, 2, 0x02, 0, 0x03, 1],
            touch_disabled: 0,
            auto_power_off_secs: 30 * 60,
            eq: [0; 5],
            sound_mode: 1,
            bass_boost: 0,
            smart_pause: 1,
            on_head: 1,
            auto_answer: 0,
            comfort_call: 1,
        }
    }
}

pub struct MockTransport {
    connected: bool,
    regs: Registers,
    rejected: HashSet<u16>,
    latency: Duration,
    battery_start: u8,
    started: Instant,
    decoder: Decoder,
}

impl MockTransport {
    /// Realistic: ~40 ms per request so loading states show in the UI.
    pub fn new() -> Self {
        Self::with_latency(Duration::from_millis(40))
    }

    pub fn new_instant() -> Self {
        Self::with_latency(Duration::ZERO)
    }

    fn with_latency(latency: Duration) -> Self {
        Self {
            connected: false,
            regs: Registers::default(),
            rejected: HashSet::new(),
            latency,
            battery_start: 78,
            started: Instant::now(),
            decoder: Decoder::new(),
        }
    }

    /// Makes the simulated firmware reject `command` (to test "unsupported").
    pub fn reject(&mut self, command: u16) {
        self.rejected.insert(command);
    }

    /// Battery runs from its start down to 15 %, charges to 100 %, repeats.
    fn battery_and_charging(&self) -> (u8, bool) {
        let steps = (self.started.elapsed().as_secs() / PERCENT_EVERY.as_secs()) as i64;
        let (lo, hi) = (15i64, 100i64);
        let start = self.battery_start as i64;
        let first_drain = start - lo;
        if steps <= first_drain {
            return ((start - steps) as u8, false);
        }
        let span = hi - lo;
        let pos = (steps - first_drain) % (2 * span);
        if pos < span {
            ((lo + pos) as u8, true)
        } else {
            ((hi - (pos - span)) as u8, false)
        }
    }

    /// The simulated headset: one request frame in, one reply frame out.
    fn handle(&mut self, frame: &[u8]) -> Vec<u8> {
        let mut d = Decoder::new();
        let Some(req) = d.push(frame).pop() else {
            return Vec::new();
        };
        let c = req.command;
        let p = &req.payload;
        if self.rejected.contains(&c) {
            return gaia::encode_rejection(c);
        }
        let r = &mut self.regs;
        let byte = |p: &[u8]| p.first().copied().unwrap_or(0);

        let reply: Vec<u8> = match c {
            cmd::BATTERY => vec![self.battery_and_charging().0],
            cmd::GET_ANC => vec![r.anc],
            cmd::SET_ANC => {
                r.anc = byte(p).min(1);
                vec![]
            }
            cmd::GET_TRANSPARENCY => vec![r.transparency],
            cmd::SET_TRANSPARENCY => {
                r.transparency = byte(p).min(100);
                vec![]
            }
            cmd::GET_NOISE_TABLE => r.noise_table.to_vec(),
            cmd::SET_NOISE_TABLE if p.len() >= 6 => {
                r.noise_table.copy_from_slice(&p[..6]);
                vec![]
            }
            cmd::GET_TOUCH_CONTROLS => vec![r.touch_disabled],
            cmd::SET_TOUCH_CONTROLS => {
                r.touch_disabled = byte(p);
                vec![]
            }
            cmd::GET_AUTO_POWER_OFF => {
                let s = r.auto_power_off_secs.to_be_bytes();
                vec![0, s[0], s[1]]
            }
            cmd::SET_AUTO_POWER_OFF if p.len() >= 3 => {
                r.auto_power_off_secs = u16::from_be_bytes([p[1], p[2]]);
                vec![]
            }
            cmd::FIRMWARE => vec![0, 2, 0, 12, 0, 24],
            cmd::MODEL_ID => b"M4AEBT Black".to_vec(),
            cmd::GET_EQ => r.eq.iter().map(|g| *g as u8).collect(),
            cmd::SET_EQ_BAND if p.len() >= 2 && (p[0] as usize) < 5 => {
                r.eq[p[0] as usize] = p[1] as i8;
                vec![]
            }
            cmd::GET_SOUND_MODE => r.sound_mode.to_be_bytes().to_vec(),
            cmd::SET_SOUND_MODE if p.len() >= 2 => {
                r.sound_mode = u16::from_be_bytes([p[0], p[1]]);
                vec![]
            }
            cmd::GET_BASS_BOOST => vec![r.bass_boost],
            cmd::SET_BASS_BOOST => {
                r.bass_boost = byte(p);
                vec![]
            }
            cmd::GET_SMART_PAUSE => vec![r.smart_pause],
            cmd::SET_SMART_PAUSE => {
                r.smart_pause = byte(p);
                vec![]
            }
            cmd::GET_ON_HEAD_DETECTION => vec![r.on_head],
            cmd::SET_ON_HEAD_DETECTION => {
                r.on_head = byte(p);
                vec![]
            }
            cmd::GET_AUTO_ANSWER => vec![r.auto_answer],
            cmd::SET_AUTO_ANSWER => {
                r.auto_answer = byte(p);
                vec![]
            }
            cmd::GET_COMFORT_CALL => vec![r.comfort_call],
            cmd::SET_COMFORT_CALL => {
                r.comfort_call = byte(p);
                vec![]
            }
            _ => return gaia::encode_rejection(c),
        };
        gaia::encode_reply(c, &reply)
    }
}

impl Default for MockTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl HeadphoneTransport for MockTransport {
    fn connect(&mut self) -> Result<DeviceInfo, TransportError> {
        if !self.connected {
            std::thread::sleep(self.latency * 8);
            self.connected = true;
        }
        Ok(self.device().unwrap())
    }

    fn disconnect(&mut self) {
        self.connected = false;
    }

    fn is_connected(&self) -> bool {
        self.connected
    }

    fn device(&self) -> Option<DeviceInfo> {
        self.connected.then(|| DeviceInfo {
            name: "MOMENTUM 4 (Mock)".into(),
            address: "00:1B:66:00:00:00".into(),
            channel: None,
        })
    }

    fn request(&mut self, command: u16, payload: &[u8]) -> Result<Vec<u8>, TransportError> {
        if !self.connected {
            return Err(TransportError::NotConnected);
        }
        if !self.latency.is_zero() {
            std::thread::sleep(self.latency);
        }
        let reply = self.handle(&gaia::encode(command, payload));
        for packet in self.decoder.push(&reply) {
            match gaia::match_reply(command, &packet) {
                Some(Answer::Ok(p)) => return Ok(p),
                Some(Answer::Rejected) => return Err(TransportError::Rejected(command)),
                None => {}
            }
        }
        Err(TransportError::Timeout)
    }

    fn charging(&self) -> Option<bool> {
        self.connected.then(|| self.battery_and_charging().1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_battery() {
        let mut m = MockTransport::new_instant();
        m.connect().unwrap();
        assert_eq!(m.request(cmd::BATTERY, &[]).unwrap(), vec![78]);
        assert_eq!(m.charging(), Some(false));
    }

    #[test]
    fn rejects_unknown_command() {
        let mut m = MockTransport::new_instant();
        m.connect().unwrap();
        assert!(matches!(
            m.request(0x7777, &[]),
            Err(TransportError::Rejected(0x7777))
        ));
    }
}
