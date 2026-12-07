# Ad Atomos

Ad Atomos is a Rust 3D workbench for exploring microscopic models. Its first
prototype includes an E. coli-like run-and-tumble population, an editable
idealized B-DNA helix, and a small argon cluster using a Lennard–Jones pair
potential. These are separate models at separate scales, not a unified
simulation of biology, chemistry, and materials.

## Run

```powershell
cargo run
```

Use the scale buttons or `1` / `2` / `3` to change views. Drag to orbit, right
drag to pan, and scroll to zoom. Space pauses or resumes; period/comma changes
the time warp. The timeline accepts a duration in seconds (scientific notation
is supported), for example `1e-12` for the argon model.

Run the model tests with:

```powershell
cargo test
```

## Model scope and sources

The simulation library uses SI units and `f64`; display-scale conversions live
in the viewer. See [the documentation site](docs/index.md) and its [model
notes](docs/models.md) for assumptions, parameter provenance, and limitations.
