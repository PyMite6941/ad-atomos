---
layout: page
title: Simulation models
permalink: /models/
---

## Architecture

`src/sim/` is a plain Rust library with `f64` state in SI units. The Bevy app in
`src/app.rs` advances the selected model, maps its coordinates to display
units, and exposes controls. Display scale never feeds back into the model.
Each scale keeps its own state and clock; switching scales does not imply
physical coupling between them.

The live atomic view uses fixed velocity-Verlet steps and carries unprocessed
step time forward if a frame reaches its work limit. Manual advances are
validated and bounded so a mistyped duration cannot start unbounded work.

## Models and provenance

### Bacteria

Cells move at a constant nominal swimming speed, tumble with a Poisson rate,
reflect at the boundaries of a finite box, and are separated by a simple
soft-contact correction. These rules are an educational agent model, not a
fluid-mechanics or chemotaxis solver.

- Nominal speed: 20 µm/s; run-and-tumble behavior follows the qualitative
  description and tracking measurements in H. C. Berg and D. A. Brown,
  “Chemotaxis in *Escherichia coli* analysed by three-dimensional tracking,”
  *Nature* 239 (1972), 500–504. [doi:10.1038/239500a0](https://doi.org/10.1038/239500a0).
- Tumble rate (1 s⁻¹), interaction diameter (1.5 µm), and reflecting box
  (±50 µm) are explicit prototype assumptions, not catalog measurements.

### DNA

The DNA view draws two idealized strands using a constant rise, radius, and
twist. The sequence can be edited, but the model does not calculate
base-pairing energies, folding, transcription, or strand motion.

- Geometry uses a 0.34 nm rise per base pair, 1.0 nm helix radius, and
  10.5 base pairs per turn. These are representative B-DNA values; see
  C. R. Calladine et al., *Understanding DNA: The Molecule and How It Works*,
  3rd ed., Academic Press (2004), and the structural references cited there.
- Sequence letters affect display color only; they do not alter the geometry.

### Atoms and material interactions

The atom view is an isolated cluster of eight argon atoms. Pair forces use the
12-6 Lennard–Jones potential and the state is integrated with velocity Verlet.
It is a small classical molecular-dynamics example, not a general material
simulator.

- Argon parameters: σ = 3.405 Å and ε/kB = 119.8 K; see D. Frenkel and
  B. Smit, *Understanding Molecular Simulation*, 2nd ed., Academic Press
  (2002), argon example in Chapter 2.
- Mass: 39.948 u, standard atomic weight; NIST Chemistry WebBook,
  [NIST Chemistry WebBook](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7440371).
- The initial 60 K temperature and cluster size are prototype choices.
- The model has no long-range electrostatics, quantum effects, thermostat,
  periodic boundary conditions, chemical bonds, or many-body potentials.

## Limits

The three scales are deliberately independent. This prototype does not predict
biological outcomes, DNA folding, chemical reactions, or bulk material
properties. Visual radii are enlarged for legibility and are not to scale
between views. Use it for exploring model behavior, not research or
experimental decisions.
