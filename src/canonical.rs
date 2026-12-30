//! Deterministic canonical byte encoding.
//!
//! Every content-addressed artifact in the room (tiles, log records,
//! transcript) is hashed over a byte string produced here. The rules are:
//!
//! - integers are little-endian and fixed width;
//! - byte strings and UTF-8 text are length-prefixed with a `u32` length;
//! - there is no padding, no separator and no optional field, so the encoding
//!   of a value is a pure function of the value.

use alloc::vec::Vec;

use crate::digest::Digest;

/// Append-only canonical byte builder.
#[derive(Clone, Default)]
pub struct Canonical {
    buf: Vec<u8>,
}

impl Canonical {
    /// Empty builder.
    pub fn new() -> Self {
        Canonical { buf: Vec::new() }
    }

    /// Append one byte.
    pub fn u8(&mut self, v: u8) -> &mut Self {
        self.buf.push(v);
        self
    }

    /// Append a little-endian `u16`.
    pub fn u16(&mut self, v: u16) -> &mut Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }

    /// Append a little-endian `u32`.
    pub fn u32(&mut self, v: u32) -> &mut Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }

    /// Append a little-endian `u64`.
    pub fn u64(&mut self, v: u64) -> &mut Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }

    /// Append a length-prefixed byte string.
    pub fn bytes(&mut self, v: &[u8]) -> &mut Self {
        self.u32(v.len() as u32);
        self.buf.extend_from_slice(v);
        self
    }

    /// Append a length-prefixed UTF-8 string.
    pub fn str(&mut self, v: &str) -> &mut Self {
        self.bytes(v.as_bytes())
    }

    /// Append a raw 32-byte digest (no length prefix).
    pub fn digest_bytes(&mut self, d: &Digest) -> &mut Self {
        self.buf.extend_from_slice(d.as_bytes());
        self
    }

    /// Number of bytes written so far.
    pub fn len(&self) -> usize {
        self.buf.len()
    }

    /// True when nothing has been written.
    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    /// SHA-256 over the bytes written so far.
    pub fn digest(&self) -> Digest {
        Digest::of(&self.buf)
    }

    /// Consume the builder and take the bytes.
    pub fn finish(self) -> Vec<u8> {
        self.buf
    }
}

/// Cursor over canonical bytes with checked reads.
#[derive(Clone)]
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

/// Decode error: the byte string is truncated or malformed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DecodeError;

impl core::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "canonical decode error")
    }
}

impl<'a> Reader<'a> {
    /// Reader over `data`.
    pub fn new(data: &'a [u8]) -> Self {
        Reader { data, pos: 0 }
    }

    /// Bytes not yet consumed.
    pub fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    /// True when every byte has been consumed.
    pub fn is_done(&self) -> bool {
        self.remaining() == 0
    }

    /// Read one byte.
    pub fn u8(&mut self) -> Result<u8, DecodeError> {
        let b = *self.data.get(self.pos).ok_or(DecodeError)?;
        self.pos += 1;
        Ok(b)
    }

    /// Read a little-endian `u16`.
    pub fn u16(&mut self) -> Result<u16, DecodeError> {
        let bytes = self.take(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    /// Read a little-endian `u32`.
    pub fn u32(&mut self) -> Result<u32, DecodeError> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// Read a little-endian `u64`.
    pub fn u64(&mut self) -> Result<u64, DecodeError> {
        let bytes = self.take(8)?;
        let mut arr = [0u8; 8];
        arr.copy_from_slice(bytes);
        Ok(u64::from_le_bytes(arr))
    }

    /// Read a length-prefixed byte string.
    pub fn bytes(&mut self) -> Result<&'a [u8], DecodeError> {
        let len = self.u32()? as usize;
        self.take(len)
    }

    /// Read a length-prefixed UTF-8 string.
    pub fn str(&mut self) -> Result<&'a str, DecodeError> {
        let raw = self.bytes()?;
        core::str::from_utf8(raw).map_err(|_| DecodeError)
    }

    /// Read a raw 32-byte digest.
    pub fn digest_bytes(&mut self) -> Result<Digest, DecodeError> {
        let bytes = self.take(32)?;
        let mut arr = [0u8; 32];
        arr.copy_from_slice(bytes);
        Ok(Digest::from_bytes(arr))
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        if self.remaining() < n {
            return Err(DecodeError);
        }
        let out = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::{Canonical, DecodeError, Reader};

    #[test]
    fn roundtrip_all_field_kinds() {
        let mut c = Canonical::new();
        c.u8(7)
            .u16(1000)
            .u32(70_000)
            .u64(9_000_000_000)
            .str("hello")
            .bytes(&[1, 2, 3]);
        let bytes = c.finish();
        let mut r = Reader::new(&bytes);
        assert_eq!(r.u8().unwrap(), 7);
        assert_eq!(r.u16().unwrap(), 1000);
        assert_eq!(r.u32().unwrap(), 70_000);
        assert_eq!(r.u64().unwrap(), 9_000_000_000);
        assert_eq!(r.str().unwrap(), "hello");
        assert_eq!(r.bytes().unwrap(), &[1, 2, 3]);
        assert!(r.is_done());
    }

    #[test]
    fn truncated_input_is_an_error() {
        let mut c = Canonical::new();
        c.str("abc");
        let bytes = c.finish();
        let mut r = Reader::new(&bytes[..bytes.len() - 1]);
        assert_eq!(r.str(), Err(DecodeError));
    }

    #[test]
    fn encoding_is_unambiguous() {
        // "ab"+"c" and "a"+"bc" must not collide.
        let mut a = Canonical::new();
        a.str("ab").str("c");
        let mut b = Canonical::new();
        b.str("a").str("bc");
        assert_ne!(a.finish(), b.finish());
    }
}
