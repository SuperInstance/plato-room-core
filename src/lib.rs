//! # plato-room-core
//!
//! `no_std` (+ `alloc`) core of the PLATO chess room. It owns the four
//! primitives the room is built from:
//!
//! 1. **Canonical bytes** (`canonical`) — one deterministic encoding used for
//!    every content address and every digest.
//! 2. **SHA-256** (`sha256`) — the house digest, implemented from FIPS 180-4.
//! 3. **Hash-chained public log** (`log`, `event`) — append-only records
//!    where each record commits to its predecessor.
//! 4. **Content-addressed tiles** (`tile`) — immutable, deduplicated by
//!    content, indexed by kind.
//!
//! Plus the two privacy-critical pieces: `commitment` (a per-move
//! `SHA-256(salt || reason_text)` commitment that keeps the reason text out
//! of the public feed) and `board` (the board-hash chain that a replay must
//! reproduce).
//!
//! Nothing here allocates on the hot path of a hash, no `unsafe` is used, and
//! the crate has no third-party dependencies beyond `chess-core`.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod board;
pub mod canonical;
pub mod commitment;
pub mod digest;
pub mod event;
pub mod hlc;
pub mod log;
pub mod sha256;
pub mod tile;

pub use board::{board_hash, position_bytes};
pub use canonical::{Canonical, DecodeError, Reader};
pub use commitment::Commitment;
pub use digest::Digest;
pub use event::Event;
pub use hlc::{Hlc, HlcClock};
pub use log::{genesis_hash, EventLog, LogError, LogRecord, VerifyError};
pub use sha256::{sha256, Sha256};
pub use tile::{Tile, TileCollision, TileStore};
