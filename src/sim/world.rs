//! Owns the eight models. Each has its own clock; only the shown scale runs.

use super::atoms::{self, Atoms};
use super::axon::{self, Axon};
use super::brain::{self, Brain};
use super::chemistry::Chemistry;
use super::dna::Dna;
use super::environment::{Environment, Scale};
use super::enzymes::Enzymes;
use super::microbes::{self, Microbes};
use super::neurons::{self, Neurons};
use std::time::{Duration, Instant};

pub const WARPS: [f64; 5] = [0.1, 0.5, 1.0, 10.0, 100.0];
const MAX_RUN_STEPS: f64 = 100_000.0;
/// Reaction events per frame at most (each is cheap, but there can be millions).
const MAX_EVENTS: usize = 20_000;

#[derive(Clone, Debug)]
pub struct World {
    env: Environment,
    pub scale: Scale,
    pub paused: bool,
    pub warp: f64,
    pub microbes: Microbes,
    pub dna: Dna,
    pub atoms: Atoms,
    pub reactions: Chemistry,
    pub enzymes: Enzymes,
    pub neurons: Neurons,
    pub axon: Axon,
    pub brain: Brain,
    /// The last frame could not keep up, so time ran slower than asked.
    pub limited: bool,
    /// Simulated seconds owed but smaller than one step.
    owed_s: f64,
    /// Steps still to do for "Run for".
    queued_steps: usize,
}

impl World {
    pub fn new(mut env: Environment) -> Self {
        env.sanitize();
        Self {
            scale: env.scale,
            paused: false,
            warp: 1.0,
            microbes: Microbes::new(&env.microbes),
            dna: Dna::new(&env.dna),
            atoms: Atoms::new(&env.atoms),
            reactions: Chemistry::new(&env.reactions),
            enzymes: Enzymes::new(&env.enzymes),
            neurons: Neurons::new(&env.neurons),
            axon: Axon::new(&env.axon),
            brain: Brain::new(&env.brain),
            limited: false,
            owed_s: 0.0,
            queued_steps: 0,
            env,
        }
    }

    pub fn env(&self) -> &Environment {
        &self.env
    }

    /// Update the running models to match an edited environment.
    pub fn apply(&mut self, mut env: Environment) {
        env.sanitize();
        if env.microbes != self.env.microbes {
            self.microbes.apply(&env.microbes);
        }
        if env.dna != self.env.dna {
            self.dna.apply(&env.dna);
        }
        if env.atoms != self.env.atoms {
            self.atoms.apply(&env.atoms);
        }
        if env.reactions != self.env.reactions {
            self.reactions.apply(&env.reactions);
        }
        if env.enzymes != self.env.enzymes {
            self.enzymes.apply(&env.enzymes);
        }
        if env.axon != self.env.axon {
            self.axon.apply(&env.axon);
        }
        if env.brain != self.env.brain {
            self.brain.apply(&env.brain);
        }
        if env.neurons != self.env.neurons {
            self.neurons.apply(&env.neurons);
        }
        self.env = env;
    }

    pub fn set_scale(&mut self, scale: Scale) {
        if self.scale != scale {
            self.scale = scale;
            self.owed_s = 0.0;
            self.queued_steps = 0;
            self.limited = false;
        }
    }

    /// Start the shown scale again from its environment.
    pub fn restart(&mut self) {
        match self.scale {
            Scale::Microbes => self.microbes = Microbes::new(&self.env.microbes),
            Scale::Dna => self.dna = Dna::new(&self.env.dna),
            Scale::Atoms => self.atoms = Atoms::new(&self.env.atoms),
            Scale::Reactions => self.reactions = Chemistry::new(&self.env.reactions),
            Scale::Enzymes => self.enzymes = Enzymes::new(&self.env.enzymes),
            Scale::Neurons => self.neurons = Neurons::new(&self.env.neurons),
            Scale::Axon => self.axon = Axon::new(&self.env.axon),
            Scale::Brain => self.brain = Brain::new(&self.env.brain),
        }
        self.owed_s = 0.0;
        self.queued_steps = 0;
    }

    pub fn elapsed_s(&self) -> f64 {
        match self.scale {
            Scale::Microbes => self.microbes.elapsed_s,
            Scale::Dna => self.dna.elapsed_s,
            Scale::Atoms => self.atoms.elapsed_s,
            Scale::Reactions => self.reactions.elapsed_s,
            Scale::Enzymes => self.enzymes.elapsed_s,
            Scale::Neurons => self.neurons.elapsed_s,
            Scale::Axon => self.axon.elapsed_s,
            Scale::Brain => self.brain.elapsed_s,
        }
    }

    fn step_s(&self) -> f64 {
        match self.scale {
            Scale::Microbes | Scale::Dna | Scale::Reactions | Scale::Enzymes => microbes::STEP_S,
            Scale::Atoms => atoms::STEP_S,
            Scale::Neurons => neurons::STEP_S,
            Scale::Axon => axon::STEP_S,
            Scale::Brain => brain::STEP_S,
        }
    }

    fn step(&mut self) {
        match self.scale {
            Scale::Microbes => self.microbes.step(),
            Scale::Dna => self.dna.advance(microbes::STEP_S),
            Scale::Atoms => self.atoms.step(),
            Scale::Neurons => self.neurons.step(),
            Scale::Axon => self.axon.step(),
            Scale::Brain => self.brain.step(),
            Scale::Reactions => {
                let until =
                    self.reactions.elapsed_s + microbes::STEP_S * self.reactions.time_scale();
                while !self.reactions.advance(until, MAX_EVENTS) {}
                self.reactions.drift(microbes::STEP_S);
            }
            Scale::Enzymes => {
                let until = self.enzymes.elapsed_s + microbes::STEP_S * self.enzymes.time_scale();
                while !self.enzymes.advance(until, MAX_EVENTS) {}
                self.enzymes.drift(microbes::STEP_S);
            }
        }
    }

    /// Run `seconds` of simulated time (to the nearest step), even while paused.
    /// The work is spread over frames so the window stays responsive.
    pub fn run_for(&mut self, seconds: f64) -> Result<usize, String> {
        if !seconds.is_finite() || seconds <= 0.0 {
            return Err("Enter a positive number of seconds.".into());
        }
        let per_step = match self.scale {
            Scale::Reactions => self.step_s() * self.reactions.time_scale(),
            Scale::Enzymes => self.step_s() * self.enzymes.time_scale(),
            _ => self.step_s(),
        };
        let steps = (seconds / per_step).round();
        if steps < 1.0 {
            return Err(format!("The smallest step here is {per_step:e} s."));
        }
        if steps > MAX_RUN_STEPS {
            let longest = per_step * MAX_RUN_STEPS;
            return Err(format!("The longest run here is {longest:.0e} s."));
        }
        self.queued_steps = steps as usize;
        Ok(self.queued_steps)
    }

    pub fn queued_steps(&self) -> usize {
        self.queued_steps
    }

    /// Advance by `wall_s` of real time, computing for at most `budget`. Steps are
    /// never skipped: if the computer can't keep up, simulated time just runs slower.
    pub fn advance(&mut self, wall_s: f64, budget: Duration) {
        let start = Instant::now();
        self.advance_until(wall_s, &mut || start.elapsed() >= budget);
    }

    /// `advance` with any clock: `out_of_time` says when to stop computing. (The
    /// web page uses this; browsers have no `Instant`.)
    pub fn advance_until(&mut self, wall_s: f64, out_of_time: &mut dyn FnMut() -> bool) {
        self.limited = false;
        while self.queued_steps > 0 {
            self.step();
            self.queued_steps -= 1;
            if out_of_time() {
                return;
            }
        }
        if self.paused || !wall_s.is_finite() || wall_s <= 0.0 {
            return;
        }
        if self.scale == Scale::Reactions {
            let r = &mut self.reactions;
            let until = r.elapsed_s + wall_s * self.warp * r.time_scale();
            while !r.advance(until, MAX_EVENTS) {
                if out_of_time() {
                    self.limited = true; // fall behind rather than freeze
                    break;
                }
            }
            r.drift(wall_s);
            return;
        }
        if self.scale == Scale::Enzymes {
            let e = &mut self.enzymes;
            let until = e.elapsed_s + wall_s * self.warp * e.time_scale();
            while !e.advance(until, MAX_EVENTS) {
                if out_of_time() {
                    self.limited = true;
                    break;
                }
            }
            e.drift(wall_s);
            return;
        }
        let rate = match self.scale {
            Scale::Atoms => atoms::SECONDS_PER_WALL_SECOND,
            Scale::Neurons => neurons::SECONDS_PER_WALL_SECOND,
            Scale::Axon => self.axon.time_scale(),
            Scale::Brain => self.brain.time_scale(),
            _ => 1.0,
        };
        let step_s = self.step_s();
        self.owed_s += wall_s * self.warp * rate;
        while self.owed_s >= step_s {
            if out_of_time() {
                self.limited = true;
                self.owed_s = 0.0;
                return;
            }
            self.step();
            self.owed_s -= step_s;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLENTY: Duration = Duration::from_secs(60);

    fn at(scale: Scale) -> World {
        let mut w = World::new(Environment::default());
        w.set_scale(scale);
        w
    }

    #[test]
    fn each_scale_keeps_its_own_clock() {
        let mut w = at(Scale::Microbes);
        w.advance(0.105, PLENTY);
        assert!((w.elapsed_s() - 0.1).abs() < 1e-9);
        w.set_scale(Scale::Atoms);
        assert_eq!(w.elapsed_s(), 0.0);
        w.advance(0.1, PLENTY);
        assert!((w.elapsed_s() - 1.2e-13).abs() < 3e-15);
        assert!((w.microbes.elapsed_s - 0.1).abs() < 1e-9);
    }

    #[test]
    fn pausing_stops_time_but_run_for_still_works() {
        for (scale, seconds) in [
            (Scale::Microbes, 0.29),
            (Scale::Dna, 1.0),
            (Scale::Atoms, 1e-12),
            (Scale::Reactions, 30.0),
            (Scale::Enzymes, 1e-3),
            (Scale::Neurons, 0.01),
            (Scale::Axon, 1e-3),
            (Scale::Brain, 0.05),
        ] {
            let mut w = at(scale);
            w.paused = true;
            w.advance(5.0, PLENTY);
            assert_eq!(w.elapsed_s(), 0.0);
            w.run_for(seconds).unwrap();
            w.advance(0.0, PLENTY);
            assert!((w.elapsed_s() / seconds - 1.0).abs() < 1e-9, "{scale:?}");
        }
    }

    #[test]
    fn unreasonable_runs_are_refused() {
        let mut w = at(Scale::Atoms);
        for bad in [f64::NAN, -1.0, 0.0, 1.0, 1e-20] {
            assert!(w.run_for(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn running_out_of_budget_slows_time() {
        let mut w = at(Scale::Microbes);
        w.advance(1e6, Duration::ZERO);
        assert!(w.limited);
        assert_eq!(w.elapsed_s(), 0.0);
    }

    #[test]
    fn editing_one_scale_leaves_the_others_running() {
        let mut w = at(Scale::Microbes);
        w.advance(1.0, PLENTY);
        let mut env = w.env().clone();
        env.atoms.count = 5;
        w.apply(env);
        assert_eq!(w.atoms.atoms.len(), 5);
        assert!(w.microbes.elapsed_s > 0.9);
    }

    #[test]
    fn every_preset_runs() {
        for p in crate::sim::presets::all() {
            let mut w = World::new(p);
            for _ in 0..200 {
                w.step();
            }
            assert!(w.elapsed_s() > 0.0);
        }
    }
}
