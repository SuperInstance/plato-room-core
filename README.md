# plato-room-core

The `no_std` (+ `alloc`) core of the PLATO chess room. It owns the four primitives
the room is built from:

1. **Canonical bytes** (`canonical`) — one deterministic encoding used for every
   content address and every digest.
2. **SHA-256** (`sha256`) — the house digest, implemented from FIPS 180-4.
3. **Hash-chained public log** (`log`, `event`) — append-only records where each
   record commits to its predecessor.
4. **Content-addressed tiles** (`tile`) — immutable, deduplicated by content,
   indexed by kind.

Plus the two privacy-critical pieces: `commitment` (a per-move
`SHA-256(salt || reason_text)` commitment that keeps the reason text out of the
public feed) and `board` (the board-hash chain that a replay must reproduce).

Nothing here allocates on the hot path of a hash, no `unsafe` is used, and the
crate has no third-party dependencies beyond `chess-core`.

```text
cargo add plato-room-core      # add it to your project
cargo test                     # 24 tests, debug
cargo test --release           # 24 tests, release
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

---

## Public data model

Events (all canonical-encoded, little-endian fixed width, length-prefixed
strings):

| event | payload |
|-------|---------|
| `Join` | seat, side, model digest |
| `GameStart` | game id, seed bucket, model digest, start FEN, start board hash |
| `Move` | ply, side, 16-bit move, speech token, board hash, HLC, clock, **reason commitment**, model digest |
| `TilePost` | tile id, kind, HLC |
| `Reveal` | ply, commitment, salt, reason text (published only on explicit reveal) |
| `GameEnd` | result, ply count |

Log record hash: `SHA-256(prev_hash || seq_le_u32 || canonical(event))`, with a
domain-separated genesis hash. `verify_chain` recomputes the whole chain and
reports the first bad index.

Tile id: `SHA-256(canonical(kind, room, created_hlc, payload))`. Tiles are
immutable and deduplicated by content; the store keeps a kind index.

Board hash: `SHA-256` over a canonical 70-byte position encoding (64 mailbox
bytes, side to move, castling rights, en-passant square, halfmove, fullmove).

## Privacy model

- The public feed carries **only** `SHA-256(salt || reason_text)` per move.
- The salt and the reason text live in the private store and are not published
  until the player reveals.
- A reveal is itself a public event, so the transcript stays a deterministic
  function of the log, and the reveal is verified against the commitment during
  replay.

## Module map

| module | what it provides |
|---|---|
| `canonical` | the single deterministic byte encoding + a `Reader`/`DecodeError` pair |
| `sha256` | streaming SHA-256 (FIPS 180-4), no heap |
| `digest` | the digest type wrapping a SHA-256 output |
| `event` | the public event enum and its canonical encoding |
| `log` | append-only hash-chained log, chain verification, genesis hash |
| `tile` | content-addressed immutable tile store with a kind index |
| `commitment` | per-move salted reason commitments |
| `board` | board-hash chain over a canonical position encoding |
| `hlc` | hybrid logical clock for event ordering |

## Dependencies

`chess-core` (0.1.x) supplies legal move generation, move encoding and
positions; this crate does not reimplement chess rules. Everything else —
canonical bytes, SHA-256, the log, tiles, commitments — is implemented here.

## Limits

- **[design]** The room records the board-hash chain; it does not implement
  chess rules of its own (threefold repetition, insufficient material and the
  50-move rule are inherited from `chess-core`).
- **[design]** Move tokens are `chess-core`'s compact tokens (`Nf3`, `Pe8=Q`),
  not SAN.
- **[unverified]** The MCU footprint of this crate was not measured; only a
  compile-only check for `thumbv7em-none-eabihf` was run (no flash/RAM figures,
  no hardware run).
- **[measured]** This crate was exercised on the host only. Nothing was uploaded,
  flashed, or executed on hardware.
