//! Append-only, hash-chained public event log.
//!
//! Each record carries the hash of the previous record, so the log is a chain:
//! `hash_i = SHA-256(prev_hash || seq_i || canonical(event_i))`. The genesis
//! hash is domain-separated from the room, and `verify_chain` recomputes the
//! whole chain, catching any edit to a past event.

use alloc::vec::Vec;

use crate::canonical::{Canonical, DecodeError, Reader};
use crate::digest::Digest;
use crate::event::Event;

/// Domain separation for the genesis hash.
pub const GENESIS_PREIMAGE: &[u8] = b"plato-chess-room/log/v1/genesis";

/// Hash the chain starts from.
pub fn genesis_hash() -> Digest {
    Digest::of(GENESIS_PREIMAGE)
}

/// One record of the public log.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LogRecord {
    /// Position in the log, 0-based.
    pub seq: u32,
    /// Hash of the previous record (genesis hash for the first record).
    pub prev_hash: Digest,
    /// Hash of this record.
    pub hash: Digest,
    /// The event.
    pub event: Event,
}

impl LogRecord {
    /// Canonical bytes of the record (seq, prev hash, hash, event).
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut c = Canonical::new();
        c.u32(self.seq);
        c.digest_bytes(&self.prev_hash);
        c.digest_bytes(&self.hash);
        self.event.encode(&mut c);
        c.finish()
    }

    /// Bytes the record hash is computed over.
    fn hash_preimage(prev_hash: &Digest, seq: u32, event: &Event) -> Vec<u8> {
        let mut c = Canonical::new();
        c.digest_bytes(prev_hash);
        c.u32(seq);
        event.encode(&mut c);
        c.finish()
    }
}

/// Why a chain failed verification.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VerifyError {
    /// The hash of the record at this index does not match its contents.
    BadHash {
        /// Index of the offending record.
        index: usize,
    },
    /// The record at this index does not link to its predecessor.
    BrokenLink {
        /// Index of the offending record.
        index: usize,
    },
}

impl core::fmt::Display for VerifyError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            VerifyError::BadHash { index } => write!(f, "bad record hash at index {}", index),
            VerifyError::BrokenLink { index } => write!(f, "broken chain link at index {}", index),
        }
    }
}

/// Error raised while loading a log from bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LogError {
    /// The byte string ended inside a frame.
    Truncated,
    /// A frame could not be decoded.
    BadFrame(DecodeError),
    /// The chain did not verify.
    Chain(VerifyError),
}

impl core::fmt::Display for LogError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            LogError::Truncated => write!(f, "truncated log"),
            LogError::BadFrame(e) => write!(f, "bad log frame: {}", e),
            LogError::Chain(e) => write!(f, "log chain error: {}", e),
        }
    }
}

/// The append-only public event log.
#[derive(Clone, Default)]
pub struct EventLog {
    records: Vec<LogRecord>,
}

impl EventLog {
    /// Empty log.
    pub fn new() -> Self {
        EventLog {
            records: Vec::new(),
        }
    }

    /// Append an event and return the new record.
    pub fn append(&mut self, event: Event) -> &LogRecord {
        let seq = self.records.len() as u32;
        let prev_hash = self.head_hash();
        let hash = Digest::of(&LogRecord::hash_preimage(&prev_hash, seq, &event));
        self.records.push(LogRecord {
            seq,
            prev_hash,
            hash,
            event,
        });
        self.records.last().expect("just pushed")
    }

    /// Number of records.
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// True when the log holds no records.
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// All records in order.
    pub fn records(&self) -> &[LogRecord] {
        &self.records
    }

    /// All records in order, mutably (used by tamper tests).
    pub fn records_mut(&mut self) -> &mut [LogRecord] {
        &mut self.records
    }

    /// All events in order.
    pub fn events(&self) -> impl Iterator<Item = &Event> {
        self.records.iter().map(|r| &r.event)
    }

    /// Hash of the last record (genesis hash for an empty log).
    pub fn head_hash(&self) -> Digest {
        match self.records.last() {
            Some(r) => r.hash,
            None => genesis_hash(),
        }
    }

    /// Recompute the whole chain and report the first failure.
    pub fn verify_chain(&self) -> Result<(), VerifyError> {
        let mut prev = genesis_hash();
        for (i, rec) in self.records.iter().enumerate() {
            if rec.prev_hash != prev {
                return Err(VerifyError::BrokenLink { index: i });
            }
            let expect = Digest::of(&LogRecord::hash_preimage(
                &rec.prev_hash,
                rec.seq,
                &rec.event,
            ));
            if rec.hash != expect {
                return Err(VerifyError::BadHash { index: i });
            }
            prev = rec.hash;
        }
        Ok(())
    }

    /// Serialize the log as length-prefixed frames (append-only friendly).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for rec in &self.records {
            let body = rec.canonical_bytes();
            out.extend_from_slice(&(body.len() as u32).to_le_bytes());
            out.extend_from_slice(&body);
        }
        out
    }

    /// Parse a serialized log, verifying the chain while loading.
    pub fn from_bytes(bytes: &[u8]) -> Result<EventLog, LogError> {
        let mut log = EventLog::new();
        let mut pos = 0usize;
        while pos < bytes.len() {
            if bytes.len() - pos < 4 {
                return Err(LogError::Truncated);
            }
            let len =
                u32::from_le_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]])
                    as usize;
            pos += 4;
            if bytes.len() - pos < len {
                return Err(LogError::Truncated);
            }
            let body = &bytes[pos..pos + len];
            pos += len;
            let mut r = Reader::new(body);
            let seq = r.u32().map_err(LogError::BadFrame)?;
            let prev_hash = r.digest_bytes().map_err(LogError::BadFrame)?;
            let hash = r.digest_bytes().map_err(LogError::BadFrame)?;
            let event = Event::decode(&mut r).map_err(LogError::BadFrame)?;
            log.records.push(LogRecord {
                seq,
                prev_hash,
                hash,
                event,
            });
        }
        log.verify_chain().map_err(LogError::Chain)?;
        Ok(log)
    }
}

#[cfg(test)]
mod tests {
    use super::{EventLog, LogError, VerifyError};
    use crate::digest::Digest;
    use crate::event::Event;
    use crate::hlc::Hlc;

    fn ev(n: u8) -> Event {
        Event::Move {
            ply: n as u16,
            side: 0,
            move_u16: n as u16,
            move_token: "e4".into(),
            board_hash: Digest::of(&[n]),
            hlc: Hlc::new(n as u64, 0),
            clock_ms: 0,
            reason_commitment: Digest::of(&[n, 1]),
            model_digest: Digest::of(b"m"),
        }
    }

    #[test]
    fn chain_verifies_and_head_advances() {
        let mut log = EventLog::new();
        let h0 = log.head_hash();
        log.append(ev(0));
        let h1 = log.head_hash();
        assert_ne!(h0, h1);
        log.append(ev(1));
        assert_ne!(h1, log.head_hash());
        assert_eq!(log.verify_chain(), Ok(()));
    }

    #[test]
    fn tampering_is_detected() {
        let mut log = EventLog::new();
        log.append(ev(0));
        log.append(ev(1));
        log.records[0].event = ev(9);
        assert_eq!(log.verify_chain(), Err(VerifyError::BadHash { index: 0 }));
    }

    #[test]
    fn bytes_roundtrip() {
        let mut log = EventLog::new();
        for i in 0..5u8 {
            log.append(ev(i));
        }
        let bytes = log.to_bytes();
        let back = EventLog::from_bytes(&bytes).unwrap();
        assert_eq!(back.len(), log.len());
        assert_eq!(back.head_hash(), log.head_hash());
        assert_eq!(back.verify_chain(), Ok(()));
    }

    #[test]
    fn truncated_bytes_are_rejected() {
        let mut log = EventLog::new();
        log.append(ev(0));
        let mut bytes = log.to_bytes();
        bytes.pop();
        assert!(matches!(
            EventLog::from_bytes(&bytes),
            Err(LogError::Truncated) | Err(LogError::Chain(_)) | Err(LogError::BadFrame(_))
        ));
    }
}
