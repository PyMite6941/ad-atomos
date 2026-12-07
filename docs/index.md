---
layout: home
title: Ad Atomos
---

Ad Atomos is a Rust 3D workbench for exploring microscopic models, from
run-and-tumble bacteria to DNA geometry and atomic interactions.

> These are separate, bounded models. They are not a unified simulation of
> biology, chemistry, and materials, and are not intended for research or
> experimental decisions.

## Explore

- [Getting started]({{ '/getting-started/' | relative_url }}) — build and launch the workbench.
- [Controls]({{ '/controls/' | relative_url }}) — navigate the 3D scene, control time, and edit inputs.
- [Simulation models]({{ '/models/' | relative_url }}) — equations, parameters, sources, and limitations.
- [Development]({{ '/development/' | relative_url }}) — architecture, tests, and contribution notes.

## Current prototype

| View | What it demonstrates |
|---|---|
| Bacteria | E. coli-like run-and-tumble agents with simple contact interactions |
| DNA | Editable sequence on an idealized B-DNA double helix |
| Atoms | Eight argon atoms with a Lennard–Jones potential and velocity-Verlet integration |

Model coordinates use SI units and `f64`. Rendering enlarges objects for
legibility; display scale never changes the underlying simulation.
