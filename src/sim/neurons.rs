//! Spiking neurons from different brain areas, wired into a small network.
//!
//! Cell types use Izhikevich's model (2003, 2004), whose four parameters were fitted
//! to the firing patterns of real cortical, thalamic and brainstem neurons. One type
//! is the full Hodgkin–Huxley model of the squid giant axon (1952), the biophysical
//! original, with sodium, potassium and leak currents and its measured temperature
//! dependence (Q10 = 3).
//!
//! Synapses: a spike reaches each target after the axon's conduction delay
//! (distance / speed) and adds an exponentially decaying current: 5 ms for
//! excitatory (AMPA-like) and 10 ms for inhibitory (GABA-A-like) synapses. Every
//! cell also gets random background input, held for 1 ms at a time as in
//! Izhikevich (2003), standing in for the thousands of inputs a real neuron has.
//!
//! Units inside: millivolts and milliseconds; currents in the model's own units
//! (µA/cm² for Hodgkin–Huxley).

use super::rng::Rng;
use super::units::MICROMETRE;
use super::vector::Vector3;
use serde::{Deserialize, Serialize};

pub const STEP_S: f64 = 25e-6;
const STEP_MS: f64 = STEP_S * 1e3;
/// Shown in slow motion: at 1× speed, one second of watching is 50 ms.
pub const SECONDS_PER_WALL_SECOND: f64 = 0.05;
const EXCITATORY_TAU_MS: f64 = 5.0;
const INHIBITORY_TAU_MS: f64 = 10.0;
/// How long a cell counts as "just fired", for drawing and rates.
pub const FLASH_S: f64 = 3e-3;
/// Firing rates are averaged over this window.
const RATE_WINDOW_S: f64 = 0.1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CellType {
    #[default]
    RegularSpiking,
    IntrinsicallyBursting,
    Chattering,
    FastSpiking,
    LowThreshold,
    Thalamocortical,
    Resonator,
    SquidAxon,
}

impl CellType {
    pub const ALL: [Self; 8] = [
        Self::RegularSpiking,
        Self::IntrinsicallyBursting,
        Self::Chattering,
        Self::FastSpiking,
        Self::LowThreshold,
        Self::Thalamocortical,
        Self::Resonator,
        Self::SquidAxon,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::RegularSpiking => "Regular spiking (cortex, pyramidal)",
            Self::IntrinsicallyBursting => "Bursting (cortex layer 5, pyramidal)",
            Self::Chattering => "Chattering (cortex layer 2/3, pyramidal)",
            Self::FastSpiking => "Fast spiking (cortex, basket cell)",
            Self::LowThreshold => "Low-threshold spiking (cortex, interneuron)",
            Self::Thalamocortical => "Relay cell (thalamus)",
            Self::Resonator => "Resonator (brainstem)",
            Self::SquidAxon => "Squid giant axon (Hodgkin–Huxley)",
        }
    }

    /// Inhibitory cells release GABA and quieten their targets.
    pub fn inhibitory(self) -> bool {
        matches!(self, Self::FastSpiking | Self::LowThreshold)
    }

    /// Izhikevich's a, b, c, d (2003, 2004). None for Hodgkin–Huxley.
    pub(crate) fn izhikevich(self) -> Option<[f64; 4]> {
        Some(match self {
            Self::RegularSpiking => [0.02, 0.2, -65.0, 8.0],
            Self::IntrinsicallyBursting => [0.02, 0.2, -55.0, 4.0],
            Self::Chattering => [0.02, 0.2, -50.0, 2.0],
            Self::FastSpiking => [0.1, 0.2, -65.0, 2.0],
            Self::LowThreshold => [0.02, 0.25, -65.0, 2.0],
            Self::Thalamocortical => [0.02, 0.25, -65.0, 0.05],
            Self::Resonator => [0.1, 0.26, -65.0, 2.0],
            Self::SquidAxon => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NeuronEnv {
    pub excitatory: CellType,
    pub inhibitory: CellType,
    pub count: usize,
    /// Share of cells that are inhibitory (about 0.2 in the cortex).
    pub inhibitory_share: f64,
    /// Outgoing synapses per cell (real neurons have thousands; this is scaled).
    pub connections: usize,
    /// Peak synaptic current of one excitatory / inhibitory spike.
    pub excitatory_weight: f64,
    pub inhibitory_weight: f64,
    /// Random background input (standard deviation).
    pub noise: f64,
    /// Steady current injected into every cell.
    pub current: f64,
    /// Matters for the squid axon only (its rates were measured at 6.3 °C).
    pub temperature_c: f64,
    /// Axon conduction speed, m/s (0.1–1 for thin unmyelinated cortical axons).
    pub conduction_m_s: f64,
    pub half_size_um: f64,
    pub seed: u64,
}

impl Default for NeuronEnv {
    fn default() -> Self {
        Self {
            excitatory: CellType::RegularSpiking,
            inhibitory: CellType::FastSpiking,
            count: 100,
            inhibitory_share: 0.2,
            connections: 25,
            excitatory_weight: 1.6,
            inhibitory_weight: 2.0,
            noise: 5.0,
            current: 0.0,
            temperature_c: 6.3,
            conduction_m_s: 0.5,
            half_size_um: 150.0,
            seed: 1,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Neuron {
    pub kind: CellType,
    pub position_m: Vector3,
    /// Membrane potential, mV.
    pub v: f64,
    /// Izhikevich recovery variable, or Hodgkin–Huxley gates m, h, n.
    u: f64,
    gates: [f64; 3],
    excitatory_in: f64,
    inhibitory_in: f64,
    background: f64,
    /// Outgoing synapses: target and delay in steps.
    pub targets: Vec<(usize, u32)>,
    pub last_spike_s: f64,
}

#[derive(Clone, Debug)]
pub struct Neurons {
    pub cells: Vec<Neuron>,
    pub elapsed_s: f64,
    pub spikes: u64,
    /// Recent spike times, for the firing rate.
    recent: std::collections::VecDeque<f64>,
    /// Spikes on their way: (arrival step, target, from an inhibitory cell).
    in_flight: Vec<(u64, usize, bool)>,
    step: u64,
    env: NeuronEnv,
    rng: Rng,
}

// Hodgkin–Huxley rate functions (modern sign convention, rest near −65 mV), 1/ms.
fn ratio(x: f64, y: f64) -> f64 {
    // x / (1 − e^(−x/y)), with its limit y at x = 0.
    if x.abs() < 1e-7 {
        y
    } else {
        x / (1.0 - (-x / y).exp())
    }
}
pub(crate) fn alpha_m(v: f64) -> f64 {
    0.1 * ratio(v + 40.0, 10.0)
}
pub(crate) fn beta_m(v: f64) -> f64 {
    4.0 * (-(v + 65.0) / 18.0).exp()
}
pub(crate) fn alpha_h(v: f64) -> f64 {
    0.07 * (-(v + 65.0) / 20.0).exp()
}
pub(crate) fn beta_h(v: f64) -> f64 {
    1.0 / (1.0 + (-(v + 35.0) / 10.0).exp())
}
pub(crate) fn alpha_n(v: f64) -> f64 {
    0.01 * ratio(v + 55.0, 10.0)
}
pub(crate) fn beta_n(v: f64) -> f64 {
    0.125 * (-(v + 65.0) / 80.0).exp()
}
pub(crate) const G_NA: f64 = 120.0;
pub(crate) const G_K: f64 = 36.0;
pub(crate) const G_LEAK: f64 = 0.3;
pub(crate) const E_NA: f64 = 50.0;
pub(crate) const E_K: f64 = -77.0;
pub(crate) const E_LEAK: f64 = -54.387;

impl Neurons {
    pub fn new(env: &NeuronEnv) -> Self {
        let mut rng = Rng::new(env.seed);
        let half = env.half_size_um * MICROMETRE;
        let inhibitory = (env.count as f64 * env.inhibitory_share).round() as usize;
        let mut cells: Vec<Neuron> = (0..env.count)
            .map(|i| {
                let kind = if i >= env.count - inhibitory {
                    env.inhibitory
                } else {
                    env.excitatory
                };
                let position_m = Vector3::new(
                    rng.range(-half, half),
                    rng.range(-half, half),
                    rng.range(-half, half),
                );
                let v = -65.0 + rng.range(-3.0, 3.0);
                let gates = [
                    alpha_m(v) / (alpha_m(v) + beta_m(v)),
                    alpha_h(v) / (alpha_h(v) + beta_h(v)),
                    alpha_n(v) / (alpha_n(v) + beta_n(v)),
                ];
                let b = kind.izhikevich().map_or(0.0, |p| p[1]);
                Neuron {
                    kind,
                    position_m,
                    v,
                    u: b * v,
                    gates,
                    excitatory_in: 0.0,
                    inhibitory_in: 0.0,
                    background: 0.0,
                    targets: Vec::new(),
                    last_spike_s: f64::NEG_INFINITY,
                }
            })
            .collect();
        // Mostly local wiring: nearby cells are likelier targets (100 µm length scale).
        let n = cells.len();
        let speed = env.conduction_m_s.max(1e-3);
        for i in 0..n {
            let mut targets = Vec::new();
            let wanted = env.connections.min(n.saturating_sub(1));
            let mut tries = 0;
            while targets.len() < wanted && tries < wanted * 200 {
                tries += 1;
                let j = (rng.unit() * n as f64) as usize % n;
                if j == i || targets.iter().any(|&(t, _)| t == j) {
                    continue;
                }
                let distance = (cells[j].position_m - cells[i].position_m).length();
                if rng.unit() > (-distance / (100.0 * MICROMETRE)).exp() {
                    continue;
                }
                let delay = (distance / speed / STEP_S).round().max(1.0) as u32;
                targets.push((j, delay));
            }
            cells[i].targets = targets;
        }
        Self {
            cells,
            elapsed_s: 0.0,
            spikes: 0,
            recent: Default::default(),
            in_flight: Vec::new(),
            step: 0,
            env: env.clone(),
            rng,
        }
    }

    /// Currents, noise and temperature change the running network; anything else
    /// builds a new one.
    pub fn apply(&mut self, env: &NeuronEnv) {
        let keeps = NeuronEnv {
            excitatory_weight: self.env.excitatory_weight,
            inhibitory_weight: self.env.inhibitory_weight,
            noise: self.env.noise,
            current: self.env.current,
            temperature_c: self.env.temperature_c,
            ..env.clone()
        } == self.env;
        if keeps {
            self.env = env.clone();
        } else {
            *self = Self::new(env);
        }
    }

    /// Hodgkin–Huxley rates speed up threefold per 10 °C.
    fn temperature_factor(&self) -> f64 {
        3f64.powf((self.env.temperature_c - 6.3) / 10.0)
    }

    /// Population firing rate over the last 100 ms, spikes per cell per second.
    pub fn rate_hz(&self) -> f64 {
        let window = RATE_WINDOW_S.min(self.elapsed_s.max(STEP_S));
        self.recent.len() as f64 / self.cells.len().max(1) as f64 / window
    }

    pub fn mean_v(&self) -> f64 {
        self.cells.iter().map(|c| c.v).sum::<f64>() / self.cells.len().max(1) as f64
    }

    pub fn synapses(&self) -> usize {
        self.cells.iter().map(|c| c.targets.len()).sum()
    }

    pub fn step(&mut self) {
        let dt = STEP_MS;
        let phi = self.temperature_factor();
        // New background input every millisecond (Izhikevich 2003 holds it for 1 ms).
        let new_noise = self.step.is_multiple_of((1.0 / dt).round() as u64);
        // Deliver arriving spikes.
        let now = self.step;
        let (we, wi) = (self.env.excitatory_weight, self.env.inhibitory_weight);
        let cells = &mut self.cells;
        self.in_flight.retain(|&(at, target, inhibitory)| {
            if at > now {
                return true;
            }
            if inhibitory {
                cells[target].inhibitory_in += wi;
            } else {
                cells[target].excitatory_in += we;
            }
            false
        });
        let decay_e = (-dt / EXCITATORY_TAU_MS).exp();
        let decay_i = (-dt / INHIBITORY_TAU_MS).exp();
        let mut fired = Vec::new();
        for i in 0..self.cells.len() {
            if new_noise {
                // Inhibitory cells get less background drive (2 vs 5 in Izhikevich 2003).
                let scale = if self.cells[i].kind.inhibitory() {
                    0.4
                } else {
                    1.0
                };
                self.cells[i].background = self.env.noise * scale * self.rng.normal();
            }
            let c = &mut self.cells[i];
            let input = self.env.current + c.background + c.excitatory_in - c.inhibitory_in;
            c.excitatory_in *= decay_e;
            c.inhibitory_in *= decay_i;
            let spiked = match c.kind.izhikevich() {
                Some([a, b, reset, bump]) => {
                    c.v += dt * (0.04 * c.v * c.v + 5.0 * c.v + 140.0 - c.u + input);
                    c.u += dt * a * (b * c.v - c.u);
                    if c.v >= 30.0 {
                        c.v = reset;
                        c.u += bump;
                        true
                    } else {
                        false
                    }
                }
                None => {
                    let before = c.v;
                    let v = c.v;
                    let [m, h, n] = c.gates;
                    let current = G_NA * m.powi(3) * h * (v - E_NA)
                        + G_K * n.powi(4) * (v - E_K)
                        + G_LEAK * (v - E_LEAK);
                    c.v += dt * (input - current); // C = 1 µF/cm²
                    // Exponential Euler for the gates (stable at this step).
                    let gate = |x: f64, a: f64, b: f64| {
                        let (a, b) = (a * phi, b * phi);
                        let inf = a / (a + b);
                        inf + (x - inf) * (-dt * (a + b)).exp()
                    };
                    c.gates = [
                        gate(m, alpha_m(v), beta_m(v)),
                        gate(h, alpha_h(v), beta_h(v)),
                        gate(n, alpha_n(v), beta_n(v)),
                    ];
                    // A spike: crossing 0 mV upwards.
                    before < 0.0 && c.v >= 0.0
                }
            };
            if spiked {
                c.last_spike_s = self.elapsed_s;
                fired.push(i);
            }
        }
        for i in fired {
            self.spikes += 1;
            self.recent.push_back(self.elapsed_s);
            let inhibitory = self.cells[i].kind.inhibitory();
            for &(target, delay) in &self.cells[i].targets {
                self.in_flight
                    .push((now + u64::from(delay), target, inhibitory));
            }
        }
        while self
            .recent
            .front()
            .is_some_and(|&t| t < self.elapsed_s - RATE_WINDOW_S)
        {
            self.recent.pop_front();
        }
        self.step += 1;
        self.elapsed_s += STEP_S;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One unconnected cell, no noise, a steady current: spike times in ms.
    fn spike_times(kind: CellType, current: f64, temperature_c: f64, ms: f64) -> Vec<f64> {
        let env = NeuronEnv {
            excitatory: kind,
            count: 1,
            inhibitory_share: 0.0,
            connections: 0,
            noise: 0.0,
            current,
            temperature_c,
            ..Default::default()
        };
        let mut n = Neurons::new(&env);
        n.cells[0].v = -65.0;
        let mut times = Vec::new();
        let mut last = n.cells[0].last_spike_s;
        for _ in 0..(ms / STEP_MS) as usize {
            n.step();
            if n.cells[0].last_spike_s != last {
                last = n.cells[0].last_spike_s;
                times.push(last * 1e3);
            }
        }
        times
    }

    #[test]
    fn the_squid_axon_matches_hodgkin_and_huxley() {
        // Rests near −65 mV with no input.
        assert!(spike_times(CellType::SquidAxon, 0.0, 6.3, 50.0).is_empty());
        // Below about 6 µA/cm² it does not fire repetitively.
        assert!(spike_times(CellType::SquidAxon, 3.0, 6.3, 100.0).len() <= 1);
        // At 10 µA/cm², 6.3 °C: a steady train near 70 spikes per second.
        let t = spike_times(CellType::SquidAxon, 10.0, 6.3, 300.0);
        let rate = (t.len() - 3) as f64 / ((t[t.len() - 1] - t[2]) / 1e3);
        assert!((55.0..90.0).contains(&rate), "{rate} Hz");
        // Warmer membranes fire faster (Q10 = 3).
        let warm = spike_times(CellType::SquidAxon, 10.0, 16.3, 300.0);
        assert!(warm.len() > t.len());
    }

    #[test]
    fn hodgkin_huxley_spikes_overshoot_zero() {
        let env = NeuronEnv {
            excitatory: CellType::SquidAxon,
            count: 1,
            inhibitory_share: 0.0,
            connections: 0,
            noise: 0.0,
            current: 10.0,
            ..Default::default()
        };
        let mut n = Neurons::new(&env);
        let (mut lo, mut hi) = (0.0_f64, -100.0_f64);
        for _ in 0..(50.0 / STEP_MS) as usize {
            n.step();
            lo = lo.min(n.cells[0].v);
            hi = hi.max(n.cells[0].v);
        }
        // Peak around +40 mV, undershoot towards E_K after each spike.
        assert!(
            (25.0..55.0).contains(&hi) && (-80.0..-68.0).contains(&lo),
            "{lo} {hi}"
        );
    }

    #[test]
    fn cell_types_fire_in_their_own_patterns() {
        let rs = spike_times(CellType::RegularSpiking, 10.0, 6.3, 500.0);
        let fs = spike_times(CellType::FastSpiking, 10.0, 6.3, 500.0);
        assert!(rs.len() >= 4, "{rs:?}");
        // Regular spiking cells adapt: gaps between spikes grow.
        assert!(
            rs[1] - rs[0] < rs[rs.len() - 1] - rs[rs.len() - 2],
            "{rs:?}"
        );
        // Fast-spiking interneurons fire much faster and barely adapt.
        assert!(fs.len() > 2 * rs.len(), "{} vs {}", fs.len(), rs.len());
        // Bursting and chattering cells open with closely spaced spikes.
        for kind in [CellType::IntrinsicallyBursting, CellType::Chattering] {
            let t = spike_times(kind, 10.0, 6.3, 300.0);
            assert!(t.len() >= 3 && t[1] - t[0] < 10.0, "{kind:?} {t:?}");
        }
    }

    #[test]
    fn spikes_arrive_after_the_conduction_delay() {
        let env = NeuronEnv {
            count: 2,
            inhibitory_share: 0.0,
            connections: 1,
            noise: 0.0,
            conduction_m_s: 0.1,
            ..Default::default()
        };
        let mut n = Neurons::new(&env);
        let (target, delay) = n.cells[0].targets[0];
        let distance = (n.cells[1].position_m - n.cells[0].position_m).length();
        assert_eq!(target, 1);
        assert_eq!(delay, (distance / 0.1 / STEP_S).round().max(1.0) as u32);
        n.cells[0].v = 40.0; // fire now
        n.step();
        for _ in 1..delay {
            n.step();
            assert_eq!(n.cells[1].excitatory_in, 0.0);
        }
        n.step();
        assert!(n.cells[1].excitatory_in > 0.0);
    }

    #[test]
    fn a_cortical_network_fires_at_a_plausible_rate() {
        let mut n = Neurons::new(&NeuronEnv::default());
        for _ in 0..(0.5 / STEP_S) as usize {
            n.step();
        }
        let rate = n.rate_hz();
        // Cortical neurons typically fire a few to a few tens of spikes per second.
        assert!((1.0..60.0).contains(&rate), "{rate} Hz");
        assert!(n.cells.iter().all(|c| c.v.is_finite() && c.v < 31.0));
    }
}
