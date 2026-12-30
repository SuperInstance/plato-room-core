# plato-room-core — RESULTS

All numbers below were measured on the host with this crate's own test
suite. The validation logs referenced as `logs/…` are kept in the source
repository and are not part of the published crate. Nothing was uploaded,
flashed, or executed on hardware.
**Labels:** `[proved]` definitional/exhaustive test · `[measured]` logged on this
host · `[design]` proposal not measured on hardware · `[inferred]` reasoned from
evidence · `[unverified]` not checked here.

---

## 0. TL;DR

1. **[measured] 24 unit tests pass** in debug and release (sha256 4, canonical 3,
   digest 2, event 2, hlc 1, log 4, tile 3, commitment 3, board 2);
   `cargo fmt --check` clean; `cargo clippy --all-targets -- -D warnings` clean.
2. **[measured] One third-party dependency**: `chess-core` 0.1.x (published on
   crates.io), used unmodified for legal move generation, move encoding and
   positions. Everything else in this crate is first-party.
3. **[test] The hash chain detects tampering.** Flipping a single byte in a
   persisted log makes the file fail chain verification, and a tampered board
   hash is caught by replay.
4. **[test] Privacy holds by construction.** The unrevealed reason texts and the
   commitment salts are byte-scanned for across every public artifact (log,
   transcript, tiles) with zero hits; after an explicit reveal only that one
   reason becomes public.
5. **[unverified]** No hardware run. A compile-only check for
   `thumbv7em-none-eabihf` succeeded; no flash/RAM figure is claimed.

---

## 1. What this crate provides

| component | where | what it does |
|---|---|---|
| SHA-256 (FIPS 180-4), streaming, no heap | `src/sha256.rs` | the house digest; FIPS vectors pinned |
| canonical byte encoding | `src/canonical.rs` | one deterministic encoding for every digest |
| public events | `src/event.rs` | join / game_start / move / tile_post / reveal / game_end |
| hash-chained append-only log | `src/log.rs` | `hash_i = SHA256(prev_hash ‖ seq ‖ canonical(event))` |
| content-addressed tiles | `src/tile.rs` | `id = SHA256(canonical(tile))`, immutable, kind index |
| reason commitments | `src/commitment.rs` | `SHA256(salt || reason_text)` |
| board hash | `src/board.rs` | SHA-256 over a canonical 70-byte position |
| hybrid logical clock | `src/hlc.rs` | event ordering for the public feed |

## 2. Validation [measured]

| command | result |
|---|---|
| `cargo test` (debug) | **24 passed, 0 failed** |
| `cargo test --release` | **24 passed, 0 failed** |
| `cargo clippy --all-targets -- -D warnings` | clean (exit 0) |
| `cargo fmt --check` | clean (exit 0) |
| `cargo build --target thumbv7em-none-eabihf` | compiles (bare-metal, no_std + alloc) |

## 3. Determinism and replay [test]

- Two independent rebuilds of the same log produce an identical board-hash
  chain, chain digest and transcript digest.
- A room rebuilt from its serialized bytes matches the live room.
- Two independently built rooms from the same seed match on head hash, chain
  digest and transcript digest.
- The board-hash chain digest is invariant to disclosure: an explicit reveal
  changes the log head hash and the transcript digest, but not the board-hash
  chain digest, because the chess chain does not depend on whether a reason was
  published.

## 4. Privacy [test]

- Every unrevealed reason string is byte-scanned for across every public
  artifact (the log bytes, the transcript bytes and every tile payload):
  **0 hits**.
- The commitment salts are absent from the public tree as well — publishing a
  salt would allow dictionary attacks on short reasons.
- After an explicit reveal, exactly that one reason is public and the remaining
  reasons stay absent.

## 5. Honest boundaries / unverified

- **[design]** The room records the board-hash chain; chess rules (threefold
  repetition, insufficient material, the 50-move rule) are inherited from
  `chess-core` and are not reimplemented here.
- **[design]** Move tokens are `chess-core`'s compact tokens (`Nf3`, `Pe8=Q`),
  not SAN.
- **[unverified]** The MCU footprint of this crate was not measured. Only a
  compile-only check for `thumbv7em-none-eabihf` was run; no flash/RAM figure
  is asserted and no hardware execution took place.
- **[measured]** Everything was exercised on the host only. Nothing was uploaded,
  flashed, or executed on hardware.

## 6. Reproduction

```bash
cargo test                            # debug
cargo test --release                  # release
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```
