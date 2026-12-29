//! FNV-1a hashing and a small canonical byte writer used by `state_hash` and FFI snapshots.
pub const FNV32_OFFSET: u32 = 2_166_136_261;
pub const FNV32_PRIME: u32 = 16_777_619;
pub const FNV64_OFFSET: u64 = 14_695_981_039_346_656_037;
pub const FNV64_PRIME: u64 = 1_099_511_628_211;

pub fn fnv1a_32(bytes: &[u8]) -> u32 {
    bytes.iter().fold(FNV32_OFFSET, |h, b| (h ^ *b as u32).wrapping_mul(FNV32_PRIME))
}
pub fn fnv1a_32_str(text: &str) -> u32 { fnv1a_32(text.as_bytes()) }
pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(FNV64_OFFSET, |h, b| (h ^ *b as u64).wrapping_mul(FNV64_PRIME))
}

#[derive(Default, Clone)]
pub struct HashWriter { h: u64 }
impl HashWriter {
    pub fn new() -> Self { Self { h: FNV64_OFFSET } }
    pub fn raw(&mut self, bytes: &[u8]) { for b in bytes { self.h = (self.h ^ *b as u64).wrapping_mul(FNV64_PRIME); } }
    pub fn byte(&mut self, v: u8) { self.raw(&[v]); }
    pub fn u16(&mut self, v: u16) { self.raw(&v.to_le_bytes()); }
    pub fn u32(&mut self, v: u32) { self.raw(&v.to_le_bytes()); }
    pub fn u64(&mut self, v: u64) { self.raw(&v.to_le_bytes()); }
    pub fn i32(&mut self, v: i32) { self.raw(&v.to_le_bytes()); }
    pub fn i64(&mut self, v: i64) { self.raw(&v.to_le_bytes()); }
    pub fn bool(&mut self, v: bool) { self.byte(v as u8); }
    pub fn str(&mut self, v: &str) { self.u32(v.len() as u32); self.raw(v.as_bytes()); }
    /// Quantize to 1e-4, exactly like the GDScript canonical() representation.
    pub fn q(&mut self, v: f64) { let q = if v.is_finite() { (v * 10_000.0).round() as i64 } else { i64::MIN }; self.i64(q); }
    pub fn finish(&self) -> u64 { self.h }
}

/// Deterministic binary encoder; all integers are little-endian.
#[derive(Default, Clone)]
pub struct ByteWriter { pub bytes: Vec<u8> }
impl ByteWriter {
    pub fn new() -> Self { Self::default() }
    pub fn with_capacity(n: usize) -> Self { Self { bytes: Vec::with_capacity(n) } }
    pub fn len(&self) -> usize { self.bytes.len() }
    pub fn is_empty(&self) -> bool { self.bytes.is_empty() }
    pub fn u8(&mut self, v: u8) { self.bytes.push(v); }
    pub fn bool(&mut self, v: bool) { self.u8(v as u8); }
    pub fn u16(&mut self, v: u16) { self.bytes.extend_from_slice(&v.to_le_bytes()); }
    pub fn i16(&mut self, v: i16) { self.bytes.extend_from_slice(&v.to_le_bytes()); }
    pub fn u32(&mut self, v: u32) { self.bytes.extend_from_slice(&v.to_le_bytes()); }
    pub fn i32(&mut self, v: i32) { self.bytes.extend_from_slice(&v.to_le_bytes()); }
    pub fn u64(&mut self, v: u64) { self.bytes.extend_from_slice(&v.to_le_bytes()); }
    pub fn f32(&mut self, v: f32) { self.bytes.extend_from_slice(&v.to_le_bytes()); }
    pub fn raw(&mut self, v: &[u8]) { self.bytes.extend_from_slice(v); }
    pub fn str_u16(&mut self, v: &str) { let b = v.as_bytes(); self.u16(b.len().min(u16::MAX as usize) as u16); self.raw(&b[..b.len().min(u16::MAX as usize)]); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fnv_known_vectors() {
        assert_eq!(fnv1a_32(b"hello"), 0x4F9F2CAB);
        assert_eq!(fnv1a_64(b"hello"), 0xA430_D846_80AA_BD0B);
        let mut a = HashWriter::new(); a.q(1.0); a.str("x");
        let mut b = HashWriter::new(); b.q(1.0); b.str("x");
        assert_eq!(a.finish(), b.finish());
        b.q(0.1); assert_ne!(a.finish(), b.finish());
    }
}
