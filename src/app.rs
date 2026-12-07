use ad_atomos::sim::{
    Scale, Simulation, Vector3, ARGON_SIGMA_M, BACTERIA_BOX_HALF_WIDTH_M,
    BACTERIA_INTERACTION_DIAMETER_M, BACTERIA_SPEED_M_S, MAX_BACTERIA,
};
use bevy::light::GlobalAmbientLight;
use bevy::prelude::*;
use bevy::render::view::Msaa;
use bevy::window::{PresentMode, WindowPlugin};
use bevy_egui::{egui, EguiContexts, EguiPlugin, EguiPrimaryContextPass};
use bevy_panorbit_camera::{PanOrbitCamera, PanOrbitCameraPlugin};

const BACTERIA_DISPLAY_SCALE: f64 = 2.0e5;
const DNA_DISPLAY_SCALE: f64 = 1.0e9;
const ATOM_DISPLAY_SCALE: f64 = 1.0e10;
const MAX_DNA_BASE_PAIRS: usize = 64;

#[derive(Resource)]
struct Session {
    simulation: Simulation,
    duration_input: String,
    speed_input: String,
    population_input: String,
    dna_input: String,
    message: String,
}

impl Default for Session {
    fn default() -> Self {
        let simulation = Simulation::default();
        Self {
            population_input: simulation.bacteria.agents.len().to_string(),
            dna_input: simulation.dna.sequence.clone(),
            simulation,
            duration_input: "1e-2".into(),
            speed_input: "1".into(),
            message: String::new(),
        }
    }
}

#[derive(Resource)]
struct Palette {
    dna_bases: [Handle<StandardMaterial>; 4],
}

#[derive(Component)]
struct MainCamera;

#[derive(Component)]
struct SceneTag(Scale);

#[derive(Component)]
struct BacteriumVisual(usize);

#[derive(Component)]
struct DnaBaseVisual {
    index: usize,
    strand: usize,
}

#[derive(Component)]
struct AtomVisual(usize);

#[derive(Component)]
enum BondVisual {
    DnaBackbone { index: usize, strand: usize },
    DnaPair { index: usize },
    ArgonPair { first: usize, second: usize },
}

pub fn run() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Ad Atomos | Micro-world workbench".into(),
                resolution: (1500, 920).into(),
                present_mode: PresentMode::AutoVsync,
                ..default()
            }),
            ..default()
        }))
        .add_plugins(EguiPlugin::default())
        .add_plugins(PanOrbitCameraPlugin)
        .insert_resource(ClearColor(Color::srgb(0.012, 0.019, 0.032)))
        .insert_resource(Session::default())
        .add_systems(Startup, setup_scene)
        .add_systems(
            Update,
            (keyboard_controls, advance_simulation, sync_scene).chain(),
        )
        .add_systems(EguiPrimaryContextPass, control_panel)
        .run();
}

fn setup_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(GlobalAmbientLight {
        color: Color::WHITE,
        brightness: 180.0,
        affects_lightmapped_meshes: true,
    });

    commands.spawn((
        MainCamera,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            near: 0.01,
            far: 1.0e6,
            ..default()
        }),
        Msaa::Off,
        Transform::from_xyz(0.0, 5.0, 16.0).looking_at(Vec3::ZERO, Vec3::Y),
        PanOrbitCamera {
            zoom_lower_limit: 0.15,
            ..default()
        },
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 4_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(-6.0, 9.0, 7.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    let sphere_mesh = meshes.add(Sphere::new(1.0).mesh().uv(20, 12));
    let bond_mesh = meshes.add(Cylinder::new(0.035, 1.0));
    let bacterium_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.29, 0.86, 0.67),
        perceptual_roughness: 0.85,
        ..default()
    });
    let atom_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.75, 0.72, 0.96),
        metallic: 0.12,
        perceptual_roughness: 0.32,
        ..default()
    });
    let bond_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.58, 0.68, 0.8),
        perceptual_roughness: 0.8,
        ..default()
    });
    let dna_bases = [
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.94, 0.39, 0.32),
            ..default()
        }),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.35, 0.68, 0.95),
            ..default()
        }),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.97, 0.73, 0.31),
            ..default()
        }),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.46, 0.82, 0.53),
            ..default()
        }),
    ];
    commands.insert_resource(Palette {
        dna_bases: dna_bases.clone(),
    });

    for index in 0..MAX_BACTERIA {
        commands.spawn((
            SceneTag(Scale::Bacteria),
            BacteriumVisual(index),
            Mesh3d(sphere_mesh.clone()),
            MeshMaterial3d(bacterium_material.clone()),
            Transform::from_scale(Vec3::new(0.24, 0.10, 0.10)),
            Visibility::Hidden,
        ));
    }

    for index in 0..MAX_DNA_BASE_PAIRS {
        for strand in 0..2 {
            commands.spawn((
                SceneTag(Scale::Dna),
                DnaBaseVisual { index, strand },
                Mesh3d(sphere_mesh.clone()),
                MeshMaterial3d(dna_bases[0].clone()),
                Transform::from_scale(Vec3::splat(0.12)),
                Visibility::Hidden,
            ));
        }
        commands.spawn((
            SceneTag(Scale::Dna),
            BondVisual::DnaPair { index },
            Mesh3d(bond_mesh.clone()),
            MeshMaterial3d(bond_material.clone()),
            Transform::default(),
            Visibility::Hidden,
        ));
        if index + 1 < MAX_DNA_BASE_PAIRS {
            for strand in 0..2 {
                commands.spawn((
                    SceneTag(Scale::Dna),
                    BondVisual::DnaBackbone { index, strand },
                    Mesh3d(bond_mesh.clone()),
                    MeshMaterial3d(bond_material.clone()),
                    Transform::default(),
                    Visibility::Hidden,
                ));
            }
        }
    }

    let argon = ad_atomos::sim::ArgonSimulation::default();
    for index in 0..argon.atoms.len() {
        commands.spawn((
            SceneTag(Scale::Atoms),
            AtomVisual(index),
            Mesh3d(sphere_mesh.clone()),
            MeshMaterial3d(atom_material.clone()),
            Transform::from_scale(Vec3::splat(0.19)),
            Visibility::Hidden,
        ));
        for second in 0..index {
            commands.spawn((
                SceneTag(Scale::Atoms),
                BondVisual::ArgonPair {
                    first: second,
                    second: index,
                },
                Mesh3d(bond_mesh.clone()),
                MeshMaterial3d(bond_material.clone()),
                Transform::default(),
                Visibility::Hidden,
            ));
        }
    }
}

fn advance_simulation(time: Res<Time>, mut session: ResMut<Session>) {
    session.simulation.advance_frame(time.delta_secs_f64());
}

fn keyboard_controls(
    keys: Res<ButtonInput<KeyCode>>,
    mut contexts: EguiContexts,
    mut session: ResMut<Session>,
    mut camera: Query<&mut PanOrbitCamera, With<MainCamera>>,
) {
    if contexts
        .ctx_mut()
        .is_ok_and(|ctx| ctx.egui_wants_keyboard_input())
    {
        return;
    }
    if keys.just_pressed(KeyCode::Digit1) {
        session.simulation.scale = Scale::Bacteria;
    } else if keys.just_pressed(KeyCode::Digit2) {
        session.simulation.scale = Scale::Dna;
    } else if keys.just_pressed(KeyCode::Digit3) {
        session.simulation.scale = Scale::Atoms;
    }
    if keys.just_pressed(KeyCode::Space) {
        session.simulation.paused = !session.simulation.paused;
    }
    if keys.just_pressed(KeyCode::Period) || keys.just_pressed(KeyCode::Equal) {
        session.simulation.time_warp = (session.simulation.time_warp * 2.0).min(100.0);
        session.speed_input = format!("{:.3}", session.simulation.time_warp);
    }
    if keys.just_pressed(KeyCode::Comma) || keys.just_pressed(KeyCode::Minus) {
        session.simulation.time_warp = (session.simulation.time_warp * 0.5).max(0.1);
        session.speed_input = format!("{:.3}", session.simulation.time_warp);
    }
    if keys.just_pressed(KeyCode::Home) {
        if let Ok(mut camera) = camera.single_mut() {
            camera.target_focus = Vec3::ZERO;
            camera.target_radius = 16.0;
            camera.target_pitch = 0.25;
            camera.target_yaw = 0.0;
            camera.force_update = true;
        }
    }
}

fn control_panel(mut contexts: EguiContexts, mut session: ResMut<Session>) -> Result {
    let context = contexts.ctx_mut()?.clone();
    context.set_visuals(egui::Visuals::dark());

    egui::Window::new("Ad Atomos")
        .anchor(egui::Align2::LEFT_TOP, egui::vec2(12.0, 10.0))
        .title_bar(false)
        .resizable(false)
        .show(&context, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("AD ATOMOS")
                        .strong()
                        .size(19.0)
                        .color(egui::Color32::from_rgb(124, 211, 190)),
                );
                ui.separator();
                ui.label("MICRO-WORLD WORKBENCH");
                ui.label("Drag: orbit  ·  Right-drag: pan  ·  Scroll: zoom");
            });
        });

    egui::Window::new("Simulation workbench")
        .default_pos(egui::pos2(12.0, 58.0))
        .default_width(310.0)
        .resizable(false)
        .show(&context, |ui| {
        ui.heading("Scale");
        ui.horizontal(|ui| {
            for scale in Scale::ALL {
                if ui.selectable_label(session.simulation.scale == scale, scale.label()).clicked() {
                    session.simulation.scale = scale;
                }
            }
        });
        ui.small("Each view uses its own model and clock; display scale never changes model coordinates.");

        ui.separator();
        ui.heading("Timeline");
        ui.horizontal(|ui| {
            let label = if session.simulation.paused { "Resume" } else { "Pause" };
            if ui.button(label).clicked() {
                session.simulation.paused = !session.simulation.paused;
            }
            if ui.button("Reset model").clicked() {
                session.simulation.reset_current();
                session.dna_input = session.simulation.dna.sequence.clone();
                session.population_input = session.simulation.bacteria.agents.len().to_string();
                session.message.clear();
            }
        });
        ui.label(format!("Elapsed: {}", format_elapsed(&session.simulation)));
        ui.horizontal(|ui| {
            ui.label("Speed");
            let mut warp = session.simulation.time_warp;
            if ui.add(egui::Slider::new(&mut warp, 0.1..=100.0).logarithmic(true).suffix("×")).changed() {
                session.simulation.time_warp = warp;
                session.speed_input = format!("{warp:.3}");
            }
        });
        ui.horizontal(|ui| {
            ui.label("Set speed");
            ui.add(egui::TextEdit::singleline(&mut session.speed_input).desired_width(80.0));
            if ui.button("Apply").clicked() {
                match session.speed_input.trim().parse::<f64>() {
                    Ok(speed) if speed.is_finite() && (0.1..=100.0).contains(&speed) => {
                        session.simulation.time_warp = speed;
                        session.message.clear();
                    }
                    _ => session.message = "Speed must be between 0.1× and 100×.".into(),
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Advance (s)");
            ui.add(egui::TextEdit::singleline(&mut session.duration_input).desired_width(100.0));
            if ui.button("Run").clicked() {
                match session.duration_input.trim().parse::<f64>() {
                    Ok(seconds) => match session.simulation.advance_by(seconds) {
                        Ok(()) => session.message = format!("Advanced by {seconds:.3e} s."),
                        Err(error) => session.message = error.message().into(),
                    },
                    Err(_) => session.message = "Enter a finite duration in seconds (scientific notation is supported).".into(),
                }
            }
        });
        ui.small("Atoms advance in femtosecond steps. Try 1e-12 s for a short molecular interval.");

        match session.simulation.scale {
            Scale::Bacteria => bacteria_controls(ui, &mut session),
            Scale::Dna => dna_controls(ui, &mut session),
            Scale::Atoms => argon_summary(ui, &session.simulation),
        }

        if !session.message.is_empty() {
            ui.separator();
            ui.label(egui::RichText::new(&session.message).color(egui::Color32::from_rgb(255, 190, 110)));
        }
        ui.separator();
        ui.collapsing("Controls", |ui| {
            ui.label("1 / 2 / 3  —  bacteria / DNA / atoms");
            ui.label("Space  —  pause or resume");
            ui.label("Period / comma  —  faster / slower");
            ui.label("Home  —  reset camera");
            ui.label("Left-drag  —  orbit; right-drag  —  pan; wheel  —  zoom");
        });
    });

    Ok(())
}

fn bacteria_controls(ui: &mut egui::Ui, session: &mut Session) {
    ui.separator();
    ui.heading("Bacterial population");
    ui.label("E. coli-like agents · run-and-tumble · soft contact");
    ui.horizontal(|ui| {
        ui.label("Cells");
        ui.add(egui::TextEdit::singleline(&mut session.population_input).desired_width(70.0));
        if ui.button("Set").clicked() {
            match session.population_input.trim().parse::<usize>() {
                Ok(count) => match session.simulation.bacteria.set_population(count) {
                    Ok(()) => session.message.clear(),
                    Err(error) => session.message = error.message().into(),
                },
                Err(_) => session.message = SimulationErrorMessage::population(),
            }
        }
    });
    ui.small(format!(
        "Speed {:.1} µm/s · interaction diameter {:.1} µm",
        BACTERIA_SPEED_M_S * 1.0e6,
        BACTERIA_INTERACTION_DIAMETER_M * 1.0e6
    ));
    ui.small(format!(
        "Reflecting box: ±{:.0} µm",
        BACTERIA_BOX_HALF_WIDTH_M * 1.0e6
    ));
}

fn dna_controls(ui: &mut egui::Ui, session: &mut Session) {
    ui.separator();
    ui.heading("B-DNA structure");
    ui.label("Idealized double helix · edit base sequence");
    ui.add(
        egui::TextEdit::singleline(&mut session.dna_input)
            .desired_width(f32::INFINITY)
            .hint_text("A, T, G, C"),
    );
    if ui.button("Apply sequence").clicked() {
        match session.simulation.dna.set_sequence(&session.dna_input) {
            Ok(()) => {
                session.dna_input = session.simulation.dna.sequence.clone();
                session.message.clear();
            }
            Err(error) => session.message = error.message().into(),
        }
    }
    ui.small(format!(
        "{} base pairs · {}",
        session.simulation.dna.sequence.len(),
        session.simulation.dna.sequence
    ));
    ui.small("Structure only: no folding, transcription, or bond dynamics.");
}

fn argon_summary(ui: &mut egui::Ui, simulation: &Simulation) {
    ui.separator();
    ui.heading("Argon cluster");
    ui.label(format!(
        "{} atoms · pairwise Lennard–Jones potential",
        simulation.argon.atoms.len()
    ));
    ui.label(format!(
        "Total energy: {:.3e} J",
        simulation.argon.total_energy_j()
    ));
    ui.small(format!(
        "σ = {:.3} Å · ε/kB = 119.8 K",
        ARGON_SIGMA_M * 1.0e10
    ));
    ui.small("Velocity-Verlet integrator · 2 fs fixed step · isolated 8-atom cluster.");
}

struct SimulationErrorMessage;

impl SimulationErrorMessage {
    fn population() -> String {
        format!("Population must be between 1 and {MAX_BACTERIA} bacteria.")
    }
}

fn format_elapsed(simulation: &Simulation) -> String {
    match simulation.scale {
        Scale::Atoms => format!("{:.3} fs", simulation.elapsed_s() * 1.0e15),
        Scale::Bacteria => format!("{:.3} s", simulation.elapsed_s()),
        Scale::Dna => format!("{:.3} s", simulation.elapsed_s()),
    }
}

fn sync_scene(
    session: Res<Session>,
    palette: Res<Palette>,
    mut scene: Query<(
        &SceneTag,
        &mut Visibility,
        &mut Transform,
        Option<&BacteriumVisual>,
        Option<&DnaBaseVisual>,
        Option<&AtomVisual>,
        Option<&BondVisual>,
        Option<&mut MeshMaterial3d<StandardMaterial>>,
    )>,
) {
    for (tag, mut visibility, mut transform, bacterium, dna_base, atom, bond, material) in
        &mut scene
    {
        let mut visible = tag.0 == session.simulation.scale;
        if let Some(bacterium) = bacterium {
            if let Some(agent) = session.simulation.bacteria.agents.get(bacterium.0) {
                transform.translation = to_render(agent.position_m * BACTERIA_DISPLAY_SCALE);
                transform.rotation =
                    Quat::from_rotation_arc(Vec3::X, to_render(agent.heading).normalize_or_zero());
            } else {
                visible = false;
            }
        }
        if let Some(base) = dna_base {
            if let (Some(position), Some(letter)) = (
                session
                    .simulation
                    .dna
                    .base_position_m(base.index, base.strand),
                session.simulation.dna.sequence.as_bytes().get(base.index),
            ) {
                transform.translation = to_render(position * DNA_DISPLAY_SCALE);
                if let Some(mut material) = material {
                    let letter = if base.strand == 1 {
                        complement_base(*letter)
                    } else {
                        *letter
                    };
                    if let Some(index) = base_material_index(letter) {
                        *material = MeshMaterial3d(palette.dna_bases[index].clone());
                    }
                }
            } else {
                visible = false;
            }
        }
        if let Some(atom) = atom {
            if let Some(particle) = session.simulation.argon.atoms.get(atom.0) {
                transform.translation = to_render(particle.position_m * ATOM_DISPLAY_SCALE);
            } else {
                visible = false;
            }
        }
        if let Some(bond) = bond {
            let endpoints = match bond {
                BondVisual::DnaBackbone { index, strand } => {
                    let a = session.simulation.dna.base_position_m(*index, *strand);
                    let b = session.simulation.dna.base_position_m(*index + 1, *strand);
                    a.zip(b).map(|(a, b)| {
                        (
                            to_render(a * DNA_DISPLAY_SCALE),
                            to_render(b * DNA_DISPLAY_SCALE),
                        )
                    })
                }
                BondVisual::DnaPair { index } => {
                    let a = session.simulation.dna.base_position_m(*index, 0);
                    let b = session.simulation.dna.base_position_m(*index, 1);
                    a.zip(b).map(|(a, b)| {
                        (
                            to_render(a * DNA_DISPLAY_SCALE),
                            to_render(b * DNA_DISPLAY_SCALE),
                        )
                    })
                }
                BondVisual::ArgonPair { first, second } => {
                    let atoms = &session.simulation.argon.atoms;
                    atoms
                        .get(*first)
                        .zip(atoms.get(*second))
                        .and_then(|(a, b)| {
                            let distance = (a.position_m - b.position_m).length();
                            visible &= distance < 1.55 * ARGON_SIGMA_M;
                            Some((
                                to_render(a.position_m * ATOM_DISPLAY_SCALE),
                                to_render(b.position_m * ATOM_DISPLAY_SCALE),
                            ))
                        })
                }
            };
            if let Some((start, end)) = endpoints {
                set_segment(&mut transform, start, end);
            } else {
                visible = false;
            }
        }
        *visibility = if visible {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

fn to_render(position: Vector3) -> Vec3 {
    Vec3::new(position.x as f32, position.z as f32, -position.y as f32)
}

fn set_segment(transform: &mut Transform, start: Vec3, end: Vec3) {
    let offset = end - start;
    let length = offset.length();
    if length > f32::EPSILON {
        transform.translation = (start + end) * 0.5;
        transform.rotation = Quat::from_rotation_arc(Vec3::Y, offset / length);
        transform.scale = Vec3::new(1.0, length, 1.0);
    }
}

fn base_material_index(base: u8) -> Option<usize> {
    match base {
        b'A' => Some(0),
        b'T' => Some(1),
        b'G' => Some(2),
        b'C' => Some(3),
        _ => None,
    }
}

fn complement_base(base: u8) -> u8 {
    match base {
        b'A' => b'T',
        b'T' => b'A',
        b'G' => b'C',
        b'C' => b'G',
        _ => base,
    }
}
