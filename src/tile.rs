//! Content-addressed tiles.
//!
//! A tile is immutable: its id is the SHA-256 of its canonical bytes, so the
//! same content posted twice yields the same id and the same bytes. The store
//! is indexable by kind so a browser can ask "all note tiles" without reading
//! the whole room.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::canonical::Canonical;
use crate::digest::Digest;
use crate::hlc::Hlc;

/// An immutable room tile.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Tile {
    /// Free-form tile kind (e.g. "position-note", "dataset-row").
    pub kind: String,
    /// Room the tile belongs to.
    pub room: String,
    /// When the tile was created.
    pub created_hlc: Hlc,
    /// Opaque payload bytes.
    pub payload: Vec<u8>,
}

impl Tile {
    /// Build a tile.
    pub fn new(kind: &str, room: &str, created_hlc: Hlc, payload: Vec<u8>) -> Self {
        Tile {
            kind: kind.into(),
            room: room.into(),
            created_hlc,
            payload,
        }
    }

    /// Canonical bytes that the tile id is computed over.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut c = Canonical::new();
        c.str(&self.kind).str(&self.room);
        self.created_hlc.encode(&mut c);
        c.bytes(&self.payload);
        c.finish()
    }

    /// Content address of the tile: SHA-256 over the canonical bytes.
    pub fn tile_id(&self) -> Digest {
        Digest::of(&self.canonical_bytes())
    }
}

/// Error raised when a tile id would collide with different bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TileCollision;

impl core::fmt::Display for TileCollision {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "tile id collision: different bytes for the same content address"
        )
    }
}

/// In-memory content-addressed tile store with a kind index.
#[derive(Clone, Default)]
pub struct TileStore {
    tiles: BTreeMap<Digest, Vec<u8>>,
    kinds: BTreeMap<String, Vec<Digest>>,
}

impl TileStore {
    /// Empty store.
    pub fn new() -> Self {
        TileStore {
            tiles: BTreeMap::new(),
            kinds: BTreeMap::new(),
        }
    }

    /// Insert a tile, returning its content address.
    ///
    /// Inserting the same tile twice is a no-op (same id, same bytes).
    pub fn insert(&mut self, tile: &Tile) -> Result<Digest, TileCollision> {
        let id = tile.tile_id();
        let bytes = tile.canonical_bytes();
        match self.tiles.get(&id) {
            Some(existing) if *existing != bytes => Err(TileCollision),
            Some(_) => Ok(id),
            None => {
                self.tiles.insert(id, bytes);
                let kind = self.kinds.entry(tile.kind.clone()).or_default();
                if !kind.contains(&id) {
                    kind.push(id);
                }
                Ok(id)
            }
        }
    }

    /// Bytes of a stored tile.
    pub fn get(&self, id: &Digest) -> Option<&[u8]> {
        self.tiles.get(id).map(|v| v.as_slice())
    }

    /// Ids of the tiles with the given kind.
    pub fn by_kind(&self, kind: &str) -> &[Digest] {
        self.kinds.get(kind).map(|v| v.as_slice()).unwrap_or(&[])
    }

    /// Number of distinct tiles.
    pub fn len(&self) -> usize {
        self.tiles.len()
    }

    /// True when the store holds no tiles.
    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    /// Iterate over all tiles in content-address order.
    pub fn iter(&self) -> impl Iterator<Item = (&Digest, &[u8])> {
        self.tiles.iter().map(|(k, v)| (k, v.as_slice()))
    }
}

#[cfg(test)]
mod tests {
    use super::{Tile, TileStore};
    use crate::hlc::Hlc;

    fn tile(payload: &[u8]) -> Tile {
        Tile::new("note", "room-a", Hlc::new(5, 0), payload.to_vec())
    }

    #[test]
    fn same_content_same_id() {
        assert_eq!(tile(b"x").tile_id(), tile(b"x").tile_id());
        assert_ne!(tile(b"x").tile_id(), tile(b"y").tile_id());
    }

    #[test]
    fn insert_is_idempotent() {
        let mut s = TileStore::new();
        let id = s.insert(&tile(b"x")).unwrap();
        let again = s.insert(&tile(b"x")).unwrap();
        assert_eq!(id, again);
        assert_eq!(s.len(), 1);
        assert_eq!(s.by_kind("note").len(), 1);
        assert_eq!(s.get(&id).unwrap(), tile(b"x").canonical_bytes().as_slice());
    }

    #[test]
    fn kind_index_separates_kinds() {
        let mut s = TileStore::new();
        s.insert(&tile(b"x")).unwrap();
        let mut other = tile(b"y");
        other.kind = "dataset-row".into();
        s.insert(&other).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s.by_kind("note").len(), 1);
        assert_eq!(s.by_kind("dataset-row").len(), 1);
        assert!(s.by_kind("missing").is_empty());
    }
}
