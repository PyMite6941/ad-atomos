//! DNA: ideal helix geometry plus an estimate of when the two strands come apart.
//!
//! Geometry: representative rise, radius and twist per form. Melting temperature:
//! the usual bench formulas (Wallace rule for short strands, a GC/salt/length fit
//! for longer). Assumptions: a 3 °C-wide melting curve, a 2 s response, and
//! strands that open from the ends inward.

use super::environment::{DnaEnv, DnaForm};
use super::units::NANOMETRE;
use super::vector::Vector3;
use std::f64::consts::{PI, TAU};

const MELT_WIDTH_C: f64 = 3.0;
const RESPONSE_S: f64 = 2.0;

pub struct Geometry {
    pub rise_m: f64,
    pub radius_m: f64,
    /// Twist per base pair, radians; positive = right-handed.
    pub twist: f64,
}

pub fn geometry(form: DnaForm) -> Geometry {
    let (rise, radius, per_turn) = match form {
        DnaForm::A => (0.26, 1.15, 11.0),
        DnaForm::B => (0.34, 1.0, 10.5),
        DnaForm::Z => (0.37, 0.9, -12.0),
    };
    Geometry {
        rise_m: rise * NANOMETRE,
        radius_m: radius * NANOMETRE,
        twist: TAU / per_turn,
    }
}

pub fn complement(base: u8) -> u8 {
    match base {
        b'A' => b'T',
        b'T' => b'A',
        b'G' => b'C',
        b'C' => b'G',
        other => other,
    }
}

#[derive(Clone, Debug)]
pub struct Dna {
    pub elapsed_s: f64,
    /// Fraction of the helix that has come apart, 0 to 1.
    pub open: f64,
    env: DnaEnv,
}

impl Dna {
    pub fn new(env: &DnaEnv) -> Self {
        Self {
            elapsed_s: 0.0,
            open: 0.0,
            env: env.clone(),
        }
    }

    pub fn apply(&mut self, env: &DnaEnv) {
        self.env = env.clone();
    }

    pub fn sequence(&self) -> &str {
        &self.env.sequence
    }

    pub fn gc_fraction(&self) -> f64 {
        let bases = self.env.sequence.bytes();
        bases.filter(|b| b"GC".contains(b)).count() as f64 / self.env.sequence.len() as f64
    }

    /// Estimated melting temperature, °C.
    pub fn melting_c(&self) -> f64 {
        let n = self.env.sequence.len() as f64;
        let gc = self.gc_fraction();
        if n < 14.0 {
            2.0 * n * (1.0 - gc) + 4.0 * n * gc
        } else {
            81.5 + 16.6 * (self.env.salt_mm / 1000.0).log10() + 41.0 * gc - 675.0 / n
        }
    }

    /// Open fraction the helix settles to at this temperature.
    pub fn settled_open(&self) -> f64 {
        1.0 / (1.0 + (-(self.env.temperature_c - self.melting_c()) / MELT_WIDTH_C).exp())
    }

    /// Any step size is safe: the relaxation is solved exactly.
    pub fn advance(&mut self, seconds: f64) {
        let target = self.settled_open();
        self.open = target + (self.open - target) * (-seconds / RESPONSE_S).exp();
        self.elapsed_s += seconds;
    }

    /// How far base pair `index` has opened, 0 to 1. Ends open first.
    pub fn pair_open(&self, index: usize) -> f64 {
        let n = self.env.sequence.len();
        let from_end = index.min(n.saturating_sub(index + 1)) as f64;
        (self.open * (n as f64 / 2.0 + 1.0) - from_end).clamp(0.0, 1.0)
    }

    pub fn length_m(&self) -> f64 {
        (self.env.sequence.len() - 1) as f64 * geometry(self.env.form).rise_m
    }

    /// Backbone position of base `index` on strand 0 or 1. The helix runs along Y,
    /// centred on the origin.
    pub fn base_position_m(&self, index: usize, strand: usize) -> Vector3 {
        let g = geometry(self.env.form);
        let angle = index as f64 * g.twist + strand as f64 * PI;
        let radius = g.radius_m * (1.0 + 1.5 * self.pair_open(index));
        // −sin on Z makes a positive twist right-handed about +Y.
        Vector3::new(
            radius * angle.cos(),
            index as f64 * g.rise_m - self.length_m() / 2.0,
            -radius * angle.sin(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(temperature_c: f64) -> Dna {
        Dna::new(&DnaEnv {
            temperature_c,
            ..Default::default()
        })
    }

    #[test]
    fn geometry_matches_the_table_and_handedness() {
        for (form, sign) in [(DnaForm::A, 1.0), (DnaForm::B, 1.0), (DnaForm::Z, -1.0)] {
            let dna = Dna::new(&DnaEnv {
                form,
                ..Default::default()
            });
            let g = geometry(form);
            let (a, b) = (dna.base_position_m(0, 0), dna.base_position_m(1, 0));
            assert!((a.x.hypot(a.z) - g.radius_m).abs() < 1e-18);
            assert!((b.y - a.y - g.rise_m).abs() < 1e-18);
            // Y part of a × b: positive = turning counter-clockwise about +Y while rising.
            assert!((a.z * b.x - a.x * b.z) * sign > 0.0);
        }
    }

    #[test]
    fn strands_are_paired_when_cold_and_apart_when_hot() {
        let (mut cold, mut hot) = (at(20.0), at(105.0));
        cold.advance(60.0);
        hot.advance(60.0);
        assert!(cold.open < 0.01 && hot.open > 0.99);
        assert_eq!(hot.pair_open(9), 1.0);
    }

    #[test]
    fn ends_open_before_the_middle() {
        let mut dna = at(0.0);
        dna.open = 0.3;
        assert!(dna.pair_open(0) > dna.pair_open(10));
        assert_eq!(dna.pair_open(0), dna.pair_open(19));
    }

    #[test]
    fn gc_and_salt_raise_the_melting_point() {
        let tm = |s: &str, salt_mm| {
            Dna::new(&DnaEnv {
                sequence: s.into(),
                salt_mm,
                ..Default::default()
            })
            .melting_c()
        };
        assert!(tm(&"GC".repeat(10), 150.0) > tm(&"AT".repeat(10), 150.0));
        assert!(tm(&"AT".repeat(10), 1000.0) > tm(&"AT".repeat(10), 50.0));
        assert_eq!(tm("ATGC", 150.0), 12.0); // Wallace: 2·2 + 4·2
    }
}
