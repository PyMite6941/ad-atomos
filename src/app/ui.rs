//! All egui windows. UI code only READS simulation results or EDITS the environment
//! and view — it never computes physics. Edits go to `Editor::env`; `step_simulation`
//! passes them on to the running models.

use super::builder;
use super::settings::{Action, MouseScheme, Settings, Windows, focus_selection, settings_path};
use super::{Editor, MainCamera, SimWorld, Tool, ViewState};
use super::{environments_dir, open_environment, show_scale};
use ad_atomos::sim::environment::*;
use ad_atomos::sim::units::fmt_time;
use ad_atomos::sim::world::{WARPS, World};
use ad_atomos::sim::{dna, presets};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use bevy_panorbit_camera::PanOrbitCamera;
use std::collections::VecDeque;
use std::ops::RangeInclusive;
use std::path::PathBuf;

const ACCENT: egui::Color32 = egui::Color32::from_rgb(110, 225, 190);
const WARNING: egui::Color32 = egui::Color32::from_rgb(255, 190, 90);

/// Square dark windows, plus a system font as fallback for symbols such as σ and ₂.
pub fn setup_style(mut contexts: EguiContexts, mut done: Local<bool>) -> Result {
    if *done {
        return Ok(());
    }
    *done = true;
    let ctx = contexts.ctx_mut()?;
    let mut fonts = egui::FontDefinitions::default();
    for path in [
        "C:/Windows/Fonts/segoeui.ttf",
        "C:/Windows/Fonts/seguisym.ttf",
        "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            let data = egui::FontData::from_owned(bytes);
            fonts.font_data.insert(path.into(), data.into());
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts.families.entry(family).or_default().push(path.into());
            }
        }
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| s.visuals.window_corner_radius = egui::CornerRadius::ZERO);
    Ok(())
}

fn small(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.label(egui::RichText::new(text).small().weak());
}

fn heading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(egui::RichText::new(text).strong().color(ACCENT));
}

fn slider<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut N,
    range: RangeInclusive<N>,
    unit: &str,
) -> egui::Response {
    ui.label(label);
    let r = ui.add(egui::Slider::new(value, range).suffix(unit));
    ui.end_row();
    r
}

fn row(ui: &mut egui::Ui, label: &str, value: String) {
    ui.label(label);
    ui.monospace(value);
    ui.end_row();
}

fn rows(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Grid::new(id)
        .num_columns(2)
        .striped(true)
        .show(ui, add);
}

// ---------------------------------------------------------------------------
// Top bar
// ---------------------------------------------------------------------------

pub struct RunInput {
    text: String,
    scale: Scale,
}

impl Default for RunInput {
    fn default() -> Self {
        Self {
            text: "10".into(),
            scale: Scale::Microbes,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn top_bar(
    mut contexts: EguiContexts,
    mut world: ResMut<SimWorld>,
    mut vs: ResMut<ViewState>,
    mut editor: ResMut<Editor>,
    mut windows: ResMut<Windows>,
    settings: Res<Settings>,
    mut run: Local<RunInput>,
) -> Result {
    let ctx = contexts.ctx_mut()?.clone();
    let key = |a| settings.key_label(a);
    if run.scale != world.scale {
        run.scale = world.scale;
        run.text = match world.scale {
            Scale::Atoms => "1e-12",
            Scale::Reactions => "1",
            Scale::Neurons => "0.1",
            Scale::Enzymes => "0.01",
            Scale::Axon => "0.01",
            Scale::Brain => "0.5",
            _ => "10",
        }
        .into();
    }
    egui::Window::new("AD ATOMOS")
        .anchor(egui::Align2::CENTER_TOP, [0.0, 4.0])
        .resizable(false)
        .title_bar(false)
        .show(&ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("AD ATOMOS").strong().color(ACCENT));
                ui.separator();
                for scale in Scale::ALL {
                    if ui.selectable_label(world.scale == scale, scale.label()).clicked() {
                        show_scale(&mut world, &mut editor, &mut vs, scale);
                    }
                }
                ui.separator();
                ui.toggle_value(&mut editor.building, "🔧 Build")
                    .on_hover_text(format!("click and drag objects in the scene ({})", key(Action::Build)));
                ui.separator();
                ui.checkbox(&mut vs.show_trails, "trails");
                ui.checkbox(&mut vs.show_labels, "labels");
                ui.checkbox(&mut vs.show_box, "box");
                ui.checkbox(&mut vs.show_explain, "explain")
                    .on_hover_text("hover over anything to see what it is and what it is doing");
                if world.scale == Scale::Microbes {
                    ui.checkbox(&mut vs.show_clouds, "clouds")
                        .on_hover_text("dissolved sugar (green) and repellent (red)");
                }
                if ui.button("Settings").clicked() {
                    windows.settings = !windows.settings;
                }
                if ui.button("? Help").clicked() {
                    vs.show_help = !vs.show_help;
                }
                if ui.button("Tutorial").clicked() {
                    windows.tutorial = Some(0);
                }
            });
            ui.horizontal(|ui| {
                ui.monospace(format!("t = {:>10}", fmt_time(world.elapsed_s())));
                let label = if world.paused { "▶ Run" } else { "⏸ Pause" };
                if ui.button(label).on_hover_text(key(Action::Pause)).clicked() {
                    world.paused = !world.paused;
                }
                if ui.button("Restart").on_hover_text(key(Action::Restart)).clicked() {
                    world.restart();
                }
                for w in WARPS {
                    if ui.selectable_label(world.warp == w, format!("{w}×")).clicked() {
                        world.warp = w;
                    }
                }
                ui.separator();
                ui.label("Run for");
                ui.add(egui::TextEdit::singleline(&mut run.text).desired_width(56.0));
                ui.label("s");
                if ui.button("Go").clicked() {
                    editor.message = match run.text.trim().parse::<f64>() {
                        Ok(seconds) => match world.run_for(seconds) {
                            Ok(steps) => format!("Running {steps} steps."),
                            Err(e) => e,
                        },
                        Err(_) => "Type a number of seconds, such as 10 or 1e-12.".into(),
                    };
                }
                if world.queued_steps() > 0 {
                    ui.label(format!("{} steps left", world.queued_steps()));
                } else if world.limited {
                    ui.colored_label(WARNING, "running slower than asked").on_hover_text(
                        "Steps are never skipped. When the computer can't keep up, time just passes more slowly.",
                    );
                }
            });
        });
    Ok(())
}

// ---------------------------------------------------------------------------
// Environment window
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct EnvMemory {
    saved: Vec<PathBuf>,
    listed: bool,
    dna_text: String,
    /// The sequence `dna_text` was last copied from.
    dna_from: String,
    dna_error: String,
}

pub fn environment_window(
    mut contexts: EguiContexts,
    mut world: ResMut<SimWorld>,
    mut vs: ResMut<ViewState>,
    mut editor: ResMut<Editor>,
    mut mem: Local<EnvMemory>,
) -> Result {
    let ctx = contexts.ctx_mut()?.clone();
    egui::Window::new("Environment")
        .default_pos([8.0, 84.0])
        .default_width(310.0)
        .default_height(680.0)
        .vscroll(true)
        .show(&ctx, |ui| {
            file_controls(ui, &mut world, &mut vs, &mut editor, &mut mem);
            ui.separator();
            let scale = world.scale;
            match scale {
                Scale::Microbes => microbe_controls(ui, &mut editor.env.microbes),
                Scale::Dna => dna_controls(ui, &mut editor.env.dna, &mut mem),
                Scale::Atoms => atom_controls(ui, &mut editor.env.atoms, &world),
                Scale::Reactions => reaction_controls(ui, &mut editor.env.reactions),
                Scale::Neurons => neuron_controls(ui, &mut editor.env.neurons),
                Scale::Enzymes => enzyme_controls(ui, &mut editor.env.enzymes),
                Scale::Axon => axon_controls(ui, &mut editor.env.axon),
                Scale::Brain => brain_controls(ui, &mut editor.env.brain, &mut world.0),
            }
            if !PropKind::for_scale(scale).is_empty() {
                ui.separator();
                object_controls(ui, &mut editor, scale);
            }
            if !editor.message.is_empty() {
                ui.separator();
                ui.colored_label(WARNING, &editor.message);
            }
        });
    // While a slider is held, keep the whole drag as one undo step. (The builder
    // manages its own drags, when the pointer is not on the UI.)
    if ctx.egui_is_using_pointer() {
        editor.dragging = true;
    } else if !ctx.input(|i| i.pointer.primary_down()) {
        editor.dragging = false;
    }
    Ok(())
}

fn file_controls(
    ui: &mut egui::Ui,
    world: &mut World,
    vs: &mut ViewState,
    editor: &mut Editor,
    mem: &mut EnvMemory,
) {
    if !mem.listed {
        mem.saved = list_saved(&environments_dir());
        mem.listed = true;
    }
    ui.horizontal(|ui| {
        ui.menu_button("Presets", |ui| {
            let mut last = None;
            for p in presets::all() {
                if last.is_some_and(|s| s != p.scale) {
                    ui.separator();
                }
                last = Some(p.scale);
                if ui
                    .button(format!("{}: {}", p.scale.label(), p.name))
                    .clicked()
                {
                    presets::apply_preset(&mut editor.env, &p);
                    show_scale(world, editor, vs, p.scale);
                    editor.selected = None;
                    world.apply(editor.env.clone());
                    world.restart();
                    ui.close();
                }
            }
        });
        let open = ui.menu_button("Open", |ui| {
            if mem.saved.is_empty() {
                ui.label("Nothing saved yet.");
            }
            for path in &mem.saved {
                let name = path.file_stem().unwrap_or_default().to_string_lossy();
                if ui.button(name).clicked() {
                    open_environment(path, editor, world, vs);
                    ui.close();
                }
            }
        });
        if open.response.clicked() {
            mem.saved = list_saved(&environments_dir());
        }
        if ui.button("Save").clicked() {
            editor.env.scale = world.scale;
            editor.message = match editor.env.save(&environments_dir()) {
                Ok(path) => format!("Saved to {}", path.display()),
                Err(e) => e,
            };
            mem.listed = false;
        }
        if ui
            .add_enabled(editor.can_undo(), egui::Button::new("↶"))
            .on_hover_text("undo")
            .clicked()
        {
            editor.undo();
        }
        if ui
            .add_enabled(editor.can_redo(), egui::Button::new("↷"))
            .on_hover_text("redo")
            .clicked()
        {
            editor.redo();
        }
    });
    ui.horizontal(|ui| {
        ui.label("Name");
        ui.add(
            egui::TextEdit::singleline(&mut editor.env.name)
                .char_limit(60)
                .desired_width(200.0),
        );
    });
}

fn boundary_picker(ui: &mut egui::Ui, value: &mut Boundary, choices: &[(Boundary, &str)]) {
    ui.label("Edges");
    ui.horizontal(|ui| {
        for (b, name) in choices {
            ui.selectable_value(value, *b, *name);
        }
    });
    ui.end_row();
}

fn seed_row(ui: &mut egui::Ui, seed: &mut u64) {
    ui.label("Random start");
    ui.horizontal(|ui| {
        ui.add(egui::DragValue::new(seed).range(0..=9999));
        if ui.button("New").clicked() {
            *seed = (*seed + 1) % 10_000;
        }
    });
    ui.end_row();
}

fn microbe_controls(ui: &mut egui::Ui, m: &mut MicrobeEnv) {
    heading(ui, "Liquid");
    rows(ui, "liquid", |ui| {
        slider(ui, "Temperature", &mut m.temperature_c, 1.0..=60.0, " °C");
        ui.label("Thickness");
        ui.add(
            egui::Slider::new(&mut m.viscosity, 0.5..=100.0)
                .logarithmic(true)
                .suffix("× water"),
        );
        ui.end_row();
        for (i, axis) in ["Flow X", "Flow Y", "Flow Z"].into_iter().enumerate() {
            slider(ui, axis, &mut m.flow_um_s[i], -100.0..=100.0, " µm/s");
        }
    });
    heading(ui, "Box");
    rows(ui, "box", |ui| {
        for (i, axis) in ["Half width", "Half height", "Half depth"]
            .into_iter()
            .enumerate()
        {
            slider(ui, axis, &mut m.half_size_um[i], 10.0..=200.0, " µm");
        }
        let choices = [(Boundary::Walls, "Walls"), (Boundary::Wrap, "Wrap around")];
        boundary_picker(ui, &mut m.boundary, &choices);
    });
    heading(ui, "Cells");
    rows(ui, "cells", |ui| {
        slider(ui, "How many", &mut m.population, 1..=MAX_CELLS, "");
        slider(
            ui,
            "Speed in water",
            &mut m.swim_speed_um_s,
            0.0..=100.0,
            " µm/s",
        );
        slider(ui, "Tumbles", &mut m.tumble_rate_hz, 0.0..=20.0, " /s");
        slider(ui, "Sense of smell", &mut m.sensitivity, 0.0..=20.0, "")
            .on_hover_text("How strongly cells react to sugar and repellent. 0 = not at all.");
        seed_row(ui, &mut m.seed);
    });
    heading(ui, "Food and growth");
    rows(ui, "growth", |ui| {
        ui.label("Sugar everywhere");
        ui.add(
            egui::Slider::new(&mut m.glucose_mm, 0.0..=100.0)
                .logarithmic(true)
                .max_decimals(3)
                .suffix(" mM glucose"),
        );
        ui.end_row();
        ui.label("");
        ui.checkbox(&mut m.growth, "cells eat, grow and divide");
        ui.end_row();
        ui.label("Growth time-lapse");
        ui.add(
            egui::Slider::new(&mut m.fast_forward, 1.0..=3600.0)
                .logarithmic(true)
                .suffix("×"),
        )
        .on_hover_text("Growth takes tens of minutes, so it runs this much faster than swimming.");
        ui.end_row();
    });
}

fn neuron_controls(ui: &mut egui::Ui, n: &mut NeuronEnv) {
    let picker = |ui: &mut egui::Ui, id: &str, value: &mut CellType| {
        egui::ComboBox::from_id_salt(id.to_string())
            .selected_text(value.label())
            .width(260.0)
            .show_ui(ui, |ui| {
                for kind in CellType::ALL {
                    ui.selectable_value(value, kind, kind.label());
                }
            });
    };
    heading(ui, "Cells (brain area)");
    ui.label("Main cells");
    picker(ui, "excitatory", &mut n.excitatory);
    ui.label("Second group (usually inhibitory)");
    picker(ui, "inhibitory", &mut n.inhibitory);
    rows(ui, "neurons", |ui| {
        slider(ui, "How many", &mut n.count, 1..=MAX_NEURONS, "");
        slider(ui, "Second group", &mut n.inhibitory_share, 0.0..=1.0, "");
        slider(
            ui,
            "Synapses per cell",
            &mut n.connections,
            0..=MAX_SYNAPSES_PER_CELL,
            "",
        );
        slider(
            ui,
            "Region size",
            &mut n.half_size_um,
            20.0..=1000.0,
            " µm half-width",
        );
        seed_row(ui, &mut n.seed);
    });
    heading(ui, "Signals");
    rows(ui, "signals", |ui| {
        slider(
            ui,
            "Excitatory synapse",
            &mut n.excitatory_weight,
            0.0..=50.0,
            "",
        );
        slider(
            ui,
            "Inhibitory synapse",
            &mut n.inhibitory_weight,
            0.0..=50.0,
            "",
        );
        slider(ui, "Background input", &mut n.noise, 0.0..=30.0, "");
        slider(ui, "Injected current", &mut n.current, -20.0..=50.0, "");
        ui.label("Axon speed");
        ui.add(
            egui::Slider::new(&mut n.conduction_m_s, 0.05..=100.0)
                .logarithmic(true)
                .suffix(" m/s"),
        );
        ui.end_row();
        slider(ui, "Temperature", &mut n.temperature_c, 0.0..=40.0, " °C")
            .on_hover_text("Changes the squid axon only (Q10 = 3 from 6.3 °C).");
    });
    small(
        ui,
        "Shown in slow motion: 50 ms per second at 1×. Cells flash when they fire, and their axons light up.",
    );
}

fn axon_controls(ui: &mut egui::Ui, x: &mut AxonEnv) {
    heading(ui, "Fibre");
    let before = x.myelinated;
    ui.checkbox(&mut x.myelinated, "Myelinated (nodes of Ranvier)");
    if x.myelinated != before {
        *x = if x.myelinated {
            AxonEnv::myelinated(10.0)
        } else {
            AxonEnv::squid()
        };
    }
    if !x.myelinated {
        ui.checkbox(&mut x.mammalian, "Mammalian channels (else squid)")
            .on_hover_text(
                "Squid channels stop working near 30 °C; mammalian ones are adapted to body heat.",
            );
    }
    let widest = if x.myelinated { 25.0 } else { 1000.0 };
    rows(ui, "fibre", |ui| {
        ui.label("Diameter");
        ui.add(
            egui::Slider::new(&mut x.diameter_um, 0.2..=widest)
                .logarithmic(true)
                .suffix(" µm"),
        );
        ui.end_row();
        ui.label("Length");
        ui.add(
            egui::Slider::new(&mut x.length_mm, 1.0..=200.0)
                .logarithmic(true)
                .suffix(" mm"),
        );
        ui.end_row();
        slider(
            ui,
            "Axoplasm resistivity",
            &mut x.resistivity,
            10.0..=300.0,
            " Ω·cm",
        );
    });
    heading(ui, "Conditions");
    rows(ui, "axon_conditions", |ui| {
        slider(ui, "Temperature", &mut x.temperature_c, 0.0..=45.0, " °C");
        slider(ui, "Stimulus", &mut x.stimulus, 0.0..=20.0, "")
            .on_hover_text("1 is about the weakest stimulus that fires.");
        slider(
            ui,
            "Stimulus every",
            &mut x.interval_ms,
            1.0..=1000.0,
            " ms",
        );
        ui.label("Time per second");
        ui.add(
            egui::Slider::new(&mut x.time_scale, 1e-6..=0.1)
                .logarithmic(true)
                .suffix(" s"),
        )
        .on_hover_text("Simulated seconds per second of watching, at 1× speed.");
        ui.end_row();
    });
    small(
        ui,
        "Temperature, stimulus and speed change the running fibre; anything else builds a new one. The fibre is drawn thicker than life; colour shows the membrane voltage.",
    );
}

fn brain_controls(ui: &mut egui::Ui, b: &mut BrainEnv, world: &mut World) {
    heading(ui, "Person");
    egui::ComboBox::from_id_salt("brain_state")
        .selected_text(b.state.label())
        .show_ui(ui, |ui| {
            for s in BrainState::ALL {
                ui.selectable_value(&mut b.state, s, s.label());
            }
        });
    ui.checkbox(&mut b.respond, "Press the button when something happens")
        .on_hover_text("A simple reaction-time task. Untick it to just watch.");
    heading(ui, "Stimuli");
    for sense in Sense::ALL {
        let s = b.stimulus_mut(sense);
        ui.horizontal(|ui| {
            ui.add_sized([58.0, 18.0], egui::Label::new(sense.label()));
            ui.selectable_value(&mut s.pattern, Pattern::Off, "Off");
            ui.selectable_value(&mut s.pattern, Pattern::Repeat, "Repeat");
            ui.selectable_value(&mut s.pattern, Pattern::Steady, "Steady");
            if ui
                .button("Now")
                .on_hover_text(format!("Present {} once, now.", sense.organ()))
                .clicked()
            {
                world.brain.trigger(sense);
            }
        });
        if s.pattern != Pattern::Off {
            rows(ui, &format!("stimulus_{}", sense as usize), |ui| {
                slider(ui, "    Strength", &mut s.strength, 0.0..=2.0, "");
                if s.pattern == Pattern::Repeat {
                    slider(ui, "    Every", &mut s.every_s, 0.2..=10.0, " s");
                    slider(ui, "    Lasting", &mut s.duration_ms, 5.0..=1000.0, " ms");
                }
            });
        }
    }
    heading(ui, "Model");
    rows(ui, "brain_model", |ui| {
        ui.label("Time per second");
        ui.add(
            egui::Slider::new(&mut b.time_scale, 0.005..=1.0)
                .logarithmic(true)
                .suffix(" s"),
        )
        .on_hover_text("Brain seconds per second of watching, at 1× speed.");
        ui.end_row();
        slider(ui, "Cells per area", &mut b.cells_per_area, 5..=80, "");
        slider(ui, "Background noise", &mut b.noise, 0.0..=10.0, "");
    });
    small(
        ui,
        "The left half of a brain: it feels the right hand and moves it. Each area is a small population of spiking neurons; signals take real times to travel. Cells and noise build a new brain; everything else changes it as it runs.",
    );
}

fn enzyme_controls(ui: &mut egui::Ui, e: &mut EnzymeEnv) {
    heading(ui, "Enzyme");
    let before = e.enzyme;
    egui::ComboBox::from_id_salt("enzyme")
        .selected_text(e.enzyme.data().name)
        .width(260.0)
        .show_ui(ui, |ui| {
            for kind in EnzymeKind::ALL {
                ui.selectable_value(&mut e.enzyme, kind, kind.data().name);
            }
        });
    if e.enzyme != before {
        *e = EnzymeEnv::for_enzyme(e.enzyme);
    }
    let d = e.enzyme.data();
    small(ui, format!("{} → {}: {}.", d.substrate, d.product, d.role));
    small(
        ui,
        format!("k_cat {:.3e} per second, K_M {:.3} µM.", d.kcat, d.km * 1e6),
    );
    heading(ui, "Mixture");
    let most_s = e.most_substrate_mm();
    let most_i = e.most_inhibitor_um();
    rows(ui, "mixture", |ui| {
        slider(ui, "Enzyme molecules", &mut e.enzymes, 1..=MAX_ENZYMES, "");
        ui.label("Enzyme");
        ui.add(
            egui::Slider::new(&mut e.enzyme_um, 1e-4..=1000.0)
                .logarithmic(true)
                .suffix(" µM"),
        );
        ui.end_row();
        ui.label("Substrate");
        ui.add(
            egui::Slider::new(&mut e.substrate_mm, 0.0..=most_s)
                .logarithmic(true)
                .suffix(" mM"),
        );
        ui.end_row();
        ui.label("Inhibitor");
        ui.add(
            egui::Slider::new(&mut e.inhibitor_um, 0.0..=most_i.max(1e-3))
                .logarithmic(true)
                .suffix(" µM"),
        );
        ui.end_row();
        ui.label("Inhibitor K_i");
        ui.add(
            egui::Slider::new(&mut e.ki_um, 1e-3..=1e5)
                .logarithmic(true)
                .suffix(" µM"),
        );
        ui.end_row();
        ui.label("Time per second");
        ui.add(
            egui::Slider::new(&mut e.time_scale, 1e-9..=10.0)
                .logarithmic(true)
                .suffix(" s"),
        )
        .on_hover_text("Simulated seconds per second of watching, at 1× speed.");
        ui.end_row();
        seed_row(ui, &mut e.seed);
    });
    small(
        ui,
        "Speed changes the running mixture; anything else starts again. The inhibitor competes with the substrate for the active site. Molecules are drawn larger and slower than life.",
    );
}

fn reaction_controls(ui: &mut egui::Ui, r: &mut ChemEnv) {
    use ad_atomos::sim::chemistry::ReactionKind;
    heading(ui, "Reaction");
    let before = r.reaction;
    egui::ComboBox::from_id_salt("reaction")
        .selected_text(r.reaction.label())
        .show_ui(ui, |ui| {
            for kind in ReactionKind::ALL {
                ui.selectable_value(&mut r.reaction, kind, kind.label());
            }
        });
    if r.reaction != before {
        *r = ChemEnv::for_reaction(r.reaction);
    }
    heading(ui, "Starting molecules");
    rows(ui, "amounts", |ui| {
        for (m, n) in r.reaction.species().into_iter().zip(r.amounts.iter_mut()) {
            slider(ui, m.data().formula, n, 0..=MAX_MOLECULES, "");
        }
    });
    heading(ui, "Conditions");
    rows(ui, "conditions", |ui| {
        ui.label("Temperature");
        ui.add(
            egui::Slider::new(&mut r.temperature_k, 200.0..=1500.0)
                .logarithmic(true)
                .suffix(" K"),
        );
        ui.end_row();
        ui.label("Starting pressure");
        ui.add(
            egui::Slider::new(&mut r.pressure_bar, 0.01..=100.0)
                .logarithmic(true)
                .suffix(" bar"),
        );
        ui.end_row();
        ui.label("Time per second");
        ui.add(
            egui::Slider::new(&mut r.time_scale, 1e-9..=1e4)
                .logarithmic(true)
                .suffix(" s"),
        )
        .on_hover_text("Simulated seconds per second of watching, at 1× speed.");
        ui.end_row();
        seed_row(ui, &mut r.seed);
    });
    small(
        ui,
        "Temperature and speed change the running mixture; anything else starts it again. Molecules are drawn 4× larger and drifting slowly: real ones move a million times faster.",
    );
}

fn dna_controls(ui: &mut egui::Ui, d: &mut DnaEnv, mem: &mut EnvMemory) {
    // Pick up changes made elsewhere (presets, undo, opening a file).
    if mem.dna_from != d.sequence {
        mem.dna_from.clone_from(&d.sequence);
        mem.dna_text.clone_from(&d.sequence);
        mem.dna_error.clear();
    }
    heading(ui, "Sequence");
    let edit = egui::TextEdit::multiline(&mut mem.dna_text)
        .desired_rows(2)
        .desired_width(f32::INFINITY);
    let changed = ui.add(edit.font(egui::TextStyle::Monospace)).changed();
    if changed {
        match parse_sequence(&mem.dna_text) {
            Ok(s) => {
                d.sequence.clone_from(&s);
                mem.dna_from = s;
                mem.dna_error.clear();
            }
            Err(e) => mem.dna_error = e,
        }
    }
    if !mem.dna_error.is_empty() {
        ui.colored_label(WARNING, &mem.dna_error);
    }
    heading(ui, "Conditions");
    rows(ui, "dna", |ui| {
        slider(ui, "Temperature", &mut d.temperature_c, 0.0..=110.0, " °C");
        ui.label("Salt");
        ui.add(
            egui::Slider::new(&mut d.salt_mm, 1.0..=2000.0)
                .logarithmic(true)
                .suffix(" mM"),
        );
        ui.end_row();
        ui.label("Helix form");
        egui::ComboBox::from_id_salt("form")
            .selected_text(d.form.label())
            .show_ui(ui, |ui| {
                for form in DnaForm::ALL {
                    ui.selectable_value(&mut d.form, form, form.label());
                }
            });
        ui.end_row();
    });
    small(
        ui,
        "Heat it past the melting point and the strands come apart from the ends.",
    );
}

fn atom_controls(ui: &mut egui::Ui, a: &mut AtomEnv, world: &World) {
    heading(ui, "Atoms");
    rows(ui, "atoms", |ui| {
        ui.label("Element");
        egui::ComboBox::from_id_salt("species")
            .selected_text(a.species.label())
            .show_ui(ui, |ui| {
                for s in Species::ALL {
                    ui.selectable_value(&mut a.species, s, s.label());
                }
            });
        ui.end_row();
        slider(ui, "How many", &mut a.count, 1..=MAX_ATOMS, "");
        ui.label("Start as");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut a.lattice, Lattice::Cubic, "Cubes");
            ui.selectable_value(&mut a.lattice, Lattice::Fcc, "Close-packed");
        });
        ui.end_row();
        slider(ui, "Spacing", &mut a.spacing, 0.95..=5.0, "×");
        seed_row(ui, &mut a.seed);
    });
    heading(ui, "Heat");
    rows(ui, "heat", |ui| {
        ui.label("Temperature");
        ui.add(
            egui::Slider::new(&mut a.temperature_k, 1.0..=1000.0)
                .logarithmic(true)
                .suffix(" K"),
        );
        ui.end_row();
        ui.label("");
        ui.checkbox(&mut a.thermostat, "hold this temperature");
        ui.end_row();
    });
    heading(ui, "Box");
    rows(ui, "atom_box", |ui| {
        let choices = [
            (Boundary::Open, "None"),
            (Boundary::Walls, "Walls"),
            (Boundary::Wrap, "Wrap around"),
        ];
        boundary_picker(ui, &mut a.boundary, &choices);
        if a.boundary != Boundary::Open {
            slider(ui, "Half width", &mut a.half_size_a, 8.0..=80.0, " Å");
        }
    });
    let used = world.atoms.half_m * 1e10;
    if a.boundary != Boundary::Open && used > a.half_size_a + 0.01 {
        small(ui, format!("Grown to {used:.1} Å so the atoms fit."));
    }
    small(ui, "Changes other than temperature start the atoms again.");
}

fn object_controls(ui: &mut egui::Ui, editor: &mut Editor, scale: Scale) {
    heading(ui, "Objects");
    ui.horizontal_wrapped(|ui| {
        for kind in PropKind::for_scale(scale) {
            if ui.button(format!("+ {}", kind.label())).clicked() {
                builder::add(editor, scale, *kind);
            }
        }
    });
    let list: Vec<(u32, PropKind)> = editor
        .env
        .props(scale)
        .iter()
        .map(|p| (p.id, p.kind))
        .collect();
    for (id, kind) in list {
        let on = editor.selected == Some(id);
        if ui
            .selectable_label(on, format!("{} {id}", kind.label()))
            .clicked()
        {
            editor.selected = if on { None } else { Some(id) };
            editor.building |= !on;
        }
    }
    let selected = editor.selected;
    let half = match scale {
        Scale::Microbes => editor.env.microbes.half_size_um,
        _ => [editor.env.atoms.half_size_a; 3],
    };
    let prop = editor
        .env
        .props_mut(scale)
        .and_then(|v| v.iter_mut().find(|p| Some(p.id) == selected));
    let Some(p) = prop else { return };
    rows(ui, "prop", |ui| {
        for (i, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
            ui.label(axis);
            let drag = egui::DragValue::new(&mut p.position[i]);
            ui.add(
                drag.range(-half[i]..=half[i])
                    .speed(0.5)
                    .suffix(format!(" {}", scale.unit())),
            );
            ui.end_row();
        }
        if p.kind.resizable() {
            let label = if p.kind == PropKind::Obstacle {
                "Radius"
            } else {
                "Reach"
            };
            slider(ui, label, &mut p.radius, 0.5..=100.0, " µm");
        }
        if matches!(p.kind, PropKind::Food | PropKind::Repellent) {
            ui.label("Holds");
            ui.add(
                egui::Slider::new(&mut p.strength, 0.0..=100.0)
                    .logarithmic(true)
                    .suffix(" mM"),
            );
            ui.end_row();
        }
    });
    ui.horizontal(|ui| {
        ui.selectable_value(&mut editor.tool, Tool::Move, "Move");
        ui.selectable_value(&mut editor.tool, Tool::Scale, "Resize");
        if ui.button("Duplicate").clicked() {
            builder::duplicate_selected(editor, scale);
        }
        if ui.button("Delete").clicked() {
            builder::delete_selected(editor, scale);
        }
    });
    ui.horizontal(|ui| {
        ui.label("Grid step");
        ui.add(
            egui::DragValue::new(&mut editor.snap)
                .range(0.0..=20.0)
                .speed(0.1),
        );
        small(ui, "0 = off");
    });
}

// ---------------------------------------------------------------------------
// Inspector
// ---------------------------------------------------------------------------

/// Recent readings for the charts.
#[derive(Resource, Default)]
pub struct History {
    values: VecDeque<[f64; 2]>,
    scale: Option<Scale>,
    last_s: f64,
}

/// Two charted readings per scale.
fn readings(w: &World) -> [f64; 2] {
    match w.scale {
        Scale::Microbes => [w.microbes.cells.len() as f64, w.microbes.glucose.mean()],
        Scale::Neurons => [
            w.neurons.rate_hz(),
            w.neurons.cells.first().map_or(0.0, |c| c.v),
        ],
        Scale::Reactions => {
            let species = w.env().reactions.reaction.species();
            let share = |m| w.reactions.count(m) as f64;
            [
                share(species[0]),
                share(*species.last().expect("a reaction has species")),
            ]
        }
        Scale::Axon => [w.axon.velocity_m_s.unwrap_or(0.0), w.axon.middle_mv()],
        Scale::Brain => [
            w.brain.reactions_ms.back().copied().unwrap_or(0.0),
            w.brain.activity(ad_atomos::sim::brain::Area::V1).rate_hz,
        ],
        Scale::Enzymes => [
            w.enzymes.rate(),
            w.enzymes.molar(ad_atomos::sim::enzymes::Small::Substrate) * 1e6,
        ],
        Scale::Dna => [w.dna.open * 100.0, 0.0],
        Scale::Atoms => [w.atoms.temperature_k(), w.atoms.potential_j() * 1e21],
    }
}

pub fn record_history(world: Res<SimWorld>, mut h: ResMut<History>) {
    let now = world.elapsed_s();
    if h.scale != Some(world.scale) || now < h.last_s {
        *h = History {
            scale: Some(world.scale),
            last_s: f64::NEG_INFINITY,
            ..default()
        };
    }
    if now > h.last_s {
        h.last_s = now;
        h.values.push_back(readings(&world));
        if h.values.len() > 600 {
            h.values.pop_front();
        }
    }
}

/// Tiny line chart.
fn sparkline(ui: &mut egui::Ui, label: &str, values: &[f64], unit: &str) {
    ui.label(label);
    let width = ui.available_width().min(300.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 60.0), egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0.0, egui::Color32::from_gray(20));
    if values.len() < 2 {
        return;
    }
    let lo = values.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = if hi - lo < 1e-12 { 1.0 } else { hi - lo };
    let step = rect.width() / (values.len() - 1) as f32;
    let points = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let y = (rect.height() - 8.0) * ((v - lo) / span) as f32;
            egui::pos2(rect.left() + step * i as f32, rect.bottom() - 4.0 - y)
        })
        .collect();
    p.add(egui::Shape::line(points, egui::Stroke::new(1.5, ACCENT)));
    let font = egui::FontId::monospace(10.0);
    let gray = egui::Color32::GRAY;
    let (top, bottom) = (
        rect.left_top() + egui::vec2(3.0, 2.0),
        rect.left_bottom() + egui::vec2(3.0, -2.0),
    );
    p.text(
        top,
        egui::Align2::LEFT_TOP,
        format!("{hi:.2} {unit}"),
        font.clone(),
        gray,
    );
    p.text(
        bottom,
        egui::Align2::LEFT_BOTTOM,
        format!("{lo:.2} {unit}"),
        font,
        gray,
    );
}

pub fn inspector(
    mut contexts: EguiContexts,
    world: Res<SimWorld>,
    history: Res<History>,
) -> Result {
    let ctx = contexts.ctx_mut()?.clone();
    let chart = |i: usize| -> Vec<f64> { history.values.iter().map(|v| v[i]).collect() };
    let name = world.scale.label();
    egui::Window::new(format!("Inspector — {name}"))
        .id(egui::Id::new("inspector"))
        .anchor(egui::Align2::RIGHT_TOP, [-8.0, 84.0])
        .default_width(310.0)
        .resizable(false)
        .show(&ctx, |ui| match world.scale {
            Scale::Microbes => {
                let m = &world.microbes;
                rows(ui, "read_microbes", |ui| {
                    row(ui, "Cells", m.cells.len().to_string());
                    row(ui, "Swimming speed", format!("{:.1} µm/s", m.speed() * 1e6));
                    row(ui, "Viscosity", format!("{:.2} mPa·s", m.viscosity() * 1e3));
                    row(ui, "Average sugar", format!("{:.3} mM", m.glucose.mean()));
                    row(ui, "Born, died", format!("{}, {}", m.births, m.deaths));
                    let doubling = m.doubling_time_s();
                    let text = if doubling.is_finite() {
                        format!("{:.0} min (real time)", doubling / 60.0)
                    } else {
                        "no growth at this temperature".into()
                    };
                    row(ui, "Fastest doubling", text);
                    row(ui, "Growth time-lapse", format!("{:.0}×", m.fast_forward()));
                });
                sparkline(ui, "Cells", &chart(0), "");
                sparkline(ui, "Average sugar", &chart(1), "mM");
                small(ui, "Cells flash yellow when they tumble, and lengthen as they grow.");
            }
            Scale::Neurons => {
                let n = &world.neurons;
                rows(ui, "read_neurons", |ui| {
                    row(ui, "Neurons", n.cells.len().to_string());
                    row(ui, "Synapses", n.synapses().to_string());
                    row(ui, "Firing rate", format!("{:.1} spikes/s per cell", n.rate_hz()));
                    row(ui, "Average potential", format!("{:.1} mV", n.mean_v()));
                    row(ui, "Spikes so far", n.spikes.to_string());
                });
                sparkline(ui, "Firing rate", &chart(0), "Hz");
                sparkline(ui, "Cell 1 membrane potential", &chart(1), "mV");
                small(ui, "Blue: excitatory cells. Pink: inhibitory. White: firing now.");
            }
            Scale::Brain => {
                use ad_atomos::sim::brain::Area;
                let b = &world.brain;
                let env = &world.env().brain;
                rows(ui, "read_brain", |ui| {
                    row(ui, "State", env.state.label().to_string());
                    row(ui, "Button presses", b.presses.to_string());
                    let ms = |x: Option<f64>| x.map_or("—".into(), |v| format!("{v:.0} ms"));
                    row(ui, "Last reaction time", ms(b.reactions_ms.back().copied()));
                    row(ui, "Average", ms(b.mean_reaction_ms()));
                    if b.false_starts > 0 {
                        row(ui, "False starts", b.false_starts.to_string());
                    }
                    if let Some((sense, at)) = b.last_stimulus {
                        row(
                            ui,
                            "Last stimulus",
                            format!("{} {:.0} ms ago", sense.label(), (b.elapsed_s - at) * 1e3),
                        );
                    }
                    for area in [Area::V1, Area::A1, Area::S1, Area::Insula, Area::M1] {
                        let a = b.activity(area);
                        let latency = a.latency_ms.map_or("—".into(), |v| format!("{v:.0} ms"));
                        row(ui, &format!("{} answered", area.info().short), latency);
                    }
                    let peak = b.eeg_peak_hz(2.0).map_or("—".into(), |f| format!("{f:.1} Hz"));
                    row(ui, "Strongest EEG rhythm", peak);
                });
                let eeg: Vec<f64> = b.eeg.iter().rev().take(2000).step_by(5).rev().copied().collect();
                sparkline(ui, "EEG, last 2 s", &eeg, "");
                sparkline(ui, "Reaction time", &chart(0), "ms");
                small(
                    ui,
                    "Areas glow as they fire above their resting rate; dots are model neurons (white: firing). Hover over anything to see what it is doing.",
                );
            }
            Scale::Axon => {
                let x = &world.axon;
                rows(ui, "read_axon", |ui| {
                    row(ui, "Conduction speed", x.velocity_m_s.map_or("—".into(), |v| format!("{v:.2} m/s")));
                    row(ui, "Impulses", format!("{} sent, {} arrived", x.impulses, x.arrivals));
                    row(ui, "Peak at the middle", format!("{:+.1} mV", x.peak_mv));
                    row(ui, "Voltage at the middle", format!("{:+.1} mV", x.middle_mv()));
                    if x.env().myelinated {
                        row(ui, "Nodes of Ranvier", x.nodes().to_string());
                    }
                    row(ui, "Compartments", x.compartments.len().to_string());
                });
                sparkline(ui, "Conduction speed", &chart(0), "m/s");
                sparkline(ui, "Voltage at the middle", &chart(1), "mV");
                small(ui, "Blue: resting membrane. Yellow-white: firing. Myelinated impulses jump from node to node.");
            }
            Scale::Enzymes => {
                use ad_atomos::sim::enzymes::{Bound, Small};
                let e = &world.enzymes;
                let d = e.data();
                let top = d.kcat * e.enzymes.len() as f64;
                rows(ui, "read_enzymes", |ui| {
                    row(ui, "Enzyme", d.name.to_string());
                    row(ui, "Substrate left", format!("{} ({:.1} µM)", e.count(Small::Substrate), e.molar(Small::Substrate) * 1e6));
                    row(ui, "Product made", e.count(Small::Product).to_string());
                    row(ui, "Busy enzymes", format!("{} of {}", e.holding(Bound::Substrate), e.enzymes.len()));
                    row(ui, "Blocked enzymes", e.holding(Bound::Inhibitor).to_string());
                    row(ui, "Rate", format!("{:.3e} /s ({:.0}% of top speed)", e.rate(), e.rate() / top * 100.0));
                    row(ui, "Michaelis–Menten", format!("{:.3e} /s", e.predicted_rate()));
                });
                sparkline(ui, "Rate", &chart(0), "/s");
                sparkline(ui, "Substrate", &chart(1), "µM");
                small(ui, "Green: free enzyme. Lime: holding substrate. Purple: blocked. Orange: substrate. Blue: product.");
            }
            Scale::Reactions => {
                let c = &world.reactions;
                let r = c.reaction();
                let t = world.env().reactions.temperature_k;
                rows(ui, "read_reactions", |ui| {
                    row(ui, "Reaction", r.equation.to_string());
                    for m in world.env().reactions.reaction.species() {
                        row(ui, m.data().formula, c.count(m).to_string());
                    }
                    row(ui, "Pressure", format!("{:.3} bar", c.pressure_bar()));
                    row(ui, "Box", format!("{:.1} nm wide", c.half_m() * 2e9));
                    row(ui, "Q / K", format!("{:.3}", c.quotient() / r.kc(t)));
                    row(ui, "ΔH°", format!("{:+.1} kJ/mol", r.enthalpy_j() / 1e3));
                    row(ui, "Reactions", format!("{} forward, {} back", c.forward_events, c.reverse_events));
                });
                let species = world.env().reactions.reaction.species();
                let last = *species.last().expect("a reaction has species");
                sparkline(ui, species[0].data().formula, &chart(0), "");
                sparkline(ui, last.data().formula, &chart(1), "");
                small(ui, "Q / K below 1: the reaction runs forward; above 1: backward; at 1: equilibrium.");
            }
            Scale::Dna => {
                let d = &world.dna;
                let g = dna::geometry(world.env().dna.form);
                rows(ui, "read_dna", |ui| {
                    row(ui, "Base pairs", d.sequence().len().to_string());
                    row(ui, "Length", format!("{:.2} nm", d.length_m() * 1e9));
                    row(ui, "Width", format!("{:.2} nm", g.radius_m * 2e9));
                    row(ui, "Twist per pair", format!("{:+.1}°", g.twist.to_degrees()));
                    row(ui, "G and C", format!("{:.0} %", d.gc_fraction() * 100.0));
                    row(ui, "Melts near", format!("{:.1} °C", d.melting_c()));
                    row(ui, "Come apart", format!("{:.1} %", d.open * 100.0));
                });
                sparkline(ui, "Come apart", &chart(0), "%");
                ui.horizontal(|ui| {
                    for base in *b"ATGC" {
                        let c = super::retro::Look::Base(base).color().to_srgba().to_u8_array();
                        let color = egui::Color32::from_rgb(c[0], c[1], c[2]);
                        ui.label(egui::RichText::new((base as char).to_string()).strong().color(color));
                    }
                });
            }
            Scale::Atoms => {
                let a = &world.atoms;
                rows(ui, "read_atoms", |ui| {
                    row(ui, "Atoms", a.atoms.len().to_string());
                    row(ui, "Temperature", format!("{:.1} K", a.temperature_k()));
                    row(ui, "Motion energy", format!("{:.2} zJ", a.kinetic_j() * 1e21));
                    row(ui, "Bond energy", format!("{:.2} zJ", a.potential_j() * 1e21));
                    row(ui, "Total energy", format!("{:.2} zJ", a.total_j() * 1e21));
                    row(ui, "σ", format!("{:.3} Å", a.params().sigma_m * 1e10));
                });
                sparkline(ui, "Temperature", &chart(0), "K");
                sparkline(ui, "Bond energy", &chart(1), "zJ");
                small(ui, "Lines join neighbouring atoms; they are not chemical bonds.");
            }
        });
    Ok(())
}

// ---------------------------------------------------------------------------
// Navigate, settings, help
// ---------------------------------------------------------------------------

pub fn nav_window(
    mut contexts: EguiContexts,
    mut cam: Query<&mut PanOrbitCamera, With<MainCamera>>,
    mut vs: ResMut<ViewState>,
    editor: Res<Editor>,
    world: Res<SimWorld>,
    settings: Res<Settings>,
) -> Result {
    let ctx = contexts.ctx_mut()?.clone();
    let Ok(mut c) = cam.single_mut() else {
        return Ok(());
    };
    egui::Window::new("Navigate")
        .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -8.0])
        .resizable(false)
        .show(&ctx, |ui| {
            ui.horizontal(|ui| {
                ui.monospace(format!("{:>6.1} {}", c.target_radius, world.scale.unit()));
                let mut r = c.target_radius;
                let zoom = egui::Slider::new(&mut r, 0.5..=3000.0)
                    .logarithmic(true)
                    .show_value(false);
                if ui.add(zoom).changed() {
                    c.target_radius = r;
                }
                if ui
                    .button("Focus")
                    .on_hover_text(settings.key_label(Action::FocusSelection))
                    .clicked()
                {
                    focus_selection(&mut vs, &editor, &world, &mut c);
                }
                if ui
                    .button("Reset")
                    .on_hover_text(settings.key_label(Action::ResetView))
                    .clicked()
                {
                    vs.reframe = true;
                }
            });
            let (orbit, pan) = match settings.mouse {
                MouseScheme::LeftOrbit => ("left", "right"),
                MouseScheme::RightOrbit => ("right", "middle"),
            };
            small(
                ui,
                format!(
                    "scroll zoom · {orbit}-drag orbit · {pan}-drag pan · Shift fine · Alt fast"
                ),
            );
        });
    Ok(())
}

pub fn settings_window(
    mut contexts: EguiContexts,
    mut settings: ResMut<Settings>,
    mut windows: ResMut<Windows>,
    mut message: Local<String>,
) -> Result {
    if !windows.settings {
        windows.rebinding = None;
        return Ok(());
    }
    let ctx = contexts.ctx_mut()?.clone();
    let mut open = true;
    let mut s = settings.clone();
    egui::Window::new("Settings")
        .open(&mut open)
        .default_pos([420.0, 90.0])
        .default_size([480.0, 600.0])
        .vscroll(true)
        .show(&ctx, |ui| {
            heading(ui, "Camera");
            rows(ui, "camera", |ui| {
                slider(ui, "Zoom speed", &mut s.zoom_speed, 0.05..=10.0, "×");
                slider(ui, "Pan speed", &mut s.pan_speed, 0.05..=10.0, "×");
                slider(ui, "Orbit speed", &mut s.orbit_speed, 0.05..=10.0, "×");
                slider(ui, "Shift (fine)", &mut s.fine_factor, 0.01..=1.0, "×");
                slider(ui, "Alt (fast)", &mut s.fast_factor, 1.0..=50.0, "×");
                slider(ui, "Smoothness", &mut s.smoothness, 0.0..=0.95, "");
                ui.label("Mouse");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut s.mouse, MouseScheme::LeftOrbit, "Left orbit, right pan");
                    ui.selectable_value(&mut s.mouse, MouseScheme::RightOrbit, "Right orbit, middle pan");
                });
                ui.end_row();
                ui.label("");
                ui.checkbox(&mut s.invert_zoom, "Invert scroll zoom");
                ui.end_row();
            });
            ui.separator();
            small(ui, "Click a key, then press the new one. Hold Ctrl or Shift for a combination; Esc cancels.");
            egui::Grid::new("binds").num_columns(3).striped(true).show(ui, |ui| {
                let mut group = "";
                for &a in Action::ALL {
                    if a.group() != group {
                        group = a.group();
                        ui.label(egui::RichText::new(group).strong().color(ACCENT));
                        ui.end_row();
                    }
                    ui.label(a.label());
                    let waiting = windows.rebinding == Some(a);
                    let text = if waiting { "press a key…".into() } else { s.key_label(a) };
                    if ui.add(egui::Button::new(text).selected(waiting)).clicked() {
                        windows.rebinding = if waiting { None } else { Some(a) };
                    }
                    if ui.small_button("reset").clicked() {
                        s.binds.remove(&a);
                        s.fill_missing();
                    }
                    ui.end_row();
                }
            });
            for (a, b) in s.conflicts() {
                let text = format!("\"{}\" and \"{}\" both use {}", a.label(), b.label(), s.key_label(a));
                ui.colored_label(WARNING, text);
            }
            ui.separator();
            if ui.button("Reset everything to defaults").clicked() {
                s = Settings::default();
            }
            small(ui, format!("Saved automatically to {}", settings_path().display()));
            if !message.is_empty() {
                ui.colored_label(WARNING, &*message);
            }
        });
    if *settings != s {
        *settings = s;
        *message = match settings.save() {
            Ok(()) => String::new(),
            Err(e) => format!("Could not save settings: {e}"),
        };
    }
    windows.settings = open;
    Ok(())
}

/// The guided tour: opens by itself on first launch, and from the Tutorial button.
#[allow(clippy::too_many_arguments)]
pub fn tutorial_window(
    mut contexts: EguiContexts,
    mut windows: ResMut<Windows>,
    mut settings: ResMut<Settings>,
    mut world: ResMut<SimWorld>,
    mut editor: ResMut<Editor>,
    mut vs: ResMut<ViewState>,
    shot: Option<Res<super::shot::ShotConfig>>,
    mut started: Local<bool>,
) -> Result {
    if !*started {
        *started = true;
        if !settings.tutorial_done && shot.is_none() {
            windows.tutorial = Some(0);
        }
    }
    let Some(at) = windows.tutorial else {
        return Ok(());
    };
    let steps = ad_atomos::sim::tutorial::steps();
    let at = at.min(steps.len() - 1);
    let step = &steps[at];
    let last = at + 1 == steps.len();
    let ctx = contexts.ctx_mut()?.clone();
    let mut open = true;
    let mut next = Some(at);
    let mut show_me = false;
    egui::Window::new(format!("Tutorial — {} of {}", at + 1, steps.len()))
        .id(egui::Id::new("tutorial"))
        .open(&mut open)
        .collapsible(false)
        // Bottom centre: always on screen, whatever the window size, and clear of
        // the Environment and Inspector panels.
        .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -16.0])
        .default_width(400.0)
        .show(&ctx, |ui| {
            ui.heading(step.title);
            ui.label(step.body);
            if !step.app.is_empty() {
                ui.label(step.app);
            }
            ui.separator();
            ui.horizontal(|ui| {
                if at > 0 && ui.button("◀ Back").clicked() {
                    next = Some(at - 1);
                }
                if step.preset.is_some() && ui.button("Show me").clicked() {
                    show_me = true;
                }
                if ui.button(if last { "Finish" } else { "Next ▶" }).clicked() {
                    next = if last { None } else { Some(at + 1) };
                }
                if !last && ui.button("Skip the tour").clicked() {
                    next = None;
                }
            });
        });
    if show_me {
        let name = step.preset.unwrap_or_default();
        if let Some(p) = presets::all().into_iter().find(|p| p.name == name) {
            let (world, editor, vs) = (&mut **world, &mut *editor, &mut *vs);
            presets::apply_preset(&mut editor.env, &p);
            show_scale(world, editor, vs, p.scale);
            world.apply(editor.env.clone());
            world.restart();
        }
    }
    if !open {
        next = None;
    }
    if next.is_none() && !settings.tutorial_done {
        settings.tutorial_done = true;
        let _ = settings.save();
    }
    windows.tutorial = next;
    Ok(())
}

pub fn help_window(
    mut contexts: EguiContexts,
    mut vs: ResMut<ViewState>,
    settings: Res<Settings>,
) -> Result {
    if !vs.show_help {
        return Ok(());
    }
    let ctx = contexts.ctx_mut()?.clone();
    let k = |a| settings.key_label(a);
    let mut open = true;
    egui::Window::new("Help")
        .open(&mut open)
        .default_pos([480.0, 120.0])
        .default_width(460.0)
        .show(&ctx, |ui| {
            heading(ui, "Eight worlds");
            ui.label(format!(
                "Press {}, {}, {}, {}, {}, {}, {} and {} for microbes, DNA, atoms, reactions, neurons, enzymes, axons and the brain. Each is its own model with its own clock. Hover over anything to see what it is and what it is doing.",
                k(Action::ShowMicrobes),
                k(Action::ShowDna),
                k(Action::ShowAtoms),
                k(Action::ShowReactions),
                k(Action::ShowNeurons),
                k(Action::ShowEnzymes),
                k(Action::ShowAxon),
                k(Action::ShowBrain)
            ));
            heading(ui, "Set up an environment");
            ui.label("Use the Environment window: start from a preset, change anything, then Save. Drop a saved file on the window to open it.");
            heading(ui, "Build");
            ui.label(format!(
                "Add objects from the Environment window. In build mode ({}), click an object and drag its arrows. {} moves, {} resizes, {} deletes, {} undoes.",
                k(Action::Build),
                k(Action::ToolMove),
                k(Action::ToolScale),
                k(Action::Delete),
                k(Action::Undo)
            ));
            heading(ui, "Time");
            ui.label(format!(
                "{} pauses; {} and {} change speed; {} starts again. \"Run for\" runs an exact time, even when paused.",
                k(Action::Pause),
                k(Action::WarpSlower),
                k(Action::WarpFaster),
                k(Action::Restart)
            ));
            ui.separator();
            small(ui, "Simplified teaching models: not for research or medical decisions.");
        });
    vs.show_help = open;
    Ok(())
}
