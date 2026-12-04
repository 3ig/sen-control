//! Typed Momentum 4 settings on top of raw GAIA requests.
//!
//! Payload layouts follow `timmo001/omarchy-momentumctl` `src/Headset.ts`.
//! Everything here goes through [`HeadphoneTransport::request`], so the mock
//! and the real Bluetooth transport share exactly the same encoding.

use serde::{Deserialize, Serialize};

use crate::gaia::cmd;
use crate::transport::{HeadphoneTransport, TransportError};

pub const EQ_BANDS: usize = 5;
pub const EQ_BAND_LABELS: [&str; EQ_BANDS] = ["63 Hz", "250 Hz", "1 kHz", "4 kHz", "8 kHz"];
/// What a signed tenths-of-a-dB byte can hold.
pub const EQ_GAIN_MIN: f32 = -12.8;
pub const EQ_GAIN_MAX: f32 = 12.7;

/// Smart Control's presets (from DanSmith888/omarchy-momentum4 via upstream).
pub const EQ_PRESETS: [(&str, [f32; EQ_BANDS]); 8] = [
    ("Neutral", [0.0, 0.0, 0.0, 0.0, 0.0]),
    ("Rock", [0.0, 2.0, 2.5, 1.5, -2.0]),
    ("Pop", [0.0, -2.5, 0.0, 2.5, 0.0]),
    ("Dance", [3.5, 2.0, -1.5, 1.5, 3.0]),
    ("Hip-hop", [3.0, 1.5, -1.5, 0.0, -1.5]),
    ("Classical", [-2.0, -1.5, 0.0, 3.5, 4.0]),
    ("Movie", [0.0, 0.0, 2.0, 2.0, -2.0]),
    ("Jazz", [-3.2, 0.0, 2.2, 2.2, 0.0]),
];

/// Indices into the 0x1A01 noise table.
const NOISE_ANTI_WIND: usize = 1;
const NOISE_ADAPTIVE: usize = 5;
const NOISE_TABLE_LEN: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SoundMode {
    /// The graphic EQ (wire value 1).
    Eq,
    /// Speech Clarity (wire value 2); the UI calls it Podcast mode.
    Speech,
}

impl SoundMode {
    pub fn to_wire(self) -> u16 {
        match self {
            SoundMode::Eq => 1,
            SoundMode::Speech => 2,
        }
    }
    pub fn from_wire(value: u16) -> Option<Self> {
        match value {
            1 => Some(SoundMode::Eq),
            2 => Some(SoundMode::Speech),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AntiWind {
    Off,
    Max,
    Auto,
}

impl AntiWind {
    pub fn from_wire(value: u8) -> Option<Self> {
        match value {
            0 => Some(AntiWind::Off),
            1 => Some(AntiWind::Max),
            2 => Some(AntiWind::Auto),
            _ => None,
        }
    }
}

/// One-byte on/off settings, as (get, set) command pairs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Switch {
    BassBoost,
    SmartPause,
    OnHeadDetection,
    AutoAnswer,
    ComfortCall,
}

impl Switch {
    pub fn commands(self) -> (u16, u16) {
        match self {
            Switch::BassBoost => (cmd::GET_BASS_BOOST, cmd::SET_BASS_BOOST),
            Switch::SmartPause => (cmd::GET_SMART_PAUSE, cmd::SET_SMART_PAUSE),
            Switch::OnHeadDetection => (cmd::GET_ON_HEAD_DETECTION, cmd::SET_ON_HEAD_DETECTION),
            Switch::AutoAnswer => (cmd::GET_AUTO_ANSWER, cmd::SET_AUTO_ANSWER),
            Switch::ComfortCall => (cmd::GET_COMFORT_CALL, cmd::SET_COMFORT_CALL),
        }
    }
}

/// A full snapshot. `None` means the firmware rejected (doesn't support) it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub battery: u8,
    /// Not part of the GAIA command set; only the mock knows it.
    pub charging: Option<bool>,
    pub anc: bool,
    pub adaptive: Option<bool>,
    pub transparency: Option<u8>,
    pub anti_wind: Option<AntiWind>,
    pub bass_boost: Option<bool>,
    pub sound_mode: Option<SoundMode>,
    pub eq: Option<[f32; EQ_BANDS]>,
    pub eq_preset: Option<String>,
    pub smart_pause: Option<bool>,
    pub on_head_detection: Option<bool>,
    pub auto_answer: Option<bool>,
    pub comfort_call: Option<bool>,
    pub touch_controls: Option<bool>,
    /// Minutes; 0 means never.
    pub auto_power_off: Option<u16>,
    pub firmware: Option<String>,
    /// Model id as reported, e.g. `M4AEBT Denim`.
    pub model: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum HeadsetError {
    #[error(transparent)]
    Transport(#[from] TransportError),
    #[error("the headset sent a short {0} reply")]
    ShortReply(&'static str),
    #[error("invalid value: {0}")]
    InvalidValue(String),
}

pub type Result<T> = std::result::Result<T, HeadsetError>;

type Transport = dyn HeadphoneTransport;

// ---- payload codecs (pure, unit-tested) -------------------------------------

pub fn eq_gain_to_byte(gain_db: f32) -> Result<u8> {
    if !gain_db.is_finite() || !(EQ_GAIN_MIN..=EQ_GAIN_MAX).contains(&gain_db) {
        return Err(HeadsetError::InvalidValue(format!("EQ gain {gain_db} dB")));
    }
    Ok(((gain_db * 10.0).round() as i8) as u8)
}

pub fn eq_byte_to_gain(byte: u8) -> f32 {
    (byte as i8) as f32 / 10.0
}

pub fn set_eq_band_payload(band: usize, gain_db: f32) -> Result<[u8; 2]> {
    if band >= EQ_BANDS {
        return Err(HeadsetError::InvalidValue(format!("EQ band {band}")));
    }
    Ok([band as u8, eq_gain_to_byte(gain_db)?])
}

pub fn parse_eq(payload: &[u8]) -> Result<[f32; EQ_BANDS]> {
    if payload.len() < EQ_BANDS {
        return Err(HeadsetError::ShortReply("EQ"));
    }
    Ok(std::array::from_fn(|i| eq_byte_to_gain(payload[i])))
}

pub fn matching_preset(gains: &[f32; EQ_BANDS]) -> Option<String> {
    EQ_PRESETS
        .iter()
        .find(|(_, p)| p.iter().zip(gains).all(|(a, b)| (a - b).abs() < 0.05))
        .map(|(name, _)| name.to_string())
}

pub fn preset(name: &str) -> Option<[f32; EQ_BANDS]> {
    EQ_PRESETS
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|(_, g)| *g)
}

pub fn auto_power_off_payload(minutes: u16) -> Result<[u8; 3]> {
    let secs = minutes
        .checked_mul(60)
        .ok_or_else(|| HeadsetError::InvalidValue(format!("{minutes} minutes")))?
        .to_be_bytes();
    Ok([0, secs[0], secs[1]])
}

pub fn parse_auto_power_off(payload: &[u8]) -> Result<u16> {
    if payload.len() < 3 {
        return Err(HeadsetError::ShortReply("auto power off"));
    }
    Ok(u16::from_be_bytes([payload[1], payload[2]]) / 60)
}

pub fn parse_firmware(payload: &[u8]) -> Result<String> {
    if payload.len() < 6 {
        return Err(HeadsetError::ShortReply("firmware"));
    }
    let part = |i: usize| u16::from_be_bytes([payload[i], payload[i + 1]]);
    Ok(format!("{}.{}.{}", part(0), part(2), part(4)))
}

pub fn parse_sound_mode(payload: &[u8]) -> Result<Option<SoundMode>> {
    if payload.len() < 2 {
        return Err(HeadsetError::ShortReply("sound mode"));
    }
    Ok(SoundMode::from_wire(u16::from_be_bytes([
        payload[0], payload[1],
    ])))
}

// ---- requests ----------------------------------------------------------------

/// Maps a firmware rejection to `None`, as upstream does for newer settings.
fn optional<T>(result: Result<T>) -> Result<Option<T>> {
    match result {
        Ok(v) => Ok(Some(v)),
        Err(HeadsetError::Transport(TransportError::Rejected(_))) => Ok(None),
        Err(e) => Err(e),
    }
}

fn first_byte(t: &mut Transport, command: u16) -> Result<u8> {
    t.request(command, &[])?
        .first()
        .copied()
        .ok_or(HeadsetError::ShortReply("one-byte"))
}

fn write_byte(t: &mut Transport, command: u16, value: u8) -> Result<()> {
    t.request(command, &[value])?;
    Ok(())
}

fn noise_table(t: &mut Transport) -> Result<Vec<u8>> {
    let table = t.request(cmd::GET_NOISE_TABLE, &[])?;
    if table.len() < NOISE_TABLE_LEN {
        return Err(HeadsetError::ShortReply("noise control table"));
    }
    Ok(table)
}

fn write_noise_field(t: &mut Transport, index: usize, value: u8) -> Result<()> {
    let mut table = noise_table(t)?;
    table[index] = value;
    t.request(cmd::SET_NOISE_TABLE, &table)?;
    Ok(())
}

/// Whether the headset is charging, if it reports it.
pub fn charging(t: &mut Transport) -> Result<Option<bool>> {
    optional(
        t.request(cmd::CHARGING, &[])
            .map_err(Into::into)
            .and_then(|p| parse_charging(&p)),
    )
}

/// `Battery_ChargingStatus`: one state per battery (earbuds report two); any 1 = charging.
pub fn parse_charging(p: &[u8]) -> Result<bool> {
    if p.is_empty() {
        return Err(HeadsetError::ShortReply("charging"));
    }
    Ok(p.contains(&1))
}

pub fn battery(t: &mut Transport) -> Result<u8> {
    first_byte(t, cmd::BATTERY)
}

pub fn status(t: &mut Transport) -> Result<Status> {
    let table = optional(noise_table(t))?;
    let eq = optional(
        t.request(cmd::GET_EQ, &[0])
            .map_err(Into::into)
            .and_then(|p| parse_eq(&p)),
    )?;
    let switch = |t: &mut Transport, s: Switch| -> Result<Option<bool>> {
        optional(first_byte(t, s.commands().0).map(|v| v != 0))
    };

    Ok(Status {
        battery: battery(t)?,
        charging: charging(t)?,
        anc: first_byte(t, cmd::GET_ANC)? != 0,
        adaptive: table.as_ref().map(|t| t[NOISE_ADAPTIVE] != 0),
        transparency: optional(first_byte(t, cmd::GET_TRANSPARENCY))?,
        anti_wind: table
            .as_ref()
            .and_then(|t| AntiWind::from_wire(t[NOISE_ANTI_WIND])),
        bass_boost: switch(t, Switch::BassBoost)?,
        sound_mode: optional(
            t.request(cmd::GET_SOUND_MODE, &[])
                .map_err(Into::into)
                .and_then(|p| parse_sound_mode(&p)),
        )?
        .flatten(),
        eq_preset: eq.as_ref().and_then(matching_preset),
        eq,
        smart_pause: switch(t, Switch::SmartPause)?,
        on_head_detection: switch(t, Switch::OnHeadDetection)?,
        auto_answer: switch(t, Switch::AutoAnswer)?,
        comfort_call: switch(t, Switch::ComfortCall)?,
        touch_controls: optional(first_byte(t, cmd::GET_TOUCH_CONTROLS).map(|v| v == 0))?,
        auto_power_off: optional(
            t.request(cmd::GET_AUTO_POWER_OFF, &[0])
                .map_err(Into::into)
                .and_then(|p| parse_auto_power_off(&p)),
        )?,
        firmware: optional(
            t.request(cmd::FIRMWARE, &[])
                .map_err(Into::into)
                .and_then(|p| parse_firmware(&p)),
        )?,
        model: optional(
            t.request(cmd::MODEL_ID, &[])
                .map_err(Into::into)
                .map(|p| parse_model(&p)),
        )?,
    })
}

/// The model id is a UTF-8 string, sometimes NUL-padded.
pub fn parse_model(payload: &[u8]) -> String {
    String::from_utf8_lossy(payload)
        .trim_matches(|c: char| c == '\0' || c.is_whitespace())
        .to_string()
}

pub fn set_anc(t: &mut Transport, on: bool) -> Result<()> {
    write_byte(t, cmd::SET_ANC, on as u8)
}

pub fn set_adaptive(t: &mut Transport, on: bool) -> Result<()> {
    write_noise_field(t, NOISE_ADAPTIVE, on as u8)
}

pub fn set_transparency(t: &mut Transport, level: u8) -> Result<()> {
    if level > 100 {
        return Err(HeadsetError::InvalidValue(format!("transparency {level}")));
    }
    write_byte(t, cmd::SET_TRANSPARENCY, level)
}

pub fn set_switch(t: &mut Transport, s: Switch, on: bool) -> Result<()> {
    write_byte(t, s.commands().1, on as u8)
}

/// The headset stores a "disabled" flag, so on = 0.
pub fn set_touch_controls(t: &mut Transport, on: bool) -> Result<()> {
    write_byte(t, cmd::SET_TOUCH_CONTROLS, if on { 0 } else { 1 })
}

pub fn set_eq_band(t: &mut Transport, band: usize, gain_db: f32) -> Result<()> {
    t.request(cmd::SET_EQ_BAND, &set_eq_band_payload(band, gain_db)?)?;
    Ok(())
}

/// No whole-curve setter exists, so bands are written in turn (as Smart
/// Control does when applying a preset).
pub fn set_eq(t: &mut Transport, gains: &[f32; EQ_BANDS]) -> Result<()> {
    for (band, gain) in gains.iter().enumerate() {
        set_eq_band(t, band, *gain)?;
    }
    Ok(())
}

pub fn set_sound_mode(t: &mut Transport, mode: SoundMode) -> Result<()> {
    t.request(cmd::SET_SOUND_MODE, &mode.to_wire().to_be_bytes())?;
    Ok(())
}

pub fn set_auto_power_off(t: &mut Transport, minutes: u16) -> Result<()> {
    t.request(cmd::SET_AUTO_POWER_OFF, &auto_power_off_payload(minutes)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::mock::MockTransport;

    #[test]
    fn eq_gain_round_trip() {
        assert_eq!(eq_gain_to_byte(-1.5).unwrap(), 0xF1);
        assert_eq!(eq_gain_to_byte(6.0).unwrap(), 60);
        assert_eq!(eq_byte_to_gain(0xF1), -1.5);
        assert_eq!(eq_byte_to_gain(0xC4), -6.0);
        assert!(eq_gain_to_byte(13.0).is_err());
        assert!(eq_gain_to_byte(f32::NAN).is_err());
    }

    #[test]
    fn eq_band_payload_validates_band() {
        assert_eq!(set_eq_band_payload(4, 2.5).unwrap(), [4, 25]);
        assert!(set_eq_band_payload(5, 0.0).is_err());
    }

    #[test]
    fn parses_eq_reply() {
        assert_eq!(
            parse_eq(&[0x00, 0x14, 0x19, 0x0F, 0xEC]).unwrap(),
            [0.0, 2.0, 2.5, 1.5, -2.0]
        );
        assert!(parse_eq(&[0, 0]).is_err());
    }

    #[test]
    fn finds_presets() {
        assert_eq!(
            matching_preset(&[0.0, 2.0, 2.5, 1.5, -2.0]).as_deref(),
            Some("Rock")
        );
        assert_eq!(matching_preset(&[1.0, 0.0, 0.0, 0.0, 0.0]), None);
        assert_eq!(preset("jazz"), Some([-3.2, 0.0, 2.2, 2.2, 0.0]));
    }

    #[test]
    fn auto_power_off_codec() {
        assert_eq!(auto_power_off_payload(30).unwrap(), [0x00, 0x07, 0x08]);
        assert_eq!(auto_power_off_payload(0).unwrap(), [0, 0, 0]);
        assert_eq!(parse_auto_power_off(&[0, 0x0E, 0x10]).unwrap(), 60);
    }

    #[test]
    fn firmware_and_sound_mode() {
        assert_eq!(parse_firmware(&[0, 2, 0, 12, 0, 24]).unwrap(), "2.12.24");
        assert_eq!(parse_model(b"M4AEBT Denim\0\0"), "M4AEBT Denim");
        assert_eq!(parse_sound_mode(&[0, 2]).unwrap(), Some(SoundMode::Speech));
        assert_eq!(parse_sound_mode(&[0, 9]).unwrap(), None);
    }

    #[test]
    fn mock_round_trip_through_real_frames() {
        let mut mock = MockTransport::new_instant();
        let t: &mut Transport = &mut mock;
        t.connect().unwrap();

        set_anc(t, false).unwrap();
        set_adaptive(t, true).unwrap();
        set_transparency(t, 70).unwrap();
        set_switch(t, Switch::BassBoost, true).unwrap();
        set_switch(t, Switch::SmartPause, false).unwrap();
        set_touch_controls(t, false).unwrap();
        set_sound_mode(t, SoundMode::Speech).unwrap();
        set_eq(t, &preset("Rock").unwrap()).unwrap();
        set_auto_power_off(t, 15).unwrap();

        let s = status(t).unwrap();
        assert!(!s.anc);
        assert_eq!(s.adaptive, Some(true));
        assert_eq!(s.transparency, Some(70));
        assert_eq!(s.bass_boost, Some(true));
        assert_eq!(s.smart_pause, Some(false));
        assert_eq!(s.touch_controls, Some(false));
        assert_eq!(s.sound_mode, Some(SoundMode::Speech));
        assert_eq!(s.eq, Some([0.0, 2.0, 2.5, 1.5, -2.0]));
        assert_eq!(s.eq_preset.as_deref(), Some("Rock"));
        assert_eq!(s.auto_power_off, Some(15));
        assert!(s.firmware.is_some());
        assert!(s.charging.is_some());
    }

    #[test]
    fn rejected_settings_become_none() {
        let mut mock = MockTransport::new_instant();
        mock.reject(cmd::GET_BASS_BOOST);
        mock.reject(cmd::FIRMWARE);
        let t: &mut Transport = &mut mock;
        t.connect().unwrap();
        let s = status(t).unwrap();
        assert_eq!(s.bass_boost, None);
        assert_eq!(s.firmware, None);
        assert!(s.smart_pause.is_some());
    }

    #[test]
    fn requests_fail_when_disconnected() {
        let mut mock = MockTransport::new_instant();
        let t: &mut Transport = &mut mock;
        assert!(matches!(
            battery(t),
            Err(HeadsetError::Transport(TransportError::NotConnected))
        ));
    }

    #[test]
    fn parses_charging() {
        assert!(!parse_charging(&[0]).unwrap()); // not charging
        assert!(parse_charging(&[1]).unwrap()); // charging
        assert!(!parse_charging(&[2]).unwrap()); // full
        assert!(parse_charging(&[0, 1]).unwrap()); // earbuds: either one
        assert!(parse_charging(&[]).is_err());
    }
}
