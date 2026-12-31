//! Deterministic fixed-integer math, PRNG and hashing for the simulation core.
//! No floating-point numbers are used inside `src/core`, `src/rules` or `src/sim`.

use serde::{Deserialize, Serialize};

pub mod fog;
pub mod grid;
pub mod pathfind;

pub const SUB: i64 = 1024;
pub const MAP_W: usize = 72;
pub const MAP_H: usize = 72;

pub const fn sub_from_cell(c: i32) -> i64 {
    (c as i64) * SUB + SUB / 2
}

pub const fn cell_from_sub(p: i64) -> i32 {
    (p.div_euclid(SUB)) as i32
}

/// Deterministic squared Euclidean distance in sub-cell space (may saturate for huge values).
pub fn dist_sq(ax: i64, az: i64, bx: i64, bz: i64) -> i64 {
    let dx = ax.saturating_sub(bx);
    let dz = az.saturating_sub(bz);
    dx.saturating_mul(dx).saturating_add(dz.saturating_mul(dz))
}

pub fn range_sq(cells: u32) -> i64 {
    let s = (cells as i64) * SUB;
    s * s
}

/// Integer Newton square root, bit-exact on every CPU architecture.
pub fn isqrt(n: u64) -> u64 {
    if n < 2 {
        return n;
    }
    let mut x = n / 2;
    let mut y = (x + n / x) / 2;
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

/// Convert cells/second to integer sub-cell steps per simulation tick at `tps`.
pub const fn cps_to_sub_per_tick(cps_tenths: u32, tps: u32) -> u32 {
    (cps_tenths * (SUB as u32) / 10) / tps
}

/// Xorshift64* deterministic PRNG.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Rng {
    pub state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self { state: if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed } }
    }
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub fn below(&mut self, n: u64) -> u64 {
        if n == 0 { 0 } else { self.next_u64() % n }
    }
    pub fn chance_pct(&mut self, pct: u32) -> bool {
        self.below(100) < pct as u64
    }
    pub fn range_i64(&mut self, lo: i64, hi: i64) -> i64 {
        if hi <= lo { lo } else { lo + (self.below((hi - lo) as u64 + 1) as i64) }
    }
}

/// FNV-1a 64-bit streaming hasher for state checksums.
pub struct Hasher(pub u64);

impl Hasher {
    pub fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
    pub fn write_u64(&mut self, v: u64) {
        for b in v.to_le_bytes() {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(0x100_0000_01b3);
        }
    }
    pub fn write_i64(&mut self, v: i64) {
        self.write_u64(v as u64);
    }
    pub fn write_u32(&mut self, v: u32) {
        self.write_u64(v as u64);
    }
    pub fn finish(&self) -> u64 {
        self.0
    }
}
