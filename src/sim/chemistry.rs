//! Gas-phase chemical reactions, molecule by molecule.
//!
//! WHEN reactions happen is exact for the model: Gillespie's stochastic simulation
//! algorithm with mass-action rates. Forward rate constants are Arrhenius fits from
//! the literature; reverse rate constants come from the equilibrium constant, which
//! comes from standard enthalpies and entropies (NIST), so the mixture settles to the
//! right equilibrium at every temperature.
//!
//! WHERE molecules are is only a picture: real gas molecules would cross this box
//! billions of times between reactions, so they are shown drifting slowly and the
//! molecules that react are chosen near each other. Positions never affect rates.

use super::rng::Rng;
use super::units::{ATOMIC_MASS_UNIT, AVOGADRO, BOLTZMANN, GAS_CONSTANT, NANOMETRE};
use super::vector::Vector3;
use serde::{Deserialize, Serialize};

/// Standard pressure for the tabulated data, Pa.
const STANDARD_PRESSURE: f64 = 1.0e5;
/// Shown drift speed per metre-per-second of real thermal speed (display only).
const DRIFT_PER_SPEED: f64 = 0.012 * NANOMETRE;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Element {
    H,
    N,
    O,
    I,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Molecule {
    H2,
    I2,
    HI,
    NO,
    O2,
    NO2,
    N2O4,
    O3,
}

pub struct MoleculeData {
    pub formula: &'static str,
    pub name: &'static str,
    pub mass_u: f64,
    /// Standard enthalpy of formation of the gas at 298.15 K, kJ/mol.
    pub enthalpy_kj: f64,
    /// Standard molar entropy of the gas at 298.15 K, J/(mol·K).
    pub entropy_j: f64,
    /// Atoms and their positions in ångströms, from typical bond lengths and angles.
    pub atoms: &'static [(Element, [f64; 3])],
}

impl Molecule {
    /// Thermochemistry: NIST Chemistry WebBook.
    pub fn data(self) -> &'static MoleculeData {
        use Element::*;
        match self {
            Molecule::H2 => &MoleculeData {
                formula: "H₂",
                name: "hydrogen",
                mass_u: 2.016,
                enthalpy_kj: 0.0,
                entropy_j: 130.68,
                atoms: &[(H, [-0.37, 0.0, 0.0]), (H, [0.37, 0.0, 0.0])],
            },
            Molecule::I2 => &MoleculeData {
                formula: "I₂",
                name: "iodine",
                mass_u: 253.809,
                enthalpy_kj: 62.42,
                entropy_j: 260.69,
                atoms: &[(I, [-1.33, 0.0, 0.0]), (I, [1.33, 0.0, 0.0])],
            },
            Molecule::HI => &MoleculeData {
                formula: "HI",
                name: "hydrogen iodide",
                mass_u: 127.912,
                enthalpy_kj: 26.50,
                entropy_j: 206.59,
                atoms: &[(H, [-1.2, 0.0, 0.0]), (I, [0.41, 0.0, 0.0])],
            },
            Molecule::NO => &MoleculeData {
                formula: "NO",
                name: "nitric oxide",
                mass_u: 30.006,
                enthalpy_kj: 90.29,
                entropy_j: 210.76,
                atoms: &[(N, [-0.575, 0.0, 0.0]), (O, [0.575, 0.0, 0.0])],
            },
            Molecule::O2 => &MoleculeData {
                formula: "O₂",
                name: "oxygen",
                mass_u: 31.998,
                enthalpy_kj: 0.0,
                entropy_j: 205.15,
                atoms: &[(O, [-0.605, 0.0, 0.0]), (O, [0.605, 0.0, 0.0])],
            },
            Molecule::NO2 => &MoleculeData {
                formula: "NO₂",
                name: "nitrogen dioxide",
                mass_u: 46.005,
                enthalpy_kj: 33.10,
                entropy_j: 240.04,
                atoms: &[
                    (N, [0.0, 0.16, 0.0]),
                    (O, [-1.10, -0.31, 0.0]),
                    (O, [1.10, -0.31, 0.0]),
                ],
            },
            Molecule::N2O4 => &MoleculeData {
                formula: "N₂O₄",
                name: "dinitrogen tetroxide",
                mass_u: 92.011,
                enthalpy_kj: 9.08,
                entropy_j: 304.38,
                atoms: &[
                    (N, [-0.89, 0.0, 0.0]),
                    (N, [0.89, 0.0, 0.0]),
                    (O, [-1.35, 1.10, 0.0]),
                    (O, [-1.35, -1.10, 0.0]),
                    (O, [1.35, 1.10, 0.0]),
                    (O, [1.35, -1.10, 0.0]),
                ],
            },
            Molecule::O3 => &MoleculeData {
                formula: "O₃",
                name: "ozone",
                mass_u: 47.997,
                enthalpy_kj: 142.67,
                entropy_j: 238.92,
                atoms: &[
                    (O, [0.0, 0.45, 0.0]),
                    (O, [-1.09, -0.22, 0.0]),
                    (O, [1.09, -0.22, 0.0]),
                ],
            },
        }
    }
}

/// The reactions on offer. Each runs both ways.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ReactionKind {
    /// H₂ + I₂ ⇌ 2 HI — Bodenstein's classic.
    #[default]
    HydrogenIodide,
    /// N₂O₄ ⇌ 2 NO₂ — the brown gas that darkens when warmed.
    NitrogenDioxide,
    /// NO + O₃ ⇌ NO₂ + O₂ — how traffic fumes destroy ozone.
    OzoneNitricOxide,
}

pub struct Reaction {
    pub equation: &'static str,
    pub reactants: &'static [(Molecule, u32)],
    pub products: &'static [(Molecule, u32)],
    /// Arrhenius factor, SI units: 1/s for one reactant, m³/(mol·s) for two.
    pub prefactor: f64,
    /// Activation energy, J/mol.
    pub activation_j: f64,
    pub source: &'static str,
}

impl ReactionKind {
    pub const ALL: [Self; 3] = [
        Self::HydrogenIodide,
        Self::NitrogenDioxide,
        Self::OzoneNitricOxide,
    ];

    pub fn reaction(self) -> &'static Reaction {
        use Molecule::*;
        match self {
            Self::HydrogenIodide => &Reaction {
                equation: "H₂ + I₂ ⇌ 2 HI",
                reactants: &[(H2, 1), (I2, 1)],
                products: &[(HI, 2)],
                // 1.0×10¹¹ L/(mol·s), 165 kJ/mol: about 0.05 L/(mol·s) at 700 K.
                prefactor: 1.0e8,
                activation_j: 165.0e3,
                source: "Arrhenius fit to Sullivan (1967) and Bodenstein's data; approximate",
            },
            Self::NitrogenDioxide => &Reaction {
                equation: "N₂O₄ ⇌ 2 NO₂",
                reactants: &[(N2O4, 1)],
                products: &[(NO2, 2)],
                // Near 10⁵ /s at room temperature and 1 bar (the rate varies with pressure).
                prefactor: 4.0e14,
                activation_j: 54.4e3,
                source: "order of magnitude from relaxation studies near 1 bar; approximate",
            },
            Self::OzoneNitricOxide => &Reaction {
                equation: "NO + O₃ ⇌ NO₂ + O₂",
                reactants: &[(NO, 1), (O3, 1)],
                products: &[(NO2, 1), (O2, 1)],
                // 3.0×10⁻¹² exp(−1500/T) cm³/(molecule·s), JPL evaluation.
                prefactor: 3.0e-12 * 1e-6 * AVOGADRO,
                activation_j: 1500.0 * GAS_CONSTANT,
                source: "NASA JPL kinetics evaluation (Burkholder et al. 2019)",
            },
        }
    }

    pub fn label(self) -> &'static str {
        self.reaction().equation
    }

    /// Every molecule involved, reactants first.
    pub fn species(self) -> Vec<Molecule> {
        let r = self.reaction();
        r.reactants
            .iter()
            .chain(r.products)
            .map(|(m, _)| *m)
            .collect()
    }
}

impl Reaction {
    /// Standard reaction enthalpy, J/mol (taken as constant with temperature).
    pub fn enthalpy_j(&self) -> f64 {
        self.sum(|d| d.enthalpy_kj * 1e3)
    }

    /// Standard reaction entropy, J/(mol·K) (taken as constant with temperature).
    pub fn entropy_j(&self) -> f64 {
        self.sum(|d| d.entropy_j)
    }

    fn sum(&self, f: impl Fn(&MoleculeData) -> f64) -> f64 {
        let side = |s: &[(Molecule, u32)]| {
            s.iter()
                .map(|(m, n)| f64::from(*n) * f(m.data()))
                .sum::<f64>()
        };
        side(self.products) - side(self.reactants)
    }

    fn mole_change(&self) -> f64 {
        let count = |s: &[(Molecule, u32)]| s.iter().map(|(_, n)| f64::from(*n)).sum::<f64>();
        count(self.products) - count(self.reactants)
    }

    /// Equilibrium constant in pressures (bar): exp(−ΔG°/RT).
    pub fn kp(&self, temperature_k: f64) -> f64 {
        let dg = self.enthalpy_j() - temperature_k * self.entropy_j();
        (-dg / (GAS_CONSTANT * temperature_k)).exp()
    }

    /// Equilibrium constant in concentrations (mol/m³ to the power of the mole change).
    pub fn kc(&self, temperature_k: f64) -> f64 {
        let reference = STANDARD_PRESSURE / (GAS_CONSTANT * temperature_k);
        self.kp(temperature_k) * reference.powf(self.mole_change())
    }

    pub fn forward_k(&self, temperature_k: f64) -> f64 {
        self.prefactor * (-self.activation_j / (GAS_CONSTANT * temperature_k)).exp()
    }

    /// Chosen so that forward / reverse = Kc (detailed balance).
    pub fn reverse_k(&self, temperature_k: f64) -> f64 {
        self.forward_k(temperature_k) / self.kc(temperature_k)
    }
}

/// How the start of a reaction is set up.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChemEnv {
    pub reaction: ReactionKind,
    /// Starting number of each molecule, in `ReactionKind::species` order.
    pub amounts: Vec<u32>,
    pub temperature_k: f64,
    /// Starting pressure; it sets the size of the (rigid) box.
    pub pressure_bar: f64,
    /// Simulated seconds per second of watching, at 1× speed.
    pub time_scale: f64,
    pub seed: u64,
}

impl Default for ChemEnv {
    fn default() -> Self {
        Self::for_reaction(ReactionKind::HydrogenIodide)
    }
}

impl ChemEnv {
    /// A sensible start for each reaction.
    pub fn for_reaction(reaction: ReactionKind) -> Self {
        let (amounts, temperature_k, time_scale) = match reaction {
            ReactionKind::HydrogenIodide => (vec![80, 80, 0], 700.0, 300.0),
            ReactionKind::NitrogenDioxide => (vec![120, 0], 298.15, 1e-5),
            ReactionKind::OzoneNitricOxide => (vec![100, 100, 0, 0], 298.15, 1e-5),
        };
        Self {
            reaction,
            amounts,
            temperature_k,
            pressure_bar: 1.0,
            time_scale,
            seed: 1,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub molecule: Molecule,
    pub position_m: Vector3,
    velocity: Vector3,
    /// Display-only tumbling: axis and angle.
    pub axis: Vector3,
    pub angle: f64,
    spin: f64,
}

#[derive(Clone, Debug)]
pub struct Chemistry {
    pub particles: Vec<Particle>,
    pub elapsed_s: f64,
    pub volume_m3: f64,
    /// Reactions that have happened each way.
    pub forward_events: u64,
    pub reverse_events: u64,
    env: ChemEnv,
    rng: Rng,
}

fn avogadro_volume(v: f64) -> f64 {
    AVOGADRO * v
}

impl Chemistry {
    pub fn new(env: &ChemEnv) -> Self {
        let total: u32 = env.amounts.iter().sum();
        let temperature = env.temperature_k;
        let volume_m3 =
            f64::from(total.max(1)) * BOLTZMANN * temperature / (env.pressure_bar * 1e5);
        let mut s = Self {
            particles: Vec::new(),
            elapsed_s: 0.0,
            volume_m3,
            forward_events: 0,
            reverse_events: 0,
            env: env.clone(),
            rng: Rng::new(env.seed),
        };
        for (m, n) in env.reaction.species().into_iter().zip(&env.amounts) {
            for _ in 0..*n {
                let p = s.random_point();
                s.spawn(m, p);
            }
        }
        s
    }

    /// Temperature and speed change the running mixture; anything else starts again.
    pub fn apply(&mut self, env: &ChemEnv) {
        let same_start = ChemEnv {
            temperature_k: self.env.temperature_k,
            time_scale: self.env.time_scale,
            ..env.clone()
        } == self.env;
        if same_start {
            self.env = env.clone();
        } else {
            *self = Self::new(env);
        }
    }

    pub fn reaction(&self) -> &'static Reaction {
        self.env.reaction.reaction()
    }

    pub fn time_scale(&self) -> f64 {
        self.env.time_scale
    }

    /// Half the side of the cubic box, m.
    pub fn half_m(&self) -> f64 {
        self.volume_m3.cbrt() / 2.0
    }

    pub fn count(&self, m: Molecule) -> usize {
        self.particles.iter().filter(|p| p.molecule == m).count()
    }

    pub fn concentration(&self, m: Molecule) -> f64 {
        self.count(m) as f64 / avogadro_volume(self.volume_m3)
    }

    /// Current pressure from the ideal gas law, bar.
    pub fn pressure_bar(&self) -> f64 {
        self.particles.len() as f64 * BOLTZMANN * self.env.temperature_k / self.volume_m3 / 1e5
    }

    /// Reaction quotient Q in concentrations; compare with `Reaction::kc`.
    pub fn quotient(&self) -> f64 {
        let r = self.reaction();
        let side = |s: &[(Molecule, u32)]| {
            s.iter()
                .map(|(m, n)| self.concentration(*m).powi(*n as i32))
                .product::<f64>()
        };
        side(r.products) / side(r.reactants)
    }

    fn random_point(&mut self) -> Vector3 {
        let h = self.half_m() * 0.9;
        Vector3::new(
            self.rng.range(-h, h),
            self.rng.range(-h, h),
            self.rng.range(-h, h),
        )
    }

    fn spawn(&mut self, molecule: Molecule, position_m: Vector3) {
        let mass = molecule.data().mass_u * ATOMIC_MASS_UNIT;
        let thermal = (BOLTZMANN * self.env.temperature_k / mass).sqrt();
        let velocity = self.rng.normal_vector() * (thermal * DRIFT_PER_SPEED);
        let axis = self.rng.direction();
        let angle = self.rng.range(0.0, std::f64::consts::TAU);
        let spin = self.rng.normal() * 2.0;
        self.particles.push(Particle {
            molecule,
            position_m,
            velocity,
            axis,
            angle,
            spin,
        });
    }

    /// Ways a reaction side can be chosen from the molecules present, over (N_A V)^(order-1).
    fn propensity(&self, side: &[(Molecule, u32)], k: f64) -> f64 {
        let mut ways = 1.0;
        let mut order = 0;
        for (m, n) in side {
            let have = self.count(*m) as f64;
            for i in 0..*n {
                ways *= (have - f64::from(i)).max(0.0);
            }
            order += *n as i32;
        }
        k * ways / avogadro_volume(self.volume_m3).powi(order - 1)
    }

    /// Forward and reverse reaction events per second right now.
    pub fn rates(&self) -> (f64, f64) {
        let r = self.reaction();
        let t = self.env.temperature_k;
        (
            self.propensity(r.reactants, r.forward_k(t)),
            self.propensity(r.products, r.reverse_k(t)),
        )
    }

    /// Run reactions until simulated time `until_s`, or until `max_events` have
    /// happened. Returns true if `until_s` was reached.
    pub fn advance(&mut self, until_s: f64, max_events: usize) -> bool {
        for _ in 0..max_events {
            let (forward, reverse) = self.rates();
            let total = forward + reverse;
            let wait = -(1.0 - self.rng.unit()).ln() / total;
            if total <= 0.0 || self.elapsed_s + wait > until_s {
                // Memoryless: nothing happens before the deadline.
                if until_s.is_finite() {
                    self.elapsed_s = self.elapsed_s.max(until_s);
                }
                return true;
            }
            self.elapsed_s += wait;
            let r = self.reaction();
            if self.rng.unit() * total < forward {
                self.react(r.reactants, r.products);
                self.forward_events += 1;
            } else {
                self.react(r.products, r.reactants);
                self.reverse_events += 1;
            }
        }
        false
    }

    /// Replace one set of molecules with another, near each other in the picture.
    fn react(&mut self, from: &[(Molecule, u32)], to: &[(Molecule, u32)]) {
        let first = from[0].0;
        let candidates: Vec<usize> = (0..self.particles.len())
            .filter(|&i| self.particles[i].molecule == first)
            .collect();
        let pick = candidates[(self.rng.unit() * candidates.len() as f64) as usize];
        let centre = self.particles[pick].position_m;
        let mut chosen = vec![pick];
        for (m, n) in from {
            let already = chosen
                .iter()
                .filter(|&&i| self.particles[i].molecule == *m)
                .count();
            for _ in already..*n as usize {
                let nearest = (0..self.particles.len())
                    .filter(|i| !chosen.contains(i) && self.particles[*i].molecule == *m)
                    .min_by(|&a, &b| {
                        let d = |i: usize| (self.particles[i].position_m - centre).length_squared();
                        d(a).total_cmp(&d(b))
                    })
                    .expect("propensity > 0 means enough molecules");
                chosen.push(nearest);
            }
        }
        let mean = chosen
            .iter()
            .fold(Vector3::ZERO, |s, &i| s + self.particles[i].position_m)
            / chosen.len() as f64;
        chosen.sort_unstable_by(|a, b| b.cmp(a));
        for i in chosen {
            self.particles.swap_remove(i);
        }
        for (m, n) in to {
            for _ in 0..*n {
                let nudge = self.rng.direction() * (0.3 * NANOMETRE);
                self.spawn(*m, mean + nudge);
            }
        }
    }

    /// Display only: drift and tumble the molecules for `wall_s` seconds of watching.
    pub fn drift(&mut self, wall_s: f64) {
        let half = self.half_m();
        for i in 0..self.particles.len() {
            // Now and then a "collision" picks a new direction.
            if self.rng.unit() < wall_s * 2.0 {
                let speed = self.particles[i].velocity.length();
                self.particles[i].velocity = self.rng.direction() * speed;
            }
            let p = &mut self.particles[i];
            p.position_m += p.velocity * wall_s;
            p.angle += p.spin * wall_s;
            let mut x = p.position_m.to_array();
            let mut v = p.velocity.to_array();
            for k in 0..3 {
                if x[k].abs() > half {
                    x[k] = x[k].signum() * half;
                    v[k] = -v[k];
                }
            }
            p.position_m = Vector3::from_array(x);
            p.velocity = Vector3::from_array(v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(reaction: ReactionKind, temperature_k: f64) -> ChemEnv {
        ChemEnv {
            temperature_k,
            ..ChemEnv::for_reaction(reaction)
        }
    }

    #[test]
    fn equilibrium_constants_match_the_literature() {
        // N₂O₄ ⇌ 2NO₂: Kp ≈ 0.15 bar at 25 °C.
        let kp = ReactionKind::NitrogenDioxide.reaction().kp(298.15);
        assert!((0.10..0.20).contains(&kp), "{kp}");
        // H₂ + I₂ ⇌ 2HI: K ≈ 54 at 698 K (Δn = 0, so Kc = Kp).
        let r = ReactionKind::HydrogenIodide.reaction();
        let k = r.kc(698.0);
        assert!((40.0..75.0).contains(&k), "{k}");
        assert!((r.kp(698.0) - k).abs() < 1e-9 * k);
    }

    #[test]
    fn rate_constants_match_the_literature() {
        // JPL: 3.0e-12 exp(-1500/298) = 1.9e-14 cm³/(molecule·s).
        let k = ReactionKind::OzoneNitricOxide.reaction().forward_k(298.0) / AVOGADRO * 1e6;
        assert!((k / 1.95e-14 - 1.0).abs() < 0.02, "{k}");
        // H₂ + I₂ at 700 K: a few hundredths of a L/(mol·s).
        let k = ReactionKind::HydrogenIodide.reaction().forward_k(700.0) * 1e3;
        assert!((0.02..0.12).contains(&k), "{k}");
    }

    #[test]
    fn molecules_and_atoms_are_conserved() {
        for kind in ReactionKind::ALL {
            let mut c = Chemistry::new(&env(kind, kind_default_t(kind)));
            let atoms = |c: &Chemistry| -> usize {
                c.particles
                    .iter()
                    .map(|p| p.molecule.data().atoms.len())
                    .sum()
            };
            let before = atoms(&c);
            c.advance(f64::INFINITY, 5000);
            c.drift(1.0);
            assert_eq!(atoms(&c), before, "{kind:?}");
            assert!(c.forward_events > 0, "{kind:?} never reacted");
            let h = c.half_m();
            assert!(
                c.particles
                    .iter()
                    .all(|p| p.position_m.to_array().iter().all(|x| x.abs() <= h))
            );
        }
    }

    fn kind_default_t(kind: ReactionKind) -> f64 {
        ChemEnv::for_reaction(kind).temperature_k
    }

    /// Average NO₂ fraction after settling, at a temperature.
    fn no2_share(temperature_k: f64) -> f64 {
        let mut c = Chemistry::new(&env(ReactionKind::NitrogenDioxide, temperature_k));
        c.advance(f64::INFINITY, 20_000);
        let (mut total, start) = (0.0, c.elapsed_s);
        for _ in 0..20_000 {
            let share = c.count(Molecule::NO2) as f64 / 240.0;
            let before = c.elapsed_s;
            c.advance(f64::INFINITY, 1);
            total += share * (c.elapsed_s - before);
        }
        total / (c.elapsed_s - start)
    }

    #[test]
    fn the_mixture_settles_at_the_predicted_equilibrium() {
        let c = Chemistry::new(&env(ReactionKind::NitrogenDioxide, 298.15));
        let r = c.reaction();
        // Solve Kc = [NO2]² / [N2O4] for the share of nitrogen in NO2.
        let n_total = 120.0 * 2.0 / avogadro_volume(c.volume_m3); // mol/m³ of N atoms
        let kc = r.kc(298.15);
        let x = (-kc + (kc * kc + 8.0 * kc * n_total).sqrt()) / 4.0; // [NO2]
        let predicted = x / n_total;
        let simulated = no2_share(298.15);
        assert!(
            (simulated - predicted).abs() < 0.05,
            "{simulated} vs {predicted}"
        );
    }

    #[test]
    fn warming_shifts_an_endothermic_equilibrium_forward() {
        assert!(no2_share(350.0) > no2_share(298.15) + 0.1);
    }

    #[test]
    fn deadlines_are_kept() {
        let mut c = Chemistry::new(&env(ReactionKind::HydrogenIodide, 700.0));
        assert!(c.advance(10.0, 1_000_000));
        assert_eq!(c.elapsed_s, 10.0);
        // An event limit stops early, at the time of the last event.
        let mut c = Chemistry::new(&env(ReactionKind::NitrogenDioxide, 298.15));
        assert!(!c.advance(1.0, 10));
        assert!(c.elapsed_s < 1.0);
    }
}
