//! Minimal protobuf writer/reader on growable buffers, for the parts of the
//! Meshtastic protocol whose messages are assembled at run time (node
//! database, settings, telemetry).

extern crate alloc;
use alloc::vec::Vec;

/// Protobuf writer. Field numbers and wire types follow mesh.proto; callers
/// pick the method matching the declared type.
#[derive(Default, Clone, Debug)]
pub struct W(pub Vec<u8>);

impl W {
    pub fn new() -> Self {
        Self(Vec::new())
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn raw_varint(&mut self, mut v: u64) {
        loop {
            let b = (v & 0x7F) as u8;
            v >>= 7;
            if v == 0 {
                self.0.push(b);
                break;
            }
            self.0.push(b | 0x80);
        }
    }

    fn tag(&mut self, field: u32, wire: u8) {
        self.raw_varint(((field as u64) << 3) | wire as u64);
    }

    /// uint32 / uint64 / enum; written even when zero.
    pub fn varint(&mut self, field: u32, v: u64) -> &mut Self {
        self.tag(field, 0);
        self.raw_varint(v);
        self
    }

    /// uint32 / enum, omitted when zero (proto3 default).
    pub fn varint_nz(&mut self, field: u32, v: u64) -> &mut Self {
        if v != 0 {
            self.varint(field, v);
        }
        self
    }

    /// int32: negatives are sign-extended to 64 bits (not zig-zag).
    pub fn int32(&mut self, field: u32, v: i32) -> &mut Self {
        if v != 0 {
            self.varint(field, v as i64 as u64);
        }
        self
    }

    /// bool, omitted when false.
    pub fn boolean(&mut self, field: u32, v: bool) -> &mut Self {
        if v {
            self.varint(field, 1);
        }
        self
    }

    /// fixed32 / sfixed32, omitted when zero.
    pub fn fixed32(&mut self, field: u32, v: u32) -> &mut Self {
        if v != 0 {
            self.tag(field, 5);
            self.0.extend_from_slice(&v.to_le_bytes());
        }
        self
    }

    /// float, omitted when zero.
    pub fn float(&mut self, field: u32, v: f32) -> &mut Self {
        if v != 0.0 {
            self.tag(field, 5);
            self.0.extend_from_slice(&v.to_bits().to_le_bytes());
        }
        self
    }

    /// bytes / string / embedded message; written even when empty.
    pub fn bytes(&mut self, field: u32, b: &[u8]) -> &mut Self {
        self.tag(field, 2);
        self.raw_varint(b.len() as u64);
        self.0.extend_from_slice(b);
        self
    }

    /// bytes / string, omitted when empty.
    pub fn bytes_nz(&mut self, field: u32, b: &[u8]) -> &mut Self {
        if !b.is_empty() {
            self.bytes(field, b);
        }
        self
    }

    /// Re-emit a field exactly as it was read.
    pub fn val(&mut self, field: u32, v: Val<'_>) -> &mut Self {
        match v {
            Val::Varint(x) => {
                self.varint(field, x);
            }
            Val::Fixed32(x) => {
                self.tag(field, 5);
                self.0.extend_from_slice(&x.to_le_bytes());
            }
            Val::Fixed64(x) => {
                self.tag(field, 1);
                self.0.extend_from_slice(&x.to_le_bytes());
            }
            Val::Bytes(b) => {
                self.bytes(field, b);
            }
        }
        self
    }

    pub fn msg(&mut self, field: u32, m: &W) -> &mut Self {
        self.bytes(field, &m.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Val<'a> {
    Varint(u64),
    Fixed32(u32),
    Fixed64(u64),
    Bytes(&'a [u8]),
}

impl<'a> Val<'a> {
    pub fn as_u64(&self) -> u64 {
        match *self {
            Val::Varint(v) => v,
            Val::Fixed32(v) => v as u64,
            Val::Fixed64(v) => v,
            Val::Bytes(_) => 0,
        }
    }

    pub fn as_u32(&self) -> u32 {
        self.as_u64() as u32
    }

    pub fn as_bytes(&self) -> &'a [u8] {
        match *self {
            Val::Bytes(b) => b,
            _ => &[],
        }
    }
}

/// Field iterator over one message. Ends (returns None) at the first
/// malformed field, so truncated input never panics.
pub struct R<'a> {
    d: &'a [u8],
    pos: usize,
}

impl<'a> R<'a> {
    pub fn new(d: &'a [u8]) -> Self {
        Self { d, pos: 0 }
    }

    fn varint(&mut self) -> Option<u64> {
        let mut v = 0u64;
        let mut shift = 0;
        loop {
            let b = *self.d.get(self.pos)?;
            self.pos += 1;
            if shift < 64 {
                v |= ((b & 0x7F) as u64) << shift;
            }
            if b & 0x80 == 0 {
                return Some(v);
            }
            shift += 7;
            if shift > 70 {
                return None;
            }
        }
    }
}

/// Bare varints of a packed repeated field.
pub fn packed_varints(d: &[u8]) -> impl Iterator<Item = u64> + '_ {
    let mut r = R::new(d);
    core::iter::from_fn(move || if r.pos < r.d.len() { r.varint() } else { None })
}

impl<'a> Iterator for R<'a> {
    type Item = (u32, Val<'a>);

    fn next(&mut self) -> Option<Self::Item> {
        if self.pos >= self.d.len() {
            return None;
        }
        let tag = self.varint()?;
        let field = (tag >> 3) as u32;
        let val = match tag & 7 {
            0 => Val::Varint(self.varint()?),
            5 => {
                let b = self.d.get(self.pos..self.pos + 4)?;
                self.pos += 4;
                Val::Fixed32(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            }
            1 => {
                let b = self.d.get(self.pos..self.pos + 8)?;
                self.pos += 8;
                let mut a = [0u8; 8];
                a.copy_from_slice(b);
                Val::Fixed64(u64::from_le_bytes(a))
            }
            2 => {
                let len = self.varint()? as usize;
                let end = self.pos.checked_add(len)?;
                let b = self.d.get(self.pos..end)?;
                self.pos = end;
                Val::Bytes(b)
            }
            _ => return None,
        };
        Some((field, val))
    }
}

/// Last occurrence of a length-delimited field.
pub fn find_bytes(d: &[u8], field: u32) -> Option<&[u8]> {
    let mut out = None;
    for (f, v) in R::new(d) {
        if f == field {
            if let Val::Bytes(b) = v {
                out = Some(b);
            }
        }
    }
    out
}

/// Last occurrence of a scalar field (varint or fixed).
pub fn find_num(d: &[u8], field: u32) -> Option<u64> {
    let mut out = None;
    for (f, v) in R::new(d) {
        if f == field && !matches!(v, Val::Bytes(_)) {
            out = Some(v.as_u64());
        }
    }
    out
}

/// A repeated fixed32 field, packed or not.
pub fn repeated_fixed32(d: &[u8], field: u32) -> Vec<u32> {
    let mut out = Vec::new();
    for (f, v) in R::new(d) {
        if f != field {
            continue;
        }
        match v {
            Val::Fixed32(x) => out.push(x),
            Val::Bytes(b) => {
                for c in b.chunks_exact(4) {
                    out.push(u32::from_le_bytes([c[0], c[1], c[2], c[3]]));
                }
            }
            _ => {}
        }
    }
    out
}

/// A repeated int32 field, packed or not.
pub fn repeated_int32(d: &[u8], field: u32) -> Vec<i32> {
    let mut out = Vec::new();
    for (f, v) in R::new(d) {
        if f != field {
            continue;
        }
        match v {
            Val::Varint(x) => out.push(x as i32),
            Val::Bytes(b) => {
                let mut r = R::new(b);
                while r.pos < b.len() {
                    match r.varint() {
                        Some(x) => out.push(x as i32),
                        None => break,
                    }
                }
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_all_wire_types() {
        let mut inner = W::new();
        inner.varint(1, 300).fixed32(2, 0xDEADBEEF);
        let mut w = W::new();
        w.varint(1, 0)
            .int32(2, -5)
            .float(3, 1.5)
            .bytes(4, b"hi")
            .msg(5, &inner)
            .boolean(6, true)
            .boolean(7, false)
            .varint(200, 9);
        let f: Vec<_> = R::new(&w.0).collect();
        assert_eq!(f[0], (1, Val::Varint(0)));
        assert_eq!(f[1].1.as_u64() as i32, -5);
        assert_eq!(f[2], (3, Val::Fixed32(1.5f32.to_bits())));
        assert_eq!(f[3], (4, Val::Bytes(b"hi")));
        assert_eq!(find_num(f[4].1.as_bytes(), 1), Some(300));
        assert_eq!(f[5], (6, Val::Varint(1)));
        assert_eq!(f[6], (200, Val::Varint(9)));
        assert_eq!(f.len(), 7);
    }

    #[test]
    fn truncated_input_stops_cleanly() {
        let mut w = W::new();
        w.bytes(1, b"hello world");
        for cut in 0..w.0.len() {
            let _ = R::new(&w.0[..cut]).count();
        }
        assert_eq!(R::new(&[0x0A, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F]).count(), 0);
    }

    #[test]
    fn packed_and_unpacked_repeats() {
        let mut w = W::new();
        w.bytes(1, &[1, 0, 0, 0, 2, 0, 0, 0]);
        w.fixed32(1, 3);
        assert_eq!(repeated_fixed32(&w.0, 1), [1, 2, 3]);
        let mut w = W::new();
        // packed: 5, -1 (ten-byte varint)
        w.bytes(2, &[5, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x01]);
        w.varint(2, 7);
        assert_eq!(repeated_int32(&w.0, 2), [5, -1, 7]);
    }
}
