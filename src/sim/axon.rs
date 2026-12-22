//! A nerve fibre conducting action potentials: a cable of membrane compartments.
//!
//! Unmyelinated fibres are Hodgkin–Huxley membrane all along (A. L. Hodgkin and
//! A. F. Huxley, *J. Physiol.* 117 (1952) 500–544, who computed 18.8 m/s for the squid
//! giant axon at 18.5 °C and measured 21.2 m/s). Myelinated fibres have excitable nodes
//! of Ranvier, 1 µm long, every 100 fibre diameters, joined by internodes wrapped in
//! myelin: a capacitor and leak of one membrane per 8.5 nm of sheath, so thicker
//! fibres have thicker sheaths, which is what makes speed grow with diameter. Nodes use
//! Hodgkin–Huxley kinetics (Q10 = 3 from 6.3 °C) at 100× the squid's channel density, a
//! simplification chosen to give the measured speeds: about 4.7 m/s per µm of fibre
//! diameter here, against 4.5–6 measured (Hursh 1939; Boyd and Kalu 1979).
//!
//! Voltage is solved implicitly (backward Euler with a tridiagonal solve), so the
//! step is stable however fine the compartments; gates use exponential Euler.

use super::neurons::{
    E_K, E_LEAK, E_NA, G_K, G_LEAK, G_NA, alpha_h, alpha_m, alpha_n, beta_h, beta_m, beta_n,
};
use serde::{Deserialize, Serialize};

pub const STEP_S: f64 = 2e-6;
const STEP_MS: f64 = STEP_S * 1e3;
const REST_MV: f64 = -65.0;
/// Membrane capacitance, µF/cm².
const CM: f64 = 1.0;
/// Myelin: wraps of membrane in series, one wrap (two membranes) per 17 nm of
/// sheath thickness, so thicker fibres have thicker, less leaky sheaths.
const LAMELLA_CM: f64 = 17e-7;
/// Temperature at which bare mammalian fibres' rates equal the squid's at 6.3 °C.
const MAMMAL_REFERENCE_C: f64 = 24.8;
/// Channel density at nodes of Ranvier, relative to the squid axon.
const NODE_DENSITY: f64 = 100.0;
const NODE_LENGTH_CM: f64 = 1e-4;
/// The axon inside the myelin is about 0.7 of the fibre's outer diameter.
const AXON_SHARE: f64 = 0.7;
const INTERNODE_PIECES: usize = 6;
/// Stimulus pulse length.
const PULSE_MS: f64 = 0.1;
pub const MAX_COMPARTMENTS: usize = 1500;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AxonEnv {
    pub myelinated: bool,
    /// Bare mammalian fibres: squid kinetics shifted so 37 °C acts like the squid at
    /// 18.5 °C (squid channels themselves stop working near 30 °C). Nodes of
    /// myelinated fibres don't need it.
    pub mammalian: bool,
    /// Outer diameter of the fibre (including myelin), µm.
    pub diameter_um: f64,
    pub length_mm: f64,
    pub temperature_c: f64,
    /// Axoplasm resistivity, Ω·cm.
    pub resistivity: f64,
    /// Stimulus strength: 1 is about the least that fires.
    pub stimulus: f64,
    /// Time between stimuli, ms.
    pub interval_ms: f64,
    /// Simulated seconds per second of watching, at 1× speed.
    pub time_scale: f64,
}

impl Default for AxonEnv {
    fn default() -> Self {
        Self::squid()
    }
}

impl AxonEnv {
    /// Hodgkin and Huxley's propagated action potential: 476 µm, 18.5 °C, 35.4 Ω·cm.
    pub fn squid() -> Self {
        Self {
            myelinated: false,
            mammalian: false,
            diameter_um: 476.0,
            length_mm: 60.0,
            temperature_c: 18.5,
            resistivity: 35.4,
            stimulus: 3.0,
            interval_ms: 10.0,
            time_scale: 1e-3,
        }
    }

    /// A mammalian motor fibre at body temperature.
    pub fn myelinated(diameter_um: f64) -> Self {
        Self {
            myelinated: true,
            mammalian: true,
            diameter_um,
            length_mm: 30.0 * 100.0 * diameter_um * 1e-3,
            temperature_c: 37.0,
            resistivity: 70.0,
            stimulus: 3.0,
            interval_ms: 5.0,
            time_scale: 2e-4,
        }
    }

    /// A thin unmyelinated mammalian (C) fibre, like those carrying slow pain.
    pub fn c_fibre() -> Self {
        Self {
            myelinated: false,
            mammalian: true,
            diameter_um: 1.0,
            length_mm: 10.0,
            temperature_c: 37.0,
            resistivity: 70.0,
            stimulus: 3.0,
            interval_ms: 20.0,
            time_scale: 2e-3,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Compartment {
    /// Distance from the stimulated end, m.
    pub x_m: f64,
    pub length_m: f64,
    /// Excitable membrane (all of an unmyelinated fibre; nodes of a myelinated one).
    pub excitable: bool,
    pub v: f64,
    gates: [f64; 3],
    /// µF and mS for this whole compartment.
    capacitance: f64,
    leak: f64,
    /// Channel conductances at full opening, mS: sodium, potassium.
    channels: [f64; 2],
    /// Axial conductance to the next compartment, mS.
    to_next: f64,
    /// When the voltage last rose through 0 mV, s.
    pub last_crossing_s: f64,
}

#[derive(Clone, Debug)]
pub struct Axon {
    pub compartments: Vec<Compartment>,
    pub elapsed_s: f64,
    /// Measured conduction velocity, m/s, from the latest impulse that got through.
    pub velocity_m_s: Option<f64>,
    pub impulses: u64,
    /// Impulses that reached the far end.
    pub arrivals: u64,
    /// Highest voltage at the middle in the latest impulse, mV.
    pub peak_mv: f64,
    env: AxonEnv,
    stimulated: Vec<usize>,
    stimulus_ua: f64,
    probes: [usize; 2],
    next_stimulus_s: f64,
    pulse_until_s: f64,
}

fn steady(v: f64) -> [f64; 3] {
    let inf = |a: f64, b: f64| a / (a + b);
    [
        inf(alpha_m(v), beta_m(v)),
        inf(alpha_h(v), beta_h(v)),
        inf(alpha_n(v), beta_n(v)),
    ]
}

impl Axon {
    pub fn new(env: &AxonEnv) -> Self {
        let mut parts = Vec::new();
        let length_cm = env.length_mm * 0.1;
        let d_cm = env.diameter_um * 1e-4;
        let ri = env.resistivity;
        let piece = |x_cm: f64, len_cm: f64, excitable: bool, axon_cm: f64, outer_cm: f64| {
            let area = std::f64::consts::PI * outer_cm * len_cm;
            let (capacitance, leak, channels) = if excitable {
                let k = if env.myelinated { NODE_DENSITY } else { 1.0 };
                (
                    CM * area,
                    G_LEAK * k * area,
                    [G_NA * k * area, G_K * k * area],
                )
            } else {
                let membranes = 2.0 * ((outer_cm - axon_cm) / 2.0 / LAMELLA_CM).max(1.0);
                (CM / membranes * area, G_LEAK / membranes * area, [0.0, 0.0])
            };
            // Resistance of half this compartment's core, Ω: ρL / (πd²/4).
            let half_r = ri * (len_cm / 2.0) / (std::f64::consts::PI * axon_cm * axon_cm / 4.0);
            (
                Compartment {
                    x_m: x_cm * 1e-2,
                    length_m: len_cm * 1e-2,
                    excitable,
                    v: REST_MV,
                    gates: steady(REST_MV),
                    capacitance,
                    leak,
                    channels,
                    to_next: 0.0,
                    last_crossing_s: f64::NEG_INFINITY,
                },
                half_r,
            )
        };
        if env.myelinated {
            let axon = d_cm * AXON_SHARE;
            let internode = 100.0 * d_cm;
            let nodes = ((length_cm / internode).floor() as usize)
                .clamp(2, MAX_COMPARTMENTS / (INTERNODE_PIECES + 1));
            let mut x = 0.0;
            for k in 0..nodes {
                parts.push(piece(
                    x + NODE_LENGTH_CM / 2.0,
                    NODE_LENGTH_CM,
                    true,
                    axon,
                    axon,
                ));
                x += NODE_LENGTH_CM;
                if k + 1 < nodes {
                    let len = internode / INTERNODE_PIECES as f64;
                    for _ in 0..INTERNODE_PIECES {
                        parts.push(piece(x + len / 2.0, len, false, axon, d_cm));
                        x += len;
                    }
                }
            }
        } else {
            // Compartments a twentieth of the resting length constant, λ = √(R_m d / 4ρ).
            let lambda = (d_cm / (G_LEAK * 1e-3 * 4.0 * ri)).sqrt();
            let n = ((length_cm / (lambda / 20.0)).ceil() as usize).clamp(100, MAX_COMPARTMENTS);
            let len = length_cm / n as f64;
            for k in 0..n {
                parts.push(piece((k as f64 + 0.5) * len, len, true, d_cm, d_cm));
            }
        }
        let mut compartments: Vec<Compartment> = Vec::with_capacity(parts.len());
        for i in 0..parts.len() {
            let (mut c, r) = parts[i].clone();
            if let Some(&(_, r_next)) = parts.get(i + 1) {
                c.to_next = 1e3 / (r + r_next);
            }
            compartments.push(c);
        }
        // Stimulate the first node, or the first 2% of a bare fibre.
        let stimulated: Vec<usize> = if env.myelinated {
            vec![0]
        } else {
            let reach = compartments.len() / 50;
            (0..reach.max(1)).collect()
        };
        // Strength 1: about enough charge to lift the stimulated membrane and the
        // fibre within reach of it by 15 mV in one pulse.
        let charge_on: f64 = compartments
            .iter()
            .take(match env.myelinated {
                true => INTERNODE_PIECES + 1,
                false => stimulated.len() * 2,
            })
            .map(|c| c.capacitance)
            .sum();
        let stimulus_ua = env.stimulus * charge_on * 15.0 / PULSE_MS;
        let n = compartments.len();
        let probe = |share: f64| {
            let target = share * compartments[n - 1].x_m;
            (0..n)
                .filter(|&i| compartments[i].excitable)
                .min_by(|&a, &b| {
                    (compartments[a].x_m - target)
                        .abs()
                        .total_cmp(&(compartments[b].x_m - target).abs())
                })
                .expect("there are excitable compartments")
        };
        let probes = [probe(0.25), probe(0.75)];
        Self {
            compartments,
            elapsed_s: 0.0,
            velocity_m_s: None,
            impulses: 0,
            arrivals: 0,
            peak_mv: REST_MV,
            env: env.clone(),
            stimulated,
            stimulus_ua,
            probes,
            next_stimulus_s: 0.5e-3,
            pulse_until_s: f64::NEG_INFINITY,
        }
    }

    /// Temperature, speed, stimulus and interval change the running fibre; anything
    /// else builds a new one.
    pub fn apply(&mut self, env: &AxonEnv) {
        let same = AxonEnv {
            temperature_c: self.env.temperature_c,
            stimulus: self.env.stimulus,
            interval_ms: self.env.interval_ms,
            time_scale: self.env.time_scale,
            ..env.clone()
        } == self.env;
        if same {
            let scale = env.stimulus / self.env.stimulus.max(1e-12);
            self.stimulus_ua *= if scale.is_finite() { scale } else { 1.0 };
            if self.env.stimulus <= 0.0 {
                *self = Self::new(env);
                return;
            }
            self.env = env.clone();
        } else {
            *self = Self::new(env);
        }
    }

    pub fn env(&self) -> &AxonEnv {
        &self.env
    }

    pub fn time_scale(&self) -> f64 {
        self.env.time_scale
    }

    pub fn length_m(&self) -> f64 {
        self.compartments
            .last()
            .map_or(0.0, |c| c.x_m + c.length_m / 2.0)
    }

    pub fn nodes(&self) -> usize {
        if self.env.myelinated {
            self.compartments.iter().filter(|c| c.excitable).count()
        } else {
            0
        }
    }

    /// Voltage halfway along, mV.
    pub fn middle_mv(&self) -> f64 {
        let half = self.length_m() / 2.0;
        self.compartments
            .iter()
            .min_by(|a, b| (a.x_m - half).abs().total_cmp(&(b.x_m - half).abs()))
            .map_or(REST_MV, |c| c.v)
    }

    pub fn step(&mut self) {
        let dt = STEP_MS;
        let reference = if self.env.mammalian && !self.env.myelinated {
            MAMMAL_REFERENCE_C
        } else {
            6.3
        };
        let phi = 3f64.powf((self.env.temperature_c - reference) / 10.0);
        let now = self.elapsed_s;
        if now >= self.next_stimulus_s && self.env.stimulus > 0.0 {
            self.pulse_until_s = now + PULSE_MS * 1e-3;
            self.next_stimulus_s = now + self.env.interval_ms * 1e-3;
            self.impulses += 1;
        }
        let pulsing = now < self.pulse_until_s;
        let n = self.compartments.len();
        // Tridiagonal system a·V[i−1] + b·V[i] + c·V[i+1] = r.
        let mut b = vec![0.0; n];
        let mut r = vec![0.0; n];
        for (i, c) in self.compartments.iter_mut().enumerate() {
            let mut g = c.leak;
            let mut drive = c.leak * if c.excitable { E_LEAK } else { REST_MV };
            if c.excitable {
                let v = c.v;
                let [m, h, k] = c.gates;
                let step = |x: f64, a: f64, b: f64| {
                    let (a, b) = (a * phi, b * phi);
                    let inf = a / (a + b);
                    inf + (x - inf) * (-dt * (a + b)).exp()
                };
                c.gates = [
                    step(m, alpha_m(v), beta_m(v)),
                    step(h, alpha_h(v), beta_h(v)),
                    step(k, alpha_n(v), beta_n(v)),
                ];
                let [m, h, k] = c.gates;
                let g_na = c.channels[0] * m * m * m * h;
                let g_k = c.channels[1] * k.powi(4);
                g += g_na + g_k;
                drive += g_na * E_NA + g_k * E_K;
            }
            b[i] = c.capacitance / dt + g;
            r[i] = c.capacitance / dt * c.v + drive;
            if pulsing && self.stimulated.contains(&i) {
                r[i] += self.stimulus_ua / self.stimulated.len() as f64;
            }
        }
        for i in 0..n.saturating_sub(1) {
            let g = self.compartments[i].to_next;
            b[i] += g;
            b[i + 1] += g;
        }
        // Thomas algorithm; the off-diagonals are −to_next.
        let off: Vec<f64> = self.compartments.iter().map(|c| -c.to_next).collect();
        for i in 1..n {
            let w = off[i - 1] / b[i - 1];
            b[i] -= w * off[i - 1];
            r[i] -= w * r[i - 1];
        }
        let mut v = vec![0.0; n];
        v[n - 1] = r[n - 1] / b[n - 1];
        for i in (0..n - 1).rev() {
            v[i] = (r[i] - off[i] * v[i + 1]) / b[i];
        }
        self.elapsed_s += STEP_S;
        let t = self.elapsed_s;
        let middle = n / 2;
        for (i, (c, new)) in self.compartments.iter_mut().zip(v).enumerate() {
            if c.v < 0.0 && new >= 0.0 {
                c.last_crossing_s = t;
            }
            c.v = new;
            if i == middle && new > self.peak_mv {
                self.peak_mv = new;
            }
        }
        // Velocity once an impulse passes the second probe.
        let [p, q] = self.probes;
        let (tp, tq) = (
            self.compartments[p].last_crossing_s,
            self.compartments[q].last_crossing_s,
        );
        if tq == t && tp.is_finite() && tp < tq {
            self.velocity_m_s =
                Some((self.compartments[q].x_m - self.compartments[p].x_m) / (tq - tp));
        }
        if self.compartments[n - 1].last_crossing_s == t || {
            let far = (0..n)
                .rev()
                .find(|&i| self.compartments[i].excitable)
                .unwrap_or(n - 1);
            self.compartments[far].last_crossing_s == t && far != n - 1
        } {
            self.arrivals += 1;
        }
        if pulsing && t >= self.pulse_until_s {
            self.peak_mv = REST_MV;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run until the first impulse has crossed both probes; its velocity, m/s.
    fn velocity(env: &AxonEnv) -> Option<f64> {
        let mut a = Axon::new(env);
        let travel = a.length_m() / 0.05; // slower than 0.05 m/s counts as failure
        let steps = ((0.5e-3 + travel.min(0.05)) / STEP_S) as usize;
        for _ in 0..steps {
            a.step();
            if a.velocity_m_s.is_some() {
                break;
            }
        }
        a.velocity_m_s
    }

    #[test]
    fn the_squid_axon_conducts_at_hodgkin_and_huxleys_speed() {
        let v = velocity(&AxonEnv::squid()).expect("an impulse gets through");
        // HH computed 18.8 m/s and measured 21.2 m/s.
        assert!((16.0..23.0).contains(&v), "{v}");
        // Warming speeds conduction; a weak stimulus fires nothing.
        let warm = velocity(&AxonEnv {
            temperature_c: 25.0,
            ..AxonEnv::squid()
        })
        .unwrap();
        assert!(warm > v, "{warm} vs {v}");
        let weak = AxonEnv {
            stimulus: 0.1,
            ..AxonEnv::squid()
        };
        assert!(velocity(&weak).is_none());
    }

    #[test]
    fn bare_fibres_scale_with_the_square_root_of_diameter() {
        let thin = velocity(&AxonEnv::c_fibre()).expect("a C fibre conducts");
        // Real C fibres: about 0.5–2 m/s.
        assert!((0.3..3.0).contains(&thin), "{thin}");
        let thick = velocity(&AxonEnv {
            diameter_um: 4.0,
            ..AxonEnv::c_fibre()
        })
        .unwrap();
        assert!((thick / thin - 2.0).abs() < 0.3, "{}", thick / thin);
    }

    #[test]
    fn myelin_makes_conduction_fast_and_proportional_to_diameter() {
        let v10 = velocity(&AxonEnv::myelinated(10.0)).expect("a myelinated fibre conducts");
        // Hursh (1939): about 6 m/s per µm of fibre diameter in mammals.
        assert!((40.0..65.0).contains(&v10), "{v10}");
        let v5 = velocity(&AxonEnv::myelinated(5.0)).unwrap();
        assert!((v10 / v5 - 2.0).abs() < 0.4, "{}", v10 / v5);
        // Far faster than a bare fibre of the same size.
        let bare = velocity(&AxonEnv {
            diameter_um: 10.0,
            length_mm: 20.0,
            ..AxonEnv::c_fibre()
        })
        .unwrap();
        assert!(v10 > 10.0 * bare, "{v10} vs {bare}");
    }

    #[test]
    fn impulses_repeat_and_arrive() {
        let mut a = Axon::new(&AxonEnv::squid());
        for _ in 0..(25e-3 / STEP_S) as usize {
            a.step();
        }
        assert_eq!(a.impulses, 3);
        assert!(a.arrivals >= 2, "{}", a.arrivals);
        assert!(a.compartments.iter().all(|c| c.v.is_finite()));
    }
}
