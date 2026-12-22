//! Small seeded random generator (xorshift64), so every run can be repeated.

use super::vector::Vector3;
use std::f64::consts::TAU;

#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        // Spread small seeds over all 64 bits; xorshift otherwise starts near zero.
        let mixed = seed
            .wrapping_add(0x9E37_79B9_7F4A_7C15)
            .wrapping_mul(0xBF58_476D_1CE4_E5B9);
        Self(mixed.max(1))
    }

    /// Uniform in [0, 1).
    pub fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }

    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    /// Standard normal sample (Box–Muller).
    pub fn normal(&mut self) -> f64 {
        let radius = (-2.0 * (1.0 - self.unit()).ln()).sqrt();
        radius * (TAU * self.unit()).cos()
    }

    pub fn normal_vector(&mut self) -> Vector3 {
        Vector3::new(self.normal(), self.normal(), self.normal())
    }

    /// Uniform direction on the unit sphere.
    pub fn direction(&mut self) -> Vector3 {
        let z = self.range(-1.0, 1.0);
        let angle = self.range(0.0, TAU);
        let radial = (1.0 - z * z).sqrt();
        Vector3::new(radial * angle.cos(), radial * angle.sin(), z)
    }
}
