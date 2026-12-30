//! Hybrid logical clock (HLC) used to order room events.
//!
//! The clock is a small, explicit type rather than a wall-clock read so that
//! a room run can be made deterministic: the host decides what "now" is and
//! the clock only guarantees monotonic, unique stamps.

use crate::canonical::Canonical;

/// A hybrid logical timestamp: physical milliseconds plus a logical counter.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub struct Hlc {
    /// Physical milliseconds (as reported by the host clock).
    pub ms: u64,
    /// Logical counter, bumped when the physical clock does not advance.
    pub counter: u16,
}

impl Hlc {
    /// Build a stamp.
    pub const fn new(ms: u64, counter: u16) -> Self {
        Hlc { ms, counter }
    }

    /// Append the canonical encoding of the stamp.
    pub fn encode(&self, c: &mut Canonical) {
        c.u64(self.ms).u16(self.counter);
    }

    /// Decode a stamp from a canonical reader.
    pub fn decode(
        r: &mut crate::canonical::Reader<'_>,
    ) -> Result<Hlc, crate::canonical::DecodeError> {
        let ms = r.u64()?;
        let counter = r.u16()?;
        Ok(Hlc { ms, counter })
    }
}

/// Monotonic HLC generator.
#[derive(Clone, Copy, Debug, Default)]
pub struct HlcClock {
    last: Hlc,
}

impl HlcClock {
    /// New clock with no history.
    pub const fn new() -> Self {
        HlcClock {
            last: Hlc { ms: 0, counter: 0 },
        }
    }

    /// Stamp an event at the given physical time.
    ///
    /// If the physical clock moved forward the counter resets; otherwise the
    /// counter advances so that stamps stay strictly increasing.
    pub fn now(&mut self, physical_ms: u64) -> Hlc {
        if physical_ms > self.last.ms {
            self.last = Hlc {
                ms: physical_ms,
                counter: 0,
            };
        } else {
            self.last.counter = self.last.counter.saturating_add(1);
        }
        self.last
    }

    /// Last stamp handed out.
    pub fn last(&self) -> Hlc {
        self.last
    }
}

#[cfg(test)]
mod tests {
    use super::HlcClock;

    #[test]
    fn stamps_are_strictly_increasing() {
        let mut c = HlcClock::new();
        let a = c.now(10);
        let b = c.now(10);
        let d = c.now(11);
        assert!(b > a);
        assert!(d > b);
        assert_eq!(d.counter, 0);
    }
}
