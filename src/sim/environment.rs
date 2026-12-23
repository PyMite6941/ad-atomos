//! The environment: everything a user can set up, saved as one JSON file.
//!
//! An environment is only a *description*. `World::apply` turns it into running
//! models. Files are hand-editable, so `sanitize` forces every value into a range
//! the models can handle; missing fields get defaults.

pub use super::axon::AxonEnv;
pub use super::brain::{BrainEnv, BrainState, Pattern, Sense, Stimulus};
pub use super::chemistry::ChemEnv;
pub use super::enzymes::{EnzymeEnv, EnzymeKind};
pub use super::neurons::{CellType, NeuronEnv};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const MAX_CELLS: usize = 256;
pub const MAX_BASES: usize = 64;
pub const MAX_ATOMS: usize = 128;
pub const MAX_PROPS: usize = 32;
pub const MAX_MOLECULES: u32 = 400;
pub const MAX_ENZYMES: usize = 40;
pub const MAX_NEURONS: usize = 300;
pub const MAX_SYNAPSES_PER_CELL: usize = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Scale {
    #[default]
    Microbes,
    Dna,
    Atoms,
    Reactions,
    Enzymes,
    Neurons,
    Axon,
    Brain,
}

impl Scale {
    pub const ALL: [Self; 8] = [
        Self::Microbes,
        Self::Dna,
        Self::Atoms,
        Self::Reactions,
        Self::Neurons,
        Self::Enzymes,
        Self::Axon,
        Self::Brain,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Microbes => "Microbes",
            Self::Dna => "DNA",
            Self::Atoms => "Atoms",
            Self::Reactions => "Reactions",
            Self::Enzymes => "Enzymes",
            Self::Axon => "Axon",
            Self::Neurons => "Neurons",
            Self::Brain => "Brain",
        }
    }
    /// Length unit used by this scale's settings and shown as one display unit.
    pub fn unit(self) -> &'static str {
        match self {
            Self::Microbes | Self::Neurons => "µm",
            Self::Dna | Self::Enzymes => "nm",
            Self::Atoms | Self::Reactions => "Å",
            Self::Axon => "mm",
            Self::Brain => "cm",
        }
    }
}

/// What happens at the edge of the box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Boundary {
    /// No box (atoms only; microbes treat it as walls).
    Open,
    #[default]
    Walls,
    /// Leave on one side, re-enter on the other.
    Wrap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PropKind {
    Food,
    Repellent,
    Obstacle,
    PinnedAtom,
}

impl PropKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Food => "Sugar crystal",
            Self::Repellent => "Repellent crystal",
            Self::Obstacle => "Obstacle",
            Self::PinnedAtom => "Pinned atom",
        }
    }
    pub fn for_scale(scale: Scale) -> &'static [PropKind] {
        match scale {
            Scale::Microbes => &[Self::Food, Self::Repellent, Self::Obstacle],
            Scale::Dna
            | Scale::Reactions
            | Scale::Enzymes
            | Scale::Neurons
            | Scale::Axon
            | Scale::Brain => &[],
            Scale::Atoms => &[Self::PinnedAtom],
        }
    }
    pub fn resizable(self) -> bool {
        self != Self::PinnedAtom
    }
}

/// Something the user placed in the box. Lengths are in the scale's unit (µm or Å).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Prop {
    pub id: u32,
    pub kind: PropKind,
    pub position: [f64; 3],
    pub radius: f64,
    /// Concentration a crystal holds around itself, mM (sugar and repellent only).
    pub strength: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MicrobeEnv {
    pub half_size_um: [f64; 3],
    pub boundary: Boundary,
    pub temperature_c: f64,
    /// Thickness of the liquid compared with water at the same temperature.
    pub viscosity: f64,
    pub flow_um_s: [f64; 3],
    pub population: usize,
    /// Swimming speed in water at 25 °C.
    pub swim_speed_um_s: f64,
    pub tumble_rate_hz: f64,
    /// How strongly cells respond to food and repellent (0 = ignore them).
    pub sensitivity: f64,
    /// Glucose dissolved everywhere at the start, and in the liquid beyond the box, mM.
    pub glucose_mm: f64,
    /// Cells eat, grow, divide and die.
    pub growth: bool,
    /// How much faster growth runs than swimming (growth takes tens of minutes).
    pub fast_forward: f64,
    pub seed: u64,
    pub props: Vec<Prop>,
}

impl Default for MicrobeEnv {
    fn default() -> Self {
        Self {
            half_size_um: [50.0; 3],
            boundary: Boundary::Walls,
            temperature_c: 25.0,
            viscosity: 1.0,
            flow_um_s: [0.0; 3],
            population: 16,
            swim_speed_um_s: 20.0,
            tumble_rate_hz: 1.0,
            sensitivity: 4.0,
            glucose_mm: 0.0,
            growth: true,
            fast_forward: 60.0,
            seed: 1,
            props: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DnaForm {
    A,
    #[default]
    B,
    Z,
}

impl DnaForm {
    pub const ALL: [Self; 3] = [Self::A, Self::B, Self::Z];

    pub fn label(self) -> &'static str {
        match self {
            Self::A => "A (dry, wide)",
            Self::B => "B (in cells)",
            Self::Z => "Z (left-handed)",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DnaEnv {
    pub sequence: String,
    pub form: DnaForm,
    pub temperature_c: f64,
    /// Sodium concentration, millimolar.
    pub salt_mm: f64,
}

impl Default for DnaEnv {
    fn default() -> Self {
        Self {
            sequence: "ATGCGTACGTAGCTAGGCTA".into(),
            form: DnaForm::B,
            temperature_c: 37.0,
            salt_mm: 150.0,
        }
    }
}

/// Check and tidy a typed sequence.
pub fn parse_sequence(text: &str) -> Result<String, String> {
    let s: String = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if s.is_empty() || s.chars().count() > MAX_BASES {
        return Err(format!("A sequence needs 1 to {MAX_BASES} bases."));
    }
    match s.chars().find(|c| !"ATGC".contains(*c)) {
        Some(c) => Err(format!("\"{c}\" is not a DNA base; use A, T, G and C.")),
        None => Ok(s),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Species {
    Neon,
    #[default]
    Argon,
    Krypton,
    Xenon,
}

impl Species {
    pub const ALL: [Self; 4] = [Self::Neon, Self::Argon, Self::Krypton, Self::Xenon];

    pub fn label(self) -> &'static str {
        match self {
            Self::Neon => "Neon",
            Self::Argon => "Argon",
            Self::Krypton => "Krypton",
            Self::Xenon => "Xenon",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lattice {
    #[default]
    Cubic,
    Fcc,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AtomEnv {
    pub species: Species,
    pub count: usize,
    pub lattice: Lattice,
    /// Starting distance between neighbours; 1 = where the pair force is zero.
    pub spacing: f64,
    pub temperature_k: f64,
    /// Keep pulling the temperature back to `temperature_k`.
    pub thermostat: bool,
    pub boundary: Boundary,
    /// Half the box width (grown automatically if the atoms don't fit).
    pub half_size_a: f64,
    pub seed: u64,
    pub props: Vec<Prop>,
}

impl Default for AtomEnv {
    fn default() -> Self {
        Self {
            species: Species::Argon,
            count: 27,
            lattice: Lattice::Cubic,
            spacing: 1.0,
            temperature_k: 30.0,
            thermostat: false,
            boundary: Boundary::Open,
            half_size_a: 15.0,
            seed: 1,
            props: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Environment {
    pub name: String,
    /// The scale to show when this environment is opened.
    pub scale: Scale,
    pub microbes: MicrobeEnv,
    pub dna: DnaEnv,
    pub atoms: AtomEnv,
    pub reactions: ChemEnv,
    pub enzymes: EnzymeEnv,
    pub neurons: NeuronEnv,
    pub axon: AxonEnv,
    pub brain: BrainEnv,
}

impl Default for Environment {
    fn default() -> Self {
        super::presets::pond()
    }
}

fn fix(value: &mut f64, lo: f64, hi: f64, default: f64) {
    *value = if value.is_finite() {
        value.clamp(lo, hi)
    } else {
        default
    };
}

fn fix_props(props: &mut Vec<Prop>, scale: Scale, half: [f64; 3]) {
    props.retain(|p| PropKind::for_scale(scale).contains(&p.kind));
    props.truncate(MAX_PROPS);
    let mut seen = std::collections::HashSet::new();
    for p in props.iter_mut() {
        while !seen.insert(p.id) {
            p.id = p.id.wrapping_add(1);
        }
        for (x, h) in p.position.iter_mut().zip(half) {
            fix(x, -h, h, 0.0);
        }
        fix(&mut p.radius, 0.5, 100.0, 10.0);
        fix(&mut p.strength, 0.0, 100.0, 1.0);
    }
}

impl Environment {
    /// Force every value into the range the models support.
    pub fn sanitize(&mut self) {
        let m = &mut self.microbes;
        for h in &mut m.half_size_um {
            fix(h, 10.0, 200.0, 50.0);
        }
        for f in &mut m.flow_um_s {
            fix(f, -100.0, 100.0, 0.0);
        }
        fix(&mut m.temperature_c, 1.0, 60.0, 25.0);
        fix(&mut m.viscosity, 0.5, 100.0, 1.0);
        fix(&mut m.swim_speed_um_s, 0.0, 100.0, 20.0);
        fix(&mut m.tumble_rate_hz, 0.0, 20.0, 1.0);
        fix(&mut m.sensitivity, 0.0, 20.0, 4.0);
        fix(&mut m.glucose_mm, 0.0, 100.0, 0.0);
        fix(&mut m.fast_forward, 1.0, 3600.0, 60.0);
        m.population = m.population.clamp(1, MAX_CELLS);
        fix_props(&mut m.props, Scale::Microbes, m.half_size_um);

        let d = &mut self.dna;
        d.sequence = parse_sequence(&d.sequence).unwrap_or_else(|_| DnaEnv::default().sequence);
        fix(&mut d.temperature_c, 0.0, 110.0, 37.0);
        fix(&mut d.salt_mm, 1.0, 2000.0, 150.0);

        let a = &mut self.atoms;
        a.count = a.count.clamp(1, MAX_ATOMS);
        fix(&mut a.spacing, 0.95, 5.0, 1.0);
        fix(&mut a.temperature_k, 1.0, 1000.0, 30.0);
        fix(&mut a.half_size_a, 8.0, 80.0, 15.0);
        fix_props(&mut a.props, Scale::Atoms, [a.half_size_a; 3]);

        let r = &mut self.reactions;
        let species = r.reaction.species().len();
        r.amounts.resize(species, 0);
        for n in &mut r.amounts {
            *n = (*n).min(MAX_MOLECULES);
        }
        if r.amounts.iter().sum::<u32>() == 0 {
            r.amounts = ChemEnv::for_reaction(r.reaction).amounts;
        }
        while r.amounts.iter().sum::<u32>() > MAX_MOLECULES {
            let biggest = (0..species).max_by_key(|&i| r.amounts[i]).unwrap_or(0);
            r.amounts[biggest] -= 1;
        }
        fix(&mut r.temperature_k, 200.0, 1500.0, 298.15);
        fix(&mut r.pressure_bar, 0.01, 100.0, 1.0);
        fix(&mut r.time_scale, 1e-9, 1e4, 1.0);

        let e = &mut self.enzymes;
        e.enzymes = e.enzymes.clamp(1, MAX_ENZYMES);
        fix(&mut e.enzyme_um, 1e-4, 1000.0, 1.0);
        fix(&mut e.substrate_mm, 0.0, 1000.0, 0.1);
        fix(&mut e.inhibitor_um, 0.0, 1e6, 0.0);
        fix(&mut e.ki_um, 1e-3, 1e5, 10.0);
        fix(&mut e.time_scale, 1e-9, 10.0, 1e-4);
        e.substrate_mm = e.substrate_mm.min(e.most_substrate_mm());
        e.inhibitor_um = e.inhibitor_um.min(e.most_inhibitor_um());

        let x = &mut self.axon;
        fix(
            &mut x.diameter_um,
            0.2,
            if x.myelinated { 25.0 } else { 1000.0 },
            10.0,
        );
        fix(&mut x.length_mm, 1.0, 200.0, 30.0);
        fix(&mut x.temperature_c, 0.0, 45.0, 37.0);
        fix(&mut x.resistivity, 10.0, 300.0, 70.0);
        fix(&mut x.stimulus, 0.0, 20.0, 3.0);
        fix(&mut x.interval_ms, 1.0, 1000.0, 10.0);
        fix(&mut x.time_scale, 1e-6, 0.1, 1e-3);

        let b = &mut self.brain;
        b.cells_per_area = b.cells_per_area.clamp(5, super::brain::MAX_CELLS_PER_AREA);
        fix(&mut b.noise, 0.0, 10.0, 2.5);
        fix(&mut b.time_scale, 0.005, 1.0, 0.25);
        for sense in Sense::ALL {
            let s = b.stimulus_mut(sense);
            fix(&mut s.strength, 0.0, 2.0, 1.0);
            fix(&mut s.every_s, 0.2, 10.0, 1.0);
            fix(&mut s.duration_ms, 5.0, 1000.0, 50.0);
        }

        let n = &mut self.neurons;
        n.count = n.count.clamp(1, MAX_NEURONS);
        n.connections = n.connections.min(MAX_SYNAPSES_PER_CELL);
        fix(&mut n.inhibitory_share, 0.0, 1.0, 0.2);
        fix(&mut n.excitatory_weight, 0.0, 50.0, 1.6);
        fix(&mut n.inhibitory_weight, 0.0, 50.0, 2.0);
        fix(&mut n.noise, 0.0, 30.0, 5.0);
        fix(&mut n.current, -20.0, 50.0, 0.0);
        fix(&mut n.temperature_c, 0.0, 40.0, 6.3);
        fix(&mut n.conduction_m_s, 0.05, 100.0, 0.5);
        fix(&mut n.half_size_um, 20.0, 1000.0, 150.0);
        if n.inhibitory.inhibitory() == n.excitatory.inhibitory() && n.excitatory.inhibitory() {
            n.excitatory = CellType::RegularSpiking;
        }
    }

    pub fn props(&self, scale: Scale) -> &[Prop] {
        match scale {
            Scale::Microbes => &self.microbes.props,
            Scale::Dna
            | Scale::Reactions
            | Scale::Enzymes
            | Scale::Neurons
            | Scale::Axon
            | Scale::Brain => &[],
            Scale::Atoms => &self.atoms.props,
        }
    }

    pub fn props_mut(&mut self, scale: Scale) -> Option<&mut Vec<Prop>> {
        match scale {
            Scale::Microbes => Some(&mut self.microbes.props),
            Scale::Dna
            | Scale::Reactions
            | Scale::Enzymes
            | Scale::Neurons
            | Scale::Axon
            | Scale::Brain => None,
            Scale::Atoms => Some(&mut self.atoms.props),
        }
    }

    /// Place an object. Returns its id, or None if this scale is full or takes no objects.
    pub fn add_prop(&mut self, scale: Scale, kind: PropKind, position: [f64; 3]) -> Option<u32> {
        let props = self.props_mut(scale)?;
        if props.len() >= MAX_PROPS {
            return None;
        }
        let id = (1..).find(|id| props.iter().all(|p| p.id != *id))?;
        let radius = match kind {
            PropKind::Food | PropKind::Repellent => 18.0,
            PropKind::Obstacle => 10.0,
            PropKind::PinnedAtom => 1.5,
        };
        props.push(Prop {
            id,
            kind,
            position,
            radius,
            strength: 1.0,
        });
        Some(id)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("an environment is plain data")
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let mut env: Self =
            serde_json::from_str(text).map_err(|e| format!("Not a valid environment file: {e}"))?;
        env.sanitize();
        Ok(env)
    }

    /// Save as `<dir>/<name>.json`, via a temporary file so a crash can't leave half a file.
    pub fn save(&self, dir: &Path) -> Result<PathBuf, String> {
        let stem: String = self
            .name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || "-_ ".contains(c) {
                    c
                } else {
                    '_'
                }
            })
            .take(60)
            .collect();
        let stem = stem.trim();
        if stem.is_empty() {
            return Err("Give the environment a name first.".into());
        }
        let path = dir.join(format!("{stem}.json"));
        let temp = dir.join(format!("{stem}.json.tmp"));
        std::fs::create_dir_all(dir)
            .and_then(|()| std::fs::write(&temp, self.to_json()))
            .and_then(|()| std::fs::rename(&temp, &path))
            .map_err(|e| format!("Could not save {}: {e}", path.display()))?;
        Ok(path)
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
        Self::from_json(&text)
    }
}

/// Saved environment files, by name.
pub fn list_saved(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_round_trip() {
        let mut env = Environment {
            name: "My: test/env".into(),
            ..Default::default()
        };
        env.add_prop(Scale::Microbes, PropKind::Food, [1.0, 2.0, 3.0]);
        let dir = std::env::temp_dir().join(format!("ad-atomos-test-{}", std::process::id()));
        let path = env.save(&dir).unwrap();
        assert_eq!(path.file_name().unwrap(), "My_ test_env.json");
        env.save(&dir).unwrap(); // saving over an existing file works
        assert_eq!(Environment::load(&path).unwrap(), env);
        assert_eq!(list_saved(&dir), vec![path]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn bad_files_are_repaired_or_refused() {
        let text = r#"{"name":"x","microbes":{"population":9999,"viscosity":-3,
            "props":[{"id":1,"kind":"Food","position":[1e9,0,0],"radius":-1,"strength":1},
                     {"id":1,"kind":"PinnedAtom","position":[0,0,0],"radius":1,"strength":1},
                     {"id":1,"kind":"Obstacle","position":[0,0,0],"radius":5,"strength":1}]},
            "dna":{"sequence":"hello"},"atoms":{"count":0}}"#;
        let env = Environment::from_json(text).unwrap();
        let m = &env.microbes;
        assert_eq!(m.population, MAX_CELLS);
        assert_eq!(m.viscosity, 0.5);
        assert_eq!(m.props.len(), 2, "pinned atoms don't belong with microbes");
        assert_ne!(m.props[0].id, m.props[1].id);
        assert_eq!(m.props[0].position[0], m.half_size_um[0]);
        assert_eq!(env.atoms.count, 1);
        assert!(parse_sequence(&env.dna.sequence).is_ok());
        assert!(Environment::from_json("[1, 2").is_err());
    }

    #[test]
    fn sequences_are_checked() {
        assert_eq!(parse_sequence(" ac gt\n").unwrap(), "ACGT");
        assert!(parse_sequence("ACX").is_err());
        assert!(parse_sequence("").is_err());
        assert!(parse_sequence(&"A".repeat(MAX_BASES + 1)).is_err());
    }
}
