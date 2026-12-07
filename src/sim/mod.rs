//! Small, independent models for exploring three very different length scales.
//!
//! Coordinates are metres, times are seconds, and all model state uses `f64`.
//! Rendering and display-scale conversions belong in the Bevy app.

use std::f64::consts::{PI, TAU};

const BOLTZMANN: f64 = 1.380_649e-23;
const ATOMIC_MASS_UNIT: f64 = 1.660_539_066_60e-27;

pub const BACTERIA_STEP_S: f64 = 0.01;
pub const BACTERIA_SPEED_M_S: f64 = 20.0e-6;
pub const BACTERIA_TUMBLE_RATE_HZ: f64 = 1.0;
pub const BACTERIA_INTERACTION_DIAMETER_M: f64 = 1.5e-6;
pub const BACTERIA_BOX_HALF_WIDTH_M: f64 = 50.0e-6;
pub const MAX_BACTERIA: usize = 64;

pub const DNA_BASE_PAIR_RISE_M: f64 = 0.34e-9;
pub const DNA_HELIX_RADIUS_M: f64 = 1.0e-9;
pub const DNA_BASE_PAIRS_PER_TURN: f64 = 10.5;

pub const ARGON_SIGMA_M: f64 = 3.405e-10;
pub const ARGON_EPSILON_J: f64 = 119.8 * BOLTZMANN;
pub const ARGON_MASS_KG: f64 = 39.948 * ATOMIC_MASS_UNIT;
pub const ARGON_STEP_S: f64 = 2.0e-15;
const ARGON_TEMPERATURE_K: f64 = 60.0;

const MAX_LIVE_STEPS_PER_FRAME: usize = 4_000;
const MAX_MANUAL_STEPS: usize = 100_000;
const ARGON_STEPS_PER_WALL_SECOND: f64 = 600.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vector3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vector3 {
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);

    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn length(self) -> f64 {
        self.length_squared().sqrt()
    }

    pub fn length_squared(self) -> f64 {
        self.x * self.x + self.y * self.y + self.z * self.z
    }

    pub fn normalized(self) -> Self {
        let length = self.length();
        if length > 0.0 {
            self / length
        } else {
            Self::ZERO
        }
    }
}

impl std::ops::Add for Vector3 {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }
}

impl std::ops::AddAssign for Vector3 {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl std::ops::Sub for Vector3 {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        Self::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }
}

impl std::ops::SubAssign for Vector3 {
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

impl std::ops::Mul<f64> for Vector3 {
    type Output = Self;

    fn mul(self, rhs: f64) -> Self::Output {
        Self::new(self.x * rhs, self.y * rhs, self.z * rhs)
    }
}

impl std::ops::Div<f64> for Vector3 {
    type Output = Self;

    fn div(self, rhs: f64) -> Self::Output {
        Self::new(self.x / rhs, self.y / rhs, self.z / rhs)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scale {
    Bacteria,
    Dna,
    Atoms,
}

impl Scale {
    pub const ALL: [Self; 3] = [Self::Bacteria, Self::Dna, Self::Atoms];

    pub fn label(self) -> &'static str {
        match self {
            Self::Bacteria => "Bacteria",
            Self::Dna => "DNA",
            Self::Atoms => "Atoms",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Bacterium {
    pub position_m: Vector3,
    pub heading: Vector3,
}

#[derive(Clone, Debug)]
pub struct BacteriaSimulation {
    pub agents: Vec<Bacterium>,
    pub elapsed_s: f64,
    step_remainder_s: f64,
    rng: DeterministicRng,
}

impl Default for BacteriaSimulation {
    fn default() -> Self {
        let mut simulation = Self {
            agents: Vec::new(),
            elapsed_s: 0.0,
            step_remainder_s: 0.0,
            rng: DeterministicRng::new(0xA70_6BA),
        };
        simulation
            .set_population(8)
            .expect("default population is valid");
        simulation
    }
}

impl BacteriaSimulation {
    pub fn set_population(&mut self, population: usize) -> Result<(), SimulationError> {
        if !(1..=MAX_BACTERIA).contains(&population) {
            return Err(SimulationError::InvalidPopulation);
        }
        while self.agents.len() < population {
            let position_m = Vector3::new(
                self.rng.range(-35.0e-6, 35.0e-6),
                self.rng.range(-35.0e-6, 35.0e-6),
                self.rng.range(-35.0e-6, 35.0e-6),
            );
            let heading = self.random_heading();
            self.agents.push(Bacterium {
                position_m,
                heading,
            });
        }
        self.agents.truncate(population);
        Ok(())
    }

    pub fn advance_live(&mut self, requested_s: f64) {
        if !requested_s.is_finite() || requested_s <= 0.0 {
            return;
        }
        self.step_remainder_s += requested_s;
        let available = (self.step_remainder_s / BACTERIA_STEP_S).floor() as usize;
        let steps = available.min(MAX_LIVE_STEPS_PER_FRAME);
        for _ in 0..steps {
            self.step();
        }
        self.step_remainder_s -= steps as f64 * BACTERIA_STEP_S;
    }

    pub fn advance_for(&mut self, duration_s: f64) -> Result<(), SimulationError> {
        if !duration_s.is_finite() || duration_s < 0.0 {
            return Err(SimulationError::InvalidDuration);
        }
        let total_s = self.step_remainder_s + duration_s;
        let steps = (total_s / BACTERIA_STEP_S).floor();
        if !steps.is_finite() || steps > MAX_MANUAL_STEPS as f64 {
            return Err(SimulationError::DurationTooLarge);
        }
        let steps = steps as usize;
        for _ in 0..steps {
            self.step();
        }
        self.step_remainder_s = total_s - steps as f64 * BACTERIA_STEP_S;
        Ok(())
    }

    fn step(&mut self) {
        let tumble_probability = 1.0 - (-BACTERIA_TUMBLE_RATE_HZ * BACTERIA_STEP_S).exp();
        for index in 0..self.agents.len() {
            let new_heading = if self.rng.next_f64() < tumble_probability {
                Some(self.random_heading())
            } else {
                None
            };
            let agent = &mut self.agents[index];
            agent.position_m += agent.heading * (BACTERIA_SPEED_M_S * BACTERIA_STEP_S);
            if let Some(heading) = new_heading {
                agent.heading = heading;
            }
            reflect_at_box(agent);
        }
        resolve_overlaps(&mut self.agents);
        for agent in &mut self.agents {
            reflect_at_box(agent);
        }
        self.elapsed_s += BACTERIA_STEP_S;
    }

    fn random_heading(&mut self) -> Vector3 {
        let z = self.rng.range(-1.0, 1.0);
        let angle = self.rng.range(0.0, TAU);
        let radial = (1.0 - z * z).sqrt();
        Vector3::new(radial * angle.cos(), radial * angle.sin(), z)
    }
}

fn reflect_at_box(agent: &mut Bacterium) {
    for (coordinate, heading) in [
        (&mut agent.position_m.x, &mut agent.heading.x),
        (&mut agent.position_m.y, &mut agent.heading.y),
        (&mut agent.position_m.z, &mut agent.heading.z),
    ] {
        if *coordinate > BACTERIA_BOX_HALF_WIDTH_M {
            *coordinate = BACTERIA_BOX_HALF_WIDTH_M;
            *heading = -heading.abs();
        } else if *coordinate < -BACTERIA_BOX_HALF_WIDTH_M {
            *coordinate = -BACTERIA_BOX_HALF_WIDTH_M;
            *heading = heading.abs();
        }
    }
}

fn resolve_overlaps(agents: &mut [Bacterium]) {
    for i in 0..agents.len() {
        for j in i + 1..agents.len() {
            let displacement = agents[j].position_m - agents[i].position_m;
            let distance = displacement.length();
            if distance < BACTERIA_INTERACTION_DIAMETER_M {
                let direction = if distance > f64::EPSILON {
                    displacement / distance
                } else {
                    Vector3::new(1.0, 0.0, 0.0)
                };
                let correction = direction * ((BACTERIA_INTERACTION_DIAMETER_M - distance) * 0.5);
                agents[i].position_m -= correction;
                agents[j].position_m += correction;
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DnaSimulation {
    pub sequence: String,
    pub elapsed_s: f64,
}

impl Default for DnaSimulation {
    fn default() -> Self {
        Self {
            sequence: "ATGCGTACGTAG".into(),
            elapsed_s: 0.0,
        }
    }
}

impl DnaSimulation {
    pub fn set_sequence(&mut self, sequence: &str) -> Result<(), SimulationError> {
        let sequence = sequence.trim().to_ascii_uppercase();
        if sequence.is_empty()
            || sequence.len() > 64
            || !sequence.bytes().all(|base| b"ATGC".contains(&base))
        {
            return Err(SimulationError::InvalidDnaSequence);
        }
        self.sequence = sequence;
        Ok(())
    }

    pub fn base_position_m(&self, index: usize, strand: usize) -> Option<Vector3> {
        if index >= self.sequence.len() || strand > 1 {
            return None;
        }
        let angle = index as f64 * TAU / DNA_BASE_PAIRS_PER_TURN + strand as f64 * PI;
        Some(Vector3::new(
            DNA_HELIX_RADIUS_M * angle.cos(),
            DNA_HELIX_RADIUS_M * angle.sin(),
            index as f64 * DNA_BASE_PAIR_RISE_M,
        ))
    }
}

#[derive(Clone, Debug)]
pub struct Atom {
    pub position_m: Vector3,
    pub velocity_m_s: Vector3,
}

#[derive(Clone, Debug)]
pub struct ArgonSimulation {
    pub atoms: Vec<Atom>,
    pub elapsed_s: f64,
    step_remainder: f64,
}

impl Default for ArgonSimulation {
    fn default() -> Self {
        let spacing = 2.0_f64.powf(1.0 / 6.0) * ARGON_SIGMA_M;
        let thermal_speed = (BOLTZMANN * ARGON_TEMPERATURE_K / ARGON_MASS_KG).sqrt();
        let mut atoms = Vec::with_capacity(8);
        for x in [-1.0, 1.0] {
            for y in [-1.0, 1.0] {
                for z in [-1.0, 1.0] {
                    atoms.push(Atom {
                        position_m: Vector3::new(
                            x * spacing * 0.5,
                            y * spacing * 0.5,
                            z * spacing * 0.5,
                        ),
                        velocity_m_s: Vector3::new(
                            x * thermal_speed,
                            y * thermal_speed,
                            z * thermal_speed,
                        ),
                    });
                }
            }
        }
        Self {
            atoms,
            elapsed_s: 0.0,
            step_remainder: 0.0,
        }
    }
}

impl ArgonSimulation {
    pub fn advance_live(&mut self, wall_seconds: f64, warp: f64) {
        if !wall_seconds.is_finite() || wall_seconds <= 0.0 || !warp.is_finite() || warp <= 0.0 {
            return;
        }
        self.step_remainder += wall_seconds * warp * ARGON_STEPS_PER_WALL_SECOND;
        let available = self.step_remainder.floor() as usize;
        let steps = available.min(MAX_LIVE_STEPS_PER_FRAME);
        self.advance_steps(steps);
        self.step_remainder -= steps as f64;
    }

    pub fn advance_for(&mut self, duration_s: f64) -> Result<(), SimulationError> {
        let steps = validated_steps(duration_s, ARGON_STEP_S)?;
        for _ in 0..steps {
            self.step();
        }
        Ok(())
    }

    pub fn total_energy_j(&self) -> f64 {
        let kinetic = self
            .atoms
            .iter()
            .map(|atom| 0.5 * ARGON_MASS_KG * atom.velocity_m_s.length_squared())
            .sum::<f64>();
        kinetic + self.potential_energy_j()
    }

    pub fn potential_energy_j(&self) -> f64 {
        let mut energy = 0.0;
        for i in 0..self.atoms.len() {
            for j in i + 1..self.atoms.len() {
                let distance = (self.atoms[i].position_m - self.atoms[j].position_m).length();
                let ratio_6 = (ARGON_SIGMA_M / distance).powi(6);
                energy += 4.0 * ARGON_EPSILON_J * (ratio_6 * ratio_6 - ratio_6);
            }
        }
        energy
    }

    fn advance_steps(&mut self, steps: usize) {
        for _ in 0..steps {
            self.step();
        }
    }

    fn step(&mut self) {
        let forces_before = self.forces();
        for (atom, force) in self.atoms.iter_mut().zip(forces_before) {
            atom.velocity_m_s += force * (0.5 * ARGON_STEP_S / ARGON_MASS_KG);
            atom.position_m += atom.velocity_m_s * ARGON_STEP_S;
        }
        let forces_after = self.forces();
        for (atom, force) in self.atoms.iter_mut().zip(forces_after) {
            atom.velocity_m_s += force * (0.5 * ARGON_STEP_S / ARGON_MASS_KG);
        }
        self.elapsed_s += ARGON_STEP_S;
    }

    fn forces(&self) -> Vec<Vector3> {
        let mut forces = vec![Vector3::ZERO; self.atoms.len()];
        for i in 0..self.atoms.len() {
            for j in i + 1..self.atoms.len() {
                let separation = self.atoms[i].position_m - self.atoms[j].position_m;
                let r_squared = separation.length_squared();
                if r_squared <= f64::MIN_POSITIVE {
                    continue;
                }
                let sigma_over_r_squared = ARGON_SIGMA_M.powi(2) / r_squared;
                let ratio_6 = sigma_over_r_squared.powi(3);
                let magnitude_factor =
                    24.0 * ARGON_EPSILON_J / r_squared * (2.0 * ratio_6 * ratio_6 - ratio_6);
                let force = separation * magnitude_factor;
                forces[i] += force;
                forces[j] -= force;
            }
        }
        forces
    }
}

#[derive(Clone, Debug)]
pub struct Simulation {
    pub scale: Scale,
    pub paused: bool,
    pub time_warp: f64,
    pub bacteria: BacteriaSimulation,
    pub dna: DnaSimulation,
    pub argon: ArgonSimulation,
}

impl Default for Simulation {
    fn default() -> Self {
        Self {
            scale: Scale::Bacteria,
            paused: false,
            time_warp: 1.0,
            bacteria: BacteriaSimulation::default(),
            dna: DnaSimulation::default(),
            argon: ArgonSimulation::default(),
        }
    }
}

impl Simulation {
    pub fn advance_frame(&mut self, wall_seconds: f64) {
        if self.paused || !wall_seconds.is_finite() || wall_seconds <= 0.0 {
            return;
        }
        match self.scale {
            Scale::Bacteria => self.bacteria.advance_live(wall_seconds * self.time_warp),
            Scale::Dna => self.dna.elapsed_s += wall_seconds * self.time_warp,
            Scale::Atoms => self.argon.advance_live(wall_seconds, self.time_warp),
        }
    }

    pub fn advance_by(&mut self, duration_s: f64) -> Result<(), SimulationError> {
        if !duration_s.is_finite() || duration_s < 0.0 {
            return Err(SimulationError::InvalidDuration);
        }
        match self.scale {
            Scale::Bacteria => self.bacteria.advance_for(duration_s),
            Scale::Dna => {
                self.dna.elapsed_s += duration_s;
                Ok(())
            }
            Scale::Atoms => self.argon.advance_for(duration_s),
        }
    }

    pub fn elapsed_s(&self) -> f64 {
        match self.scale {
            Scale::Bacteria => self.bacteria.elapsed_s,
            Scale::Dna => self.dna.elapsed_s,
            Scale::Atoms => self.argon.elapsed_s,
        }
    }

    pub fn reset_current(&mut self) {
        match self.scale {
            Scale::Bacteria => self.bacteria = BacteriaSimulation::default(),
            Scale::Dna => self.dna = DnaSimulation::default(),
            Scale::Atoms => self.argon = ArgonSimulation::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimulationError {
    InvalidDuration,
    DurationTooLarge,
    InvalidPopulation,
    InvalidDnaSequence,
}

impl SimulationError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidDuration => "Duration must be a finite, non-negative number of seconds.",
            Self::DurationTooLarge => {
                "That duration exceeds the manual stepping limit; use a smaller interval."
            }
            Self::InvalidPopulation => "Population must be between 1 and 64 bacteria.",
            Self::InvalidDnaSequence => "DNA must contain 1–64 bases, using only A, T, G, and C.",
        }
    }
}

fn validated_steps(duration_s: f64, step_s: f64) -> Result<usize, SimulationError> {
    if !duration_s.is_finite() || duration_s < 0.0 {
        return Err(SimulationError::InvalidDuration);
    }
    let steps = (duration_s / step_s).ceil();
    if !steps.is_finite() || steps > MAX_MANUAL_STEPS as f64 {
        return Err(SimulationError::DurationTooLarge);
    }
    Ok(steps as usize)
}

#[derive(Clone, Debug)]
struct DeterministicRng(u64);

impl DeterministicRng {
    fn new(seed: u64) -> Self {
        Self(if seed == 0 { 1 } else { seed })
    }

    fn next_f64(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }

    fn range(&mut self, minimum: f64, maximum: f64) -> f64 {
        minimum + (maximum - minimum) * self.next_f64()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dna_helix_has_sourced_rise_and_radius() {
        let dna = DnaSimulation::default();
        let first = dna.base_position_m(0, 0).unwrap();
        let next = dna.base_position_m(1, 0).unwrap();
        assert!((first.length() - DNA_HELIX_RADIUS_M).abs() < 1e-21);
        assert!((next.z - first.z - DNA_BASE_PAIR_RISE_M).abs() < 1e-21);
        assert!(dna.base_position_m(dna.sequence.len(), 0).is_none());
    }

    #[test]
    fn dna_sequence_validation_is_explicit() {
        let mut dna = DnaSimulation::default();
        dna.set_sequence("acgt").unwrap();
        assert_eq!(dna.sequence, "ACGT");
        assert_eq!(
            dna.set_sequence("ACX"),
            Err(SimulationError::InvalidDnaSequence)
        );
    }

    #[test]
    fn bacteria_are_reproducible_and_remain_in_the_box() {
        let mut a = BacteriaSimulation::default();
        let mut b = BacteriaSimulation::default();
        a.advance_for(2.0).unwrap();
        b.advance_for(2.0).unwrap();
        assert_eq!(a.agents.len(), b.agents.len());
        for (left, right) in a.agents.iter().zip(&b.agents) {
            assert_eq!(left.position_m, right.position_m);
            assert!(left.position_m.x.abs() <= BACTERIA_BOX_HALF_WIDTH_M);
            assert!(left.position_m.y.abs() <= BACTERIA_BOX_HALF_WIDTH_M);
            assert!(left.position_m.z.abs() <= BACTERIA_BOX_HALF_WIDTH_M);
        }
    }

    #[test]
    fn bacterial_contacts_separate_overlapping_agents() {
        let mut agents = [
            Bacterium {
                position_m: Vector3::ZERO,
                heading: Vector3::new(1.0, 0.0, 0.0),
            },
            Bacterium {
                position_m: Vector3::new(BACTERIA_INTERACTION_DIAMETER_M * 0.25, 0.0, 0.0),
                heading: Vector3::new(-1.0, 0.0, 0.0),
            },
        ];
        resolve_overlaps(&mut agents);
        let distance = (agents[1].position_m - agents[0].position_m).length();
        assert!((distance - BACTERIA_INTERACTION_DIAMETER_M).abs() < 1e-18);
    }

    #[test]
    fn manual_bacteria_timeline_keeps_fractional_steps() {
        let mut bacteria = BacteriaSimulation::default();
        bacteria.advance_for(BACTERIA_STEP_S / 2.0).unwrap();
        assert_eq!(bacteria.elapsed_s, 0.0);
        bacteria.advance_for(BACTERIA_STEP_S / 2.0).unwrap();
        assert!((bacteria.elapsed_s - BACTERIA_STEP_S).abs() < 1e-15);
    }

    #[test]
    fn argon_force_is_zero_at_the_lennard_jones_minimum() {
        let minimum = 2.0_f64.powf(1.0 / 6.0) * ARGON_SIGMA_M;
        let ratio_6 = (ARGON_SIGMA_M / minimum).powi(6);
        assert!((2.0 * ratio_6.powi(2) - ratio_6).abs() < 1e-14);
    }

    #[test]
    fn argon_velocity_verlet_keeps_energy_bounded() {
        let mut argon = ArgonSimulation::default();
        let initial_energy = argon.total_energy_j();
        argon.advance_for(1_000.0 * ARGON_STEP_S).unwrap();
        let relative_drift = (argon.total_energy_j() - initial_energy).abs() / initial_energy.abs();
        assert!(
            relative_drift < 2e-5,
            "relative energy drift was {relative_drift}"
        );
        assert!((argon.elapsed_s - 1_000.0 * ARGON_STEP_S).abs() < 1e-25);
    }

    #[test]
    fn manual_advance_rejects_unbounded_work() {
        let mut simulation = Simulation::default();
        assert_eq!(
            simulation.advance_by(f64::NAN),
            Err(SimulationError::InvalidDuration)
        );
        assert_eq!(
            simulation.bacteria.advance_for(10_000.0),
            Err(SimulationError::DurationTooLarge)
        );
    }

    #[test]
    fn pause_prevents_live_time_from_advancing() {
        let mut simulation = Simulation::default();
        simulation.paused = true;
        simulation.advance_frame(1.0);
        assert_eq!(simulation.elapsed_s(), 0.0);
    }

    #[test]
    fn population_limits_are_enforced() {
        let mut bacteria = BacteriaSimulation::default();
        assert_eq!(
            bacteria.set_population(0),
            Err(SimulationError::InvalidPopulation)
        );
        assert_eq!(
            bacteria.set_population(MAX_BACTERIA + 1),
            Err(SimulationError::InvalidPopulation)
        );
    }
}
