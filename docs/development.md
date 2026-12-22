---
layout: page
title: Development
permalink: /development/
---

## Code layout

```
src/sim/            no graphics; SI units; f64
  environment.rs    everything the user can set up; saving and loading
  presets.rs        ready-made environments
  microbes.rs  dna.rs  atoms.rs   the models
  world.rs          owns the models and their clocks
src/app/            Bevy + egui; never computes physics
  micro.rs          draws the scene
  retro.rs          low-poly meshes and tiny textures
  builder.rs        selecting and dragging objects
  ui.rs             all windows
  settings.rs       key bindings and camera
  icon.rs  shot.rs  window icon; screenshot mode
```

UI code edits `Editor::env`. Once a frame, `step_simulation` passes a changed
environment to `World::apply`, which updates the running models.

When adding a setting: add it to `environment.rs` with a default and a range in
`sanitize`, use it in the model, test it, add a control in `ui.rs`, and document it in
`environments.md` and `models.md`.

## Checks

```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

CI runs these on Windows, macOS and Linux. To check the visuals:

```
./run.sh --screenshot shot.png --view dna
./run.sh --screenshot shot.png --preset "Xenon crystal" --warp 10 --frames 300
```

A Bevy `target/` folder is several GB. If the project is in a synced folder such as
OneDrive, make a local `.cargo/config.toml` (ignored by git) that sets
`build.target-dir` to somewhere outside it.

## Releases

Set the version in `Cargo.toml`, then push a matching tag such as `v0.1.0`.
`release.yml` builds a Windows installer and ZIP, a macOS disk image (Apple silicon and
Intel) and a Linux archive, and publishes them. They are not code-signed, so Windows and
macOS warn the first time they are opened.

`scripts/make_icon.py` redraws the icon.

## Documentation site

`pages.yml` publishes `docs/` when it changes on the main branch. In the repository
settings, set **Pages → Source** to **GitHub Actions** first.
