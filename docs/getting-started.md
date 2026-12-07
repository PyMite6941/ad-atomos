---
layout: page
title: Getting started
permalink: /getting-started/
---

## Requirements

- Rust stable and Cargo
- A graphics driver that supports Bevy's 3D renderer

## Build and launch

From the repository root:

```powershell
cargo run
```

The app opens on the bacterial simulation. Select another scale with the
buttons or press `1`, `2`, or `3`.

## Run the tests

```powershell
cargo test
```

The model tests cover reproducible bacterial motion and bounds, DNA geometry
and sequence validation, argon force behavior and energy drift, pause behavior,
and bounded manual stepping.

## Project layout

```text
src/
  lib.rs       simulation library entry point
  sim/         SI-unit models and model tests
  app.rs       Bevy rendering, camera, inputs, and workbench UI
docs/          GitHub Pages documentation source
```

See [Development]({{ '/development/' | relative_url }}) for the architecture boundary and model
change checklist.
