//! The Bevy app. It owns NO physics: each frame it
//!   1. applies environment edits to the simulation and advances it,
//!   2. moves meshes to where the simulation says things are,
//!   3. draws the egui panels that read results and edit the environment.
//!
//! Modules:
//!   retro    — low-poly flat-shaded meshes and tiny textures
//!   micro    — draws cells, DNA, atoms, placed objects, trails and the backdrop
//!   builder  — click, drag and resize placed objects
//!   ui       — all egui windows
//!   settings — key bindings and camera control (settings.json)
//!   icon     — window / taskbar icon
//!   shot     — `--screenshot` command-line mode for visual checks

mod builder;
mod hover;
mod icon;
mod micro;
mod retro;
mod settings;
mod shot;
mod ui;

use ad_atomos::sim::environment::{Environment, Scale};
use ad_atomos::sim::units::{ANGSTROM, MICROMETRE, NANOMETRE};
use ad_atomos::sim::vector::Vector3;
use ad_atomos::sim::world::World;
use bevy::prelude::*;
use bevy::render::view::Msaa;
use bevy::window::{FileDragAndDrop, PresentMode, WindowPlugin};
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};
use bevy_panorbit_camera::{PanOrbitCamera, PanOrbitCameraPlugin};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The single simulation world.
#[derive(Resource, Deref, DerefMut)]
pub struct SimWorld(pub World);

/// What the user is looking at (not physics).
#[derive(Resource)]
pub struct ViewState {
    pub show_trails: bool,
    pub show_labels: bool,
    pub show_box: bool,
    /// Dissolved sugar and repellent (microbes).
    pub show_clouds: bool,
    /// Explain whatever the pointer is over.
    pub show_explain: bool,
    pub show_help: bool,
    /// Set when the camera should jump to a sensible place.
    pub reframe: bool,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            show_trails: true,
            show_labels: true,
            show_box: true,
            show_clouds: true,
            show_explain: true,
            show_help: false,
            reframe: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Move,
    Scale,
}

/// The environment being edited, with undo.
#[derive(Resource)]
pub struct Editor {
    pub env: Environment,
    committed: Environment,
    undo: Vec<Environment>,
    redo: Vec<Environment>,
    pub building: bool,
    pub selected: Option<u32>,
    pub tool: Tool,
    /// Grid step for dragging, in the scale's unit. 0 = off.
    pub snap: f64,
    /// An edit is still in progress, so don't record an undo step yet.
    pub dragging: bool,
    pub message: String,
}

impl Editor {
    pub fn new(env: Environment) -> Self {
        Self {
            committed: env.clone(),
            env,
            undo: Vec::new(),
            redo: Vec::new(),
            building: false,
            selected: None,
            tool: Tool::Move,
            snap: 1.0,
            dragging: false,
            message: String::new(),
        }
    }

    /// Record an undo step if the environment changed. Called once per frame.
    fn commit(&mut self) {
        if !self.dragging && self.env != self.committed {
            let before = std::mem::replace(&mut self.committed, self.env.clone());
            self.undo.push(before);
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn undo(&mut self) {
        self.commit();
        if let Some(env) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.env, env));
            self.committed = self.env.clone();
        }
    }
    pub fn redo(&mut self) {
        self.commit();
        if let Some(env) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.env, env));
            self.committed = self.env.clone();
        }
    }
}

/// Show another scale. Undo does not change which scale is shown.
pub fn show_scale(world: &mut World, editor: &mut Editor, vs: &mut ViewState, scale: Scale) {
    if world.scale != scale {
        world.set_scale(scale);
        editor.selected = None;
        editor.message.clear();
    }
    vs.reframe = true;
}

/// Metres per display unit: what you see is µm, nm or Å.
pub fn unit_m(scale: Scale) -> f64 {
    match scale {
        Scale::Microbes | Scale::Neurons => MICROMETRE,
        Scale::Dna | Scale::Enzymes => NANOMETRE,
        Scale::Atoms | Scale::Reactions => ANGSTROM,
        Scale::Axon => 1e-3,
        Scale::Brain => 1e-2,
    }
}

/// Simulation position (metres) → display position.
pub fn to_display(p: Vector3, scale: Scale) -> Vec3 {
    let u = unit_m(scale);
    Vec3::new((p.x / u) as f32, (p.y / u) as f32, (p.z / u) as f32)
}

#[derive(Component)]
pub struct MainCamera;

pub fn run() {
    let shot = shot::ShotConfig::from_args();
    let env = Environment::default();
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Ad Atomos — a microscopic world simulator".into(),
            // Linux desktops match this with the .desktop file, so the pinned icon
            // and the running window are the same taskbar entry.
            name: Some("ad-atomos".into()),
            resolution: (1600, 900).into(),
            present_mode: PresentMode::AutoVsync,
            ..default()
        }),
        ..default()
    }))
    .add_plugins(EguiPlugin::default())
    .add_plugins(PanOrbitCameraPlugin)
    .insert_resource(SimWorld(World::new(env.clone())))
    .insert_resource(Editor::new(env))
    .insert_resource(ViewState::default())
    .insert_resource(settings::Settings::load())
    .init_resource::<settings::Windows>()
    .init_resource::<micro::Trails>()
    .init_resource::<ui::History>()
    .add_systems(Startup, (retro::setup, micro::setup, setup_camera).chain())
    .add_systems(
        Update,
        (
            icon::set_window_icon,
            icon::fit_small_screen,
            file_drop,
            settings::capture_rebind,
            settings::controls,
            builder::input,
            step_simulation,
            ui::record_history,
            frame_camera,
            micro::sync_scene,
            micro::update_backdrop,
            micro::draw_lines,
            builder::draw_handles,
        )
            .chain(),
    )
    .add_systems(
        EguiPrimaryContextPass,
        (
            ui::setup_style,
            ui::top_bar,
            ui::environment_window,
            ui::inspector,
            ui::nav_window,
            ui::settings_window,
            ui::help_window,
            ui::tutorial_window,
            micro::draw_labels,
            hover::hover,
        )
            .chain(),
    );
    if let Some(cfg) = shot {
        app.insert_resource(cfg)
            .add_systems(Update, shot::driver.before(step_simulation));
    }
    app.run();
}

fn setup_camera(mut commands: Commands) {
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            near: 0.01,
            far: 1.0e5,
            fov: 50f32.to_radians(),
            ..default()
        }),
        // No anti-aliasing: hard pixel edges are part of the retro look.
        Msaa::Off,
        Transform::from_xyz(90.0, 75.0, 130.0).looking_at(Vec3::ZERO, Vec3::Y),
        PanOrbitCamera {
            zoom_lower_limit: 0.5,
            zoom_upper_limit: Some(3000.0),
            ..default()
        },
    ));
}

fn step_simulation(time: Res<Time>, mut world: ResMut<SimWorld>, mut editor: ResMut<Editor>) {
    editor.env.sanitize();
    if editor.env != *world.env() {
        world.apply(editor.env.clone());
    }
    editor.commit();
    world.advance(time.delta_secs_f64(), Duration::from_millis(12));
}

/// Half the size of what is shown, in display units.
pub fn extent(world: &World) -> f32 {
    match world.scale {
        Scale::Microbes => {
            let h = world.env().microbes.half_size_um;
            h.into_iter().fold(0.0, f64::max) as f32
        }
        Scale::Dna => ((world.dna.length_m() / NANOMETRE) as f32 * 0.5).max(3.0),
        Scale::Atoms => {
            use ad_atomos::sim::environment::Boundary;
            if world.env().atoms.boundary == Boundary::Open {
                let far = world.atoms.atoms.iter().map(|a| a.position_m.length());
                (far.fold(0.0, f64::max) / ANGSTROM).clamp(6.0, 60.0) as f32
            } else {
                (world.atoms.half_m / ANGSTROM) as f32
            }
        }
        Scale::Reactions => (world.reactions.half_m() / ANGSTROM) as f32,
        Scale::Neurons => world.env().neurons.half_size_um as f32,
        Scale::Enzymes => (world.enzymes.half_m() / NANOMETRE) as f32,
        Scale::Axon => (world.axon.length_m() * 1e3 / 2.0) as f32,
        Scale::Brain => 8.0,
    }
}

fn frame_camera(
    mut vs: ResMut<ViewState>,
    mut cam: Query<&mut PanOrbitCamera, With<MainCamera>>,
    world: Res<SimWorld>,
) {
    if !vs.reframe {
        return;
    }
    let Ok(mut c) = cam.single_mut() else { return };
    vs.reframe = false;
    c.target_focus = Vec3::ZERO;
    c.target_radius = extent(&world) * 3.4;
    c.target_pitch = if world.scale == Scale::Dna { 0.1 } else { 0.4 };
    c.target_yaw = 0.6;
    if world.scale == Scale::Brain {
        // From the left and a little in front: the modelled half faces the camera,
        // with the spinal cord and hand below.
        c.target_focus = Vec3::new(-1.0, -2.5, 0.5);
        c.target_yaw = -1.15;
        c.target_pitch = 0.2;
    }
    c.force_update = true;
}

/// Load an environment file and show it.
pub fn open_environment(path: &Path, editor: &mut Editor, world: &mut World, vs: &mut ViewState) {
    match Environment::load(path) {
        Ok(env) => {
            let scale = env.scale;
            let name = env.name.clone();
            editor.env = env;
            show_scale(world, editor, vs, scale);
            editor.selected = None;
            editor.message = format!("Opened \"{name}\".");
        }
        Err(e) => editor.message = e,
    }
}

/// Dropping an environment file on the window opens it.
fn file_drop(
    mut drops: MessageReader<FileDragAndDrop>,
    mut editor: ResMut<Editor>,
    mut world: ResMut<SimWorld>,
    mut vs: ResMut<ViewState>,
) {
    for drop in drops.read() {
        if let FileDragAndDrop::DroppedFile { path_buf, .. } = drop {
            open_environment(path_buf, &mut editor, &mut world, &mut vs);
        }
    }
}

/// Where settings and saved environments live: the usual per-user folder of each
/// system, never the install folder. AD_ATOMOS_DATA_DIR overrides it.
pub fn data_dir() -> PathBuf {
    let var = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    if let Some(dir) = var("AD_ATOMOS_DATA_DIR") {
        return dir;
    }
    let base = if cfg!(windows) {
        var("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local/share")))
    };
    base.unwrap_or_else(|| PathBuf::from(".")).join("Ad Atomos")
}

pub fn environments_dir() -> PathBuf {
    data_dir().join("environments")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_and_redo_walk_through_edits() {
        let mut e = Editor::new(Environment::default());
        let first = e.env.microbes.population;
        e.env.microbes.population = 3;
        e.commit();
        e.dragging = true;
        e.env.microbes.population = 4;
        e.commit();
        e.env.microbes.population = 5;
        e.dragging = false;
        e.commit();
        e.undo();
        assert_eq!(e.env.microbes.population, 3, "a drag is one undo step");
        e.undo();
        assert_eq!(e.env.microbes.population, first);
        assert!(!e.can_undo());
        e.redo();
        e.redo();
        assert_eq!(e.env.microbes.population, 5);
        assert!(!e.can_redo());
    }
}
