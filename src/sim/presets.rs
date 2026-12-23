//! Ready-made environments. Each one is about a single scale; `apply_preset`
//! leaves the others alone.

use super::chemistry::ReactionKind;
use super::environment::*;

fn prop(id: u32, kind: PropKind, position: [f64; 3], radius: f64) -> Prop {
    Prop {
        id,
        kind,
        position,
        radius,
        strength: 1.0,
    }
}

fn microbes(name: &str, microbes: MicrobeEnv) -> Environment {
    Environment {
        name: name.into(),
        scale: Scale::Microbes,
        microbes,
        dna: DnaEnv::default(),
        atoms: AtomEnv::default(),
        reactions: ChemEnv::default(),
        enzymes: EnzymeEnv::default(),
        neurons: NeuronEnv::default(),
        axon: AxonEnv::default(),
        brain: BrainEnv::default(),
    }
}

fn dna(name: &str, dna: DnaEnv) -> Environment {
    Environment {
        scale: Scale::Dna,
        dna,
        ..microbes(name, MicrobeEnv::default())
    }
}

fn neurons(name: &str, neurons: NeuronEnv) -> Environment {
    Environment {
        scale: Scale::Neurons,
        neurons,
        ..microbes(name, MicrobeEnv::default())
    }
}

fn enzymes(name: &str, enzymes: EnzymeEnv) -> Environment {
    Environment {
        scale: Scale::Enzymes,
        enzymes,
        ..microbes(name, MicrobeEnv::default())
    }
}

fn axon(name: &str, axon: AxonEnv) -> Environment {
    Environment {
        scale: Scale::Axon,
        axon,
        ..microbes(name, MicrobeEnv::default())
    }
}

fn brain(name: &str, brain: BrainEnv) -> Environment {
    Environment {
        scale: Scale::Brain,
        brain,
        ..microbes(name, MicrobeEnv::default())
    }
}

fn every(pattern: Pattern, every_s: f64) -> Stimulus {
    Stimulus {
        pattern,
        every_s,
        ..Stimulus::default()
    }
}

fn reactions(name: &str, reactions: ChemEnv) -> Environment {
    Environment {
        scale: Scale::Reactions,
        reactions,
        ..microbes(name, MicrobeEnv::default())
    }
}

fn atoms(name: &str, atoms: AtomEnv) -> Environment {
    Environment {
        scale: Scale::Atoms,
        atoms,
        ..microbes(name, MicrobeEnv::default())
    }
}

pub fn pond() -> Environment {
    microbes(
        "Pond drop",
        MicrobeEnv {
            population: 24,
            props: vec![
                prop(1, PropKind::Food, [25.0, 10.0, 0.0], 20.0),
                prop(2, PropKind::Obstacle, [-22.0, -18.0, 12.0], 13.0),
                prop(3, PropKind::Obstacle, [-5.0, 18.0, -26.0], 8.0),
            ],
            ..Default::default()
        },
    )
}

/// All presets, in menu order.
pub fn all() -> Vec<Environment> {
    let corner = |i: u32| {
        let side = |right: bool| if right { 7.0 } else { -7.0 };
        prop(
            i + 1,
            PropKind::PinnedAtom,
            [side(i & 1 == 1), side(i & 2 == 2), 0.0],
            1.5,
        )
    };
    vec![
        pond(),
        microbes(
            "Chemotaxis choice",
            MicrobeEnv {
                population: 40,
                half_size_um: [80.0, 25.0, 25.0],
                sensitivity: 8.0,
                props: vec![
                    prop(1, PropKind::Food, [50.0, 0.0, 0.0], 35.0),
                    prop(2, PropKind::Repellent, [-50.0, 0.0, 0.0], 35.0),
                ],
                ..Default::default()
            },
        ),
        microbes(
            "Colony growth (37 °C, time-lapse)",
            MicrobeEnv {
                population: 6,
                temperature_c: 37.0,
                glucose_mm: 2.0,
                fast_forward: 600.0,
                ..Default::default()
            },
        ),
        microbes(
            "Heat shock (55 °C)",
            MicrobeEnv {
                population: 48,
                temperature_c: 55.0,
                glucose_mm: 1.0,
                fast_forward: 600.0,
                ..Default::default()
            },
        ),
        microbes(
            "Thick mucus",
            MicrobeEnv {
                viscosity: 8.0,
                temperature_c: 37.0,
                ..Default::default()
            },
        ),
        microbes(
            "Flowing channel",
            MicrobeEnv {
                half_size_um: [100.0, 25.0, 25.0],
                boundary: Boundary::Wrap,
                flow_um_s: [30.0, 0.0, 0.0],
                population: 32,
                props: vec![
                    prop(1, PropKind::Obstacle, [-30.0, 0.0, 0.0], 14.0),
                    prop(2, PropKind::Obstacle, [40.0, 10.0, -5.0], 10.0),
                ],
                ..Default::default()
            },
        ),
        dna("DNA in a cell", DnaEnv::default()),
        dna(
            "DNA melting (PCR)",
            DnaEnv {
                temperature_c: 95.0,
                salt_mm: 50.0,
                ..Default::default()
            },
        ),
        dna(
            "Z-DNA",
            DnaEnv {
                sequence: "CG".repeat(10),
                form: DnaForm::Z,
                salt_mm: 2000.0,
                temperature_c: 25.0,
            },
        ),
        atoms("Argon cluster", AtomEnv::default()),
        atoms(
            "Xenon crystal",
            AtomEnv {
                species: Species::Xenon,
                count: 79,
                lattice: Lattice::Fcc,
                temperature_k: 40.0,
                thermostat: true,
                ..Default::default()
            },
        ),
        atoms(
            "Krypton gas box",
            AtomEnv {
                species: Species::Krypton,
                count: 64,
                spacing: 1.9,
                temperature_k: 400.0,
                boundary: Boundary::Walls,
                half_size_a: 18.0,
                ..Default::default()
            },
        ),
        atoms(
            "Neon with pinned atoms",
            AtomEnv {
                species: Species::Neon,
                count: 48,
                temperature_k: 12.0,
                thermostat: true,
                boundary: Boundary::Walls,
                props: (0..4).map(corner).collect(),
                ..Default::default()
            },
        ),
        reactions(
            "Hydrogen iodide (Bodenstein, 700 K)",
            ChemEnv::for_reaction(ReactionKind::HydrogenIodide),
        ),
        reactions(
            "Brown gas: N₂O₄ ⇌ 2 NO₂ (25 °C)",
            ChemEnv::for_reaction(ReactionKind::NitrogenDioxide),
        ),
        reactions(
            "Brown gas warmed (80 °C)",
            ChemEnv {
                temperature_k: 353.15,
                ..ChemEnv::for_reaction(ReactionKind::NitrogenDioxide)
            },
        ),
        reactions(
            "Smog: NO + O₃ → NO₂ + O₂",
            ChemEnv::for_reaction(ReactionKind::OzoneNitricOxide),
        ),
        enzymes(
            "Acetylcholinesterase (nerve synapse)",
            EnzymeEnv::for_enzyme(EnzymeKind::Acetylcholinesterase),
        ),
        enzymes(
            "Carbonic anhydrase (red blood cell)",
            EnzymeEnv::for_enzyme(EnzymeKind::CarbonicAnhydrase),
        ),
        enzymes(
            "Fumarase (citric acid cycle)",
            EnzymeEnv::for_enzyme(EnzymeKind::Fumarase),
        ),
        enzymes(
            "β-Lactamase destroying penicillin",
            EnzymeEnv::for_enzyme(EnzymeKind::BetaLactamase),
        ),
        enzymes(
            "Competitive inhibitor (teaching example)",
            EnzymeEnv {
                inhibitor_um: 20.0,
                ki_um: 10.0,
                ..EnzymeEnv::for_enzyme(EnzymeKind::Acetylcholinesterase)
            },
        ),
        enzymes(
            "Nearly saturated: substrate at 6 × K_M",
            EnzymeEnv {
                substrate_mm: 0.525,
                ..EnzymeEnv::for_enzyme(EnzymeKind::Acetylcholinesterase)
            },
        ),
        neurons("Cortex: pyramidal and basket cells", NeuronEnv::default()),
        neurons(
            "Cortex layer 5: bursting cells",
            NeuronEnv {
                excitatory: CellType::IntrinsicallyBursting,
                ..Default::default()
            },
        ),
        neurons(
            "Cortex layer 2/3: chattering (gamma rhythm)",
            NeuronEnv {
                excitatory: CellType::Chattering,
                ..Default::default()
            },
        ),
        neurons(
            "Thalamus: relay cells",
            NeuronEnv {
                excitatory: CellType::Thalamocortical,
                inhibitory: CellType::LowThreshold,
                ..Default::default()
            },
        ),
        neurons(
            "Brainstem: resonator cells",
            NeuronEnv {
                excitatory: CellType::Resonator,
                count: 60,
                ..Default::default()
            },
        ),
        neurons(
            "Squid giant axon (Hodgkin–Huxley)",
            NeuronEnv {
                excitatory: CellType::SquidAxon,
                count: 1,
                inhibitory_share: 0.0,
                connections: 0,
                noise: 0.0,
                current: 10.0,
                half_size_um: 20.0,
                ..Default::default()
            },
        ),
        axon("Squid giant axon (Hodgkin–Huxley 1952)", AxonEnv::squid()),
        axon(
            "Squid axon warmed to 25 °C",
            AxonEnv {
                temperature_c: 25.0,
                ..AxonEnv::squid()
            },
        ),
        axon(
            "Motor nerve fibre (myelinated, 10 µm)",
            AxonEnv::myelinated(10.0),
        ),
        axon("Thin myelinated fibre (4 µm)", AxonEnv::myelinated(4.0)),
        axon(
            "Cooled nerve (myelinated, 25 °C)",
            AxonEnv {
                temperature_c: 25.0,
                ..AxonEnv::myelinated(10.0)
            },
        ),
        axon(
            "Pain fibre (C fibre, unmyelinated, 1 µm)",
            AxonEnv::c_fibre(),
        ),
        brain(
            "Reaction time: press when the light flashes",
            BrainEnv::default(),
        ),
        brain(
            "Reaction time to a sound",
            BrainEnv {
                light: Stimulus::default(),
                sound: every(Pattern::Repeat, 1.0),
                ..BrainEnv::default()
            },
        ),
        brain(
            "A tap on the fingertip",
            BrainEnv {
                light: Stimulus::default(),
                touch: every(Pattern::Repeat, 1.0),
                ..BrainEnv::default()
            },
        ),
        brain(
            "Pinprick: first and second pain",
            BrainEnv {
                light: Stimulus::default(),
                pain: every(Pattern::Repeat, 2.0),
                respond: false,
                ..BrainEnv::default()
            },
        ),
        brain(
            "Watching without responding",
            BrainEnv {
                respond: false,
                ..BrainEnv::default()
            },
        ),
        brain(
            "Eyes closed: alpha waves",
            BrainEnv {
                state: BrainState::EyesClosed,
                light: Stimulus::default(),
                ..BrainEnv::default()
            },
        ),
        brain(
            "Deep sleep: slow waves",
            BrainEnv {
                state: BrainState::Asleep,
                light: Stimulus::default(),
                sound: every(Pattern::Repeat, 1.5),
                ..BrainEnv::default()
            },
        ),
        brain(
            "Busy senses: sight, sound and touch",
            BrainEnv {
                light: every(Pattern::Repeat, 1.3),
                sound: every(Pattern::Repeat, 1.7),
                touch: every(Pattern::Repeat, 2.3),
                ..BrainEnv::default()
            },
        ),
    ]
}

/// Copy a preset's own scale into `env`, keeping the other scales.
pub fn apply_preset(env: &mut Environment, preset: &Environment) {
    env.name.clone_from(&preset.name);
    env.scale = preset.scale;
    match preset.scale {
        Scale::Microbes => env.microbes = preset.microbes.clone(),
        Scale::Dna => env.dna = preset.dna.clone(),
        Scale::Atoms => env.atoms = preset.atoms.clone(),
        Scale::Reactions => env.reactions = preset.reactions.clone(),
        Scale::Enzymes => env.enzymes = preset.enzymes.clone(),
        Scale::Neurons => env.neurons = preset.neurons.clone(),
        Scale::Axon => env.axon = preset.axon.clone(),
        Scale::Brain => env.brain = preset.brain.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_valid_and_uniquely_named() {
        let mut names = std::collections::HashSet::new();
        for p in all() {
            let mut fixed = p.clone();
            fixed.sanitize();
            assert_eq!(p, fixed, "{} has out-of-range values", p.name);
            assert!(names.insert(p.name));
        }
    }
}
