//! Public room events and their canonical encoding.
//!
//! Everything the room broadcasts is one of these variants. The private reason
//! text of a move never appears here: only a commitment digest
//! (`reason_commitment`) is published. A `Reveal` event exists so a player
//! can publish their own reason text *after* the game, explicitly.

use alloc::string::{String, ToString};

use crate::canonical::{Canonical, DecodeError, Reader};
use crate::digest::Digest;
use crate::hlc::Hlc;

/// A public event in the room's append-only log.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Event {
    /// A seat joined the room.
    Join {
        /// Seat index (0 = first to sit).
        seat: u8,
        /// Side to play for that seat: 0 = White, 1 = Black.
        side: u8,
        /// Digest of the model weights used by that seat.
        model_digest: Digest,
    },
    /// The game started.
    GameStart {
        /// Room-scoped game identifier.
        game_id: String,
        /// Seed bucket for the ablation dimension.
        seed_bucket: u16,
        /// Digest of the shared model weights.
        model_digest: Digest,
        /// Starting position in FEN.
        start_fen: String,
        /// Board hash of the starting position.
        start_board_hash: Digest,
    },
    /// One ply was played.
    Move {
        /// Ply index, 0-based.
        ply: u16,
        /// Side that moved: 0 = White, 1 = Black.
        side: u8,
        /// Compact 16-bit move encoding.
        move_u16: u16,
        /// Public speech token, e.g. "Nf3".
        move_token: String,
        /// Board hash of the position *after* the move.
        board_hash: Digest,
        /// Event timestamp.
        hlc: Hlc,
        /// Side clock reading in milliseconds at the move.
        clock_ms: u64,
        /// Commitment to the private reason: SHA-256(salt || reason_text).
        reason_commitment: Digest,
        /// Digest of the model weights that chose the move.
        model_digest: Digest,
    },
    /// A content-addressed tile was posted to the room.
    TilePost {
        /// Tile id: SHA-256 over the canonical tile bytes.
        tile_id: Digest,
        /// Tile kind (free-form, indexed by the tile store).
        kind: String,
        /// Event timestamp.
        hlc: Hlc,
    },
    /// A player published their own private reason after the game.
    Reveal {
        /// Ply the revealed reason belongs to.
        ply: u16,
        /// Commitment that the revealed text must satisfy.
        commitment: Digest,
        /// The salt used to build the commitment.
        salt: [u8; 32],
        /// The revealed reason text.
        reason_text: String,
    },
    /// The game ended.
    GameEnd {
        /// Result string, e.g. "1-0", "0-1", "1/2-1/2".
        result: String,
        /// Number of plies played.
        plies: u16,
    },
}

const TAG_JOIN: u8 = 1;
const TAG_GAME_START: u8 = 2;
const TAG_MOVE: u8 = 3;
const TAG_TILE_POST: u8 = 4;
const TAG_REVEAL: u8 = 5;
const TAG_GAME_END: u8 = 6;

impl Event {
    /// Append the canonical encoding of the event.
    pub fn encode(&self, c: &mut Canonical) {
        match self {
            Event::Join {
                seat,
                side,
                model_digest,
            } => {
                c.u8(TAG_JOIN).u8(*seat).u8(*side);
                c.digest_bytes(model_digest);
            }
            Event::GameStart {
                game_id,
                seed_bucket,
                model_digest,
                start_fen,
                start_board_hash,
            } => {
                c.u8(TAG_GAME_START);
                c.str(game_id).u16(*seed_bucket);
                c.digest_bytes(model_digest);
                c.str(start_fen);
                c.digest_bytes(start_board_hash);
            }
            Event::Move {
                ply,
                side,
                move_u16,
                move_token,
                board_hash,
                hlc,
                clock_ms,
                reason_commitment,
                model_digest,
            } => {
                c.u8(TAG_MOVE);
                c.u16(*ply).u8(*side).u16(*move_u16);
                c.str(move_token);
                c.digest_bytes(board_hash);
                hlc.encode(c);
                c.u64(*clock_ms);
                c.digest_bytes(reason_commitment);
                c.digest_bytes(model_digest);
            }
            Event::TilePost { tile_id, kind, hlc } => {
                c.u8(TAG_TILE_POST);
                c.digest_bytes(tile_id);
                c.str(kind);
                hlc.encode(c);
            }
            Event::Reveal {
                ply,
                commitment,
                salt,
                reason_text,
            } => {
                c.u8(TAG_REVEAL);
                c.u16(*ply);
                c.digest_bytes(commitment);
                c.bytes(salt);
                c.str(reason_text);
            }
            Event::GameEnd { result, plies } => {
                c.u8(TAG_GAME_END);
                c.str(result).u16(*plies);
            }
        }
    }

    /// Canonical bytes of the event.
    pub fn to_bytes(&self) -> alloc::vec::Vec<u8> {
        let mut c = Canonical::new();
        self.encode(&mut c);
        c.finish()
    }

    /// Decode an event from canonical bytes.
    pub fn decode(r: &mut Reader<'_>) -> Result<Event, DecodeError> {
        let tag = r.u8()?;
        match tag {
            TAG_JOIN => {
                let seat = r.u8()?;
                let side = r.u8()?;
                let model_digest = r.digest_bytes()?;
                Ok(Event::Join {
                    seat,
                    side,
                    model_digest,
                })
            }
            TAG_GAME_START => {
                let game_id = r.str()?.to_string();
                let seed_bucket = r.u16()?;
                let model_digest = r.digest_bytes()?;
                let start_fen = r.str()?.to_string();
                let start_board_hash = r.digest_bytes()?;
                Ok(Event::GameStart {
                    game_id,
                    seed_bucket,
                    model_digest,
                    start_fen,
                    start_board_hash,
                })
            }
            TAG_MOVE => {
                let ply = r.u16()?;
                let side = r.u8()?;
                let move_u16 = r.u16()?;
                let move_token = r.str()?.to_string();
                let board_hash = r.digest_bytes()?;
                let hlc = Hlc::decode(r)?;
                let clock_ms = r.u64()?;
                let reason_commitment = r.digest_bytes()?;
                let model_digest = r.digest_bytes()?;
                Ok(Event::Move {
                    ply,
                    side,
                    move_u16,
                    move_token,
                    board_hash,
                    hlc,
                    clock_ms,
                    reason_commitment,
                    model_digest,
                })
            }
            TAG_TILE_POST => {
                let tile_id = r.digest_bytes()?;
                let kind = r.str()?.to_string();
                let hlc = Hlc::decode(r)?;
                Ok(Event::TilePost { tile_id, kind, hlc })
            }
            TAG_REVEAL => {
                let ply = r.u16()?;
                let commitment = r.digest_bytes()?;
                let salt_bytes = r.bytes()?;
                if salt_bytes.len() != 32 {
                    return Err(DecodeError);
                }
                let mut salt = [0u8; 32];
                salt.copy_from_slice(salt_bytes);
                let reason_text = r.str()?.to_string();
                Ok(Event::Reveal {
                    ply,
                    commitment,
                    salt,
                    reason_text,
                })
            }
            TAG_GAME_END => {
                let result = r.str()?.to_string();
                let plies = r.u16()?;
                Ok(Event::GameEnd { result, plies })
            }
            _ => Err(DecodeError),
        }
    }

    /// Convenience: the reason commitment carried by a move event.
    pub fn reason_commitment(&self) -> Option<&Digest> {
        match self {
            Event::Move {
                reason_commitment, ..
            } => Some(reason_commitment),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Event;
    use crate::canonical::Reader;
    use crate::digest::Digest;
    use crate::hlc::Hlc;

    fn sample() -> Event {
        Event::Move {
            ply: 3,
            side: 1,
            move_u16: 0x1234,
            move_token: "Nf3".into(),
            board_hash: Digest::of(b"b"),
            hlc: Hlc::new(42, 1),
            clock_ms: 1234,
            reason_commitment: Digest::of(b"c"),
            model_digest: Digest::of(b"m"),
        }
    }

    #[test]
    fn roundtrip() {
        for ev in [
            sample(),
            Event::Join {
                seat: 1,
                side: 1,
                model_digest: Digest::of(b"m"),
            },
            Event::GameStart {
                game_id: "g1".into(),
                seed_bucket: 7,
                model_digest: Digest::of(b"m"),
                start_fen: "start".into(),
                start_board_hash: Digest::of(b"b"),
            },
            Event::TilePost {
                tile_id: Digest::of(b"t"),
                kind: "note".into(),
                hlc: Hlc::new(1, 0),
            },
            Event::Reveal {
                ply: 0,
                commitment: Digest::of(b"c"),
                salt: [9u8; 32],
                reason_text: "because".into(),
            },
            Event::GameEnd {
                result: "1-0".into(),
                plies: 12,
            },
        ] {
            let bytes = ev.to_bytes();
            let mut r = Reader::new(&bytes);
            assert_eq!(Event::decode(&mut r).unwrap(), ev);
            assert!(r.is_done());
        }
    }

    #[test]
    fn unknown_tag_is_rejected() {
        let bytes = [99u8];
        let mut r = Reader::new(&bytes);
        assert!(Event::decode(&mut r).is_err());
    }
}
