//! Command-line screenshot mode, used to check the visuals automatically:
//!
//!   ad-atomos --screenshot out.png [--view microbes|dna|atoms] [--preset NAME]
//!             [--frames 120] [--warp 10] [--build ID] [--settings] [--help-window]
//!             [--hover X,Y]
//!
//! Waits `frames` frames (so the simulation runs), saves the window to `out.png`,
//! then exits. The exit code is 1 if no picture was written. `--hover` puts a
//! pretend pointer at window position X,Y, to show its hover explanation.

use super::settings::Windows;
use super::{Editor, SimWorld, ViewState, show_scale};
use ad_atomos::sim::environment::Scale;
use ad_atomos::sim::presets;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};

#[derive(Resource)]
pub struct ShotConfig {
    path: String,
    view: Option<String>,
    preset: Option<String>,
    frames: u32,
    warp: f64,
    build: Option<u32>,
    settings: bool,
    help: bool,
    /// Where to pretend the pointer is.
    pub hover: Option<Vec2>,
}

impl ShotConfig {
    pub fn from_args() -> Option<Self> {
        let args: Vec<String> = std::env::args().collect();
        let has = |k: &str| args.iter().any(|a| a == k);
        let get = |k: &str| {
            let i = args.iter().position(|a| a == k)?;
            args.get(i + 1).cloned()
        };
        Some(Self {
            path: get("--screenshot")?,
            view: get("--view"),
            preset: get("--preset"),
            frames: get("--frames").and_then(|s| s.parse().ok()).unwrap_or(120),
            warp: get("--warp").and_then(|s| s.parse().ok()).unwrap_or(1.0),
            build: get("--build").and_then(|s| s.parse().ok()),
            settings: has("--settings"),
            help: has("--help-window"),
            hover: get("--hover").and_then(|s| {
                let (x, y) = s.split_once(',')?;
                Some(Vec2::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
            }),
        })
    }
}

#[allow(clippy::too_many_arguments)]
pub fn driver(
    mut commands: Commands,
    cfg: Res<ShotConfig>,
    mut frame: Local<u32>,
    mut seen_at: Local<Option<u32>>,
    mut vs: ResMut<ViewState>,
    mut world: ResMut<SimWorld>,
    mut editor: ResMut<Editor>,
    mut windows: ResMut<Windows>,
    mut exit: MessageWriter<AppExit>,
) {
    *frame += 1;
    if *frame == 1 {
        // Remove an old file so "the file exists" really means this run wrote it.
        let _ = std::fs::remove_file(&cfg.path);
    }
    if *frame == 2 {
        world.warp = cfg.warp;
        if let Some(name) = &cfg.preset {
            match presets::all().iter().find(|p| p.name == *name) {
                Some(p) => {
                    presets::apply_preset(&mut editor.env, p);
                    show_scale(&mut world, &mut editor, &mut vs, p.scale);
                }
                None => error!("no preset called {name}"),
            }
        }
        let scale = match cfg.view.as_deref() {
            Some("microbes") => Some(Scale::Microbes),
            Some("dna") => Some(Scale::Dna),
            Some("atoms") => Some(Scale::Atoms),
            Some("reactions") => Some(Scale::Reactions),
            Some("neurons") => Some(Scale::Neurons),
            Some("enzymes") => Some(Scale::Enzymes),
            Some("axon") => Some(Scale::Axon),
            Some("brain") => Some(Scale::Brain),
            _ => None,
        };
        if let Some(scale) = scale {
            show_scale(&mut world, &mut editor, &mut vs, scale);
        }
        editor.building = cfg.build.is_some();
        editor.selected = cfg.build;
        windows.settings = cfg.settings;
        vs.show_help = cfg.help;
    }
    if *frame == cfg.frames {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(cfg.path.clone()));
    }
    // The file can appear before it is fully written, so wait a little after it does.
    if *frame > cfg.frames && seen_at.is_none() && std::path::Path::new(&cfg.path).exists() {
        *seen_at = Some(*frame);
    }
    if seen_at.is_some_and(|s| *frame >= s + 10) {
        exit.write(AppExit::Success);
    } else if *frame > cfg.frames + 600 {
        error!("screenshot {} was not written", cfg.path);
        exit.write(AppExit::error());
    }
}
