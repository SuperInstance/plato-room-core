//! Board hashing for the public transcript.
//!
//! `board_hash` is SHA-256 over a canonical encoding of the full position
//! (mailbox, side to move, castling rights, en-passant square, halfmove and
//! fullmove counters), so two positions with different rule state never share
//! a hash. The hash is taken on the position *after* the move it belongs to.

use chess_core::Position;

use crate::canonical::Canonical;
use crate::digest::Digest;

/// Canonical bytes of a position.
pub fn position_bytes(pos: &Position) -> alloc::vec::Vec<u8> {
    let mut c = Canonical::new();
    for sq in 0..64 {
        c.u8(pos.board[sq]);
    }
    c.u8(pos.side)
        .u8(pos.castling)
        .u8(pos.ep)
        .u8(pos.halfmove)
        .u16(pos.fullmove);
    c.finish()
}

/// SHA-256 board hash of a position.
pub fn board_hash(pos: &Position) -> Digest {
    let mut c = Canonical::new();
    for sq in 0..64 {
        c.u8(pos.board[sq]);
    }
    c.u8(pos.side)
        .u8(pos.castling)
        .u8(pos.ep)
        .u8(pos.halfmove)
        .u16(pos.fullmove);
    c.digest()
}

#[cfg(test)]
mod tests {
    use super::{board_hash, position_bytes};
    use chess_core::Position;

    #[test]
    fn start_position_hash_is_stable() {
        let p = Position::startpos();
        let a = board_hash(&p);
        let b = board_hash(&Position::startpos());
        assert_eq!(a, b);
        assert_eq!(a.to_hex().len(), 64);
        assert_eq!(position_bytes(&p).len(), 70);
    }

    #[test]
    fn different_positions_hash_differently() {
        let mut p = Position::startpos();
        let before = board_hash(&p);
        p.make_move(chess_core::Move::new(12, 28, 0, 0)); // e2e4
        assert_ne!(before, board_hash(&p));
    }
}
