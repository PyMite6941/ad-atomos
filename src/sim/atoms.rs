//! Noble-gas molecular dynamics: 12-6 Lennard-Jones forces, velocity Verlet.

use super::environment::{AtomEnv, Boundary, Lattice, Species};
use super::rng::Rng;
use super::units::{ANGSTROM, ATOMIC_MASS_UNIT, BOLTZMANN};
use super::vector::Vector3;

pub const STEP_S: f64 = 2.0e-15;
/// Simulated time per second of watching, at 1× speed.
pub const SECONDS_PER_WALL_SECOND: f64 = 1.2e-12;
const THERMOSTAT_TIME_S: f64 = 0.5e-12;

/// Lennard-Jones parameters of one element.
#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub sigma_m: f64,
    pub epsilon_j: f64,
    pub mass_kg: f64,
}

pub fn params(species: Species) -> Params {
    // σ (Å), ε/k (K), mass (u)
    let (sigma, eps_k, mass) = match species {
        Species::Neon => (2.749, 35.6, 20.180),
        Species::Argon => (3.405, 119.8, 39.948),
        Species::Krypton => (3.60, 171.0, 83.798),
        Species::Xenon => (4.10, 221.0, 131.293),
    };
    Params {
        sigma_m: sigma * ANGSTROM,
        epsilon_j: eps_k * BOLTZMANN,
        mass_kg: mass * ATOMIC_MASS_UNIT,
    }
}

impl Params {
    /// Separation where the force between two atoms is zero.
    pub fn rest_distance_m(&self) -> f64 {
        2f64.powf(1.0 / 6.0) * self.sigma_m
    }
}

#[derive(Clone, Debug)]
pub struct Atom {
    pub position_m: Vector3,
    pub velocity_m_s: Vector3,
}

#[derive(Clone, Debug)]
pub struct Atoms {
    pub atoms: Vec<Atom>,
    pub elapsed_s: f64,
    /// Half the box width actually used (the setting, or larger if needed to fit).
    pub half_m: f64,
    env: AtomEnv,
    params: Params,
    pinned: Vec<Vector3>,
    forces: Vec<Vector3>,
    potential_j: f64,
}

impl Atoms {
    pub fn new(env: &AtomEnv) -> Self {
        let params = params(env.species);
        let pinned: Vec<Vector3> = env
            .props
            .iter()
            .map(|p| Vector3::from_array(p.position) * ANGSTROM)
            .collect();
        let spacing = params.rest_distance_m() * env.spacing;
        let sites = sites(env, spacing, &pinned, params.sigma_m);
        let reach = sites
            .iter()
            .flat_map(|p| p.to_array())
            .fold(0.0, |m: f64, x| m.max(x.abs()));
        let mut rng = Rng::new(env.seed);
        let atoms = sites
            .into_iter()
            .map(|position_m| Atom {
                position_m,
                velocity_m_s: rng.normal_vector(),
            })
            .collect();
        let mut s = Self {
            atoms,
            elapsed_s: 0.0,
            half_m: (env.half_size_a * ANGSTROM).max(reach + spacing * 0.5),
            env: env.clone(),
            params,
            pinned,
            forces: Vec::new(),
            potential_j: 0.0,
        };
        if s.drift_free() {
            let total = s
                .atoms
                .iter()
                .fold(Vector3::ZERO, |sum, a| sum + a.velocity_m_s);
            let mean = total / s.atoms.len() as f64;
            for a in &mut s.atoms {
                a.velocity_m_s -= mean;
            }
        }
        s.set_temperature(env.temperature_k);
        s.update_forces();
        s
    }

    /// Change the environment. Temperature and thermostat act on the running atoms;
    /// anything else starts again from the new lattice.
    pub fn apply(&mut self, env: &AtomEnv) {
        let same_start = AtomEnv {
            temperature_k: self.env.temperature_k,
            thermostat: self.env.thermostat,
            ..env.clone()
        } == self.env;
        if !same_start {
            *self = Self::new(env);
            return;
        }
        if env.temperature_k != self.env.temperature_k && !env.thermostat {
            self.set_temperature(env.temperature_k);
        }
        self.env = env.clone();
    }

    pub fn params(&self) -> Params {
        self.params
    }

    /// True when nothing outside can give the atoms a net push.
    fn drift_free(&self) -> bool {
        self.atoms.len() > 1 && self.pinned.is_empty() && self.env.boundary != Boundary::Walls
    }

    fn degrees_of_freedom(&self) -> f64 {
        3.0 * self.atoms.len() as f64 - if self.drift_free() { 3.0 } else { 0.0 }
    }

    pub fn kinetic_j(&self) -> f64 {
        let v2: f64 = self
            .atoms
            .iter()
            .map(|a| a.velocity_m_s.length_squared())
            .sum();
        0.5 * self.params.mass_kg * v2
    }

    pub fn potential_j(&self) -> f64 {
        self.potential_j
    }

    pub fn total_j(&self) -> f64 {
        self.kinetic_j() + self.potential_j
    }

    pub fn temperature_k(&self) -> f64 {
        2.0 * self.kinetic_j() / (self.degrees_of_freedom() * BOLTZMANN)
    }

    fn set_temperature(&mut self, kelvin: f64) {
        let now = self.temperature_k();
        if now > 0.0 {
            self.scale_velocities((kelvin / now).sqrt());
        }
    }

    fn scale_velocities(&mut self, factor: f64) {
        for a in &mut self.atoms {
            a.velocity_m_s = a.velocity_m_s * factor;
        }
    }

    pub fn step(&mut self) {
        let half_kick = 0.5 * STEP_S / self.params.mass_kg;
        for (a, f) in self.atoms.iter_mut().zip(&self.forces) {
            a.velocity_m_s += *f * half_kick;
            a.position_m += a.velocity_m_s * STEP_S;
        }
        self.confine();
        self.update_forces();
        for (a, f) in self.atoms.iter_mut().zip(&self.forces) {
            a.velocity_m_s += *f * half_kick;
        }
        if self.env.thermostat {
            // Berendsen: pull the temperature toward the target over THERMOSTAT_TIME_S.
            let now = self.temperature_k().max(1e-3);
            let factor = 1.0 + STEP_S / THERMOSTAT_TIME_S * (self.env.temperature_k / now - 1.0);
            self.scale_velocities(factor.clamp(0.81, 1.21).sqrt());
        }
        self.elapsed_s += STEP_S;
    }

    fn confine(&mut self) {
        let half = self.half_m;
        if self.env.boundary == Boundary::Open {
            return;
        }
        for a in &mut self.atoms {
            let mut p = a.position_m.to_array();
            let mut v = a.velocity_m_s.to_array();
            for k in 0..3 {
                if p[k].abs() <= half {
                    continue;
                }
                if self.env.boundary == Boundary::Wrap {
                    p[k] = ((p[k] + half).rem_euclid(2.0 * half) - half).clamp(-half, half);
                } else {
                    let side = p[k].signum();
                    p[k] = side * half;
                    v[k] = -side * v[k].abs();
                }
            }
            a.position_m = Vector3::from_array(p);
            a.velocity_m_s = Vector3::from_array(v);
        }
    }

    /// Vector from b to a, by the shortest way round when the box wraps.
    fn separation(&self, a: Vector3, b: Vector3) -> Vector3 {
        let d = a - b;
        if self.env.boundary != Boundary::Wrap {
            return d;
        }
        let width = 2.0 * self.half_m;
        Vector3::from_array(d.to_array().map(|x| x - width * (x / width).round()))
    }

    fn update_forces(&mut self) {
        let n = self.atoms.len();
        let mut forces = vec![Vector3::ZERO; n];
        let mut potential = 0.0;
        for i in 0..n {
            let here = self.atoms[i].position_m;
            for j in i + 1..n {
                let (f, e) = self.pair(self.separation(here, self.atoms[j].position_m));
                forces[i] += f;
                forces[j] -= f;
                potential += e;
            }
            for &p in &self.pinned {
                let (f, e) = self.pair(self.separation(here, p));
                forces[i] += f;
                potential += e;
            }
        }
        self.forces = forces;
        self.potential_j = potential;
    }

    /// Force on the first atom, and energy, of a pair separated by `d`.
    fn pair(&self, d: Vector3) -> (Vector3, f64) {
        let r2 = d.length_squared().max(1e-24);
        let s6 = (self.params.sigma_m * self.params.sigma_m / r2).powi(3);
        let eps = self.params.epsilon_j;
        (
            d * (24.0 * eps / r2 * (2.0 * s6 * s6 - s6)),
            4.0 * eps * (s6 * s6 - s6),
        )
    }
}

/// The `count` lattice sites nearest the centre that don't overlap a pinned atom.
fn sites(env: &AtomEnv, spacing: f64, pinned: &[Vector3], sigma: f64) -> Vec<Vector3> {
    // Plenty for MAX_ATOMS even with sites lost to pinned atoms.
    const N: i32 = 6;
    let mut v = Vec::new();
    for i in -N..=N {
        for j in -N..=N {
            for k in -N..=N {
                let p = Vector3::new(f64::from(i), f64::from(j), f64::from(k));
                match env.lattice {
                    // Half-step offset so 8 atoms make a cube around the centre.
                    Lattice::Cubic => v.push((p + Vector3::new(0.5, 0.5, 0.5)) * spacing),
                    Lattice::Fcc if (i + j + k) % 2 == 0 => {
                        v.push(p * (spacing / 2f64.sqrt()));
                    }
                    Lattice::Fcc => {}
                }
            }
        }
    }
    v.retain(|s| pinned.iter().all(|p| (*s - *p).length() > sigma));
    v.sort_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
    v.truncate(env.count);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::environment::{MAX_ATOMS, MAX_PROPS, Prop, PropKind};

    fn steps(a: &mut Atoms, n: usize) {
        for _ in 0..n {
            a.step();
        }
    }

    #[test]
    fn force_is_zero_at_rest_distance_and_matches_the_energy_slope() {
        for species in Species::ALL {
            let a = Atoms::new(&AtomEnv {
                species,
                ..Default::default()
            });
            let p = a.params();
            let at = |r: f64| a.pair(Vector3::new(r, 0.0, 0.0));
            assert!((at(p.rest_distance_m()).0.x * p.sigma_m / p.epsilon_j).abs() < 1e-9);
            assert!(at(0.95 * p.sigma_m).0.x > 0.0 && at(1.5 * p.sigma_m).0.x < 0.0);
            for r in [0.95, 1.1, 1.5, 2.5].map(|k| k * p.sigma_m) {
                let h = 1e-5 * p.sigma_m;
                let slope = -(at(r + h).1 - at(r - h).1) / (2.0 * h);
                assert!((at(r).0.x - slope).abs() < 1e-6 * slope.abs());
            }
        }
    }

    #[test]
    fn starts_at_the_set_temperature_without_drift() {
        let a = Atoms::new(&AtomEnv::default());
        assert!((a.temperature_k() - 30.0).abs() < 1e-9);
        let drift = a
            .atoms
            .iter()
            .fold(Vector3::ZERO, |s, x| s + x.velocity_m_s);
        assert!(drift.length() < 1e-9);
    }

    #[test]
    fn energy_is_conserved_for_every_species_and_boundary() {
        for species in Species::ALL {
            for boundary in [Boundary::Open, Boundary::Walls] {
                let mut a = Atoms::new(&AtomEnv {
                    species,
                    boundary,
                    count: 8,
                    ..Default::default()
                });
                let start = a.total_j();
                steps(&mut a, 2000);
                let drift = ((a.total_j() - start) / start).abs();
                assert!(drift < 2e-3, "{species:?} {boundary:?}: {drift}");
            }
        }
    }

    #[test]
    fn thermostat_reaches_its_target() {
        let mut a = Atoms::new(&AtomEnv {
            thermostat: true,
            temperature_k: 40.0,
            ..Default::default()
        });
        steps(&mut a, 5000);
        let mut mean = 0.0;
        for _ in 0..2000 {
            a.step();
            mean += a.temperature_k() / 2000.0;
        }
        assert!((mean - 40.0).abs() < 4.0, "{mean} K");
    }

    #[test]
    fn boxes_hold_hot_gas() {
        for boundary in [Boundary::Walls, Boundary::Wrap] {
            let mut a = Atoms::new(&AtomEnv {
                boundary,
                temperature_k: 800.0,
                spacing: 1.5,
                ..Default::default()
            });
            steps(&mut a, 2000);
            for x in &a.atoms {
                assert!(x.position_m.to_array().iter().all(|p| p.abs() <= a.half_m));
            }
        }
    }

    #[test]
    fn every_allowed_size_fits_and_stays_finite() {
        for lattice in [Lattice::Cubic, Lattice::Fcc] {
            for count in [1, 2, MAX_ATOMS] {
                let props = (0..MAX_PROPS as u32)
                    .map(|i| Prop {
                        id: i,
                        kind: PropKind::PinnedAtom,
                        position: [
                            f64::from(i % 4) * 4.0 - 6.0,
                            f64::from(i / 4) * 2.0 - 6.0,
                            0.0,
                        ],
                        radius: 1.5,
                        strength: 1.0,
                    })
                    .collect();
                let mut a = Atoms::new(&AtomEnv {
                    lattice,
                    count,
                    props,
                    boundary: Boundary::Walls,
                    ..Default::default()
                });
                assert_eq!(a.atoms.len(), count);
                steps(&mut a, 20);
                assert!(a.temperature_k().is_finite());
            }
        }
    }

    #[test]
    fn temperature_edits_keep_the_run_and_other_edits_restart_it() {
        let mut env = AtomEnv::default();
        let mut a = Atoms::new(&env);
        steps(&mut a, 10);
        env.temperature_k = 60.0;
        a.apply(&env);
        assert!(a.elapsed_s > 0.0 && (a.temperature_k() - 60.0).abs() < 1e-9);
        env.count = 8;
        a.apply(&env);
        assert_eq!((a.elapsed_s, a.atoms.len()), (0.0, 8));
    }
}
