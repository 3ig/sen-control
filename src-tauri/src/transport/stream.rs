//! GAIA request/reply over any byte stream (RFCOMM on every platform).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::TransportError;
use crate::gaia::{self, Answer, Decoder, Packet};

pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(3);

pub trait ByteStream {
    fn write(&mut self, bytes: &[u8]) -> Result<(), TransportError>;
    /// Waits up to `timeout` for bytes; `Ok(empty)` means nothing arrived yet.
    fn read(&mut self, timeout: Duration) -> Result<Vec<u8>, TransportError>;
}

pub struct GaiaSession<S> {
    pub stream: S,
    decoder: Decoder,
    /// Packets decoded after a reply in the same chunk, kept for later.
    queued: VecDeque<Packet>,
    /// Unsolicited notifications, kept until [`Self::take_notifications`].
    notifications: Vec<Packet>,
    timeout: Duration,
}

impl<S: ByteStream> GaiaSession<S> {
    pub fn new(stream: S) -> Self {
        Self::with_timeout(stream, REQUEST_TIMEOUT)
    }

    pub fn with_timeout(stream: S, timeout: Duration) -> Self {
        Self {
            stream,
            decoder: Decoder::new(),
            queued: VecDeque::new(),
            notifications: Vec::new(),
            timeout,
        }
    }

    /// Returns pushed notifications received so far, waiting up to `wait`
    /// for more to arrive.
    pub fn take_notifications(&mut self, wait: Duration) -> Result<Vec<Packet>, TransportError> {
        // Notifications decoded alongside an earlier reply are still queued.
        let (pushed, rest) = std::mem::take(&mut self.queued)
            .into_iter()
            .partition::<Vec<_>, _>(|p| gaia::is_notification(p.command));
        self.notifications.extend(pushed);
        self.queued = rest.into();
        let chunk = self.stream.read(wait)?;
        for packet in self.decoder.push(&chunk) {
            self.keep(packet);
        }
        Ok(std::mem::take(&mut self.notifications))
    }

    /// Stores a packet that isn't the reply being waited for.
    fn keep(&mut self, packet: Packet) {
        if gaia::is_notification(packet.command) {
            self.notifications.push(packet);
        } else {
            self.queued.push_back(packet);
        }
    }

    /// Writes one framed request and waits for its reply. Notifications that
    /// arrive meanwhile are kept; other unrelated packets are dropped.
    pub fn request(&mut self, command: u16, payload: &[u8]) -> Result<Vec<u8>, TransportError> {
        self.stream.write(&gaia::encode(command, payload))?;
        let deadline = Instant::now() + self.timeout;

        loop {
            while let Some(packet) = self.queued.pop_front() {
                match gaia::match_reply(command, &packet) {
                    Some(Answer::Ok(p)) => return Ok(p),
                    Some(Answer::Rejected) => return Err(TransportError::Rejected(command)),
                    None if gaia::is_notification(packet.command) => {
                        self.notifications.push(packet)
                    }
                    None => {}
                }
            }
            let now = Instant::now();
            if now >= deadline {
                return Err(TransportError::Timeout);
            }
            let chunk = self.stream.read(deadline - now)?;
            self.queued.extend(self.decoder.push(&chunk));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gaia::{cmd, encode, encode_rejection, encode_reply};
    use std::collections::VecDeque;

    /// Replays scripted chunks and records writes.
    struct Scripted {
        written: Vec<Vec<u8>>,
        chunks: VecDeque<Vec<u8>>,
    }

    impl ByteStream for Scripted {
        fn write(&mut self, bytes: &[u8]) -> Result<(), TransportError> {
            self.written.push(bytes.to_vec());
            Ok(())
        }
        fn read(&mut self, _: Duration) -> Result<Vec<u8>, TransportError> {
            Ok(self.chunks.pop_front().unwrap_or_default())
        }
    }

    fn session(chunks: Vec<Vec<u8>>) -> GaiaSession<Scripted> {
        GaiaSession::with_timeout(
            Scripted {
                written: vec![],
                chunks: chunks.into(),
            },
            Duration::from_millis(20),
        )
    }

    #[test]
    fn writes_frame_and_returns_reply_across_chunks() {
        let reply = encode_reply(cmd::BATTERY, &[64]);
        let mut s = session(vec![reply[..3].to_vec(), reply[3..].to_vec()]);
        assert_eq!(s.request(cmd::BATTERY, &[]).unwrap(), vec![64]);
        assert_eq!(s.stream.written, vec![encode(cmd::BATTERY, &[])]);
    }

    #[test]
    fn skips_unrelated_packets() {
        let mut chunk = encode_reply(cmd::GET_ANC, &[1]);
        chunk.extend(encode_reply(cmd::BATTERY, &[50]));
        let mut s = session(vec![chunk]);
        assert_eq!(s.request(cmd::BATTERY, &[]).unwrap(), vec![50]);
    }

    #[test]
    fn keeps_leftover_for_next_request() {
        let mut chunk = encode_reply(cmd::BATTERY, &[50]);
        chunk.extend(encode_reply(cmd::GET_ANC, &[1]));
        let mut s = session(vec![chunk]);
        assert_eq!(s.request(cmd::BATTERY, &[]).unwrap(), vec![50]);
        assert_eq!(s.request(cmd::GET_ANC, &[]).unwrap(), vec![1]);
    }

    #[test]
    fn keeps_notifications_seen_while_waiting() {
        let mut chunk = encode(cmd::GET_ANC | crate::gaia::NOTIFY_BIT, &[0]);
        chunk.extend(encode_reply(cmd::BATTERY, &[50]));
        chunk.extend(encode(cmd::BATTERY | crate::gaia::NOTIFY_BIT, &[49]));
        let mut s = session(vec![chunk]);
        assert_eq!(s.request(cmd::BATTERY, &[]).unwrap(), vec![50]);
        let n = s.take_notifications(Duration::ZERO).unwrap();
        assert_eq!(n.len(), 2);
        assert_eq!(n[0].command, 0x1A85);
        assert_eq!(n[1].payload, vec![49]);
        assert!(s.take_notifications(Duration::ZERO).unwrap().is_empty());
    }

    #[test]
    fn maps_rejection_and_timeout() {
        let mut s = session(vec![encode_rejection(cmd::GET_BASS_BOOST)]);
        assert!(matches!(
            s.request(cmd::GET_BASS_BOOST, &[]),
            Err(TransportError::Rejected(0x1009))
        ));
        let mut s = session(vec![]);
        assert!(matches!(
            s.request(cmd::BATTERY, &[]),
            Err(TransportError::Timeout)
        ));
    }
}
