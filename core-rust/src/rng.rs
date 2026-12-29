//! Deterministic, dependency-free PRNG. SplitMix64 has a tiny state and stable output on every platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetRng {
    state: u64,
}

impl DetRng {
    pub fn new(seed: u64) -> Self { Self { state: seed.wrapping_add(0x9E37_79B9_7F4A_7C15) } }
    pub fn state(&self) -> u64 { self.state }
    pub fn set_state(&mut self, state: u64) { self.state = state; }
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn next_u32(&mut self) -> u32 { (self.next_u64() >> 32) as u32 }
    /// Uniform float in [0, 1).
    pub fn f64(&mut self) -> f64 { ((self.next_u64() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64)) }
    /// Integer in the inclusive range [lo, hi].
    pub fn range_i32(&mut self, lo: i32, hi: i32) -> i32 {
        if hi <= lo { return lo; }
        let span = (hi as i64 - lo as i64 + 1) as u64;
        (lo as i64 + (self.next_u64() % span) as i64) as i32
    }
    pub fn range_usize(&mut self, lo: usize, hi_exclusive: usize) -> usize {
        if hi_exclusive <= lo { return lo; }
        lo + (self.next_u64() % ((hi_exclusive - lo) as u64)) as usize
    }
    pub fn chance(&mut self, p: f64) -> bool {
        if p <= 0.0 { let _ = self.next_u64(); return false; }
        if p >= 1.0 { let _ = self.next_u64(); return true; }
        self.f64() < p
    }
    pub fn pick_weighted(&mut self, weights: &[f64]) -> usize {
        let total: f64 = weights.iter().filter(|w| **w > 0.0).sum();
        if total <= 0.0 { return 0; }
        let mut roll = self.f64() * total;
        for (i, w) in weights.iter().enumerate() {
            if *w <= 0.0 { continue; }
            if roll < *w { return i; }
            roll -= *w;
        }
        weights.iter().rposition(|w| *w > 0.0).unwrap_or(0)
    }
    pub fn shuffle<T>(&mut self, values: &mut [T]) {
        for i in (1..values.len()).rev() {
            let j = (self.next_u64() % (i as u64 + 1)) as usize;
            values.swap(i, j);
        }
    }
    pub fn fork(&mut self, salt: u64) -> Self {
        let a = self.next_u64();
        let b = self.next_u64().rotate_left(17);
        Self::new(a ^ b.wrapping_mul(0xD6E8_FEB8_6659_FD93) ^ salt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deterministic_and_bounded() {
        let mut a = DetRng::new(42); let mut b = DetRng::new(42);
        for _ in 0..2000 { assert_eq!(a.next_u32(), b.next_u32()); }
        let mut r = DetRng::new(99);
        for _ in 0..10000 { let v = r.f64(); assert!((0.0..1.0).contains(&v)); }
        for _ in 0..1000 { let v = r.range_i32(-3, 5); assert!((-3..=5).contains(&v)); }
        assert_eq!(DetRng::new(7).pick_weighted(&[0.0, 0.0, 3.0]), 2);
    }
}
