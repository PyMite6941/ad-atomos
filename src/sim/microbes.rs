//! E. coli-like cells in a liquid with dissolved sugar (glucose) and a repellent.
//!
//! Movement (every 0.01 s): run-and-tumble swimming at a speed set by the liquid's
//! viscosity, rotational and translational Brownian motion, and chemotaxis: cells
//! compare what their receptors sense with a moment ago and tumble less when things
//! improve. Receptors respond to the logarithm of concentration, as real ones do over
//! a wide range.
//!
//! Chemicals (every 0.1 s): glucose and repellent diffuse through the box on a grid,
//! are carried by the current, and are held at a fixed concentration around crystals.
//!
//! Biology: cells take up glucose with Monod kinetics, grow at a rate set by
//! temperature (Rosso's cardinal temperature model), divide when they have doubled,
//! and die above their maximum temperature (D/z thermal death). Growth takes tens of
//! minutes, so it runs `fast_forward` times faster than the swimming; that factor is
//! shown wherever growth is.

use super::environment::{Boundary, MAX_CELLS, MicrobeEnv, PropKind};
use super::field::{Edge, Field};
use super::rng::Rng;
use super::units::{BOLTZMANN, MICROMETRE, kelvin, water_viscosity};
use super::vector::Vector3;
use std::f64::consts::{LN_2, PI};

pub const STEP_S: f64 = 0.01;
pub const CELL_DIAMETER_M: f64 = 1.5e-6;
const FIELD_STEP_S: f64 = 0.1;
/// Radius of a sphere with the same translational drag as the cell body.
const DRAG_RADIUS_M: f64 = 1.0e-6;
/// Radius giving E. coli's measured rotational diffusion, 0.062 rad²/s in water
/// at about 32 °C (Berg & Brown 1972): a rod turns more slowly than a 1 µm sphere.
const ROTATION_RADIUS_M: f64 = 1.52e-6;
/// Tumble turn angles: mean 68°, standard deviation 36° (Berg & Brown 1972). Turns
/// can't be negative, so the bell curve is centred at 65.5° to make them average 68°.
const TUMBLE_MEAN_DEG: f64 = 65.5;
const TUMBLE_SD_DEG: f64 = 36.0;
/// Glucose diffusion coefficient in water at 25 °C, m²/s.
pub const GLUCOSE_D: f64 = 6.7e-10;
/// A generic small-molecule repellent, m²/s.
pub const REPELLENT_D: f64 = 1.0e-9;
/// Receptor sensitivity: concentrations well below this are barely noticed, mM.
const SENSING_MM: f64 = 0.01;

/// Growth on glucose: Monod half-saturation (mM), yield (g dry mass per g glucose),
/// dry mass of a newborn cell (g) and fastest growth rate (1/s).
pub const MONOD_KS_MM: f64 = 0.015;
const YIELD: f64 = 0.5;
const BIRTH_DRY_MASS_G: f64 = 0.28e-12;
const GLUCOSE_G_PER_MOL: f64 = 180.16;
pub const FASTEST_GROWTH_PER_S: f64 = 0.9 / 3600.0;
/// Cardinal temperatures for growth, °C.
pub const T_MIN_C: f64 = 5.0;
pub const T_OPT_C: f64 = 39.0;
pub const T_MAX_C: f64 = 47.0;
/// Heat kills: 90 s to kill 90% at 60 °C, ten times faster every 5 °C hotter.
const D_60_S: f64 = 90.0;
const Z_C: f64 = 5.0;

#[derive(Clone, Debug)]
pub struct Cell {
    pub position_m: Vector3,
    pub heading: Vector3,
    /// Simulation time of the last tumble.
    pub tumbled_at_s: f64,
    /// Dry mass relative to a newborn cell (it divides at 2).
    pub mass: f64,
    signal: f64,
}

#[derive(Clone, Debug)]
pub struct Microbes {
    pub cells: Vec<Cell>,
    pub elapsed_s: f64,
    pub glucose: Field,
    pub repellent: Field,
    pub births: u64,
    pub deaths: u64,
    env: MicrobeEnv,
    rng: Rng,
    field_clock_s: f64,
}

/// Growth rate at a temperature with unlimited food, 1/s (Rosso et al. 1993).
pub fn growth_rate(temperature_c: f64) -> f64 {
    let (t, lo, opt, hi) = (temperature_c, T_MIN_C, T_OPT_C, T_MAX_C);
    if t <= lo || t >= hi {
        return 0.0;
    }
    let numerator = (t - hi) * (t - lo).powi(2);
    let denominator = (opt - lo) * ((opt - lo) * (t - opt) - (opt - hi) * (opt + lo - 2.0 * t));
    FASTEST_GROWTH_PER_S * (numerator / denominator).max(0.0)
}

/// Thermal death rate, 1/s (0 below the growth maximum).
pub fn death_rate(temperature_c: f64) -> f64 {
    if temperature_c <= T_MAX_C {
        return 0.0;
    }
    std::f64::consts::LN_10 / D_60_S * 10f64.powf((temperature_c - 60.0) / Z_C)
}

impl Microbes {
    pub fn new(env: &MicrobeEnv) -> Self {
        let half = env.half_size_um.map(|h| h * MICROMETRE);
        let mut s = Self {
            cells: Vec::new(),
            elapsed_s: 0.0,
            glucose: Field::new(half, env.glucose_mm),
            repellent: Field::new(half, 0.0),
            births: 0,
            deaths: 0,
            env: env.clone(),
            rng: Rng::new(env.seed),
            field_clock_s: 0.0,
        };
        s.hold_sources();
        // Let the chemicals spread before the cells arrive.
        for _ in 0..50 {
            s.step_fields(2.0);
        }
        s.fill(env.population);
        s
    }

    /// Change the environment while running. Cells stay where they are.
    pub fn apply(&mut self, env: &MicrobeEnv) {
        if env.seed != self.env.seed {
            *self = Self::new(env);
            return;
        }
        let old = std::mem::replace(&mut self.env, env.clone());
        if old.half_size_um != env.half_size_um {
            let half = env.half_size_um.map(|h| h * MICROMETRE);
            self.glucose = self.glucose.regrid(half);
            self.repellent = self.repellent.regrid(half);
        }
        if old.glucose_mm != env.glucose_mm {
            let shift = env.glucose_mm - old.glucose_mm;
            self.glucose
                .c
                .iter_mut()
                .for_each(|c| *c = (*c + shift).max(0.0));
        }
        self.hold_sources();
        if old.population != env.population {
            self.fill(env.population);
        }
        for i in 0..self.cells.len() {
            self.push_out_of_obstacles(i);
            self.confine(i);
            self.cells[i].signal = self.signal_at(self.cells[i].position_m);
        }
    }

    fn hold_sources(&mut self) {
        self.glucose.release_all();
        self.repellent.release_all();
        for p in &self.env.props {
            let centre = Vector3::from_array(p.position) * MICROMETRE;
            let radius = p.radius * MICROMETRE;
            match p.kind {
                PropKind::Food => self.glucose.hold(centre, radius, p.strength),
                PropKind::Repellent => self.repellent.hold(centre, radius, p.strength),
                _ => {}
            }
        }
    }

    fn fill(&mut self, count: usize) {
        while self.cells.len() < count {
            let half = self.env.half_size_um;
            let p = half.map(|h| self.rng.range(-0.8, 0.8) * h * MICROMETRE);
            let position_m = Vector3::from_array(p);
            let heading = self.rng.direction();
            let mass = self.rng.range(1.0, 2.0);
            self.cells.push(Cell {
                position_m,
                heading,
                tumbled_at_s: f64::NEG_INFINITY,
                mass,
                signal: self.signal_at(position_m),
            });
        }
        self.cells.truncate(count);
        for i in 0..self.cells.len() {
            self.push_out_of_obstacles(i);
            self.confine(i);
        }
    }

    /// Viscosity of the liquid, Pa·s.
    pub fn viscosity(&self) -> f64 {
        water_viscosity(self.env.temperature_c) * self.env.viscosity
    }

    /// Swimming speed in this liquid, m/s.
    pub fn speed(&self) -> f64 {
        self.env.swim_speed_um_s * MICROMETRE * water_viscosity(25.0) / self.viscosity()
    }

    /// Stokes–Einstein: diffusion scales with temperature over viscosity.
    fn diffusion_scale(&self) -> f64 {
        kelvin(self.env.temperature_c) / kelvin(25.0) * water_viscosity(25.0) / self.viscosity()
    }

    /// What the receptors make of a place: log-sensing of sugar minus repellent.
    pub fn signal_at(&self, p: Vector3) -> f64 {
        (1.0 + self.glucose.sample(p) / SENSING_MM).ln()
            - (1.0 + self.repellent.sample(p) / SENSING_MM).ln()
    }

    /// Average signal over all cells (how well the population found food).
    pub fn mean_signal(&self) -> f64 {
        if self.cells.is_empty() {
            return 0.0;
        }
        self.cells.iter().map(|c| c.signal).sum::<f64>() / self.cells.len() as f64
    }

    /// Growth rate of a cell at a place, real 1/s.
    pub fn growth_at(&self, p: Vector3) -> f64 {
        if !self.env.growth {
            return 0.0;
        }
        let s = self.glucose.sample(p);
        growth_rate(self.env.temperature_c) * s / (MONOD_KS_MM + s)
    }

    /// Doubling time with plenty of food at this temperature, real seconds.
    pub fn doubling_time_s(&self) -> f64 {
        LN_2 / growth_rate(self.env.temperature_c)
    }

    pub fn fast_forward(&self) -> f64 {
        self.env.fast_forward
    }

    fn edge(&self) -> Edge {
        if self.env.boundary == Boundary::Wrap {
            Edge::Wrap
        } else {
            Edge::Reservoir(self.env.glucose_mm)
        }
    }

    fn step_fields(&mut self, dt: f64) {
        let flow = Vector3::from_array(self.env.flow_um_s) * MICROMETRE;
        let scale = self.diffusion_scale();
        let edge = self.edge();
        self.glucose.step(GLUCOSE_D * scale, flow, dt, edge);
        let edge = if edge == Edge::Wrap {
            Edge::Wrap
        } else {
            Edge::Reservoir(0.0)
        };
        self.repellent.step(REPELLENT_D * scale, flow, dt, edge);
    }

    pub fn step(&mut self) {
        let speed = self.speed();
        let flow = Vector3::from_array(self.env.flow_um_s) * MICROMETRE;
        let kt = BOLTZMANN * kelvin(self.env.temperature_c);
        let eta = self.viscosity();
        let rotation = kt / (8.0 * PI * eta * ROTATION_RADIUS_M.powi(3));
        let wobble = (2.0 * rotation * STEP_S).sqrt();
        let jiggle = (2.0 * kt / (6.0 * PI * eta * DRAG_RADIUS_M) * STEP_S).sqrt();
        for i in 0..self.cells.len() {
            let heading = self.cells[i].heading;
            let brownian = self.rng.normal_vector() * jiggle;
            self.cells[i].position_m += (heading * speed + flow) * STEP_S + brownian;
            let signal = self.signal_at(self.cells[i].position_m);
            let trend = (signal - self.cells[i].signal) / STEP_S;
            self.cells[i].signal = signal;
            let response = (-self.env.sensitivity * trend).exp().clamp(0.2, 3.0);
            let rate = self.env.tumble_rate_hz * response;
            if self.rng.unit() < 1.0 - (-rate * STEP_S).exp() {
                self.cells[i].heading = self.tumble(heading);
                self.cells[i].tumbled_at_s = self.elapsed_s;
            } else {
                let kick = self.rng.normal_vector() * wobble;
                self.cells[i].heading = (heading + kick - heading * heading.dot(kick)).normalized();
            }
        }
        self.live(STEP_S * self.env.fast_forward);
        self.separate();
        for i in 0..self.cells.len() {
            self.push_out_of_obstacles(i);
            self.confine(i);
        }
        self.field_clock_s += STEP_S;
        if self.field_clock_s >= FIELD_STEP_S - 1e-9 {
            self.field_clock_s = 0.0;
            self.step_fields(FIELD_STEP_S);
        }
        self.elapsed_s += STEP_S;
    }

    /// A new heading after a tumble: turned by a measured-looking angle about a
    /// random axis, so cells partly keep their old direction.
    fn tumble(&mut self, heading: Vector3) -> Vector3 {
        let angle = loop {
            let a = TUMBLE_MEAN_DEG + TUMBLE_SD_DEG * self.rng.normal();
            if (0.0..=180.0).contains(&a) {
                break a.to_radians();
            }
        };
        let random = self.rng.direction();
        let side = (random - heading * heading.dot(random)).normalized();
        (heading * angle.cos() + side * angle.sin()).normalized()
    }

    /// Eat, grow, divide and die over `dt` of biological time.
    fn live(&mut self, dt: f64) {
        if !self.env.growth || dt <= 0.0 {
            return;
        }
        let killed = 1.0 - (-death_rate(self.env.temperature_c) * dt).exp();
        let mut i = 0;
        while i < self.cells.len() {
            if killed > 0.0 && self.rng.unit() < killed {
                self.cells.swap_remove(i);
                self.deaths += 1;
                continue;
            }
            let p = self.cells[i].position_m;
            let wanted = self.growth_at(p) * self.cells[i].mass * dt; // in newborn masses
            if wanted > 0.0 {
                let moles = wanted * BIRTH_DRY_MASS_G / YIELD / GLUCOSE_G_PER_MOL;
                // Field units are mol/m³, so moles taken come straight from the voxel.
                let got = self.glucose.take(p, moles);
                self.cells[i].mass += wanted * got / moles;
            }
            if self.cells[i].mass >= 2.0 {
                if self.cells.len() < MAX_CELLS {
                    self.divide(i);
                } else {
                    self.cells[i].mass = 2.0; // the box is full: wait
                }
            }
            i += 1;
        }
    }

    fn divide(&mut self, i: usize) {
        let half = self.cells[i].mass / 2.0;
        let axis = self.cells[i].heading;
        let offset = axis * (CELL_DIAMETER_M * 0.4);
        self.cells[i].mass = half;
        self.cells[i].position_m -= offset;
        let mut daughter = self.cells[i].clone();
        daughter.position_m += offset * 2.0;
        daughter.heading = self.rng.direction();
        self.cells.push(daughter);
        self.births += 1;
    }

    fn separate(&mut self) {
        for i in 0..self.cells.len() {
            for j in i + 1..self.cells.len() {
                let gap = self.cells[j].position_m - self.cells[i].position_m;
                let distance = gap.length();
                if distance < CELL_DIAMETER_M {
                    let push = gap.normalized() * ((CELL_DIAMETER_M - distance) * 0.5);
                    self.cells[i].position_m -= push;
                    self.cells[j].position_m += push;
                }
            }
        }
    }

    fn push_out_of_obstacles(&mut self, i: usize) {
        let cell = &mut self.cells[i];
        for o in &self.env.props {
            if o.kind != PropKind::Obstacle {
                continue;
            }
            let centre = Vector3::from_array(o.position) * MICROMETRE;
            let reach = o.radius * MICROMETRE + CELL_DIAMETER_M * 0.5;
            let out = cell.position_m - centre;
            if out.length() < reach {
                let normal = out.normalized();
                cell.position_m = centre + normal * reach;
                // Slide along the surface instead of pushing into it.
                let slide = cell.heading - normal * cell.heading.dot(normal).min(0.0);
                cell.heading = if slide.length() > 1e-6 {
                    slide.normalized()
                } else {
                    normal
                };
            }
        }
    }

    fn confine(&mut self, i: usize) {
        let cell = &mut self.cells[i];
        let mut p = cell.position_m.to_array();
        let mut h = cell.heading.to_array();
        for k in 0..3 {
            let half = self.env.half_size_um[k] * MICROMETRE;
            if p[k].abs() <= half {
                continue;
            }
            if self.env.boundary == Boundary::Wrap {
                p[k] = ((p[k] + half).rem_euclid(2.0 * half) - half).clamp(-half, half);
            } else {
                let side = p[k].signum();
                p[k] = side * half;
                h[k] = -side * h[k].abs();
            }
        }
        cell.position_m = Vector3::from_array(p);
        cell.heading = Vector3::from_array(h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::environment::Prop;

    fn run(env: &MicrobeEnv, seconds: f64) -> Microbes {
        let mut m = Microbes::new(env);
        for _ in 0..(seconds / STEP_S).round() as usize {
            m.step();
        }
        m
    }

    fn at_centre(kind: PropKind, radius: f64) -> Vec<Prop> {
        vec![Prop {
            id: 1,
            kind,
            position: [0.0; 3],
            radius,
            strength: 1.0,
        }]
    }

    #[test]
    fn runs_repeat_exactly_and_stay_in_the_box() {
        for boundary in [Boundary::Walls, Boundary::Wrap] {
            let env = MicrobeEnv {
                boundary,
                population: 64,
                half_size_um: [12.0, 20.0, 30.0],
                flow_um_s: [50.0, 0.0, 0.0],
                glucose_mm: 1.0,
                ..Default::default()
            };
            let (a, b) = (run(&env, 10.0), run(&env, 10.0));
            assert_eq!(a.cells.len(), b.cells.len());
            for (x, y) in a.cells.iter().zip(&b.cells) {
                assert_eq!(x.position_m, y.position_m);
                for (p, h) in x.position_m.to_array().iter().zip(env.half_size_um) {
                    assert!(p.abs() <= h * MICROMETRE);
                }
                assert!((x.heading.length() - 1.0).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn tumbles_and_wobble_match_measurements() {
        let mut m = Microbes::new(&MicrobeEnv::default());
        let heading = Vector3::new(0.0, 0.0, 1.0);
        let n = 20_000;
        let mean: f64 = (0..n)
            .map(|_| {
                m.tumble(heading)
                    .dot(heading)
                    .clamp(-1.0, 1.0)
                    .acos()
                    .to_degrees()
            })
            .sum::<f64>()
            / n as f64;
        assert!((mean - 68.0).abs() < 2.0, "mean tumble {mean}°");
        // Rotational diffusion at 32 °C in water, Berg & Brown: 0.062 rad²/s.
        let t = kelvin(32.0);
        let d = BOLTZMANN * t / (8.0 * PI * water_viscosity(32.0) * ROTATION_RADIUS_M.powi(3));
        assert!((d - 0.062).abs() < 0.005, "{d}");
    }

    #[test]
    fn thick_liquid_slows_swimming() {
        let water = Microbes::new(&MicrobeEnv::default());
        let mucus = Microbes::new(&MicrobeEnv {
            viscosity: 10.0,
            ..Default::default()
        });
        assert!((water.speed() - 20e-6).abs() < 1e-12);
        assert!((mucus.speed() - 2e-6).abs() < 1e-12);
    }

    #[test]
    fn growth_follows_the_cardinal_temperatures() {
        assert!((growth_rate(T_OPT_C) - FASTEST_GROWTH_PER_S).abs() < 1e-12);
        assert_eq!(growth_rate(T_MIN_C), 0.0);
        assert_eq!(growth_rate(50.0), 0.0);
        assert!(growth_rate(25.0) < growth_rate(37.0));
        assert!(growth_rate(45.0) < growth_rate(T_OPT_C));
        // About 45 minutes to double at 37 °C.
        let minutes = LN_2 / growth_rate(37.0) / 60.0;
        assert!((40.0..60.0).contains(&minutes), "{minutes}");
        assert_eq!(death_rate(40.0), 0.0);
        assert!((death_rate(60.0) * D_60_S - std::f64::consts::LN_10).abs() < 1e-12);
    }

    #[test]
    fn fed_cells_multiply_and_eat_the_sugar() {
        let env = MicrobeEnv {
            population: 8,
            temperature_c: 37.0,
            glucose_mm: 0.5,
            fast_forward: 600.0,
            ..Default::default()
        };
        let mut m = Microbes::new(&env);
        let sugar = m.glucose.total_moles();
        for _ in 0..3000 {
            m.step();
        }
        // 30 s × 600 = 5 hours: several doublings.
        assert!(m.cells.len() > 30, "{}", m.cells.len());
        assert_eq!(m.births as usize, m.cells.len() - 8);
        assert!(m.glucose.mean() < 0.5, "sugar was eaten: {sugar}");
    }

    #[test]
    fn starving_cells_do_not_grow_and_hot_cells_die() {
        let hungry = MicrobeEnv {
            population: 8,
            glucose_mm: 0.0,
            fast_forward: 600.0,
            ..Default::default()
        };
        assert_eq!(run(&hungry, 10.0).births, 0);
        let hot = MicrobeEnv {
            temperature_c: 58.0,
            ..hungry
        };
        let m = run(&hot, 10.0);
        assert!(m.deaths > 4 && m.cells.len() < 4, "{} left", m.cells.len());
    }

    #[test]
    fn sugar_spreads_from_a_crystal() {
        let env = MicrobeEnv {
            props: at_centre(PropKind::Food, 10.0),
            growth: false,
            ..Default::default()
        };
        let m = Microbes::new(&env);
        let near = m.glucose.sample(Vector3::new(20e-6, 0.0, 0.0));
        let far = m.glucose.sample(Vector3::new(45e-6, 0.0, 0.0));
        assert!(near > far && far > 0.0 && near < 1.0, "{near} {far}");
    }

    #[test]
    fn cells_gather_at_food_and_avoid_repellent() {
        // Share of cells within 25 µm of the centre, once settled.
        let near = |kind| {
            let env = MicrobeEnv {
                population: 64,
                sensitivity: 8.0,
                growth: false,
                props: at_centre(kind, 15.0),
                ..Default::default()
            };
            let mut m = run(&env, 60.0);
            let mut total = 0.0;
            for _ in 0..6000 {
                m.step();
                let inside = m
                    .cells
                    .iter()
                    .filter(|c| c.position_m.length() < 25e-6)
                    .count();
                total += inside as f64 / m.cells.len() as f64;
            }
            total / 6000.0
        };
        let (food, repellent) = (near(PropKind::Food), near(PropKind::Repellent));
        assert!(food > 1.5 * repellent, "food {food}, repellent {repellent}");
    }

    #[test]
    fn cells_stay_out_of_obstacles() {
        let env = MicrobeEnv {
            population: 40,
            half_size_um: [30.0; 3],
            props: at_centre(PropKind::Obstacle, 15.0),
            ..Default::default()
        };
        for c in run(&env, 20.0).cells {
            assert!(c.position_m.length() >= 15.0 * MICROMETRE - 1e-9);
        }
    }

    #[test]
    fn the_environment_can_change_while_running() {
        let mut env = MicrobeEnv::default();
        let mut m = run(&env, 2.0);
        env.population = 5;
        env.half_size_um = [10.0; 3];
        m.apply(&env);
        assert_eq!(m.cells.len(), 5);
        for c in &m.cells {
            assert!(c.position_m.x.abs() <= 10.0 * MICROMETRE);
        }
        assert!(m.elapsed_s > 1.9, "editing must not reset the clock");
        assert_eq!(m.glucose.n, [3, 3, 3]);
    }
}
