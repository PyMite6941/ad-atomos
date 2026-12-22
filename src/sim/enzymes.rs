//! Enzymes turning substrate into product, one molecule at a time.
//!
//! The scheme is the textbook one, E + S ⇌ ES → E + P, plus an optional competitive
//! inhibitor, E + I ⇌ EI. Events happen by Gillespie's stochastic simulation
//! algorithm, so Michaelis–Menten kinetics is not built in: it emerges, and the tests
//! check that it does.
//!
//! Each enzyme's turnover number k_cat and specificity k_cat/K_M are textbook values
//! (Lehninger, *Principles of Biochemistry*, tables of k_cat and k_cat/K_M; approximate,
//! measured near 25 °C). Binding is taken as nearly diffusion-limited, 10⁹ /(M·s), and
//! unbinding then follows from K_M: k₋₁ = k₁·K_M − k_cat. Only K_M and k_cat affect the
//! steady rate. As in the reactions world, positions are only a picture.

use super::rng::Rng;
use super::units::{AVOGADRO, NANOMETRE};
use super::vector::Vector3;
use serde::{Deserialize, Serialize};

/// Substrate binding, 1/(M·s): close to the diffusion limit for an enzyme.
const SUBSTRATE_ON: f64 = 1e9;
/// Inhibitor binding, 1/(M·s): typical for a small drug-like molecule.
const INHIBITOR_ON: f64 = 1e8;
/// The most small molecules of one kind in the box (beyond this the page slows).
pub const MAX_SMALL_MOLECULES: f64 = 4000.0;
/// Shown drift speed of the picture, m/s of display per second of watching.
const DRIFT_M_S: f64 = 30.0 * NANOMETRE;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EnzymeKind {
    #[default]
    Acetylcholinesterase,
    CarbonicAnhydrase,
    Fumarase,
    BetaLactamase,
}

#[derive(Clone, Debug)]
pub struct EnzymeData {
    pub name: &'static str,
    pub substrate: &'static str,
    pub product: &'static str,
    /// Turnover number, 1/s.
    pub kcat: f64,
    /// Michaelis constant, M.
    pub km: f64,
    pub role: &'static str,
}

impl EnzymeKind {
    pub const ALL: [Self; 4] = [
        Self::Acetylcholinesterase,
        Self::CarbonicAnhydrase,
        Self::Fumarase,
        Self::BetaLactamase,
    ];

    /// k_cat and k_cat/K_M from Lehninger's tables; K_M follows from the two.
    pub fn data(self) -> EnzymeData {
        let (name, substrate, product, kcat, specificity, role) = match self {
            Self::Acetylcholinesterase => (
                "Acetylcholinesterase",
                "acetylcholine",
                "choline + acetate",
                1.4e4,
                1.6e8,
                "clears the signal molecule from nerve–muscle junctions in under a millisecond",
            ),
            Self::CarbonicAnhydrase => (
                "Carbonic anhydrase",
                "CO₂",
                "HCO₃⁻ + H⁺",
                4.0e5,
                8.3e7,
                "lets red blood cells carry CO₂ away from the tissues",
            ),
            Self::Fumarase => (
                "Fumarase",
                "fumarate",
                "malate",
                800.0,
                1.6e8,
                "a step of the citric acid cycle in mitochondria",
            ),
            Self::BetaLactamase => (
                "β-Lactamase",
                "benzylpenicillin",
                "penicilloic acid",
                2000.0,
                1.0e8,
                "how resistant bacteria destroy penicillin",
            ),
        };
        EnzymeData {
            name,
            substrate,
            product,
            kcat,
            km: kcat / specificity,
            role,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EnzymeEnv {
    pub enzyme: EnzymeKind,
    /// Enzyme molecules in the box.
    pub enzymes: usize,
    /// Enzyme concentration, µM (sets the box size).
    pub enzyme_um: f64,
    pub substrate_mm: f64,
    /// Competitive inhibitor concentration and its dissociation constant, µM.
    pub inhibitor_um: f64,
    pub ki_um: f64,
    /// Simulated seconds per second of watching, at 1× speed.
    pub time_scale: f64,
    pub seed: u64,
}

impl Default for EnzymeEnv {
    fn default() -> Self {
        Self::for_enzyme(EnzymeKind::Acetylcholinesterase)
    }
}

impl EnzymeEnv {
    /// A start with the substrate at twice K_M and 200 substrate molecules per enzyme
    /// (plenty, as Michaelis–Menten assumes).
    pub fn for_enzyme(enzyme: EnzymeKind) -> Self {
        let d = enzyme.data();
        let substrate_um = 2.0 * d.km * 1e6;
        Self {
            enzyme,
            enzymes: 6,
            enzyme_um: substrate_um / 200.0,
            substrate_mm: substrate_um / 1e3,
            inhibitor_um: 0.0,
            ki_um: 10.0,
            time_scale: 2.0 / d.kcat,
            seed: 1,
        }
    }

    /// Box volume, litres.
    pub fn volume_l(&self) -> f64 {
        self.enzymes.max(1) as f64 / (AVOGADRO * self.enzyme_um * 1e-6)
    }

    /// The highest substrate concentration that keeps the molecule count drawable.
    pub fn most_substrate_mm(&self) -> f64 {
        MAX_SMALL_MOLECULES / (AVOGADRO * self.volume_l()) * 1e3
    }

    pub fn most_inhibitor_um(&self) -> f64 {
        self.most_substrate_mm() * 1e3
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    Free,
    Substrate,
    Inhibitor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Small {
    Substrate,
    Product,
    Inhibitor,
}

#[derive(Clone, Debug)]
pub struct Enzyme {
    pub position_m: Vector3,
    pub bound: Bound,
    /// Display-only tumbling.
    pub axis: Vector3,
    pub angle: f64,
}

#[derive(Clone, Debug)]
pub struct Molecule {
    pub kind: Small,
    pub position_m: Vector3,
    velocity: Vector3,
}

#[derive(Clone, Debug)]
pub struct Enzymes {
    pub enzymes: Vec<Enzyme>,
    pub molecules: Vec<Molecule>,
    pub elapsed_s: f64,
    pub turnovers: u64,
    env: EnzymeEnv,
    data: EnzymeData,
    rng: Rng,
    /// Product count and time a moment ago, for the current rate.
    rate_mark: (u64, f64),
    rate: f64,
}

impl Enzymes {
    pub fn new(env: &EnzymeEnv) -> Self {
        let data = env.enzyme.data();
        let mut s = Self {
            enzymes: Vec::new(),
            molecules: Vec::new(),
            elapsed_s: 0.0,
            turnovers: 0,
            env: env.clone(),
            data,
            rng: Rng::new(env.seed),
            rate_mark: (0, 0.0),
            rate: 0.0,
        };
        let per_molar = AVOGADRO * env.volume_l();
        let substrates = (env.substrate_mm * 1e-3 * per_molar).round() as usize;
        let inhibitors = (env.inhibitor_um * 1e-6 * per_molar).round() as usize;
        // Start near the steady state: each enzyme is free, holding substrate or
        // holding inhibitor in proportion 1 : S/K_M : I/K_i.
        let (s_ratio, i_ratio) = (
            env.substrate_mm * 1e-3 / s.data.km,
            env.inhibitor_um / env.ki_um.max(1e-9),
        );
        let mut spare_s = substrates;
        let mut spare_i = inhibitors;
        for _ in 0..env.enzymes {
            let pick = s.rng.unit() * (1.0 + s_ratio + i_ratio);
            let bound = if pick < s_ratio && spare_s > 0 {
                spare_s -= 1;
                Bound::Substrate
            } else if pick >= 1.0 + s_ratio && spare_i > 0 {
                spare_i -= 1;
                Bound::Inhibitor
            } else {
                Bound::Free
            };
            let position_m = s.random_point();
            let axis = s.rng.direction();
            let angle = s.rng.range(0.0, std::f64::consts::TAU);
            s.enzymes.push(Enzyme {
                position_m,
                bound,
                axis,
                angle,
            });
        }
        for (kind, n) in [(Small::Substrate, spare_s), (Small::Inhibitor, spare_i)] {
            for _ in 0..n {
                let p = s.random_point();
                s.spawn(kind, p);
            }
        }
        s
    }

    /// Speed changes the running mixture; anything else starts again.
    pub fn apply(&mut self, env: &EnzymeEnv) {
        let same = EnzymeEnv {
            time_scale: self.env.time_scale,
            ..env.clone()
        } == self.env;
        if same {
            self.env = env.clone();
        } else {
            *self = Self::new(env);
        }
    }

    pub fn data(&self) -> &EnzymeData {
        &self.data
    }

    pub fn time_scale(&self) -> f64 {
        self.env.time_scale
    }

    /// Half the side of the cubic box, m.
    pub fn half_m(&self) -> f64 {
        (self.env.volume_l() * 1e-3).cbrt() / 2.0
    }

    pub fn count(&self, kind: Small) -> usize {
        self.molecules.iter().filter(|m| m.kind == kind).count()
    }

    pub fn holding(&self, bound: Bound) -> usize {
        self.enzymes.iter().filter(|e| e.bound == bound).count()
    }

    /// Molar concentration of free small molecules.
    pub fn molar(&self, kind: Small) -> f64 {
        self.count(kind) as f64 / (AVOGADRO * self.env.volume_l())
    }

    /// Michaelis–Menten prediction for the current substrate and inhibitor, per second.
    pub fn predicted_rate(&self) -> f64 {
        let s = self.molar(Small::Substrate);
        let i = self.molar(Small::Inhibitor);
        let km = self.data.km * (1.0 + i / (self.env.ki_um * 1e-6));
        self.data.kcat * self.enzymes.len() as f64 * s / (km + s)
    }

    /// Products made per second recently (simulated time).
    pub fn rate(&self) -> f64 {
        self.rate
    }

    fn random_point(&mut self) -> Vector3 {
        let h = self.half_m() * 0.9;
        Vector3::new(
            self.rng.range(-h, h),
            self.rng.range(-h, h),
            self.rng.range(-h, h),
        )
    }

    fn spawn(&mut self, kind: Small, position_m: Vector3) {
        let velocity = self.rng.direction() * DRIFT_M_S;
        self.molecules.push(Molecule {
            kind,
            position_m,
            velocity,
        });
    }

    /// Event rates per second: [bind S, release S, turn over, bind I, release I].
    fn rates(&self) -> [f64; 5] {
        let per_molecule = 1.0 / (AVOGADRO * self.env.volume_l());
        let free = self.holding(Bound::Free) as f64;
        let es = self.holding(Bound::Substrate) as f64;
        let ei = self.holding(Bound::Inhibitor) as f64;
        let k_off = (SUBSTRATE_ON * self.data.km - self.data.kcat).max(0.0);
        let ki = self.env.ki_um * 1e-6;
        [
            SUBSTRATE_ON * per_molecule * free * self.count(Small::Substrate) as f64,
            k_off * es,
            self.data.kcat * es,
            INHIBITOR_ON * per_molecule * free * self.count(Small::Inhibitor) as f64,
            INHIBITOR_ON * ki * ei,
        ]
    }

    /// Run events until simulated time `until_s`, or until `max_events` have
    /// happened. Returns true if `until_s` was reached.
    pub fn advance(&mut self, until_s: f64, max_events: usize) -> bool {
        let mut reached = false;
        for _ in 0..max_events {
            let rates = self.rates();
            let total: f64 = rates.iter().sum();
            let wait = -(1.0 - self.rng.unit()).ln() / total;
            if total <= 0.0 || self.elapsed_s + wait > until_s {
                if until_s.is_finite() {
                    self.elapsed_s = self.elapsed_s.max(until_s);
                }
                reached = true;
                break;
            }
            self.elapsed_s += wait;
            let mut pick = self.rng.unit() * total;
            let event = rates
                .iter()
                .position(|&r| {
                    pick -= r;
                    pick < 0.0
                })
                .unwrap_or(4);
            self.happen(event);
        }
        // The rate over the last stretch long enough for about 100 turnovers in all.
        let window = 100.0 / (self.data.kcat * self.enzymes.len().max(1) as f64);
        if self.elapsed_s - self.rate_mark.1 >= window {
            self.rate =
                (self.turnovers - self.rate_mark.0) as f64 / (self.elapsed_s - self.rate_mark.1);
            self.rate_mark = (self.turnovers, self.elapsed_s);
        }
        reached
    }

    fn enzyme_in(&mut self, state: Bound) -> usize {
        let list: Vec<usize> = (0..self.enzymes.len())
            .filter(|&i| self.enzymes[i].bound == state)
            .collect();
        list[(self.rng.unit() * list.len() as f64) as usize % list.len()]
    }

    fn happen(&mut self, event: usize) {
        match event {
            0 | 3 => {
                let (kind, bound) = if event == 0 {
                    (Small::Substrate, Bound::Substrate)
                } else {
                    (Small::Inhibitor, Bound::Inhibitor)
                };
                let e = self.enzyme_in(Bound::Free);
                let at = self.enzymes[e].position_m;
                // The nearest molecule of that kind is the one that binds (picture only).
                let nearest = (0..self.molecules.len())
                    .filter(|&i| self.molecules[i].kind == kind)
                    .min_by(|&a, &b| {
                        let d = |i: usize| (self.molecules[i].position_m - at).length_squared();
                        d(a).total_cmp(&d(b))
                    })
                    .expect("a positive rate means one exists");
                self.molecules.swap_remove(nearest);
                self.enzymes[e].bound = bound;
            }
            1 | 2 => {
                let e = self.enzyme_in(Bound::Substrate);
                self.enzymes[e].bound = Bound::Free;
                let kind = if event == 1 {
                    Small::Substrate
                } else {
                    Small::Product
                };
                if event == 2 {
                    self.turnovers += 1;
                }
                let at = self.enzymes[e].position_m + self.rng.direction() * (6.0 * NANOMETRE);
                self.spawn(kind, at);
            }
            _ => {
                let e = self.enzyme_in(Bound::Inhibitor);
                self.enzymes[e].bound = Bound::Free;
                let at = self.enzymes[e].position_m + self.rng.direction() * (6.0 * NANOMETRE);
                self.spawn(Small::Inhibitor, at);
            }
        }
    }

    /// Display only: drift the molecules for `wall_s` seconds of watching.
    pub fn drift(&mut self, wall_s: f64) {
        let half = self.half_m();
        for i in 0..self.molecules.len() {
            if self.rng.unit() < wall_s * 2.0 {
                self.molecules[i].velocity = self.rng.direction() * DRIFT_M_S;
            }
            let m = &mut self.molecules[i];
            m.position_m += m.velocity * wall_s;
            let mut x = m.position_m.to_array();
            let mut v = m.velocity.to_array();
            for k in 0..3 {
                if x[k].abs() > half {
                    x[k] = x[k].signum() * half;
                    v[k] = -v[k];
                }
            }
            m.position_m = Vector3::from_array(x);
            m.velocity = Vector3::from_array(v);
        }
        for e in &mut self.enzymes {
            e.angle += wall_s * 0.5;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_the_textbook() {
        let ache = EnzymeKind::Acetylcholinesterase.data();
        assert!((ache.km - 87.5e-6).abs() < 1e-7, "{}", ache.km); // about 90 µM
        assert_eq!(EnzymeKind::Fumarase.data().km, 5e-6);
        for kind in EnzymeKind::ALL {
            let d = kind.data();
            // Unbinding can't be negative: binding must be at least k_cat/K_M.
            assert!(SUBSTRATE_ON * d.km >= d.kcat, "{kind:?}");
            let env = EnzymeEnv::for_enzyme(kind);
            assert!(env.substrate_mm <= env.most_substrate_mm() + 1e-12);
        }
    }

    /// Products per second while the substrate stays within a few percent of its start.
    fn early_rate(env: &EnzymeEnv) -> (f64, f64) {
        let mut e = Enzymes::new(env);
        // The bound states start near steady state; let them settle briefly.
        e.advance(f64::INFINITY, 300);
        let start = (e.turnovers, e.elapsed_s);
        let before = e.predicted_rate();
        let substrate = e.count(Small::Substrate);
        while e.turnovers - start.0 < (substrate / 8) as u64 {
            e.advance(f64::INFINITY, 1);
        }
        let measured = (e.turnovers - start.0) as f64 / (e.elapsed_s - start.1);
        // The substrate fell by about 12%: compare with the average prediction.
        (measured, (before + e.predicted_rate()) / 2.0)
    }

    #[test]
    fn michaelis_menten_emerges() {
        for kind in EnzymeKind::ALL {
            let env = EnzymeEnv {
                enzymes: 20,
                seed: 3,
                ..EnzymeEnv::for_enzyme(kind)
            };
            let (measured, predicted) = early_rate(&env);
            assert!(
                (measured / predicted - 1.0).abs() < 0.15,
                "{kind:?}: {measured} vs {predicted}"
            );
            // At twice K_M the enzymes run at about 2/3 of their top speed.
            let top = kind.data().kcat * 20.0;
            assert!(
                (0.5..0.8).contains(&(measured / top)),
                "{kind:?}: {}",
                measured / top
            );
        }
    }

    #[test]
    fn a_competitive_inhibitor_slows_the_enzyme_as_predicted() {
        let base = EnzymeEnv {
            enzymes: 20,
            seed: 5,
            ..EnzymeEnv::default()
        };
        let (free, _) = early_rate(&base);
        let inhibited = EnzymeEnv {
            inhibitor_um: 10.0,
            ki_um: 10.0,
            ..base
        };
        let (slowed, predicted) = early_rate(&inhibited);
        assert!(slowed < free * 0.85, "{slowed} vs {free}");
        assert!(
            (slowed / predicted - 1.0).abs() < 0.15,
            "{slowed} vs {predicted}"
        );
    }

    #[test]
    fn nothing_is_lost() {
        let env = EnzymeEnv {
            inhibitor_um: 5.0,
            ..EnzymeEnv::default()
        };
        let mut e = Enzymes::new(&env);
        let total = |e: &Enzymes| {
            e.count(Small::Substrate) + e.count(Small::Product) + e.holding(Bound::Substrate)
        };
        let inhibitors = |e: &Enzymes| e.count(Small::Inhibitor) + e.holding(Bound::Inhibitor);
        let (s0, i0) = (total(&e), inhibitors(&e));
        e.advance(f64::INFINITY, 50_000);
        e.drift(1.0);
        assert_eq!((total(&e), inhibitors(&e)), (s0, i0));
        assert!(e.count(Small::Product) > 0);
        let h = e.half_m();
        assert!(
            e.molecules
                .iter()
                .all(|m| m.position_m.to_array().iter().all(|x| x.abs() <= h))
        );
    }
}
