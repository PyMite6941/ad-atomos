---
layout: page
title: Controls
permalink: /controls/
---

## Scene navigation

- **Left-drag:** orbit the camera
- **Right-drag:** pan the camera
- **Mouse wheel:** zoom
- **Home:** reset the camera

## Simulation

- **1 / 2 / 3:** switch between bacteria, DNA, and atoms
- **Space:** pause or resume the active model
- **Period / comma:** increase or decrease time warp
- Use the **Speed** slider or **Set speed** field for a value from `0.1×` to
  `100×`.
- Enter a duration in seconds in **Advance (s)** and press **Run** to advance
  the active model directly. Scientific notation is accepted. For atoms, try
  `1e-12` seconds (one picosecond).
- **Reset model** resets the active model, not the camera.

## Model inputs

### Bacteria

Set the population to an integer from 1 to 64. New agents are seeded
deterministically. The model uses a reflecting simulation box and a simple
soft-contact rule.

### DNA

Edit the sequence with letters `A`, `T`, `G`, and `C` (1–64 bases), then choose
**Apply sequence**. The sequence colors the idealized helix; it does not change
the structural parameters or run a folding model.

### Atoms

The live simulation uses 2 femtosecond integration steps. Its speed control
changes how many steps are requested per wall-clock second; any work that
exceeds a frame budget remains queued rather than being skipped.
