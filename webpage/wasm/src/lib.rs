//! The simulation library as a WebAssembly module, with a tiny hand-written
//! interface (no generated glue): JavaScript passes JSON in through `alloc`'d
//! memory and reads JSON out of `out_ptr` / the returned length.
//!
//! The models are the desktop app's own files, mounted from `src/sim`, so the
//! page and the app always compute the same thing.

#[path = "../../../src/sim/mod.rs"]
pub mod sim;

use serde_json::{Value, json};
use sim::chemistry::Element;
use sim::environment::{Boundary, Environment, Scale};
use sim::units::{ANGSTROM, MICROMETRE, NANOMETRE};
use sim::vector::Vector3;
use sim::world::World;
use sim::{atoms, neurons, presets};
use std::cell::RefCell;

thread_local! {
    static WORLD: RefCell<World> = RefCell::new(World::new(Environment::default()));
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
unsafe extern "C" {
    /// `performance.now()`, milliseconds.
    fn now_ms() -> f64;
}

#[cfg(target_arch = "wasm32")]
fn clock_ms() -> f64 {
    // SAFETY: an imported function with no arguments and no memory access.
    unsafe { now_ms() }
}

#[cfg(not(target_arch = "wasm32"))]
fn clock_ms() -> f64 {
    use std::sync::OnceLock;
    use std::time::Instant;
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1e3
}

fn with<R>(f: impl FnOnce(&mut World) -> R) -> R {
    WORLD.with(|w| f(&mut w.borrow_mut()))
}

/// Put text where JavaScript can read it; returns its length in bytes.
fn put(text: &str) -> usize {
    OUT.with(|o| {
        let mut o = o.borrow_mut();
        o.clear();
        o.extend_from_slice(text.as_bytes());
        o.len()
    })
}

/// Read text JavaScript wrote into memory from `alloc`, and free it.
///
/// # Safety
/// `ptr` and `len` must come from one `alloc(len)` call, filled with UTF-8.
unsafe fn take(ptr: *mut u8, len: usize) -> String {
    // SAFETY: the caller promises this is the whole buffer `alloc` returned.
    let bytes = unsafe { Vec::from_raw_parts(ptr, len, len) };
    String::from_utf8_lossy(&bytes).into_owned()
}

#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut buffer = vec![0u8; len];
    let ptr = buffer.as_mut_ptr();
    std::mem::forget(buffer);
    ptr
}

#[unsafe(no_mangle)]
pub extern "C" fn out_ptr() -> *const u8 {
    OUT.with(|o| o.borrow().as_ptr())
}

/// Replace the environment (and update the running models). Returns 0, or the
/// length of an error message.
///
/// # Safety
/// See `take`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn apply(ptr: *mut u8, len: usize) -> usize {
    // SAFETY: passed through from the caller.
    let text = unsafe { take(ptr, len) };
    match Environment::from_json(&text) {
        Ok(env) => {
            with(|w| w.apply(env));
            0
        }
        Err(e) => put(&e),
    }
}

/// Open an environment as a fresh world, showing its own scale.
///
/// # Safety
/// See `take`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn open(ptr: *mut u8, len: usize) -> usize {
    // SAFETY: passed through from the caller.
    let text = unsafe { take(ptr, len) };
    match Environment::from_json(&text) {
        Ok(env) => {
            with(|w| {
                let (paused, warp) = (w.paused, w.warp);
                *w = World::new(env);
                w.paused = paused;
                w.warp = warp;
            });
            0
        }
        Err(e) => put(&e),
    }
}

/// The current environment as JSON.
#[unsafe(no_mangle)]
pub extern "C" fn environment() -> usize {
    put(&with(|w| w.env().to_json()))
}

/// Every preset as a JSON list of environments.
#[unsafe(no_mangle)]
pub extern "C" fn preset_list() -> usize {
    put(&serde_json::to_string(&presets::all()).expect("plain data"))
}

/// The guided tour's steps.
#[unsafe(no_mangle)]
pub extern "C" fn tutorial() -> usize {
    put(&serde_json::to_string(&sim::tutorial::steps()).expect("plain data"))
}

/// Load preset `i` into its own scale, keeping the other scales.
#[unsafe(no_mangle)]
pub extern "C" fn use_preset(i: usize) {
    if let Some(preset) = presets::all().get(i) {
        with(|w| {
            let mut env = w.env().clone();
            presets::apply_preset(&mut env, preset);
            w.apply(env);
            w.set_scale(preset.scale);
            w.restart();
        });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn set_scale(i: usize) {
    with(|w| w.set_scale(Scale::ALL[i.min(Scale::ALL.len() - 1)]));
}

#[unsafe(no_mangle)]
pub extern "C" fn set_paused(paused: u32) {
    with(|w| w.paused = paused != 0);
}

#[unsafe(no_mangle)]
pub extern "C" fn set_warp(warp: f64) {
    if warp.is_finite() && warp > 0.0 {
        with(|w| w.warp = warp);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn restart() {
    with(World::restart);
}

/// Queue an exact amount of simulated time. Returns 0, or the length of an error.
#[unsafe(no_mangle)]
pub extern "C" fn run_for(seconds: f64) -> usize {
    match with(|w| w.run_for(seconds)) {
        Ok(_) => 0,
        Err(e) => put(&e),
    }
}

/// Advance by `wall_s` of real time, computing for at most `budget_ms`.
#[unsafe(no_mangle)]
pub extern "C" fn advance(wall_s: f64, budget_ms: f64) {
    let start = clock_ms();
    with(|w| w.advance_until(wall_s, &mut || clock_ms() - start >= budget_ms));
}

fn xyz(p: Vector3, unit: f64, out: &mut Vec<f64>) {
    out.extend([p.x / unit, p.y / unit, p.z / unit]);
}

/// Everything needed to draw the shown scale, as JSON; returns its length.
#[unsafe(no_mangle)]
pub extern "C" fn frame() -> usize {
    put(&with(|w| frame_json(w).to_string()))
}

pub fn frame_json(w: &World) -> Value {
    let env = w.env();
    let scene = match w.scale {
        Scale::Microbes => {
            let m = &w.microbes;
            let mut cells = Vec::with_capacity(m.cells.len() * 8);
            for c in &m.cells {
                xyz(c.position_m, MICROMETRE, &mut cells);
                cells.extend(c.heading.to_array());
                cells.push(c.mass);
                cells.push(f64::from(u8::from(m.elapsed_s - c.tumbled_at_s < 0.15)));
            }
            let doubling = m.doubling_time_s();
            json!({
                "cells": cells,
                "half": env.microbes.half_size_um,
                "grid": m.glucose.n,
                "glucose": m.glucose.c,
                "repellent": m.repellent.c,
                "stats": {
                    "cells": m.cells.len(),
                    "speed_um_s": m.speed() * 1e6,
                    "viscosity_mpa_s": m.viscosity() * 1e3,
                    "glucose_mm": m.glucose.mean(),
                    "births": m.births,
                    "deaths": m.deaths,
                    "doubling_min": if doubling.is_finite() { Some(doubling / 60.0) } else { None },
                    "fast_forward": m.fast_forward(),
                },
            })
        }
        Scale::Dna => {
            let d = &w.dna;
            let n = d.sequence().len();
            let mut pairs = Vec::with_capacity(n * 7);
            for i in 0..n {
                xyz(d.base_position_m(i, 0), NANOMETRE, &mut pairs);
                xyz(d.base_position_m(i, 1), NANOMETRE, &mut pairs);
                pairs.push(d.pair_open(i));
            }
            let g = sim::dna::geometry(env.dna.form);
            json!({
                "sequence": d.sequence(),
                "pairs": pairs,
                "stats": {
                    "pairs": n,
                    "length_nm": d.length_m() / NANOMETRE,
                    "width_nm": g.radius_m * 2.0 / NANOMETRE,
                    "twist_deg": g.twist.to_degrees(),
                    "gc_percent": d.gc_fraction() * 100.0,
                    "melting_c": d.melting_c(),
                    "open_percent": d.open * 100.0,
                },
            })
        }
        Scale::Atoms => {
            let a = &w.atoms;
            let mut positions = Vec::with_capacity(a.atoms.len() * 3);
            for atom in &a.atoms {
                xyz(atom.position_m, ANGSTROM, &mut positions);
            }
            let p = a.params();
            json!({
                "positions": positions,
                "species": env.atoms.species,
                "sigma_a": p.sigma_m / ANGSTROM,
                "bond_a": atoms::params(env.atoms.species).rest_distance_m() * 1.25 / ANGSTROM,
                "half_a": a.half_m / ANGSTROM,
                "boxed": env.atoms.boundary != Boundary::Open,
                "stats": {
                    "atoms": a.atoms.len(),
                    "temperature_k": a.temperature_k(),
                    "kinetic_zj": a.kinetic_j() * 1e21,
                    "potential_zj": a.potential_j() * 1e21,
                    "total_zj": a.total_j() * 1e21,
                },
            })
        }
        Scale::Axon => {
            let x = &w.axon;
            let all = &x.compartments;
            let half = x.length_m() / 2.0;
            // At most about 400 drawn pieces; myelinated fibres keep every node.
            let every = if x.env().myelinated { 1 } else { all.len().div_ceil(400) };
            let mut parts = Vec::with_capacity(all.len() / every * 4 + 4);
            for chunk in all.chunks(every) {
                let start = chunk[0].x_m - chunk[0].length_m / 2.0;
                let end = chunk[chunk.len() - 1].x_m + chunk[chunk.len() - 1].length_m / 2.0;
                let v = chunk.iter().map(|c| c.v).fold(f64::NEG_INFINITY, f64::max);
                parts.extend([
                    ((start + end) / 2.0 - half) * 1e3,
                    (end - start) * 1e3,
                    if chunk[0].excitable && x.env().myelinated { 1.0 } else { 0.0 },
                    v,
                ]);
            }
            json!({
                "parts": parts,
                "length_mm": x.length_m() * 1e3,
                "diameter_mm": x.env().diameter_um * 1e-3,
                "myelinated": x.env().myelinated,
                "stats": {
                    "velocity": x.velocity_m_s,
                    "impulses": x.impulses,
                    "arrivals": x.arrivals,
                    "peak_mv": x.peak_mv,
                    "middle_mv": x.middle_mv(),
                    "nodes": x.nodes(),
                    "compartments": all.len(),
                },
            })
        }
        Scale::Enzymes => {
            use sim::enzymes::{Bound, Small};
            let e = &w.enzymes;
            let d = e.data();
            let mut enzymes = Vec::with_capacity(e.enzymes.len() * 4);
            for z in &e.enzymes {
                xyz(z.position_m, NANOMETRE, &mut enzymes);
                enzymes.push(match z.bound {
                    Bound::Free => 0.0,
                    Bound::Substrate => 1.0,
                    Bound::Inhibitor => 2.0,
                });
            }
            let mut molecules = Vec::with_capacity(e.molecules.len() * 4);
            for m in &e.molecules {
                xyz(m.position_m, NANOMETRE, &mut molecules);
                molecules.push(match m.kind {
                    Small::Substrate => 0.0,
                    Small::Product => 1.0,
                    Small::Inhibitor => 2.0,
                });
            }
            json!({
                "enzymes": enzymes,
                "molecules": molecules,
                "half": e.half_m() / NANOMETRE,
                "stats": {
                    "name": d.name, "substrate": d.substrate, "product": d.product, "role": d.role,
                    "kcat": d.kcat, "km_um": d.km * 1e6,
                    "enzymes": e.enzymes.len(),
                    "substrates": e.count(Small::Substrate),
                    "products": e.count(Small::Product),
                    "inhibitors": e.count(Small::Inhibitor),
                    "busy": e.holding(Bound::Substrate),
                    "blocked": e.holding(Bound::Inhibitor),
                    "rate": e.rate(),
                    "predicted": e.predicted_rate(),
                    "vmax": d.kcat * e.enzymes.len() as f64,
                    "substrate_um": e.molar(Small::Substrate) * 1e6,
                },
            })
        }
        Scale::Reactions => {
            let c = &w.reactions;
            let r = c.reaction();
            let species = env.reactions.reaction.species();
            let kinds: Vec<Value> = species
                .iter()
                .map(|m| {
                    let d = m.data();
                    let atoms: Vec<Value> = d
                        .atoms
                        .iter()
                        .map(|(e, p)| {
                            let e = match e {
                                Element::H => "H",
                                Element::N => "N",
                                Element::O => "O",
                                Element::I => "I",
                            };
                            json!([e, p[0], p[1], p[2]])
                        })
                        .collect();
                    json!({ "formula": d.formula, "name": d.name, "atoms": atoms, "count": c.count(*m) })
                })
                .collect();
            let mut molecules = Vec::with_capacity(c.particles.len() * 8);
            for p in &c.particles {
                let kind = species.iter().position(|m| *m == p.molecule).unwrap_or(0);
                molecules.push(kind as f64);
                xyz(p.position_m, ANGSTROM, &mut molecules);
                molecules.extend(p.axis.to_array());
                molecules.push(p.angle);
            }
            let t = env.reactions.temperature_k;
            let (forward, backward) = c.rates();
            json!({
                "kinds": kinds,
                "molecules": molecules,
                "half_a": c.half_m() / ANGSTROM,
                "stats": {
                    "equation": r.equation,
                    "source": r.source,
                    "pressure_bar": c.pressure_bar(),
                    "box_nm": c.half_m() * 2.0 / NANOMETRE,
                    "q_over_k": c.quotient() / r.kc(t),
                    "kc": r.kc(t),
                    "enthalpy_kj": r.enthalpy_j() / 1e3,
                    "forward_events": c.forward_events,
                    "reverse_events": c.reverse_events,
                    "forward_per_s": forward,
                    "reverse_per_s": backward,
                    "time_scale": c.time_scale(),
                },
            })
        }
        Scale::Brain => brain_json(w),
        Scale::Neurons => {
            let n = &w.neurons;
            let now = n.elapsed_s;
            let mut cells = Vec::with_capacity(n.cells.len() * 6);
            let mut links = Vec::new();
            for c in &n.cells {
                xyz(c.position_m, MICROMETRE, &mut cells);
                let firing = now - c.last_spike_s < neurons::FLASH_S;
                cells.extend([f64::from(u8::from(c.kind.inhibitory())), c.v, f64::from(u8::from(firing))]);
                // Light up the axons of cells that just fired.
                if firing {
                    for &(t, _) in &c.targets {
                        xyz(c.position_m, MICROMETRE, &mut links);
                        xyz(n.cells[t].position_m, MICROMETRE, &mut links);
                    }
                }
            }
            json!({
                "cells": cells,
                "links": links,
                "half": env.neurons.half_size_um,
                "stats": {
                    "neurons": n.cells.len(),
                    "synapses": n.synapses(),
                    "rate_hz": n.rate_hz(),
                    "mean_v": n.mean_v(),
                    "first_v": n.cells.first().map_or(0.0, |c| c.v),
                    "first_type": n.cells.first().map_or("", |c| c.kind.label()),
                    "spikes": n.spikes,
                },
            })
        }
    };
    json!({
        "scale": w.scale,
        "elapsed_s": w.elapsed_s(),
        "paused": w.paused,
        "warp": w.warp,
        "limited": w.limited,
        "queued": w.queued_steps(),
        "scene": scene,
    })
}

fn brain_json(w: &World) -> Value {
    use sim::brain::{self, Area, PATHWAYS, Sense, body};
    let b = &w.brain;
    let env = &w.env().brain;
    let now = b.elapsed_s;
    let areas: Vec<Value> = Area::ALL
        .iter()
        .map(|&a| {
            let info = a.info();
            let act = b.activity(a);
            json!({
                "short": info.short,
                "name": info.name,
                "system": format!("{:?}", info.system),
                "centre": info.centre_cm,
                "half": info.half_cm,
                "rate": act.rate_hz,
                "rest": act.baseline_hz,
                "stimulated": act.stimulated.is_some(),
                "latency_ms": act.latency_ms,
            })
        })
        .collect();
    let mut cells = Vec::with_capacity(b.cells.len() * 5);
    for c in &b.cells {
        cells.extend(c.position_cm);
        cells.push(c.area.index() as f64);
        cells.push(f64::from(u8::from(now - c.last_spike_s < brain::FLASH_S)));
    }
    let pathways: Vec<Value> = PATHWAYS
        .iter()
        .enumerate()
        .map(|(i, p)| json!([p.from.index(), p.to.index(), b.pathway_rate(i)]))
        .collect();
    let signals: Vec<Value> = b
        .signals
        .iter()
        .map(|s| {
            let route = body::route(s.sense, s.to.info().centre_cm);
            let progress = ((now - s.start_s) / (s.arrive_s - s.start_s).max(1e-9)).clamp(0.0, 1.0);
            json!({ "sense": s.sense as usize, "route": route, "progress": progress, "slow": s.slow })
        })
        .collect();
    let sources: Vec<Value> = Sense::ALL
        .iter()
        .map(|&s| {
            let active = b.signals.iter().any(|x| x.sense == s && now < x.end_s && now - x.start_s < 0.2);
            json!({ "at": body::source(s), "pattern": env.stimulus(s).pattern, "active": active })
        })
        .collect();
    let mut eeg: Vec<f64> = b.eeg.iter().rev().step_by(5).take(400).copied().collect();
    eeg.reverse();
    json!({
        "areas": areas,
        "cells": cells,
        "pathways": pathways,
        "signals": signals,
        "sources": sources,
        "spine": body::SPINE,
        "hand": body::HAND,
        "button": body::BUTTON,
        "ear": body::EAR,
        "pressed": b.pressed_recently(),
        "eeg": eeg,
        "stats": {
            "state": env.state.label(),
            "respond": env.respond,
            "presses": b.presses,
            "false_starts": b.false_starts,
            "last_rt_ms": b.reactions_ms.back(),
            "mean_rt_ms": b.mean_reaction_ms(),
            "evidence": b.evidence / b.bound,
            "eeg_peak_hz": b.eeg_peak_hz(2.0),
            "alpha_share": b.eeg_band(2.0, 8.0, 13.0),
            "last_stimulus": b.last_stimulus.map(|(s, at)| json!([s.label(), (now - at) * 1e3])),
            "time_scale": b.time_scale(),
        },
    })
}

/// Present a stimulus now (0 light, 1 sound, 2 touch, 3 pain).
#[unsafe(no_mangle)]
pub extern "C" fn trigger(sense: usize) {
    if let Some(&s) = sim::brain::Sense::ALL.get(sense) {
        with(|w| w.brain.trigger(s));
    }
}

/// What is under the pointer, in words, as JSON (or `null`); see `Target::from_code`.
#[unsafe(no_mangle)]
pub extern "C" fn explain(kind: u32, index: usize) -> usize {
    let text = with(|w| {
        sim::explain::Target::from_code(kind, index)
            .and_then(|t| sim::explain::explain(w, t))
            .map_or_else(|| "null".to_string(), |e| serde_json::to_string(&e).expect("plain data"))
    });
    put(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scale_and_preset_makes_a_frame() {
        for (i, p) in presets::all().iter().enumerate() {
            use_preset(i);
            advance(0.05, 50.0);
            let f = with(|w| frame_json(w));
            assert_eq!(f["scale"], serde_json::to_value(p.scale).unwrap());
            assert!(f["scene"]["stats"].is_object(), "{}", p.name);
        }
    }

    #[test]
    fn json_goes_in_and_out() {
        let text = with(|w| w.env().to_json());
        let ptr = alloc(text.len());
        // SAFETY: a fresh buffer of exactly this length.
        unsafe {
            std::ptr::copy_nonoverlapping(text.as_ptr(), ptr, text.len());
            assert_eq!(apply(ptr, text.len()), 0);
        }
        let ptr = alloc(3);
        // SAFETY: as above.
        let n = unsafe { apply(ptr, 3) };
        assert!(n > 0, "three zero bytes are not an environment");
    }
}
