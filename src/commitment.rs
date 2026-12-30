//! Private reason commitments.
//!
//! A player writes a short reason for a move. The room publishes only the
//! commitment `SHA-256(reason_salt || reason_text)` (DESIGN.md section 2).
//! The salt and the text live in the private store; neither is part of the
//! public feed until the player chooses to reveal.

use alloc::vec::Vec;

use crate::digest::Digest;

/// A commitment to a private reason text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Commitment {
    /// Per-move salt. Private until revealed.
    pub salt: [u8; 32],
    /// Published digest: SHA-256(salt || reason_text).
    pub digest: Digest,
}

impl Commitment {
    /// Build the commitment for `reason` under `salt`.
    pub fn new(salt: [u8; 32], reason: &str) -> Self {
        Commitment {
            salt,
            digest: Commitment::digest_of(&salt, reason),
        }
    }

    /// The published digest for a salt and reason text.
    pub fn digest_of(salt: &[u8; 32], reason: &str) -> Digest {
        let mut pre: Vec<u8> = Vec::with_capacity(32 + reason.len());
        pre.extend_from_slice(salt);
        pre.extend_from_slice(reason.as_bytes());
        Digest::of(&pre)
    }

    /// True when `reason` is the text this commitment was built from.
    pub fn verify(&self, reason: &str) -> bool {
        Commitment::digest_of(&self.salt, reason) == self.digest
    }

    /// True when `salt` and `reason` reproduce the published digest.
    pub fn verify_with(&self, salt: &[u8; 32], reason: &str) -> bool {
        Commitment::digest_of(salt, reason) == self.digest
    }
}

#[cfg(test)]
mod tests {
    use super::Commitment;
    use crate::digest::Digest;
    use alloc::vec::Vec;

    #[test]
    fn verifies_the_right_text_only() {
        let c = Commitment::new([1u8; 32], "queen to h5, threatening mate");
        assert!(c.verify("queen to h5, threatening mate"));
        assert!(!c.verify("queen to h5"));
        assert!(c.verify_with(&[1u8; 32], "queen to h5, threatening mate"));
    }

    #[test]
    fn digest_matches_manual_sha256() {
        let salt = [2u8; 32];
        let reason = "abc";
        let mut pre: Vec<u8> = Vec::new();
        pre.extend_from_slice(&salt);
        pre.extend_from_slice(reason.as_bytes());
        assert_eq!(Commitment::new(salt, reason).digest, Digest::of(&pre));
    }

    #[test]
    fn different_salt_gives_different_commitment() {
        assert_ne!(
            Commitment::new([0u8; 32], "same text").digest,
            Commitment::new([1u8; 32], "same text").digest
        );
    }
}
