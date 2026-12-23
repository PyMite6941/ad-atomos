---
layout: page
title: Environments
permalink: /environments/
---

An environment is everything you can set up, for all eight worlds. Edit it in the
**Environment** window; changes take effect at once, and ↶ ↷ undo and redo them.

## Presets, saving and sharing

**Presets** replaces the settings of one world. **Save** stores the whole environment
under its name; **Open** lists what you saved. Each is one small JSON file:

| System | Folder |
|---|---|
| Windows | `%LOCALAPPDATA%\Ad Atomos\environments` |
| macOS | `~/Library/Application Support/Ad Atomos/environments` |
| Linux | `~/.local/share/Ad Atomos/environments` |

Send someone the file and they can drop it on their Ad Atomos window to open it. Set
the `AD_ATOMOS_DATA_DIR` environment variable to keep everything somewhere else.

## Microbes

| Setting | What it does |
|---|---|
| Temperature | warmer water is thinner, so cells swim faster and wobble more |
| Thickness | how thick the liquid is compared with water |
| Flow | a steady current |
| Box, edges | the size, and whether cells hit walls or wrap around |
| Sense of smell | how strongly cells react to food and repellent |
| Random start | pick another number for a different run; the same number repeats it |

Objects: **food** (cells gather), **repellent** (cells avoid it), **obstacle** (solid).

## DNA

Type up to 64 bases. Temperature and salt decide whether the strands hold together;
the form changes the helix shape.

## Atoms

Choose the element, how many, how they start and how hot they are. **Hold this
temperature** turns on a thermostat; otherwise energy is conserved and the temperature
drifts by itself. Changing anything but temperature starts the atoms again.

Objects: **pinned atom** (never moves, but pulls and pushes the others).

## Neurons

Choose the main cell type and a second group (usually inhibitory), each labelled with
the brain area it comes from, then how many cells, how many synapses each makes, the
size of the region, synapse strengths, background input, an injected current and the
axon speed. Temperature only changes the squid axon. Changing the strengths, input,
current or temperature keeps the network running; anything else builds a new one.

## Axon

Choose a bare or myelinated fibre (switching starts from that kind's preset), squid or
mammalian channels for a bare fibre, the diameter, length and axoplasm resistivity,
the temperature, the stimulus strength (1 is about the weakest that fires) and how
often it repeats, and how many simulated seconds pass per second of watching.
Temperature, stimulus and speed change the running fibre; anything else builds a new
one.

## Brain

**Person:** awake with eyes open, awake with eyes closed, or in deep sleep, and whether
to press the button when something happens. **Stimuli:** light (a flash in front),
sound (a click at the ear), touch (a tap on the right fingertip) and a pinprick there.
Each is off, repeats every so often for a set time, or stays on; **Now** presents it
once. **Model:** simulated seconds per second of watching (0.25 by default, so you can
follow the signals), cells per area and background noise. The number of cells and the
seed build a new brain; everything else changes it as it runs.

## Enzymes

Pick an enzyme (it starts with the substrate at twice its K_M), then the number of
enzyme molecules, the enzyme and substrate concentrations, an optional competitive
inhibitor and its K_i, and how many simulated seconds pass per second of watching.
Speed changes the running mixture; anything else starts again.

## Reactions

Pick a reaction, set the starting molecules, the temperature, the starting pressure
(which sets the box size) and how many simulated seconds pass per second of watching.

## Building

Add an object, then drag its arrows in the scene. `B` turns build mode on and off; click
any object to select it. **Move** and **Resize** switch tools, and **Grid step** sets how
far each drag snaps.
