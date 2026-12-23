//! Simulation library. State is `f64` in SI units (metres, seconds, kilograms);
//! environment *settings* use lab units (µm, Å, °C) because people edit them.
//!
//! * `environment` — everything the user can set up, as a saveable file
//! * `presets`     — ready-made environments
//! * `microbes`    — swimming, sensing, eating, growing and dividing cells
//! * `field`       — dissolved chemicals diffusing on a grid
//! * `chemistry`   — gas reactions, molecule by molecule (Gillespie)
//! * `enzymes`     — enzymes and inhibitors, molecule by molecule (Gillespie)
//! * `neurons`     — spiking neurons from different brain areas
//! * `dna`         — helix geometry and melting
//! * `atoms`       — noble-gas molecular dynamics
//! * `axon`        — impulses travelling along bare and myelinated nerve fibres
//! * `brain`       — the senses, brain areas and a reaction, in a whole brain
//! * `explain`     — what the pointer is over, in words (hover explanations)
//! * `tutorial`    — the guided tour shared by the app and the web page
//! * `world`       — owns the eight models and their clocks

pub mod atoms;
pub mod axon;
pub mod brain;
pub mod chemistry;
pub mod dna;
pub mod environment;
pub mod enzymes;
pub mod explain;
pub mod field;
pub mod microbes;
pub mod neurons;
pub mod presets;
pub mod rng;
pub mod tutorial;
pub mod units;
pub mod vector;
pub mod world;
