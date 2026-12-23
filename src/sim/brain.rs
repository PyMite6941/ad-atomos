//! A whole brain in miniature: how the senses reach the cortex, and how a decision
//! becomes a movement.
//!
//! Sixteen real areas of the left half of a human brain each hold a small population
//! of Izhikevich spiking neurons (80 % excitatory, 20 % fast-spiking inhibitory;
//! thalamic relay cells use the thalamocortical type). Areas are wired by the main
//! pathways between them, each with its conduction delay. Stimuli enter through the
//! sense organs after their measured transduction and nerve delays:
//!
//! * light: about 30 ms for the retina to turn light into spikes (20–40 ms,
//!   shorter for brighter light)
//! * sound: hair cells and the auditory nerve take about 2 ms
//! * touch at the right fingertip: 0.8 m of Aβ nerve fibre at about 55 m/s
//! * pinprick pain: "first pain" on Aδ fibres (about 15 m/s), then "second pain" on
//!   C fibres (about 1 m/s), so the burning part comes nearly a second later
//!
//! Nothing in the brain is told when to respond: latencies, reaction times and the
//! effect of sleep come out of the spiking network. Brain rhythms are the exception:
//! alpha (eyes closed), theta (hippocampus) and the slow oscillation of deep sleep
//! are generated in real brains by thalamic and cortical pacemaker circuits too
//! small to model here, so they enter as rhythmic synaptic drive to the areas that
//! show them. See docs/models.md.
//!
//! Units inside: millivolts and milliseconds (Izhikevich's model units for currents);
//! positions in centimetres in a head frame (x to the right, y up, z forward).

use super::neurons::CellType;
use super::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::f64::consts::TAU;

pub const STEP_S: f64 = 1e-4;
const STEP_MS: f64 = STEP_S * 1e3;
/// Spikes in flight inside the brain: longer than the longest delay (25.6 ms).
const WHEEL: usize = 256;
/// Cells each spike reaches in a connected area, and in its own area.
const FAN: usize = 8;
const LOCAL_FAN: usize = 8;
const EXCITATORY_TAU_MS: f64 = 5.0;
const INHIBITORY_TAU_MS: f64 = 10.0;
/// The decision: a leaky accumulator (Usher & McClelland 2001) adds up how far
/// premotor activity rises above its resting level, forgetting with this time
/// constant, and commits when it reaches the bound.
const EVIDENCE_TAU_S: f64 = 0.1;
/// How long the committed command drives the motor cortex, and how hard.
const COMMAND_S: f64 = 0.025;
const COMMAND_CURRENT: f64 = 15.0;
/// Strength of cortex-to-cortex pathways in deep sleep.
const SLEEP_GAIN: f64 = 0.25;
/// Hz·s of premotor activity above rest needed to commit.
const BOUND: f64 = 0.3;
/// Rises smaller than this (Hz) are noise and add nothing.
const DRIVE_HZ: f64 = 25.0;
/// The brain runs this long before time zero, so it starts settled.
const WARM_UP_S: f64 = 0.4;
pub const MAX_CELLS_PER_AREA: usize = 80;
pub const FLASH_S: f64 = 3e-3;
/// From the motor cortex to a pressed button. Motor-cortex cells fire about 50 ms
/// before the muscle does (Evarts 1966: the command needs about 20 ms to get down
/// the spinal cord and nerve, and time to recruit the motor neurons), and the
/// muscle takes about 50 ms more to press the button (the "motor time", Botwinick
/// & Thompson 1966).
pub const PRESS_DELAY_S: f64 = 0.100;
/// Motor-cortex population rate that commits to a press, spikes per cell per second.
const PRESS_HZ: f64 = 45.0;
/// Shortest time between two presses.
const PRESS_GAP_S: f64 = 0.3;
pub const EEG_SAMPLE_S: f64 = 1e-3;
const EEG_KEEP: usize = 4000;
/// A response counts from the stimulus it follows only within this window.
const RESPONSE_WINDOW_S: f64 = 1.0;

/// What an area is for, which picks its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum System {
    Vision,
    Hearing,
    Touch,
    Pain,
    Movement,
    Memory,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tissue {
    /// A sense organ (the retina).
    Organ,
    Brainstem,
    Thalamus,
    Cortex,
    /// Cerebellum and hippocampus: their own kinds of circuit.
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Area {
    Retina,
    Lgn,
    V1,
    VisualAssociation,
    AuditoryBrainstem,
    Mgn,
    A1,
    Cuneate,
    Vpl,
    S1,
    Parietal,
    Premotor,
    M1,
    Cerebellum,
    Hippocampus,
    Insula,
}

pub struct AreaInfo {
    pub short: &'static str,
    pub name: &'static str,
    pub system: System,
    pub tissue: Tissue,
    /// Centre and half-sizes of the area, cm, left hemisphere (x < 0).
    pub centre_cm: [f64; 3],
    pub half_cm: [f64; 3],
    pub about: &'static str,
}

impl Area {
    pub const ALL: [Self; 16] = [
        Self::Retina,
        Self::Lgn,
        Self::V1,
        Self::VisualAssociation,
        Self::AuditoryBrainstem,
        Self::Mgn,
        Self::A1,
        Self::Cuneate,
        Self::Vpl,
        Self::S1,
        Self::Parietal,
        Self::Premotor,
        Self::M1,
        Self::Cerebellum,
        Self::Hippocampus,
        Self::Insula,
    ];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&a| a == self).unwrap_or(0)
    }

    pub fn info(self) -> AreaInfo {
        use System::*;
        use Tissue::*;
        let (short, name, system, tissue, centre_cm, half_cm, about) = match self {
            Self::Retina => (
                "Retina",
                "Retina (left eye)",
                Vision,
                Organ,
                [-3.2, -2.8, 8.6],
                [1.2, 1.2, 1.2],
                "The light-sensitive lining at the back of the eye. Rods and cones take \
                 about 30 ms to turn light into an electrical signal; ganglion cells then \
                 send it down the optic nerve.",
            ),
            Self::Lgn => (
                "LGN",
                "Lateral geniculate nucleus (thalamus)",
                Vision,
                Thalamus,
                [-2.3, -0.4, -1.4],
                [0.5, 0.4, 0.6],
                "The thalamus's relay for vision: every signal from the eye passes here on \
                 its way to the cortex. In deep sleep its cells hyperpolarise and pass on \
                 less.",
            ),
            Self::V1 => (
                "V1",
                "Primary visual cortex",
                Vision,
                Cortex,
                [-1.6, 0.6, -7.8],
                [1.2, 1.8, 0.8],
                "The first cortical stop for vision, at the back of the head. Its cells \
                 pick out edges and their orientation. It starts responding about 40–60 ms \
                 after a flash.",
            ),
            Self::VisualAssociation => (
                "V2–MT",
                "Visual association cortex (V2, V4, MT)",
                Vision,
                Cortex,
                [-4.2, 0.4, -6.0],
                [1.4, 1.8, 1.4],
                "Builds shapes, colours and motion out of V1's edges, then passes what it \
                 sees forward to the parietal and temporal lobes.",
            ),
            Self::AuditoryBrainstem => (
                "Brainstem",
                "Auditory brainstem (cochlear nucleus, olive, colliculus)",
                Hearing,
                Brainstem,
                [-0.8, -2.4, -1.9],
                [0.5, 0.7, 0.6],
                "Hair cells in the cochlea fire within a millisecond of a sound. These \
                 brainstem stations compare the timing at the two ears to tell where it \
                 came from, and keep working even in deep sleep.",
            ),
            Self::Mgn => (
                "MGN",
                "Medial geniculate nucleus (thalamus)",
                Hearing,
                Thalamus,
                [-1.6, -0.5, -1.7],
                [0.4, 0.35, 0.45],
                "The thalamus's relay for hearing, between the brainstem and the auditory \
                 cortex.",
            ),
            Self::A1 => (
                "A1",
                "Primary auditory cortex (Heschl's gyrus)",
                Hearing,
                Cortex,
                [-4.9, 0.3, -0.8],
                [1.0, 0.6, 1.2],
                "Hidden in the temporal lobe, it sorts sounds by pitch. Hearing is the \
                 fastest sense to reach the cortex: about 15 ms after a click.",
            ),
            Self::Cuneate => (
                "Cuneate",
                "Cuneate nucleus (medulla)",
                Touch,
                Brainstem,
                [-0.4, -4.1, -2.7],
                [0.3, 0.45, 0.4],
                "Touch from the hand arrives here up the dorsal columns of the spinal cord. \
                 The signal then crosses over, so the left brain feels the right hand.",
            ),
            Self::Vpl => (
                "VPL",
                "Ventral posterolateral nucleus (thalamus)",
                Touch,
                Thalamus,
                [-1.4, 0.2, -0.4],
                [0.5, 0.5, 0.6],
                "The thalamus's relay for touch and pain from the body, on the way to the \
                 somatosensory cortex.",
            ),
            Self::S1 => (
                "S1",
                "Primary somatosensory cortex (hand area)",
                Touch,
                Cortex,
                [-5.0, 3.9, -1.6],
                [1.5, 1.0, 0.7],
                "Feels where and how you were touched, on a map of the body. After a touch \
                 at the wrist its response starts at about 20 ms (the N20 wave doctors \
                 measure).",
            ),
            Self::Parietal => (
                "Parietal",
                "Posterior parietal cortex",
                Movement,
                Cortex,
                [-4.0, 4.0, -4.3],
                [1.6, 1.2, 1.4],
                "Combines sight, sound and touch into one map of what is around you and \
                 where, and hands that on to the areas that plan movements.",
            ),
            Self::Premotor => (
                "Premotor",
                "Premotor cortex",
                Movement,
                Cortex,
                [-4.5, 3.3, 2.7],
                [1.6, 1.2, 1.2],
                "Plans movements. When you are ready to respond it turns \"something \
                 happened\" into \"press\"; when you are not, the same input fades away.",
            ),
            Self::M1 => (
                "M1",
                "Primary motor cortex (hand area)",
                Movement,
                Cortex,
                [-5.0, 3.9, 0.4],
                [1.5, 1.0, 0.7],
                "Its large pyramidal cells send the command down the spinal cord to the \
                 muscles of the right hand.",
            ),
            Self::Cerebellum => (
                "Cerebellum",
                "Cerebellum",
                Movement,
                Other,
                [-3.0, -3.3, -6.0],
                [2.5, 1.6, 1.8],
                "Gets a copy of every movement command and of the touch feedback, and \
                 fine-tunes timing and coordination. It holds over half the brain's neurons.",
            ),
            Self::Hippocampus => (
                "Hippocampus",
                "Hippocampus",
                Memory,
                Other,
                [-2.7, -1.9, -1.9],
                [0.6, 0.6, 2.0],
                "Forms new memories of events and places. While you are awake its cells \
                 fire in time with a 4–8 Hz theta rhythm.",
            ),
            Self::Insula => (
                "Insula",
                "Insula and anterior cingulate cortex",
                Pain,
                Cortex,
                [-4.1, 0.7, 1.3],
                [0.6, 1.2, 1.6],
                "Where pain becomes unpleasant. The slow, burning \"second pain\" from C \
                 fibres reaches it about a second after an injury.",
            ),
        };
        AreaInfo {
            short,
            name,
            system,
            tissue,
            centre_cm,
            half_cm,
            about,
        }
    }

    /// Association cortex, beyond the primary sensory areas.
    pub fn higher_order(self) -> bool {
        matches!(
            self,
            Self::VisualAssociation | Self::Parietal | Self::Premotor | Self::Insula
        )
    }

    fn excitatory_type(self) -> CellType {
        match self.info().tissue {
            Tissue::Thalamus => CellType::Thalamocortical,
            _ => CellType::RegularSpiking,
        }
    }
}

/// A connection between areas: excitatory spikes of `from` reach `to` after `delay_ms`.
#[derive(Clone, Copy, Debug)]
pub struct Pathway {
    pub from: Area,
    pub to: Area,
    pub delay_ms: f64,
    pub weight: f64,
    pub name: &'static str,
}

const fn path(from: Area, to: Area, delay_ms: f64, weight: f64, name: &'static str) -> Pathway {
    Pathway {
        from,
        to,
        delay_ms,
        weight,
        name,
    }
}

/// The main pathways, with conduction delays from their length and fibre speed.
pub const PATHWAYS: [Pathway; 17] = [
    path(Area::Retina, Area::Lgn, 4.0, 3.0, "Optic nerve and tract"),
    path(Area::Lgn, Area::V1, 3.0, 3.0, "Optic radiation"),
    path(Area::V1, Area::VisualAssociation, 3.0, 3.0, "Visual stream"),
    path(
        Area::VisualAssociation,
        Area::Parietal,
        4.0,
        3.5,
        "Dorsal (\"where\") stream",
    ),
    path(
        Area::AuditoryBrainstem,
        Area::Mgn,
        2.0,
        3.0,
        "Lateral lemniscus",
    ),
    path(Area::Mgn, Area::A1, 2.0, 3.0, "Auditory radiation"),
    path(Area::A1, Area::Parietal, 5.0, 2.5, "Auditory to parietal"),
    path(Area::Cuneate, Area::Vpl, 2.0, 3.0, "Medial lemniscus"),
    path(Area::Vpl, Area::S1, 1.5, 3.0, "Thalamocortical (touch)"),
    path(Area::Vpl, Area::Insula, 2.0, 1.5, "Thalamocortical (pain)"),
    path(Area::S1, Area::Parietal, 3.0, 2.5, "Touch to parietal"),
    path(
        Area::Parietal,
        Area::Premotor,
        5.0,
        3.0,
        "Parietal to premotor",
    ),
    path(Area::Premotor, Area::M1, 3.0, 0.5, "Premotor to motor"),
    path(
        Area::M1,
        Area::Cerebellum,
        4.0,
        1.5,
        "Efference copy (via the pons)",
    ),
    path(
        Area::Cuneate,
        Area::Cerebellum,
        3.0,
        1.5,
        "Touch feedback to the cerebellum",
    ),
    path(
        Area::Parietal,
        Area::Hippocampus,
        8.0,
        1.0,
        "To the hippocampus (via entorhinal cortex)",
    ),
    path(Area::Insula, Area::Premotor, 6.0, 1.0, "Pain to premotor"),
];

/// The body around the brain, for drawing (cm, head frame). The arm and hand are
/// not to scale: they sit beside the head instead of 80 cm away.
pub mod body {
    use super::Sense;
    /// Where the spinal cord leaves the brainstem, and where it is drawn to.
    pub const SPINE: [[f64; 3]; 2] = [[-0.4, -4.6, -2.7], [0.0, -13.0, -3.5]];
    pub const HAND: [f64; 3] = [7.5, -12.0, 4.0];
    pub const BUTTON: [f64; 3] = [7.5, -13.2, 4.0];
    pub const EAR: [f64; 3] = [-7.4, -1.2, -0.6];

    /// Where each stimulus comes from.
    pub fn source(sense: Sense) -> [f64; 3] {
        match sense {
            Sense::Light => [-3.2, -2.8, 15.0],
            Sense::Sound => [-11.0, -1.2, -0.6],
            Sense::Touch => [8.6, -11.4, 5.4],
            Sense::Pain => [7.0, -11.2, 2.6],
        }
    }

    /// The route a sensory signal takes into the brain: a polyline from the sense
    /// organ to the area it enters.
    pub fn route(sense: Sense, to: [f64; 3]) -> Vec<[f64; 3]> {
        let cord_low = [0.0, -11.0, -3.4];
        match sense {
            Sense::Light => vec![[-3.2, -2.8, 9.6], to],
            Sense::Sound => vec![EAR, [-1.8, -2.4, -1.4], to],
            Sense::Touch | Sense::Pain => vec![source(sense), cord_low, SPINE[0], to],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Sense {
    #[default]
    Light,
    Sound,
    Touch,
    Pain,
}

impl Sense {
    pub const ALL: [Self; 4] = [Self::Light, Self::Sound, Self::Touch, Self::Pain];

    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Sound => "Sound",
            Self::Touch => "Touch",
            Self::Pain => "Pinprick",
        }
    }

    pub fn organ(self) -> &'static str {
        match self {
            Self::Light => "a flash in front of the eyes",
            Self::Sound => "a click at the left ear",
            Self::Touch => "a tap on the right fingertip",
            Self::Pain => "a pinprick on the right hand",
        }
    }

    /// Where the signal enters the brain, how long it takes to get there, and how
    /// strongly. Pain has two: the fast Aδ "first pain" and the slow C-fibre
    /// "second pain".
    pub fn routes(self) -> &'static [(Area, f64, f64, f64)] {
        // (area, delay ms, gain, duration factor)
        match self {
            // Phototransduction and the retinal circuit.
            Self::Light => &[(Area::Retina, 30.0, 1.6, 1.0)],
            // Cochlea and auditory nerve.
            Self::Sound => &[(Area::AuditoryBrainstem, 2.0, 1.0, 1.0)],
            // 0.8 m of Aβ fibre at 55 m/s, plus the receptor.
            Self::Touch => &[(Area::Cuneate, 15.0, 1.0, 1.0)],
            // Aδ: 0.8 m at 15 m/s plus the spinal relay. C: 0.8 m at 1 m/s.
            Self::Pain => &[(Area::Vpl, 58.0, 0.8, 1.0), (Area::Insula, 810.0, 0.9, 3.0)],
        }
    }
}

/// When a stimulus happens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pattern {
    #[default]
    Off,
    /// Over and over, every `every_s`.
    Repeat,
    /// On all the time (the senses adapt: the response fades to a lower level).
    Steady,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stimulus {
    pub pattern: Pattern,
    /// 1 = clearly noticeable; 0.3 = barely.
    pub strength: f64,
    pub every_s: f64,
    pub duration_ms: f64,
}

impl Default for Stimulus {
    fn default() -> Self {
        Self {
            pattern: Pattern::Off,
            strength: 1.0,
            every_s: 1.0,
            duration_ms: 50.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BrainState {
    #[default]
    Awake,
    /// Awake and relaxed with the eyes shut: alpha waves, and little light gets in.
    EyesClosed,
    /// Deep (slow-wave, N3) sleep.
    Asleep,
}

impl BrainState {
    pub const ALL: [Self; 3] = [Self::Awake, Self::EyesClosed, Self::Asleep];
    pub fn label(self) -> &'static str {
        match self {
            Self::Awake => "Awake, eyes open",
            Self::EyesClosed => "Awake, eyes closed",
            Self::Asleep => "Deep sleep",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BrainEnv {
    pub state: BrainState,
    /// The person is trying to press a button whenever they notice anything.
    pub respond: bool,
    pub light: Stimulus,
    pub sound: Stimulus,
    pub touch: Stimulus,
    pub pain: Stimulus,
    pub cells_per_area: usize,
    /// Random background input (standard deviation).
    pub noise: f64,
    /// Brain seconds per second of watching.
    pub time_scale: f64,
    pub seed: u64,
}

impl Default for BrainEnv {
    fn default() -> Self {
        Self {
            state: BrainState::Awake,
            respond: true,
            light: Stimulus {
                pattern: Pattern::Repeat,
                ..Stimulus::default()
            },
            sound: Stimulus::default(),
            touch: Stimulus::default(),
            pain: Stimulus::default(),
            cells_per_area: 40,
            noise: 2.5,
            time_scale: 0.25,
            seed: 1,
        }
    }
}

impl BrainEnv {
    pub fn stimulus(&self, sense: Sense) -> &Stimulus {
        match sense {
            Sense::Light => &self.light,
            Sense::Sound => &self.sound,
            Sense::Touch => &self.touch,
            Sense::Pain => &self.pain,
        }
    }
    pub fn stimulus_mut(&mut self, sense: Sense) -> &mut Stimulus {
        match sense {
            Sense::Light => &mut self.light,
            Sense::Sound => &mut self.sound,
            Sense::Touch => &mut self.touch,
            Sense::Pain => &mut self.pain,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Cell {
    pub area: Area,
    pub inhibitory: bool,
    /// Inside its area, cm.
    pub position_cm: [f64; 3],
    pub v: f64,
    u: f64,
    params: [f64; 4],
    excitatory_in: f64,
    inhibitory_in: f64,
    background: f64,
    /// Cells it reaches in its own area.
    local: Vec<u32>,
    pub last_spike_s: f64,
}

/// A sensory signal on its way into the brain (drawn along its nerve).
#[derive(Clone, Copy, Debug)]
pub struct Signal {
    pub sense: Sense,
    pub to: Area,
    pub start_s: f64,
    pub arrive_s: f64,
    pub end_s: f64,
    gain: f64,
    pub slow: bool,
}

/// Recent activity of one area.
#[derive(Clone, Copy, Debug, Default)]
pub struct AreaActivity {
    /// Spikes per cell per second, smoothed over about 20 ms.
    pub rate_hz: f64,
    /// Over about 3 ms, to catch the first response.
    fast_hz: f64,
    /// Over about a second: the resting level.
    pub baseline_hz: f64,
    /// When it responded to the latest stimulus, ms after it.
    pub latency_ms: Option<f64>,
    /// Input from a stimulus arriving right now.
    pub stimulated: Option<Sense>,
    spikes_this_step: u32,
}

#[derive(Clone, Debug)]
pub struct Brain {
    pub cells: Vec<Cell>,
    /// First cell of each area, in `Area::ALL` order, and one past the last.
    starts: Vec<usize>,
    pub activity: Vec<AreaActivity>,
    /// Spikes per second along each pathway, smoothed.
    pub traffic: Vec<f64>,
    pub signals: Vec<Signal>,
    pub elapsed_s: f64,
    /// The latest stimulus and when it happened.
    pub last_stimulus: Option<(Sense, f64)>,
    next_onset: [f64; 4],
    steady_since: [Option<f64>; 4],
    /// Spikes arriving: indexed by step, (target cell, current).
    wheel: Vec<Vec<(u32, f64)>>,
    pending_press_s: Option<f64>,
    pub last_press_s: Option<f64>,
    /// Reaction times of recent presses, ms (a press with no stimulus before it is
    /// a false start and is not listed).
    pub reactions_ms: VecDeque<f64>,
    pub false_starts: u32,
    pub presses: u32,
    /// EEG over the left hemisphere: summed synaptic current of cortical cells,
    /// one sample per millisecond.
    pub eeg: VecDeque<f64>,
    eeg_sum: f64,
    eeg_count: u32,
    pub spikes: u64,
    step: u64,
    /// The decision accumulator, and the bound it commits at.
    pub evidence: f64,
    pub bound: f64,
    command_until_s: f64,
    env: BrainEnv,
    rng: Rng,
}

fn inside(rng: &mut Rng, centre: [f64; 3], half: [f64; 3]) -> [f64; 3] {
    loop {
        let p = [
            rng.range(-1.0, 1.0),
            rng.range(-1.0, 1.0),
            rng.range(-1.0, 1.0),
        ];
        if p.iter().map(|x| x * x).sum::<f64>() <= 1.0 {
            return [
                centre[0] + p[0] * half[0],
                centre[1] + p[1] * half[1],
                centre[2] + p[2] * half[2],
            ];
        }
    }
}

impl Brain {
    pub fn new(env: &BrainEnv) -> Self {
        let mut rng = Rng::new(env.seed);
        let per = env.cells_per_area.clamp(5, MAX_CELLS_PER_AREA);
        let inhibitory = (per as f64 * 0.2).round() as usize;
        let mut cells = Vec::with_capacity(per * Area::ALL.len());
        let mut starts = Vec::new();
        for area in Area::ALL {
            starts.push(cells.len());
            let info = area.info();
            for i in 0..per {
                let inhibitory = i >= per - inhibitory;
                let kind = if inhibitory {
                    CellType::FastSpiking
                } else {
                    area.excitatory_type()
                };
                let params = kind.izhikevich().unwrap_or([0.02, 0.2, -65.0, 8.0]);
                let v = -65.0 + rng.range(-3.0, 3.0);
                cells.push(Cell {
                    area,
                    inhibitory,
                    position_cm: inside(&mut rng, info.centre_cm, info.half_cm),
                    v,
                    u: params[1] * v,
                    params,
                    excitatory_in: 0.0,
                    inhibitory_in: 0.0,
                    background: 0.0,
                    local: Vec::new(),
                    last_spike_s: f64::NEG_INFINITY,
                });
            }
        }
        starts.push(cells.len());
        for a in 0..Area::ALL.len() {
            let (lo, hi) = (starts[a], starts[a + 1]);
            for (i, cell) in cells.iter_mut().enumerate().take(hi).skip(lo) {
                let mut local = Vec::with_capacity(LOCAL_FAN);
                while local.len() < LOCAL_FAN.min(hi - lo - 1) {
                    let j = lo + (rng.unit() * (hi - lo) as f64) as usize % (hi - lo);
                    if j != i && !local.contains(&(j as u32)) {
                        local.push(j as u32);
                    }
                }
                cell.local = local;
            }
        }
        let mut brain = Self {
            cells,
            starts,
            activity: vec![AreaActivity::default(); Area::ALL.len()],
            traffic: vec![0.0; PATHWAYS.len()],
            signals: Vec::new(),
            elapsed_s: -WARM_UP_S,
            last_stimulus: None,
            // The first repeated stimulus comes after the network settles.
            next_onset: [0.3, 0.45, 0.6, 0.75],
            steady_since: [None; 4],
            wheel: vec![Vec::new(); WHEEL],
            pending_press_s: None,
            last_press_s: None,
            reactions_ms: VecDeque::new(),
            false_starts: 0,
            presses: 0,
            eeg: VecDeque::new(),
            eeg_sum: 0.0,
            eeg_count: 0,
            spikes: 0,
            step: 0,
            evidence: 0.0,
            bound: BOUND,
            command_until_s: f64::NEG_INFINITY,
            env: env.clone(),
            rng,
        };
        while brain.elapsed_s < -STEP_S / 2.0 {
            brain.step();
        }
        brain.elapsed_s = 0.0;
        brain.eeg.clear();
        brain.spikes = 0;
        brain
    }

    pub fn env(&self) -> &BrainEnv {
        &self.env
    }

    /// Stimuli, state and the task change the running brain; anything else builds a
    /// new one.
    pub fn apply(&mut self, env: &BrainEnv) {
        let same = env.cells_per_area == self.env.cells_per_area && env.seed == self.env.seed;
        if same {
            for (i, sense) in Sense::ALL.into_iter().enumerate() {
                let (old, new) = (self.env.stimulus(sense), env.stimulus(sense));
                if new.pattern != old.pattern || new.every_s != old.every_s {
                    self.next_onset[i] = self.elapsed_s + 0.1;
                    self.steady_since[i] = None;
                }
            }
            self.env = env.clone();
        } else {
            *self = Self::new(env);
        }
    }

    pub fn time_scale(&self) -> f64 {
        self.env.time_scale
    }

    pub fn area_cells(&self, area: Area) -> std::ops::Range<usize> {
        let a = area.index();
        self.starts[a]..self.starts[a + 1]
    }

    pub fn activity(&self, area: Area) -> &AreaActivity {
        &self.activity[area.index()]
    }

    /// Present a stimulus now (the "Flash now" buttons).
    pub fn trigger(&mut self, sense: Sense) {
        let s = *self.env.stimulus(sense);
        let strength = if s.strength > 0.0 { s.strength } else { 1.0 };
        self.start(sense, strength, s.duration_ms.max(1.0) * 1e-3);
    }

    fn start(&mut self, sense: Sense, strength: f64, duration_s: f64) {
        let now = self.elapsed_s;
        // Eyelids let through only about a tenth of the light.
        let seen = if sense == Sense::Light && self.env.state == BrainState::EyesClosed {
            0.1
        } else {
            1.0
        };
        for &(to, delay_ms, gain, length) in sense.routes() {
            let arrive_s = now + delay_ms * 1e-3;
            self.signals.push(Signal {
                sense,
                to,
                start_s: now,
                arrive_s,
                end_s: arrive_s + duration_s * length,
                gain: gain * strength * seen,
                slow: delay_ms > 500.0,
            });
        }
        self.last_stimulus = Some((sense, now));
        for a in &mut self.activity {
            a.latency_ms = None;
        }
    }

    fn steady(&mut self, sense: Sense, strength: f64) {
        let i = sense as usize;
        if self.steady_since[i].is_none() {
            self.steady_since[i] = Some(self.elapsed_s);
            // One long signal, renewed while the stimulus stays on.
            self.start(sense, strength, 0.2);
        } else if let Some(sig) = self.signals.iter_mut().rev().find(|s| s.sense == sense) {
            sig.end_s = sig
                .end_s
                .max(self.elapsed_s + sense.routes()[0].1 * 1e-3 + 0.1);
        } else {
            self.start(sense, strength, 0.2);
        }
    }

    fn schedule_stimuli(&mut self) {
        for (i, sense) in Sense::ALL.into_iter().enumerate() {
            let s = *self.env.stimulus(sense);
            match s.pattern {
                Pattern::Off => self.steady_since[i] = None,
                Pattern::Repeat => {
                    self.steady_since[i] = None;
                    if self.elapsed_s >= self.next_onset[i] {
                        self.next_onset[i] = self.elapsed_s + s.every_s.max(0.05);
                        self.start(sense, s.strength, s.duration_ms.max(1.0) * 1e-3);
                    }
                }
                Pattern::Steady => self.steady(sense, s.strength),
            }
        }
    }

    /// Steady input to an area from the brain's state, and the task.
    fn tonic(&self, area: Area) -> f64 {
        let asleep = self.env.state == BrainState::Asleep;
        match area.info().tissue {
            // In deep sleep thalamic relay cells hyperpolarise and relay less.
            Tissue::Thalamus if asleep => -3.0,
            // Beyond the primary areas, responses fade in sleep (Nir et al. 2015).
            _ if asleep && area.higher_order() => -4.0,
            _ if area == Area::Premotor => {
                if asleep {
                    -4.0
                } else if self.env.respond {
                    0.0
                } else {
                    -3.0
                }
            }
            _ => 0.0,
        }
    }

    /// Rhythmic drive from the pacemaker circuits (see the module notes).
    fn rhythm(&self, area: Area, t: f64) -> f64 {
        let info = area.info();
        let posterior = matches!(
            area,
            Area::Lgn | Area::V1 | Area::VisualAssociation | Area::Parietal
        );
        match self.env.state {
            BrainState::Asleep => {
                if info.tissue == Tissue::Cortex {
                    // Slow oscillation, about 0.8 Hz: down states silence the cortex.
                    let phase = (t * 0.8).fract();
                    if phase < 0.4 { -12.0 } else { 1.0 }
                } else {
                    0.0
                }
            }
            state => {
                let alpha = if state == BrainState::EyesClosed {
                    5.0
                } else {
                    0.3
                };
                let mut drive = 0.0;
                if posterior {
                    drive += alpha * (TAU * 10.0 * t).sin();
                }
                if area == Area::Hippocampus {
                    drive += 3.0 * (TAU * 7.0 * t).sin();
                }
                drive
            }
        }
    }

    /// Input from sensory signals arriving at an area now.
    fn sensory(&self, area: Area, t: f64) -> (f64, Option<Sense>) {
        let mut total = 0.0;
        let mut sense = None;
        for s in &self.signals {
            if s.to != area || t < s.arrive_s || t > s.end_s {
                continue;
            }
            // Receptors respond most at the start, then adapt to a lower level.
            let since_ms = (t - s.arrive_s) * 1e3;
            total += 12.0 * s.gain * (0.35 + 0.65 * (-since_ms / 40.0).exp());
            sense = Some(s.sense);
        }
        (total, sense)
    }

    pub fn step(&mut self) {
        self.schedule_stimuli();
        let t = self.elapsed_s;
        let dt = STEP_MS;
        let new_noise = self.step.is_multiple_of((1.0 / dt).round() as u64);
        let slot = (self.step as usize) % WHEEL;
        for (target, current) in std::mem::take(&mut self.wheel[slot]) {
            let c = &mut self.cells[target as usize];
            if current >= 0.0 {
                c.excitatory_in += current;
            } else {
                c.inhibitory_in -= current;
            }
        }
        let decay_e = (-dt / EXCITATORY_TAU_MS).exp();
        let decay_i = (-dt / INHIBITORY_TAU_MS).exp();
        let mut fired = Vec::new();
        let mut eeg = 0.0;
        let mut eeg_cells = 0u32;
        for (a, area) in Area::ALL.into_iter().enumerate() {
            let tonic = self.tonic(area);
            let rhythm = self.rhythm(area, t);
            let (mut stim, sense) = self.sensory(area, t);
            if area == Area::M1 && t < self.command_until_s {
                stim += COMMAND_CURRENT;
            }
            self.activity[a].stimulated = sense;
            let cortex = area.info().tissue == Tissue::Cortex;
            // Thalamic relay cells are more excitable, so they get less noise.
            let noise_scale = if area.info().tissue == Tissue::Thalamus {
                0.6
            } else {
                1.0
            };
            for i in self.starts[a]..self.starts[a + 1] {
                if new_noise {
                    let scale = if self.cells[i].inhibitory {
                        0.4
                    } else {
                        noise_scale
                    };
                    self.cells[i].background = self.env.noise * scale * self.rng.normal();
                }
                let c = &mut self.cells[i];
                // Inhibitory cells get feed-forward sensory input too, more weakly.
                let stim_here = if c.inhibitory { 0.5 * stim } else { stim };
                let synaptic = c.excitatory_in - c.inhibitory_in;
                let input = tonic + rhythm + stim_here + c.background + synaptic;
                if cortex && !c.inhibitory {
                    eeg += synaptic + rhythm;
                    eeg_cells += 1;
                }
                c.excitatory_in *= decay_e;
                c.inhibitory_in *= decay_i;
                let [pa, pb, reset, bump] = c.params;
                c.v += dt * (0.04 * c.v * c.v + 5.0 * c.v + 140.0 - c.u + input);
                c.u += dt * pa * (pb * c.v - c.u);
                if c.v >= 30.0 {
                    c.v = reset;
                    c.u += bump;
                    c.last_spike_s = t;
                    fired.push(i);
                }
            }
        }
        // Deliver new spikes: locally and along the pathways. In deep sleep the
        // cortex stops passing signals on to other cortical areas (Massimini et al.
        // 2005: a pulse to the cortex stays local instead of spreading).
        let asleep = self.env.state == BrainState::Asleep;
        let gain: Vec<f64> = PATHWAYS
            .iter()
            .map(|p| {
                let cortical = |a: Area| a.info().tissue == Tissue::Cortex;
                if asleep && cortical(p.from) && cortical(p.to) {
                    SLEEP_GAIN
                } else {
                    1.0
                }
            })
            .collect();
        for i in fired {
            self.spikes += 1;
            let (area, inhibitory) = (self.cells[i].area, self.cells[i].inhibitory);
            self.activity[area.index()].spikes_this_step += 1;
            let local_slot = (self.step as usize + 10) % WHEEL; // 1 ms synaptic delay
            let current = if inhibitory { -3.0 } else { 1.0 };
            // Thalamic relay cells don't excite each other: the thalamus's only
            // local connections are inhibitory (from the reticular nucleus).
            let relay = !inhibitory && area.info().tissue == Tissue::Thalamus;
            for k in 0..self.cells[i].local.len() {
                if relay {
                    break;
                }
                let j = self.cells[i].local[k];
                self.wheel[local_slot].push((j, current));
            }
            if inhibitory {
                continue;
            }
            for (p, path) in PATHWAYS.iter().enumerate() {
                if path.from != area {
                    continue;
                }
                self.traffic[p] += 1.0;
                let delay = (path.delay_ms / dt).round() as usize;
                let at = (self.step as usize + delay.clamp(1, WHEEL - 1)) % WHEEL;
                let range = self.area_cells(path.to);
                for _ in 0..FAN {
                    let j =
                        range.start + (self.rng.unit() * range.len() as f64) as usize % range.len();
                    self.wheel[at].push((j as u32, path.weight * gain[p]));
                }
            }
        }
        self.update_activity(t);
        if eeg_cells > 0 {
            self.eeg_sum += eeg / eeg_cells as f64;
        }
        self.eeg_count += 1;
        if self.eeg_count as f64 * STEP_S >= EEG_SAMPLE_S - 1e-12 {
            self.eeg.push_back(self.eeg_sum / self.eeg_count as f64);
            if self.eeg.len() > EEG_KEEP {
                self.eeg.pop_front();
            }
            self.eeg_sum = 0.0;
            self.eeg_count = 0;
        }
        self.signals.retain(|s| s.end_s > t);
        self.step += 1;
        self.elapsed_s += STEP_S;
    }

    fn update_activity(&mut self, t: f64) {
        let per = (self.starts[1] - self.starts[0]).max(1) as f64;
        let k = |tau_ms: f64| 1.0 - (-STEP_MS / tau_ms).exp();
        let (k20, k5) = (k(20.0), k(5.0));
        // The resting level learns quickly while warming up, then slowly, and only
        // well away from any stimulus.
        let k_rest = if t < 0.0 { k(100.0) } else { k(1000.0) };
        let since = self.last_stimulus.map(|(_, at)| (t - at) * 1e3);
        let resting = since.is_none_or(|ms| ms > 1200.0);
        for a in &mut self.activity {
            let instant = a.spikes_this_step as f64 / per / STEP_S;
            a.spikes_this_step = 0;
            a.rate_hz += k20 * (instant - a.rate_hz);
            a.fast_hz += k5 * (instant - a.fast_hz);
            if resting && a.stimulated.is_none() {
                a.baseline_hz += k_rest * (instant - a.baseline_hz);
            }
            if let Some(ms) = since
                && a.latency_ms.is_none()
                && ms < RESPONSE_WINDOW_S * 1e3
                && a.fast_hz > 3.0 * a.baseline_hz + 50.0
            {
                a.latency_ms = Some(ms);
            }
        }
        for x in &mut self.traffic {
            *x *= 1.0 - k20;
        }
        // The button.
        let m1 = self.activity[Area::M1.index()].rate_hz;
        let ready = t >= 0.0 && self.last_press_s.is_none_or(|p| t - p > PRESS_GAP_S);
        // The decision: only while trying to respond, and awake.
        let pm = &self.activity[Area::Premotor.index()];
        let trying = self.env.respond && self.env.state != BrainState::Asleep && t >= 0.0;
        let drive = if trying {
            (pm.rate_hz - pm.baseline_hz - DRIVE_HZ).max(0.0)
        } else {
            0.0
        };
        self.evidence += STEP_S * (drive - self.evidence / EVIDENCE_TAU_S);
        if self.evidence >= self.bound && ready && self.pending_press_s.is_none() {
            self.evidence = 0.0;
            self.command_until_s = t + COMMAND_S;
        }
        if self.pending_press_s.is_none() && ready && m1 > PRESS_HZ {
            self.pending_press_s = Some(t + PRESS_DELAY_S);
        }
        if let Some(at) = self.pending_press_s
            && t >= at
        {
            self.pending_press_s = None;
            self.last_press_s = Some(t);
            self.presses += 1;
            match self.last_stimulus {
                Some((_, onset)) if t - onset < RESPONSE_WINDOW_S => {
                    self.reactions_ms.push_back((t - onset) * 1e3);
                    if self.reactions_ms.len() > 20 {
                        self.reactions_ms.pop_front();
                    }
                }
                _ => self.false_starts += 1,
            }
        }
    }

    /// Spikes per second carried by a pathway (smoothed), per cell of its source.
    pub fn pathway_rate(&self, p: usize) -> f64 {
        let per = (self.starts[1] - self.starts[0]).max(1) as f64;
        self.traffic[p] * (1.0 - (-STEP_MS / 20.0).exp()) / STEP_S / per
    }

    pub fn mean_reaction_ms(&self) -> Option<f64> {
        (!self.reactions_ms.is_empty())
            .then(|| self.reactions_ms.iter().sum::<f64>() / self.reactions_ms.len() as f64)
    }

    /// Strength of the EEG at each frequency over the last `seconds`: (Hz, power).
    pub fn eeg_spectrum(&self, seconds: f64) -> Vec<(f64, f64)> {
        let n = ((seconds / EEG_SAMPLE_S) as usize).min(self.eeg.len());
        if n < 200 {
            return Vec::new();
        }
        let samples: Vec<f64> = self.eeg.iter().skip(self.eeg.len() - n).copied().collect();
        let mean = samples.iter().sum::<f64>() / n as f64;
        let mut out = Vec::new();
        let mut f = 0.5;
        while f <= 40.0 {
            let (mut re, mut im) = (0.0, 0.0);
            for (i, x) in samples.iter().enumerate() {
                let window = 0.5 - 0.5 * (TAU * i as f64 / (n - 1) as f64).cos();
                let phase = TAU * f * i as f64 * EEG_SAMPLE_S;
                re += (x - mean) * window * phase.cos();
                im += (x - mean) * window * phase.sin();
            }
            out.push((f, (re * re + im * im) / (n * n) as f64));
            f += 0.5;
        }
        out
    }

    /// The strongest EEG frequency, Hz.
    pub fn eeg_peak_hz(&self, seconds: f64) -> Option<f64> {
        self.eeg_spectrum(seconds)
            .into_iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(f, _)| f)
    }

    /// EEG power in a band (e.g. alpha, 8–13 Hz).
    pub fn eeg_power(&self, seconds: f64, lo: f64, hi: f64) -> f64 {
        self.eeg_spectrum(seconds)
            .iter()
            .filter(|x| x.0 >= lo && x.0 <= hi)
            .map(|x| x.1)
            .sum()
    }

    /// Share of EEG power in a band.
    pub fn eeg_band(&self, seconds: f64, lo: f64, hi: f64) -> f64 {
        let s = self.eeg_spectrum(seconds);
        let total: f64 = s.iter().map(|x| x.1).sum();
        let band: f64 = s
            .iter()
            .filter(|x| x.0 >= lo && x.0 <= hi)
            .map(|x| x.1)
            .sum();
        if total > 0.0 { band / total } else { 0.0 }
    }

    /// Where the press button is lit, for drawing.
    pub fn pressed_recently(&self) -> bool {
        self.last_press_s.is_some_and(|p| self.elapsed_s - p < 0.15)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(brain: &mut Brain, seconds: f64) {
        for _ in 0..(seconds / STEP_S).round() as usize {
            brain.step();
        }
    }

    /// Present one stimulus to a settled brain; latencies of every area, ms.
    fn latencies(env: BrainEnv, sense: Sense) -> Vec<(Area, Option<f64>)> {
        let mut b = Brain::new(&env);
        run(&mut b, 0.5);
        b.trigger(sense);
        run(&mut b, 0.9);
        Area::ALL
            .into_iter()
            .map(|a| (a, b.activity(a).latency_ms))
            .collect()
    }

    fn quiet() -> BrainEnv {
        BrainEnv {
            light: Stimulus::default(),
            ..BrainEnv::default()
        }
    }

    fn latency(l: &[(Area, Option<f64>)], area: Area) -> f64 {
        l.iter()
            .find(|x| x.0 == area)
            .and_then(|x| x.1)
            .unwrap_or_else(|| panic!("{area:?} never responded: {l:?}"))
    }

    #[test]
    #[ignore]
    fn trace() {
        // Rate of every area, every 10 ms, after one stimulus.
        let sense = match std::env::var("SENSE").as_deref() {
            Ok("sound") => Sense::Sound,
            Ok("touch") => Sense::Touch,
            Ok("pain") => Sense::Pain,
            _ => Sense::Light,
        };
        let mut b = Brain::new(&quiet());
        let mut rest = [0.0; 16];
        for _ in 0..5000 {
            b.step();
            for (i, a) in b.activity.iter().enumerate() {
                rest[i] += a.rate_hz / 5000.0;
            }
        }
        let names: Vec<String> = Area::ALL
            .iter()
            .map(|a| format!("{:>6.6}", a.info().short))
            .collect();
        println!("  ms {}", names.join(""));
        let r: Vec<String> = rest.iter().map(|x| format!("{x:>6.1}")).collect();
        println!("rest {}", r.join(""));
        b.trigger(sense);
        for k in 0..40 {
            for _ in 0..100 {
                b.step();
            }
            let r: Vec<String> = b
                .activity
                .iter()
                .map(|a| format!("{:>6.0}", a.rate_hz))
                .collect();
            println!("{:>4} {}", (k + 1) * 10, r.join(""));
        }
        println!("presses {} rt {:?}", b.presses, b.reactions_ms);
    }

    #[test]
    #[ignore]
    fn report() {
        for sense in Sense::ALL {
            let mut seen = Vec::new();
            for seed in 1..=5 {
                let env = BrainEnv { seed, ..quiet() };
                let mut b = Brain::new(&env);
                run(&mut b, 0.5);
                let resting: Vec<String> = Area::ALL
                    .iter()
                    .map(|a| format!("{}={:.1}", a.info().short, b.activity(*a).baseline_hz))
                    .collect();
                if seed == 1 {
                    println!("resting {}", resting.join(" "));
                }
                b.trigger(sense);
                run(&mut b, 1.0);
                let lat: Vec<String> = Area::ALL
                    .iter()
                    .filter_map(|a| {
                        Some(format!(
                            "{}={:.0}",
                            a.info().short,
                            b.activity(*a).latency_ms?
                        ))
                    })
                    .collect();
                seen.push(format!(
                    "  rt={:?} presses={} false={} | {}",
                    b.reactions_ms,
                    b.presses,
                    b.false_starts,
                    lat.join(" ")
                ));
            }
            println!("{sense:?}\n{}", seen.join("\n"));
        }
        for state in BrainState::ALL {
            let mut b = Brain::new(&BrainEnv { state, ..quiet() });
            run(&mut b, 3.0);
            println!(
                "{state:?}: peak {:?} Hz, alpha share {:.2}, delta share {:.2}",
                b.eeg_peak_hz(2.0),
                b.eeg_band(2.0, 8.0, 13.0),
                b.eeg_band(2.0, 0.5, 4.0)
            );
        }
    }

    #[test]
    fn senses_reach_the_cortex_at_their_measured_times() {
        let light = latencies(quiet(), Sense::Light);
        let sound = latencies(quiet(), Sense::Sound);
        let touch = latencies(quiet(), Sense::Touch);
        // Human and monkey V1: about 40–60 ms; A1: about 10–20 ms; S1 (N20): about 20 ms.
        let v1 = latency(&light, Area::V1);
        let a1 = latency(&sound, Area::A1);
        let s1 = latency(&touch, Area::S1);
        assert!((35.0..80.0).contains(&v1), "V1 {v1}");
        assert!((8.0..30.0).contains(&a1), "A1 {a1}");
        assert!((16.0..32.0).contains(&s1), "S1 {s1}");
        // Signals climb the hierarchy in order.
        assert!(latency(&light, Area::Retina) < latency(&light, Area::Lgn));
        assert!(latency(&light, Area::Lgn) < v1);
        assert!(latency(&touch, Area::Vpl) < s1);
    }

    #[test]
    fn hearing_is_answered_faster_than_sight() {
        // Simple reaction times: about 140–160 ms to a sound, 180–220 ms to a light.
        let mean = |sense| {
            let mut all = Vec::new();
            for seed in 1..=4 {
                let mut b = Brain::new(&BrainEnv { seed, ..quiet() });
                run(&mut b, 0.5);
                b.trigger(sense);
                run(&mut b, 0.6);
                all.extend(b.reactions_ms.iter().copied());
            }
            assert!(
                all.len() >= 3,
                "{sense:?} answered only {} times",
                all.len()
            );
            all.iter().sum::<f64>() / all.len() as f64
        };
        let (light, sound) = (mean(Sense::Light), mean(Sense::Sound));
        assert!((150.0..300.0).contains(&light), "light {light}");
        assert!((110.0..240.0).contains(&sound), "sound {sound}");
        assert!(sound + 15.0 < light, "sound {sound}, light {light}");
    }

    #[test]
    fn fainter_stimuli_are_answered_more_slowly() {
        // Piéron's law: reaction time falls as a stimulus gets stronger.
        let mean = |strength| {
            let mut all = Vec::new();
            for seed in 1..=4 {
                let mut env = BrainEnv { seed, ..quiet() };
                env.sound.strength = strength;
                let mut b = Brain::new(&env);
                run(&mut b, 0.3);
                b.trigger(Sense::Sound);
                run(&mut b, 0.6);
                all.extend(b.reactions_ms.iter().copied());
            }
            assert!(all.len() >= 3, "strength {strength}: {all:?}");
            all.iter().sum::<f64>() / all.len() as f64
        };
        let (loud, soft) = (mean(1.5), mean(0.8));
        assert!(soft > loud + 5.0, "soft {soft}, loud {loud}");
    }

    #[test]
    fn no_presses_without_a_stimulus_or_when_not_trying() {
        let mut b = Brain::new(&quiet());
        run(&mut b, 2.0);
        assert_eq!(b.presses, 0);
        let mut b = Brain::new(&BrainEnv {
            respond: false,
            ..quiet()
        });
        run(&mut b, 0.5);
        b.trigger(Sense::Sound);
        run(&mut b, 0.6);
        assert_eq!(b.presses, 0);
        assert!(b.activity(Area::A1).latency_ms.is_some(), "still heard");
    }

    #[test]
    fn a_pinprick_hurts_twice() {
        // Sharp "first pain" on Aδ fibres, then burning "second pain" on C fibres
        // about a second later.
        let l = latencies(quiet(), Sense::Pain);
        let first = latency(&l, Area::S1);
        assert!((55.0..120.0).contains(&first), "first pain {first}");
        let mut b = Brain::new(&quiet());
        run(&mut b, 0.3);
        let rest = b.activity(Area::Insula).baseline_hz;
        b.trigger(Sense::Pain);
        let mut peaks = [0.0f64; 3];
        for k in 0..12_000 {
            b.step();
            let window = match k {
                0..3000 => 0,
                3000..7500 => 1,
                _ => 2,
            };
            peaks[window] = peaks[window].max(b.activity(Area::Insula).rate_hz);
        }
        // Responds early, falls quiet, then responds again after 0.75 s.
        assert!(peaks[0] > rest + 20.0, "{peaks:?}");
        assert!(peaks[1] < 0.5 * peaks[2], "{peaks:?}");
        assert!(peaks[2] > rest + 20.0, "{peaks:?}");
    }

    #[test]
    fn closing_the_eyes_brings_alpha_waves() {
        let alpha = |state| {
            let mut b = Brain::new(&BrainEnv { state, ..quiet() });
            run(&mut b, 2.5);
            (b.eeg_power(2.0, 8.0, 13.0), b.eeg_peak_hz(2.0).unwrap())
        };
        // Berger (1929): alpha waves grow when the eyes close and fade when they open.
        let (open, _) = alpha(BrainState::Awake);
        let (closed, peak) = alpha(BrainState::EyesClosed);
        assert!((8.0..=13.0).contains(&peak), "peak {peak}");
        assert!(closed > 4.0 * open, "closed {closed}, open {open}");
    }

    #[test]
    fn deep_sleep_brings_slow_waves_and_fades_responses_beyond_the_primary_cortex() {
        let mut b = Brain::new(&BrainEnv {
            state: BrainState::Asleep,
            ..quiet()
        });
        run(&mut b, 3.0);
        assert!(b.eeg_peak_hz(2.0).unwrap() < 2.0);
        // In sleep the auditory cortex still answers a sound, much as when awake,
        // but the areas beyond it barely do, and nobody presses (Nir et al. 2015).
        // Evoked activity: a copy of the same brain without the sound is subtracted.
        let evoked = |mut b: Brain, settle: f64| {
            run(&mut b, settle);
            let mut quiet = b.clone();
            b.trigger(Sense::Sound);
            let (mut a1, mut parietal) = (0.0, 0.0);
            for _ in 0..1000 {
                b.step();
                quiet.step();
                a1 += b.activity(Area::A1).rate_hz - quiet.activity(Area::A1).rate_hz;
                parietal +=
                    b.activity(Area::Parietal).rate_hz - quiet.activity(Area::Parietal).rate_hz;
            }
            run(&mut b, 0.3);
            (a1 / 1000.0, parietal / 1000.0, b.presses)
        };
        let mut sleep = (0.0, 0.0, 0);
        let mut awake = (0.0, 0.0, 0);
        for seed in 1..=3 {
            // Mid-way through an "up" state of the slow oscillation.
            let s = evoked(
                Brain::new(&BrainEnv {
                    seed,
                    state: BrainState::Asleep,
                    ..quiet()
                }),
                3.375,
            );
            let w = evoked(Brain::new(&BrainEnv { seed, ..quiet() }), 0.5);
            sleep = (sleep.0 + s.0, sleep.1 + s.1, sleep.2 + s.2);
            awake = (awake.0 + w.0, awake.1 + w.1, awake.2 + w.2);
        }
        assert!(sleep.0 > 0.5 * awake.0, "A1 {sleep:?} vs {awake:?}");
        assert!(sleep.1 < 0.5 * awake.1, "parietal {sleep:?} vs {awake:?}");
        assert_eq!(sleep.2, 0);
        assert!(awake.2 > 0);
    }

    #[test]
    fn steady_and_repeated_stimuli_keep_coming() {
        let mut b = Brain::new(&BrainEnv::default());
        run(&mut b, 2.5);
        assert!(b.presses >= 2, "{}", b.presses);
        let mut env = quiet();
        env.touch.pattern = Pattern::Steady;
        let mut b = Brain::new(&env);
        run(&mut b, 1.0);
        assert!(b.activity(Area::Cuneate).stimulated == Some(Sense::Touch));
    }
}
