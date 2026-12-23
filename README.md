# Ad Atomos

![Ad Atomos](assets/logo/ad-atomos-banner-1280x640.png)

Ad Atomos ("to the atoms") is a microscopic simulation workbench written in Rust:
the inward-looking twin of [Ad Astra](https://github.com/PyMite6941/ad-astra). You can:

- set up an environment: the liquid, the temperature, the box, what lives in it
- build in it by placing and dragging objects
- watch it run, and save it to share

The look is low-poly and flat-shaded, like the N64 era.

## Worlds

| World | What it simulates |
|---|---|
| **Microbes** | E. coli-like cells that swim, sense sugar and repellent diffusing through the liquid, eat, grow, divide and die of heat |
| **DNA** | an A, B or Z helix of your own sequence that comes apart when heated past its melting point |
| **Atoms** | up to 128 neon, argon, krypton or xenon atoms, with a thermostat, boxes and pinned atoms |
| **Neurons** | spiking cells from the cortex, thalamus and brainstem wired into a network, plus the Hodgkin–Huxley squid axon |
| **Axon** | impulses travelling along nerve fibres: the squid giant axon (Hodgkin–Huxley), a slow pain fibre, and myelinated fibres where the impulse jumps from node to node |
| **Enzymes** | acetylcholinesterase, carbonic anhydrase, fumarase and β-lactamase working molecule by molecule; Michaelis–Menten kinetics emerges, and a competitive inhibitor slows it |
| **Reactions** | gas molecules reacting one event at a time (H₂ + I₂, N₂O₄ ⇌ 2 NO₂, NO + O₃) and settling at the equilibrium thermodynamics predicts |
| **Brain** | sixteen real brain areas made of spiking neurons: light, sound, touch and pain travel in at their measured speeds, a decision becomes a button press in about 150–180 ms, and closing the eyes or falling asleep changes the brain waves |

Hold the pointer over anything in the view to see what it is and what it is doing; in
the brain world that includes which stimulus reached each area and when.

These are separate, simplified teaching models. They are not for research or medical decisions.

## Install

Works on Windows, macOS and Linux, and can be pinned to the taskbar or Dock like any
other app. Each release (a `v*` tag) builds a Windows installer, a Microsoft Store
package, a macOS disk image and a Linux archive; see
[Publishing on Windows](docs/publishing-windows.md). To build from source instead, use
Git Bash on Windows, or any terminal on macOS and Linux.

```
./install.sh      # checks Rust, builds, and adds Ad Atomos to your app menu
./run.sh          # run from source without installing
./update.sh       # pull the latest version, rebuild and reinstall
```

The first build takes a long time (it compiles the whole Bevy engine). See
[Getting started](docs/getting-started.md) for how to pin it.

## In the browser

The same simulation, compiled to WebAssembly, runs at
**https://ad-atomos.vercel.app**. Its source is in [`webpage/`](webpage/README.md).

## Documentation

| | |
|---|---|
| [Getting started](docs/getting-started.md) | install, pin, first steps |
| [Environments](docs/environments.md) | presets, every setting, building, saving and sharing |
| [Controls](docs/controls.md) | keys and mouse |
| [Simulation models](docs/models.md) | every formula, source and assumption |
| [Development](docs/development.md) | code layout, tests, screenshots, releases |

## Layout

```
src/sim/      simulation library: every formula and its tests (no graphics)
src/app/      Bevy + egui viewer and environment builder
webpage/      the web version (Next.js + three.js + the library as WebAssembly)
assets/       app icon
packaging/    Windows installer, macOS app, Linux menu entry
docs/         documentation, also published with GitHub Pages
```

## License

Source-available, not open source: see [LICENSE](LICENSE). Anyone may use the
official app and read the code to learn from it, but copying the code or publishing
other versions of Ad Atomos is not allowed without permission.
