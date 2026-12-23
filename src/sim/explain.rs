//! What the pointer is over, in words: the hover explanations. Shared by the app
//! and the web page, so both say the same thing.

use super::brain::{self, Area, BrainState, Pattern, Sense, Tissue};
use super::environment::{PropKind, Scale};
use super::units::{ATOMIC_MASS_UNIT, BOLTZMANN, MICROMETRE};
use super::world::World;
use super::{enzymes, microbes};
use serde::Serialize;

/// Something in the scene that can be explained.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// A microbe.
    Cell(usize),
    /// A placed object (sugar crystal, obstacle, pinned atom).
    Prop(usize),
    BasePair(usize),
    Atom(usize),
    /// A gas molecule in the Reactions world.
    Molecule(usize),
    Neuron(usize),
    Enzyme(usize),
    /// A substrate, product or inhibitor molecule.
    Small(usize),
    /// A piece of nerve fibre (index into the axon's compartments).
    Segment(usize),
    Area(Area),
    BrainCell(usize),
    /// A sense organ, with what reaches it.
    Organ(Sense),
    Button,
    SpinalCord,
}

impl Target {
    /// The web page names targets by a number and an index.
    pub fn from_code(kind: u32, index: usize) -> Option<Self> {
        Some(match kind {
            0 => Self::Cell(index),
            1 => Self::Prop(index),
            2 => Self::BasePair(index),
            3 => Self::Atom(index),
            4 => Self::Molecule(index),
            5 => Self::Neuron(index),
            6 => Self::Enzyme(index),
            7 => Self::Small(index),
            8 => Self::Segment(index),
            9 => Self::Area(*Area::ALL.get(index)?),
            10 => Self::BrainCell(index),
            11 => Self::Organ(*Sense::ALL.get(index)?),
            12 => Self::Button,
            13 => Self::SpinalCord,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Explanation {
    pub title: String,
    /// What is happening right now.
    pub now: Vec<String>,
    /// What it is, in general.
    pub about: String,
}

fn ms(seconds: f64) -> String {
    format!("{:.0} ms", seconds * 1e3)
}

fn when(s: &brain::Stimulus) -> String {
    match s.pattern {
        Pattern::Off => "Off (use the button to present it once)".into(),
        Pattern::Repeat => format!("Every {:.1} s, lasting {:.0} ms", s.every_s, s.duration_ms),
        Pattern::Steady => "On all the time".into(),
    }
}

pub fn explain(w: &World, target: Target) -> Option<Explanation> {
    let env = w.env();
    let mut e = Explanation::default();
    match target {
        Target::Cell(i) => {
            let m = &w.microbes;
            let c = m.cells.get(i)?;
            let menv = &env.microbes;
            e.title = "E. coli bacterium".into();
            let tumbling = m.elapsed_s - c.tumbled_at_s < 0.15;
            e.now.push(if tumbling {
                "Tumbling: spinning on the spot to pick a new direction".into()
            } else {
                format!("Swimming at about {:.0} µm/s", m.speed() / MICROMETRE)
            });
            let sugar = m.glucose.sample(c.position_m);
            e.now.push(format!("Sugar around it: {sugar:.3} mM"));
            if menv.sensitivity > 0.0 {
                e.now.push(
                    "Chemotaxis: it compares the sugar now with a moment ago and tumbles less \
                     when things get better, so it drifts towards food"
                        .into(),
                );
            }
            let growth = m.growth_at(c.position_m);
            if menv.growth && growth > 0.0 {
                e.now.push(format!(
                    "Growing: {:.0}% of the way to dividing (doubles in {:.0} min here)",
                    (c.mass - 1.0).clamp(0.0, 1.0) * 100.0,
                    std::f64::consts::LN_2 / growth / 60.0
                ));
            } else if menv.growth {
                e.now.push("Not growing: no sugar here, or too cold".into());
            }
            let death = microbes::death_rate(menv.temperature_c);
            if death > 1e-4 {
                e.now.push(format!(
                    "Too hot ({:.0} °C): proteins unfold; half the cells die every {:.0} s",
                    menv.temperature_c,
                    std::f64::consts::LN_2 / death
                ));
            }
            e.about = "A rod about 2 µm long that swims by spinning its flagella. When they \
                       turn together it runs straight; when one reverses it tumbles."
                .into();
        }
        Target::Prop(i) => {
            let p = env.props(w.scale).get(i)?;
            e.title = p.kind.label().into();
            e.about = match p.kind {
                PropKind::Food => {
                    e.now
                        .push(format!("Holds {:.1} mM of sugar around itself", p.strength));
                    "Glucose dissolves from it and diffuses outward, so the water nearby is \
                     sweetest. Cells find it by chemotaxis and grow faster near it."
                }
                PropKind::Repellent => {
                    e.now.push(format!(
                        "Holds {:.1} mM of repellent around itself",
                        p.strength
                    ));
                    "A chemical cells dislike (like phenol): they tumble more when it gets \
                     stronger, so they drift away."
                }
                PropKind::Obstacle => {
                    "A solid object: cells bump off it and the current flows around it."
                }
                PropKind::PinnedAtom => {
                    "An atom held in place, like one in a surface. The others still feel its \
                     pull and push."
                }
            }
            .into();
            if w.scale == Scale::Atoms {
                e.now.clear();
            }
            e.now.push("Drag it in Build mode (B) to move it".into());
        }
        Target::BasePair(i) => {
            let d = &w.dna;
            let base = *d.sequence().as_bytes().get(i)?;
            let other = super::dna::complement(base);
            let gc = matches!(base, b'G' | b'C');
            e.title = format!("Base pair {}: {}–{}", i + 1, base as char, other as char);
            let open = d.pair_open(i);
            e.now.push(if open > 0.99 {
                "Apart: heat has broken its hydrogen bonds".into()
            } else if open > 0.01 {
                format!("Coming apart ({:.0}% open)", open * 100.0)
            } else {
                "Paired".into()
            });
            e.now.push(format!(
                "Melts near {:.1} °C at this salt; it is {:.0} °C now",
                d.melting_c(),
                env.dna.temperature_c
            ));
            e.about = if gc {
                "G pairs with C through three hydrogen bonds and stacks more strongly, so \
                 GC-rich DNA melts at a higher temperature."
            } else {
                "A pairs with T through two hydrogen bonds, so AT-rich stretches come apart \
                 first. Strands open from the ends inward."
            }
            .into();
        }
        Target::Atom(i) => {
            let a = &w.atoms;
            let atom = a.atoms.get(i)?;
            let p = a.params();
            let v = atom.velocity_m_s.length();
            e.title = format!("{} atom", env.atoms.species.label());
            e.now.push(format!("Moving at {v:.0} m/s"));
            // ½mv² = (3/2)kT for one atom.
            e.now.push(format!(
                "Its own energy matches {:.0} K (the average is {:.0} K)",
                p.mass_kg * v * v / (3.0 * BOLTZMANN),
                a.temperature_k()
            ));
            let reach = p.rest_distance_m() * 1.25;
            let near = a
                .atoms
                .iter()
                .enumerate()
                .filter(|(j, b)| *j != i && (b.position_m - atom.position_m).length() < reach)
                .count();
            e.now.push(match near {
                0 => "Free: no neighbours close enough to hold it (gas)".into(),
                n => format!(
                    "Held by {n} neighbours{}",
                    if n >= 8 { " (solid)" } else { "" }
                ),
            });
            e.about = format!(
                "{:.0} u. Noble-gas atoms attract weakly (van der Waals forces) and repel \
                 hard when they overlap; heat shakes them loose.",
                p.mass_kg / ATOMIC_MASS_UNIT
            );
        }
        Target::Molecule(i) => {
            let c = &w.reactions;
            let particle = c.particles.get(i)?;
            let d = particle.molecule.data();
            let r = c.reaction();
            e.title = format!("{} ({})", d.name, d.formula);
            let role = if r.reactants.iter().any(|x| x.0 == particle.molecule) {
                "a reactant (left side)"
            } else {
                "a product (right side)"
            };
            e.now.push(format!("In {}: {role}", r.equation));
            e.now.push(format!(
                "There are {} of these now",
                c.count(particle.molecule)
            ));
            e.about = format!(
                "{:.0} u. Molecules react when they collide with enough energy; the \
                 activation energy is {:.0} kJ/mol, so heat speeds reactions up.",
                d.mass_u,
                r.activation_j / 1e3
            );
        }
        Target::Neuron(i) => {
            let n = &w.neurons;
            let c = n.cells.get(i)?;
            e.title = c.kind.label().into();
            e.now.push(neuron_state(c.v, n.elapsed_s - c.last_spike_s));
            e.now.push(format!("Voltage {:.0} mV", c.v));
            e.now.push(format!(
                "Connected to {} cells, which it {}",
                c.targets.len(),
                if c.kind.inhibitory() {
                    "quietens (GABA)"
                } else {
                    "excites (glutamate)"
                }
            ));
            e.about = "A neuron rests at about −65 mV. Inputs push it up; at about −50 mV \
                       sodium channels open and it fires a spike, which travels down its \
                       axon to the cells it connects to."
                .into();
        }
        Target::Enzyme(i) => {
            let z = &w.enzymes;
            let enzyme = z.enzymes.get(i)?;
            let d = z.data();
            e.title = d.name.into();
            e.now.push(match enzyme.bound {
                enzymes::Bound::Free => {
                    format!("Free: waiting for a {} to bump into it", d.substrate)
                }
                enzymes::Bound::Substrate => format!(
                    "Holding a {}: turning it into {} (each takes about {})",
                    d.substrate,
                    d.product,
                    if d.kcat > 1e3 {
                        format!("{:.0} µs", 1e6 / d.kcat)
                    } else {
                        ms(1.0 / d.kcat)
                    }
                ),
                enzymes::Bound::Inhibitor => {
                    "Blocked: an inhibitor is sitting in its active site".into()
                }
            });
            e.now.push(format!(
                "All of them together: {:.0} reactions per second",
                z.rate()
            ));
            e.about = format!("{}. Up to {:.0} reactions per second each.", d.role, d.kcat);
        }
        Target::Small(i) => {
            let z = &w.enzymes;
            let m = z.molecules.get(i)?;
            let d = z.data();
            let (title, about) = match m.kind {
                enzymes::Small::Substrate => (
                    d.substrate.to_string(),
                    format!(
                        "The {}'s substrate: it diffuses until it meets an enzyme.",
                        d.name
                    ),
                ),
                enzymes::Small::Product => (
                    d.product.to_string(),
                    format!("What the {} makes. It drifts away.", d.name),
                ),
                enzymes::Small::Inhibitor => (
                    "Inhibitor".to_string(),
                    "Shaped enough like the substrate to fit the active site, but the enzyme \
                     can't change it. While it sits there, the enzyme is blocked."
                        .to_string(),
                ),
            };
            e.title = title;
            e.now
                .push(format!("{} like it in the box", z.count(m.kind)));
            e.about = about;
        }
        Target::Segment(i) => {
            let x = &w.axon;
            let c = x.compartments.get(i)?;
            let myelinated = x.env().myelinated;
            e.title = if !myelinated {
                "Bare nerve membrane".into()
            } else if c.excitable {
                "Node of Ranvier".into()
            } else {
                "Myelin sheath (internode)".into()
            };
            e.now.push(format!(
                "{:.1} mm along the fibre, at {:.0} mV",
                c.x_m * 1e3,
                c.v
            ));
            let since = x.elapsed_s - c.last_crossing_s;
            e.now.push(if c.v > -20.0 {
                "An impulse is passing right now".into()
            } else if since < 0.004 {
                "Just fired: recovering (refractory)".into()
            } else {
                "Resting".into()
            });
            if let Some(v) = x.velocity_m_s {
                e.now.push(format!("Impulses travel at {v:.1} m/s"));
            }
            e.about = if !myelinated {
                "Sodium channels all along the membrane open in turn, so the impulse \
                 creeps along continuously."
            } else if c.excitable {
                "A 1 µm gap in the myelin, packed with sodium channels. The impulse jumps \
                 from node to node (saltatory conduction), which is why myelinated nerves \
                 are so fast."
            } else {
                "Layers of insulating membrane wrapped around the axon. Current flows \
                 through underneath almost without leaking."
            }
            .into();
        }
        Target::Area(area) => {
            let b = &w.brain;
            let info = area.info();
            let a = b.activity(area);
            e.title = info.name.into();
            e.now.push(format!(
                "Firing {:.0} spikes/s per cell (resting about {:.0})",
                a.rate_hz, a.baseline_hz
            ));
            if let Some(sense) = a.stimulated {
                e.now
                    .push(format!("Receiving: {} right now", sense.organ()));
            }
            if let (Some(latency), Some((sense, _))) = (a.latency_ms, b.last_stimulus) {
                e.now.push(format!(
                    "Responded {latency:.0} ms after the last stimulus ({})",
                    sense.label().to_lowercase()
                ));
            }
            match env.brain.state {
                BrainState::Asleep if info.tissue == Tissue::Thalamus => e
                    .now
                    .push("Asleep: its relay cells are hyperpolarised and pass on less".into()),
                BrainState::Asleep if info.tissue == Tissue::Cortex => e.now.push(
                    "Asleep: slow waves switch it on and off about once a second, and it \
                     barely passes signals on to other cortex"
                        .into(),
                ),
                BrainState::EyesClosed
                    if matches!(
                        area,
                        Area::Lgn | Area::V1 | Area::VisualAssociation | Area::Parietal
                    ) =>
                {
                    e.now
                        .push("Eyes closed: it hums in the 10 Hz alpha rhythm".into())
                }
                _ => {}
            }
            if area == Area::Premotor {
                e.now.push(
                    if env.brain.respond && env.brain.state != BrainState::Asleep {
                        format!(
                            "Ready to respond: evidence {:.0}% of the way to \"press\"",
                            (b.evidence / b.bound * 100.0).min(100.0)
                        )
                    } else {
                        "Not trying to respond, so its input fades".into()
                    },
                );
            }
            e.about = info.about.into();
        }
        Target::BrainCell(i) => {
            let b = &w.brain;
            let c = b.cells.get(i)?;
            let info = c.area.info();
            e.title = if c.inhibitory {
                format!("Inhibitory interneuron ({})", info.short)
            } else if info.tissue == Tissue::Thalamus {
                format!("Thalamic relay cell ({})", info.short)
            } else {
                format!("Excitatory neuron ({})", info.short)
            };
            e.now.push(neuron_state(c.v, b.elapsed_s - c.last_spike_s));
            e.now.push(format!("Voltage {:.0} mV", c.v));
            e.about = format!(
                "One of {} model cells standing in for the millions in the {}.",
                b.area_cells(c.area).len(),
                info.name
            );
        }
        Target::Organ(sense) => {
            let b = &w.brain;
            let s = env.brain.stimulus(sense);
            e.title = match sense {
                Sense::Light => "Eye and light",
                Sense::Sound => "Ear and sound",
                Sense::Touch => "Right fingertip",
                Sense::Pain => "Right hand (pinprick)",
            }
            .into();
            e.now.push(when(s));
            if sense == Sense::Light && env.brain.state == BrainState::EyesClosed {
                e.now
                    .push("The eyelids let only about a tenth of the light in".into());
            }
            for sig in b.signals.iter().filter(|x| x.sense == sense) {
                if b.elapsed_s < sig.arrive_s {
                    e.now.push(format!(
                        "A signal is on its way: reaches the {} in {}",
                        sig.to.info().short,
                        ms(sig.arrive_s - b.elapsed_s)
                    ));
                } else {
                    e.now
                        .push(format!("Arriving at the {} now", sig.to.info().short));
                }
            }
            e.about = match sense {
                Sense::Light => {
                    "Light takes about 30 ms to become spikes in the retina, \
                                 then travels the optic nerve to the thalamus (LGN) and on to \
                                 the visual cortex at the back of the head."
                }
                Sense::Sound => {
                    "Hair cells in the cochlea respond within a millisecond. \
                                 The signal climbs through the brainstem and thalamus (MGN) \
                                 to the auditory cortex in about 15 ms."
                }
                Sense::Touch => {
                    "Touch receptors fire into Aβ fibres, which carry the \
                                 signal about 0.8 m to the brainstem at about 55 m/s \
                                 (about 15 ms), then to the thalamus and the touch cortex."
                }
                Sense::Pain => {
                    "Two kinds of fibre carry pain. Fast Aδ fibres (about 15 m/s) \
                                give a sharp first pain; slow C fibres (about 1 m/s) give a \
                                burning second pain nearly a second later."
                }
            }
            .into();
        }
        Target::Button => {
            let b = &w.brain;
            e.title = "The button (right hand)".into();
            e.now.push(if env.brain.respond {
                "The person is trying to press it whenever they notice something".into()
            } else {
                "The person is just watching, not responding".into()
            });
            e.now.push(format!("Pressed {} times", b.presses));
            if let Some(last) = b.reactions_ms.back() {
                e.now.push(format!("Last reaction time: {last:.0} ms"));
            }
            if let Some(mean) = b.mean_reaction_ms() {
                e.now.push(format!("Average: {mean:.0} ms"));
            }
            if b.false_starts > 0 {
                e.now.push(format!(
                    "{} false starts (pressed with nothing there)",
                    b.false_starts
                ));
            }
            e.about = format!(
                "Real people press about 150 ms after a sound and about 190 ms after a \
                 light. After the motor cortex fires, the hand takes about {} more.",
                ms(brain::PRESS_DELAY_S)
            );
        }
        Target::SpinalCord => {
            e.title = "Spinal cord".into();
            e.about = "Carries touch and pain up to the brain (dorsal columns and \
                       spinothalamic tract) and movement commands down to the muscles \
                       (corticospinal tract). The arm is not drawn to scale: its nerves \
                       are about 80 cm long."
                .into();
        }
    }
    Some(e)
}

fn neuron_state(v: f64, since_spike_s: f64) -> String {
    if since_spike_s < 0.002 {
        "Firing a spike now".into()
    } else if since_spike_s < 0.02 {
        "Just fired: recovering".into()
    } else if v > -55.0 {
        "Close to firing".into()
    } else if v < -70.0 {
        "Held down by inhibition".into()
    } else {
        "Resting".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::environment::Environment;
    use crate::sim::presets;

    #[test]
    fn everything_in_every_preset_can_be_explained() {
        for p in presets::all() {
            let mut w = World::new(p.clone());
            w.set_scale(p.scale);
            for _ in 0..50 {
                w.advance(0.02, std::time::Duration::from_secs(5));
            }
            let mut targets = vec![Target::Prop(0)];
            for kind in 0..14 {
                for i in 0..3 {
                    if let Some(t) = Target::from_code(kind, i) {
                        targets.push(t);
                    }
                }
            }
            for t in targets {
                if let Some(e) = explain(&w, t) {
                    assert!(!e.title.is_empty(), "{t:?} in {}", p.name);
                }
            }
        }
        let w = World::new(Environment::default());
        assert!(explain(&w, Target::Cell(0)).is_some());
        assert!(explain(&w, Target::Cell(100_000)).is_none());
        assert!(
            explain(&w, Target::Area(Area::V1))
                .unwrap()
                .about
                .contains("vision")
        );
    }
}
