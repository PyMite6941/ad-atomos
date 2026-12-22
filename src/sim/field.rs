//! A dissolved chemical on a coarse 3D grid: diffusion, a steady current, and
//! patches held at a fixed concentration.
//!
//! Updates are explicit finite volumes in flux form (upwind for the current), split
//! into as many sub-steps as stability needs. Concentrations are mol/m³, which is
//! the same number as mM.

use super::vector::Vector3;

/// Voxels per axis at most, and the smallest voxel, so the cost stays bounded.
const MAX_CELLS: usize = 12;
const MIN_VOXEL_M: f64 = 6.0e-6;

/// What lies beyond the edges of the grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edge {
    /// Nothing passes.
    Closed,
    /// The far side (a repeating world).
    Wrap,
    /// Fresh liquid at this concentration.
    Reservoir(f64),
}

#[derive(Clone, Debug)]
pub struct Field {
    pub n: [usize; 3],
    half_m: [f64; 3],
    pub voxel_m: [f64; 3],
    pub c: Vec<f64>,
    /// Concentration forced on a voxel (a crystal dissolving there), if any.
    held: Vec<Option<f64>>,
}

impl Field {
    pub fn new(half_m: [f64; 3], value: f64) -> Self {
        let widest = half_m.iter().fold(0.0_f64, |a, &b| a.max(b)) * 2.0;
        let voxel = (widest / MAX_CELLS as f64).max(MIN_VOXEL_M);
        let n = half_m.map(|h| ((2.0 * h / voxel).round() as usize).clamp(2, MAX_CELLS));
        let voxel_m = std::array::from_fn(|k| 2.0 * half_m[k] / n[k] as f64);
        let len = n[0] * n[1] * n[2];
        Self {
            n,
            half_m,
            voxel_m,
            c: vec![value; len],
            held: vec![None; len],
        }
    }

    /// The same chemical on a new grid, sampled from this one.
    pub fn regrid(&self, half_m: [f64; 3]) -> Self {
        let mut f = Self::new(half_m, 0.0);
        for i in 0..f.c.len() {
            f.c[i] = self.sample(f.centre(i));
        }
        f
    }

    fn index(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.n[1] + y) * self.n[0] + x
    }

    fn coords(&self, i: usize) -> [usize; 3] {
        [
            i % self.n[0],
            (i / self.n[0]) % self.n[1],
            i / (self.n[0] * self.n[1]),
        ]
    }

    pub fn centre(&self, i: usize) -> Vector3 {
        let c = self.coords(i);
        Vector3::from_array(std::array::from_fn(|k| {
            -self.half_m[k] + (c[k] as f64 + 0.5) * self.voxel_m[k]
        }))
    }

    pub fn voxel_volume(&self) -> f64 {
        self.voxel_m.iter().product()
    }

    /// The voxel containing a point.
    pub fn voxel_at(&self, p: Vector3) -> usize {
        let p = p.to_array();
        let c: [usize; 3] = std::array::from_fn(|k| {
            let f = (p[k] + self.half_m[k]) / self.voxel_m[k];
            (f.max(0.0) as usize).min(self.n[k] - 1)
        });
        self.index(c[0], c[1], c[2])
    }

    /// Smoothly interpolated concentration at a point.
    pub fn sample(&self, p: Vector3) -> f64 {
        let p = p.to_array();
        let mut lo = [0usize; 3];
        let mut w = [0.0; 3];
        for k in 0..3 {
            let f = ((p[k] + self.half_m[k]) / self.voxel_m[k] - 0.5)
                .clamp(0.0, (self.n[k] - 1) as f64);
            lo[k] = (f as usize).min(self.n[k].saturating_sub(2));
            w[k] = f - lo[k] as f64;
        }
        let mut total = 0.0;
        for corner in 0..8 {
            let mut weight = 1.0;
            let mut at = [0usize; 3];
            for k in 0..3 {
                let up = corner >> k & 1 == 1;
                at[k] = (lo[k] + usize::from(up)).min(self.n[k] - 1);
                weight *= if up { w[k] } else { 1.0 - w[k] };
            }
            total += weight * self.c[self.index(at[0], at[1], at[2])];
        }
        total
    }

    pub fn total_moles(&self) -> f64 {
        self.c.iter().sum::<f64>() * self.voxel_volume()
    }

    pub fn mean(&self) -> f64 {
        self.c.iter().sum::<f64>() / self.c.len() as f64
    }

    /// Hold every voxel within `radius` of `centre` at `value` (at least the voxel
    /// containing the centre).
    pub fn hold(&mut self, centre: Vector3, radius: f64, value: f64) {
        let own = self.voxel_at(centre);
        for i in 0..self.c.len() {
            if i == own || (self.centre(i) - centre).length() <= radius {
                self.held[i] = Some(value);
                self.c[i] = value;
            }
        }
    }

    pub fn release_all(&mut self) {
        self.held.iter_mut().for_each(|h| *h = None);
    }

    /// Take up to `moles` from the voxel containing `p`; returns what was taken.
    pub fn take(&mut self, p: Vector3, moles: f64) -> f64 {
        let i = self.voxel_at(p);
        if self.held[i].is_some() {
            return moles; // a crystal keeps it topped up
        }
        let volume = self.voxel_volume();
        let taken = moles.min(self.c[i] * volume).max(0.0);
        self.c[i] -= taken / volume;
        taken
    }

    /// Diffusion (coefficient `d`, m²/s) and drift with `flow` (m/s) for `dt` seconds.
    pub fn step(&mut self, d: f64, flow: Vector3, dt: f64, edge: Edge) {
        let flow = flow.to_array();
        // Explicit steps are stable below this length; take as many as needed.
        let speed: f64 = (0..3)
            .map(|k| 2.0 * d / self.voxel_m[k].powi(2) + flow[k].abs() / self.voxel_m[k])
            .sum();
        let substeps = ((dt * speed / 0.9).ceil() as usize).clamp(1, 10_000);
        let h = dt / substeps as f64;
        for _ in 0..substeps {
            self.substep(d, flow, h, edge);
        }
    }

    /// One explicit step in flux form: what leaves one voxel enters the next, so a
    /// closed box keeps every molecule.
    fn substep(&mut self, d: f64, flow: [f64; 3], dt: f64, edge: Edge) {
        let n = self.n;
        let mut change = vec![0.0; self.c.len()];
        for k in 0..3 {
            let h = self.voxel_m[k];
            let (forward, backward) = (flow[k].max(0.0), (-flow[k]).max(0.0));
            // Flux across the face from concentration `a` (low side) to `b` (high side),
            // times dt / h: the change of concentration it causes.
            let flux = |a: f64, b: f64| (d * (a - b) / h + forward * a - backward * b) * dt / h;
            for i in 0..self.c.len() {
                let at = self.coords(i);
                let last = at[k] + 1 == n[k];
                if !last {
                    let mut up = at;
                    up[k] += 1;
                    let j = self.index(up[0], up[1], up[2]);
                    let f = flux(self.c[i], self.c[j]);
                    change[i] -= f;
                    change[j] += f;
                    continue;
                }
                match edge {
                    Edge::Closed => {}
                    Edge::Wrap => {
                        let mut first = at;
                        first[k] = 0;
                        let j = self.index(first[0], first[1], first[2]);
                        let f = flux(self.c[i], self.c[j]);
                        change[i] -= f;
                        change[j] += f;
                    }
                    Edge::Reservoir(v) => {
                        // Faces with the fresh liquid at both ends of this axis.
                        change[i] -= flux(self.c[i], v);
                        let mut first = at;
                        first[k] = 0;
                        let j = self.index(first[0], first[1], first[2]);
                        change[j] += flux(v, self.c[j]);
                    }
                }
            }
        }
        for i in 0..self.c.len() {
            self.c[i] = match self.held[i] {
                Some(v) => v,
                None => (self.c[i] + change[i]).max(0.0),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const D: f64 = 6.7e-10;

    #[test]
    fn closed_boxes_keep_every_molecule() {
        let mut f = Field::new([50e-6; 3], 0.0);
        f.c[0] = 10.0;
        let before = f.total_moles();
        for _ in 0..50 {
            f.step(D, Vector3::ZERO, 0.1, Edge::Closed);
        }
        assert!((f.total_moles() / before - 1.0).abs() < 0.01);
        assert!(f.c[0] < 10.0 && f.c[f.c.len() - 1] > 0.0, "it spreads");
    }

    #[test]
    fn spreading_matches_the_diffusion_time() {
        // A step from 1 to 0 across a closed box of length L: the slowest mode
        // (amplitude 4/π between the ends) fades as exp(−t π² D / L²).
        let mut f = Field::new([60e-6, 6e-6, 6e-6], 0.0);
        for i in 0..f.c.len() {
            if f.centre(i).x < 0.0 {
                f.c[i] = 1.0;
            }
        }
        let fade = (120e-6_f64).powi(2) / (std::f64::consts::PI.powi(2) * D);
        let (first, last) = (0, f.n[0] - 1);
        let mut t = 0.0;
        while f.c[first] - f.c[last] > 4.0 / std::f64::consts::PI * (-1.0_f64).exp() {
            f.step(D, Vector3::ZERO, 0.05, Edge::Closed);
            t += 0.05;
        }
        assert!((0.8..1.25).contains(&(t / fade)), "{t} s vs {fade} s");
    }

    #[test]
    fn a_held_source_and_open_edges_make_a_steady_gradient() {
        let mut f = Field::new([50e-6; 3], 0.0);
        f.hold(Vector3::ZERO, 10e-6, 1.0);
        for _ in 0..200 {
            f.step(D, Vector3::ZERO, 0.5, Edge::Reservoir(0.0));
        }
        let near = f.sample(Vector3::new(15e-6, 0.0, 0.0));
        let far = f.sample(Vector3::new(45e-6, 0.0, 0.0));
        assert!(near > far && far > 0.0 && near < 1.0, "{near} {far}");
    }

    #[test]
    fn a_current_carries_chemicals_downstream() {
        let mut f = Field::new([50e-6, 10e-6, 10e-6], 0.0);
        f.hold(Vector3::new(-40e-6, 0.0, 0.0), 1e-6, 1.0);
        for _ in 0..100 {
            f.step(
                1e-11,
                Vector3::new(30e-6, 0.0, 0.0),
                0.2,
                Edge::Reservoir(0.0),
            );
        }
        let downstream = f.sample(Vector3::new(0.0, 0.0, 0.0));
        let mut still = Field::new([50e-6, 10e-6, 10e-6], 0.0);
        still.hold(Vector3::new(-40e-6, 0.0, 0.0), 1e-6, 1.0);
        for _ in 0..100 {
            still.step(1e-11, Vector3::ZERO, 0.2, Edge::Reservoir(0.0));
        }
        assert!(downstream > still.sample(Vector3::ZERO) + 0.05);
    }

    #[test]
    fn taking_never_goes_negative() {
        let mut f = Field::new([20e-6; 3], 1e-3);
        let have = f.c[0] * f.voxel_volume();
        let got = f.take(f.centre(0), have * 10.0);
        assert!((got - have).abs() < 1e-30 && f.c[0] == 0.0);
    }

    #[test]
    fn sampling_is_exact_at_centres() {
        let mut f = Field::new([30e-6; 3], 0.0);
        for (i, c) in f.c.iter_mut().enumerate() {
            *c = i as f64;
        }
        for i in [0, 7, 30] {
            assert!((f.sample(f.centre(i)) - i as f64).abs() < 1e-9);
        }
    }
}
