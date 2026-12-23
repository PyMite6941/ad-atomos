//! Drawing the microscopic world: cells, DNA, atoms, placed objects, their trails,
//! and the murky backdrop.
//!
//! Each frame `sync_scene` lists everything that should be visible (`Item`s), then
//! creates, moves and removes entities to match. Display sizes are for legibility:
//! atoms are drawn smaller than life so you can see between them.

use super::retro::{Look, RetroAssets, Shape};
use super::{Editor, MainCamera, SimWorld, ViewState, extent, to_display};
use ad_atomos::sim::brain::{self, Area, PATHWAYS, Sense, System, body};
use ad_atomos::sim::dna::complement;
use ad_atomos::sim::environment::{Boundary, Prop, PropKind, Scale, Species};
use ad_atomos::sim::explain::Target;
use ad_atomos::sim::world::World;
use ad_atomos::sim::{atoms, neurons};
use bevy::light::GlobalAmbientLight;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use bevy_panorbit_camera::PanOrbitCamera;
use std::collections::{HashMap, HashSet, VecDeque};
use std::f32::consts::TAU;

#[derive(Component)]
pub struct Sky;

/// Marks an entity managed by `sync_scene`.
#[derive(Component)]
pub struct Visual;

/// Identity of a drawn thing, stable from frame to frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Cell(usize),
    Phosphate(usize, usize),
    Backbone(usize, usize),
    /// Half a base-pair rung: (index, strand).
    Rung(usize, usize),
    Atom(usize),
    /// Atom `k` of molecule `i`.
    Molecule(usize, usize),
    Prop(Scale, u32),
    Halo(u32),
    /// Dissolved chemical in one grid cell: (0 sugar / 1 repellent, cell).
    Cloud(u8, usize),
    Neuron(usize),
    Enzyme(usize),
    Small(usize),
    /// A drawn piece of an axon.
    Segment(usize),
    Area(usize),
    BrainCell(usize),
    /// Where a stimulus comes from (lamp, speaker, prod, pin).
    Source(usize),
    Ear,
    Hand,
    Button,
    Spine,
    /// A sensory signal on its nerve: (index, sense).
    Signal(usize, usize),
}

pub struct Item {
    pub key: Key,
    pub shape: Shape,
    pub look: Look,
    pub at: Transform,
}

fn system_index(system: System) -> u8 {
    match system {
        System::Vision => 0,
        System::Hearing => 1,
        System::Touch => 2,
        System::Pain => 3,
        System::Movement => 4,
        System::Memory => 5,
    }
}

fn cm(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32)
}

/// A point `t` (0..1) of the way along a polyline.
fn along(route: &[[f64; 3]], t: f64) -> Vec3 {
    let lengths: Vec<f32> = route
        .windows(2)
        .map(|w| cm(w[0]).distance(cm(w[1])))
        .collect();
    let total: f32 = lengths.iter().sum();
    let mut left = total * t as f32;
    for (w, l) in route.windows(2).zip(lengths) {
        if left <= l || l == 0.0 {
            return cm(w[0]).lerp(cm(w[1]), if l > 0.0 { left / l } else { 0.0 });
        }
        left -= l;
    }
    cm(*route.last().unwrap_or(&[0.0; 3]))
}

/// What a drawn thing is, for the hover explanations.
pub fn target(world: &World, key: Key) -> Option<Target> {
    Some(match key {
        Key::Cell(i) => Target::Cell(i),
        Key::Phosphate(i, _) | Key::Backbone(i, _) | Key::Rung(i, _) => Target::BasePair(i),
        Key::Atom(i) => Target::Atom(i),
        Key::Molecule(i, _) => Target::Molecule(i),
        Key::Prop(scale, id) => {
            Target::Prop(world.env().props(scale).iter().position(|p| p.id == id)?)
        }
        Key::Halo(_) | Key::Cloud(..) => return None,
        Key::Neuron(i) => Target::Neuron(i),
        Key::Enzyme(i) => Target::Enzyme(i),
        Key::Small(i) => Target::Small(i),
        Key::Segment(k) => {
            let x = &world.axon;
            let every = if x.env().myelinated {
                1
            } else {
                x.compartments.len().div_ceil(400)
            };
            Target::Segment(k * every)
        }
        Key::Area(a) => Target::Area(*Area::ALL.get(a)?),
        Key::BrainCell(i) => Target::BrainCell(i),
        Key::Source(s) | Key::Signal(_, s) => Target::Organ(*Sense::ALL.get(s)?),
        Key::Ear => Target::Organ(Sense::Sound),
        Key::Hand => Target::Organ(Sense::Touch),
        Key::Button => Target::Button,
        Key::Spine => Target::SpinalCord,
    })
}

/// Where along the ray `o + t·d` it first touches the drawn thing, if it does.
fn hit(item: &Item, o: Vec3, d: Vec3) -> Option<f32> {
    let at = &item.at;
    match item.shape {
        Shape::Cylinder => {
            let axis = at.rotation * Vec3::Y;
            let half = at.scale.y / 2.0;
            let (a, b) = (at.translation - axis * half, at.translation + axis * half);
            // Closest approach between the ray and the segment.
            let (u, w0) = (b - a, o - a);
            let (aa, bb, cc, dd, ee) = (d.dot(d), d.dot(u), u.dot(u), d.dot(w0), u.dot(w0));
            let den = aa * cc - bb * bb;
            let s = if den.abs() < 1e-9 {
                0.0
            } else {
                (bb * ee - cc * dd) / den
            };
            let t = if cc > 0.0 {
                ((ee + s * bb) / cc).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let gap = (o + d * s).distance(a + u * t);
            (s > 0.0 && gap < at.scale.x.max(0.05)).then_some(s)
        }
        _ => {
            // An ellipsoid: squash space so it becomes a unit sphere.
            let inv = at.rotation.inverse();
            let scale = at.scale.max(Vec3::splat(1e-4));
            let lo = (inv * (o - at.translation)) / scale;
            let ld = (inv * d) / scale;
            let (a, b, c) = (ld.dot(ld), lo.dot(ld), lo.dot(lo) - 1.0);
            let disc = b * b - a * c;
            if disc < 0.0 {
                return None;
            }
            let t = (-b - disc.sqrt()) / a;
            let t = if t > 0.0 { t } else { (-b + disc.sqrt()) / a };
            (t > 0.0).then_some(t)
        }
    }
}

/// The thing under the pointer. See-through brain areas give way to anything
/// inside them the ray touches.
pub fn pick(world: &World, o: Vec3, d: Vec3) -> Option<Target> {
    let d = d.normalize_or(Vec3::Z);
    let mut best: Option<(bool, f32, Key)> = None;
    for item in items(world, None, 0.0, false) {
        let Some(t) = hit(&item, o, d) else { continue };
        let area = matches!(item.key, Key::Area(_));
        let better = match best {
            None => true,
            Some((best_area, best_t, _)) => {
                (best_area && !area) || (best_area == area && t < best_t)
            }
        };
        if better {
            best = Some((area, t, item.key));
        }
    }
    best.and_then(|(_, _, key)| target(world, key))
}

pub fn setup(mut commands: Commands, retro: Res<RetroAssets>) {
    commands.insert_resource(GlobalAmbientLight {
        color: Color::WHITE,
        brightness: 220.0,
        affects_lightmapped_meshes: true,
    });
    commands.spawn((
        DirectionalLight {
            illuminance: 9_000.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::default().looking_to(Vec3::new(-0.5, -1.0, -0.35), Vec3::Y),
    ));
    commands.spawn((
        Sky,
        Mesh3d(retro.sky_mesh.clone()),
        MeshMaterial3d(retro.skies[0].clone()),
        Transform::from_scale(Vec3::splat(2.0e4)),
    ));
}

fn species_look(s: Species) -> Look {
    match s {
        Species::Neon => Look::Neon,
        Species::Argon => Look::Argon,
        Species::Krypton => Look::Krypton,
        Species::Xenon => Look::Xenon,
    }
}

fn prop_look(kind: PropKind) -> Look {
    match kind {
        PropKind::Food => Look::Food,
        PropKind::Repellent => Look::Repellent,
        PropKind::Obstacle => Look::Rock,
        PropKind::PinnedAtom => Look::Pinned,
    }
}

pub fn prop_position(p: &Prop) -> Vec3 {
    Vec3::from_array(p.position.map(|x| x as f32))
}

/// Radius of the solid thing drawn (and clicked) for an object.
pub fn prop_radius(p: &Prop) -> f32 {
    match p.kind {
        PropKind::Food | PropKind::Repellent => 4.0,
        PropKind::Obstacle => p.radius as f32,
        PropKind::PinnedAtom => 1.4,
    }
}

/// A Y-aligned unit cylinder stretched between two points.
fn rod(a: Vec3, b: Vec3, radius: f32) -> Transform {
    let d = b - a;
    Transform {
        translation: (a + b) / 2.0,
        rotation: Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::Y)),
        scale: Vec3::new(radius, d.length(), radius),
    }
}

fn ball(p: Vec3, radius: f32) -> Transform {
    Transform::from_translation(p).with_scale(Vec3::splat(radius))
}

/// Everything that should be on screen now. `clock` drives purely visual motion.
pub fn items(world: &World, selected: Option<u32>, clock: f32, clouds: bool) -> Vec<Item> {
    let scale = world.scale;
    let mut out = Vec::new();
    let mut add = |key, shape, look, at| {
        out.push(Item {
            key,
            shape,
            look,
            at,
        })
    };
    match scale {
        Scale::Microbes => {
            let t = world.microbes.elapsed_s;
            for (i, c) in world.microbes.cells.iter().enumerate() {
                let heading = to_heading(c.heading);
                // Swimming cells roll against their spinning flagella.
                let roll = Quat::from_rotation_y((t as f32 * 4.0 + i as f32) % TAU);
                let at = Transform {
                    translation: to_display(c.position_m, scale),
                    rotation: Quat::from_rotation_arc(Vec3::Y, heading) * roll,
                    // Cells lengthen as they grow, then divide.
                    scale: Vec3::new(1.0, 0.6 + 0.4 * c.mass as f32, 1.0),
                };
                let look = if t - c.tumbled_at_s < 0.15 {
                    Look::CellTumbling
                } else {
                    Look::Cell
                };
                add(Key::Cell(i), Shape::Capsule, look, at);
            }
            if clouds {
                // Dissolved sugar and repellent: one faint ball per grid cell.
                let m = &world.microbes;
                let most = m
                    .glucose
                    .c
                    .iter()
                    .chain(&m.repellent.c)
                    .fold(1e-12_f64, |a, &b| a.max(b));
                for (which, field, look) in [
                    (0, &m.glucose, Look::SugarCloud),
                    (1, &m.repellent, Look::RepellentCloud),
                ] {
                    let size = field.voxel_m.iter().fold(f64::INFINITY, |a, &b| a.min(b))
                        / super::unit_m(scale);
                    for (i, c) in field.c.iter().enumerate() {
                        let share = c / most;
                        if share >= 0.08 {
                            let at = ball(
                                to_display(field.centre(i), scale),
                                (share.cbrt() * size * 0.45) as f32,
                            );
                            add(Key::Cloud(which, i), Shape::Sphere, look, at);
                        }
                    }
                }
            }
        }
        Scale::Dna => {
            let dna = &world.dna;
            let bases = dna.sequence().as_bytes();
            let at = |i, s| to_display(dna.base_position_m(i, s), scale);
            for (i, &letter) in bases.iter().enumerate() {
                let (a, b) = (at(i, 0), at(i, 1));
                let mid = (a + b) / 2.0;
                // Paired bases meet in the middle; opened ones pull back.
                let reach = 1.0 - 0.6 * dna.pair_open(i) as f32;
                for (s, p, base) in [(0, a, letter), (1, b, complement(letter))] {
                    add(
                        Key::Phosphate(i, s),
                        Shape::Sphere,
                        Look::Backbone(s as u8),
                        ball(p, 0.16),
                    );
                    let end = p + (mid - p) * reach;
                    add(
                        Key::Rung(i, s),
                        Shape::Cylinder,
                        Look::Base(base),
                        rod(p, end, 0.09),
                    );
                    if i + 1 < bases.len() {
                        add(
                            Key::Backbone(i, s),
                            Shape::Cylinder,
                            Look::Backbone(s as u8),
                            rod(p, at(i + 1, s), 0.07),
                        );
                    }
                }
            }
        }
        Scale::Atoms => {
            let radius = (world.atoms.params().sigma_m / super::unit_m(scale)) as f32 * 0.32;
            let look = species_look(world.env().atoms.species);
            for (i, a) in world.atoms.atoms.iter().enumerate() {
                let p = to_display(a.position_m, scale);
                add(Key::Atom(i), Shape::Sphere, look, ball(p, radius));
            }
        }
        Scale::Brain => {
            let b = &world.brain;
            for (i, area) in Area::ALL.into_iter().enumerate() {
                let info = area.info();
                let a = b.activity(area);
                let above = (a.rate_hz - a.baseline_hz).max(0.0);
                let level = (above / 15.0).round().clamp(0.0, 4.0) as u8;
                let at =
                    Transform::from_translation(cm(info.centre_cm)).with_scale(cm(info.half_cm));
                add(
                    Key::Area(i),
                    Shape::Sphere,
                    Look::Region(system_index(info.system), level),
                    at,
                );
            }
            for (i, c) in b.cells.iter().enumerate() {
                let firing = b.elapsed_s - c.last_spike_s < brain::FLASH_S;
                let look = match (firing, c.inhibitory) {
                    (true, _) => Look::Firing,
                    (false, true) => Look::Inhibitory,
                    (false, false) => Look::Excitatory,
                };
                let r = if firing { 0.16 } else { 0.09 };
                add(
                    Key::BrainCell(i),
                    Shape::Octahedron,
                    look,
                    ball(cm(c.position_cm), r),
                );
            }
            let now = b.elapsed_s;
            for (i, sense) in Sense::ALL.into_iter().enumerate() {
                let active = b
                    .signals
                    .iter()
                    .any(|s| s.sense == sense && now - s.start_s < 0.15);
                let look = if active { Look::Firing } else { Look::Pinned };
                let shape = match sense {
                    Sense::Sound | Sense::Pain => Shape::Octahedron,
                    _ => Shape::Sphere,
                };
                let r = match sense {
                    Sense::Light | Sense::Sound => 0.8,
                    _ => 0.35,
                };
                add(
                    Key::Source(i),
                    shape,
                    look,
                    ball(cm(body::source(sense)), r),
                );
            }
            add(Key::Ear, Shape::Rock, Look::Skin, ball(cm(body::EAR), 0.8));
            add(
                Key::Hand,
                Shape::Rock,
                Look::Skin,
                Transform::from_translation(cm(body::HAND)).with_scale(Vec3::new(1.7, 0.7, 2.3)),
            );
            let button = cm(body::BUTTON);
            add(
                Key::Button,
                Shape::Cylinder,
                if b.pressed_recently() {
                    Look::Firing
                } else {
                    Look::Button
                },
                rod(button - Vec3::Y * 0.25, button + Vec3::Y * 0.25, 1.0),
            );
            add(
                Key::Spine,
                Shape::Cylinder,
                Look::Nerve,
                rod(cm(body::SPINE[0]), cm(body::SPINE[1]), 0.5),
            );
            for (k, s) in b.signals.iter().enumerate() {
                if now >= s.arrive_s {
                    continue;
                }
                let route = body::route(s.sense, s.to.info().centre_cm);
                let progress = (now - s.start_s) / (s.arrive_s - s.start_s).max(1e-9);
                let look = if s.slow {
                    Look::Region(3, 4)
                } else {
                    Look::Firing
                };
                add(
                    Key::Signal(k, s.sense as usize),
                    Shape::Sphere,
                    look,
                    ball(along(&route, progress), 0.3),
                );
            }
        }
        Scale::Neurons => {
            let n = &world.neurons;
            for (i, c) in n.cells.iter().enumerate() {
                let firing = n.elapsed_s - c.last_spike_s < neurons::FLASH_S;
                let look = match (firing, c.kind.inhibitory()) {
                    (true, _) => Look::Firing,
                    (false, true) => Look::Inhibitory,
                    (false, false) => Look::Excitatory,
                };
                // A cell body is 10–20 µm across; firing cells swell slightly.
                let r = if firing { 9.0 } else { 7.0 };
                add(
                    Key::Neuron(i),
                    Shape::Sphere,
                    look,
                    ball(to_display(c.position_m, scale), r),
                );
            }
        }
        Scale::Axon => {
            let x = &world.axon;
            let all = &x.compartments;
            let half = x.length_m() / 2.0;
            let mm = |m: f64| ((m - half) * 1e3) as f32;
            let length = (x.length_m() * 1e3) as f32;
            // Drawn thicker than life when the true fibre would be a hair-line.
            let r = (x.env().diameter_um as f32 * 1e-3 / 2.0).max(length * 0.015);
            let myelinated = x.env().myelinated;
            let every = if myelinated {
                1
            } else {
                all.len().div_ceil(400)
            };
            for (k, chunk) in all.chunks(every).enumerate() {
                let (first, last) = (&chunk[0], &chunk[chunk.len() - 1]);
                let v = chunk.iter().map(|c| c.v).fold(f64::NEG_INFINITY, f64::max);
                let look = Look::Voltage(((v + 80.0) / 120.0 * 7.0).round().clamp(0.0, 7.0) as u8);
                if myelinated && first.excitable {
                    // A node of Ranvier: a bare ring between sheaths.
                    add(
                        Key::Segment(k),
                        Shape::Sphere,
                        look,
                        ball(Vec3::new(mm(first.x_m), 0.0, 0.0), r * 1.15),
                    );
                } else {
                    let a = Vec3::new(mm(first.x_m - first.length_m / 2.0), 0.0, 0.0);
                    let b = Vec3::new(mm(last.x_m + last.length_m / 2.0), 0.0, 0.0);
                    add(Key::Segment(k), Shape::Cylinder, look, rod(a, b, r));
                }
            }
        }
        Scale::Enzymes => {
            use ad_atomos::sim::enzymes::{Bound, Small};
            let e = &world.enzymes;
            // Real enzymes are 5–10 nm across and substrates under 1 nm: small
            // molecules are drawn larger than life so they show in the box.
            let half = (e.half_m() / super::unit_m(scale)) as f32;
            let small = (half * 0.012).max(0.8);
            for (i, z) in e.enzymes.iter().enumerate() {
                let look = match z.bound {
                    Bound::Free => Look::Enzyme,
                    Bound::Substrate => Look::EnzymeBusy,
                    Bound::Inhibitor => Look::EnzymeBlocked,
                };
                let r = (half * 0.035).max(3.0);
                add(
                    Key::Enzyme(i),
                    Shape::Sphere,
                    look,
                    ball(to_display(z.position_m, scale), r),
                );
            }
            for (i, m) in e.molecules.iter().enumerate() {
                let look = match m.kind {
                    Small::Substrate => Look::Substrate,
                    Small::Product => Look::Product,
                    Small::Inhibitor => Look::Blocker,
                };
                add(
                    Key::Small(i),
                    Shape::Sphere,
                    look,
                    ball(to_display(m.position_m, scale), small),
                );
            }
        }
        Scale::Reactions => {
            use ad_atomos::sim::chemistry::Element;
            for (i, m) in world.reactions.particles.iter().enumerate() {
                let centre = to_display(m.position_m, scale);
                let axis = Vec3::new(m.axis.x as f32, m.axis.y as f32, m.axis.z as f32);
                let turn = Quat::from_axis_angle(axis.normalize_or(Vec3::Y), m.angle as f32);
                for (k, (element, offset)) in m.molecule.data().atoms.iter().enumerate() {
                    // Rough covalent sizes, Å.
                    let (look, radius) = match element {
                        Element::H => (Look::Hydrogen, 0.32),
                        Element::N => (Look::Nitrogen, 0.55),
                        Element::O => (Look::Oxygen, 0.55),
                        Element::I => (Look::Iodine, 1.05),
                    };
                    // Drawn larger than life: true size would be specks in this box.
                    const ZOOM: f32 = 4.0;
                    let p = centre + turn * Vec3::from_array(offset.map(|x| x as f32)) * ZOOM;
                    add(
                        Key::Molecule(i, k),
                        Shape::Sphere,
                        look,
                        ball(p, radius * ZOOM),
                    );
                }
            }
        }
    }
    for p in world.env().props(scale) {
        let centre = prop_position(p);
        let look = if selected == Some(p.id) {
            Look::Selected
        } else {
            prop_look(p.kind)
        };
        let shape = match p.kind {
            PropKind::Food | PropKind::Repellent => Shape::Octahedron,
            PropKind::Obstacle => Shape::Rock,
            PropKind::PinnedAtom => Shape::Sphere,
        };
        let mut at = ball(centre, prop_radius(p));
        let halo = match p.kind {
            PropKind::Food => Some(Look::FoodHalo),
            PropKind::Repellent => Some(Look::RepellentHalo),
            _ => None,
        };
        if let Some(halo) = halo {
            at.rotation = Quat::from_rotation_y(clock % TAU);
            let pulse = 1.0 + 0.03 * (clock * 2.0).sin();
            add(
                Key::Halo(p.id),
                Shape::Sphere,
                halo,
                ball(centre, p.radius as f32 * pulse),
            );
        }
        add(Key::Prop(scale, p.id), shape, look, at);
    }
    out
}

fn to_heading(v: ad_atomos::sim::vector::Vector3) -> Vec3 {
    Vec3::new(v.x as f32, v.y as f32, v.z as f32).normalize_or(Vec3::Y)
}

type VisualParts = (
    &'static mut Transform,
    &'static mut MeshMaterial3d<StandardMaterial>,
);

/// The main camera, as the backdrop reads it.
type CameraParts = (Entity, &'static Transform, &'static PanOrbitCamera);

#[allow(clippy::too_many_arguments)] // a Bevy system: each parameter is a resource it reads
pub fn sync_scene(
    mut commands: Commands,
    world: Res<SimWorld>,
    editor: Res<Editor>,
    vs: Res<ViewState>,
    time: Res<Time>,
    retro: Res<RetroAssets>,
    mut known: Local<HashMap<Key, Entity>>,
    mut visuals: Query<VisualParts, With<Visual>>,
) {
    let mut alive = HashSet::new();
    for item in items(
        &world,
        editor.selected,
        time.elapsed_secs_wrapped(),
        vs.show_clouds,
    ) {
        alive.insert(item.key);
        let look = &retro.looks[&item.look];
        match known.get(&item.key).and_then(|e| visuals.get_mut(*e).ok()) {
            Some((mut at, mut material)) => {
                *at = item.at;
                if material.0 != *look {
                    material.0 = look.clone();
                }
            }
            None => {
                let entity = commands.spawn((
                    Visual,
                    Mesh3d(retro.meshes[&item.shape].clone()),
                    MeshMaterial3d(look.clone()),
                    item.at,
                ));
                known.insert(item.key, entity.id());
            }
        }
    }
    known.retain(|key, entity| {
        let keep = alive.contains(key);
        if !keep {
            commands.entity(*entity).despawn();
        }
        keep
    });
}

/// Backdrop colour and depth fog, so far-off things fade into the liquid.
pub fn update_backdrop(
    mut commands: Commands,
    world: Res<SimWorld>,
    retro: Res<RetroAssets>,
    cam: Query<CameraParts, (With<MainCamera>, Without<Sky>)>,
    mut sky: Query<(&mut Transform, &mut MeshMaterial3d<StandardMaterial>), With<Sky>>,
) {
    let (Ok((camera, eye, orbit)), Ok((mut at, mut material))) = (cam.single(), sky.single_mut())
    else {
        return;
    };
    at.translation = eye.translation;
    let (index, fog) = match world.scale {
        Scale::Microbes => (0, Color::srgb(0.02, 0.11, 0.13)),
        Scale::Dna => (1, Color::srgb(0.07, 0.04, 0.14)),
        Scale::Atoms => (2, Color::srgb(0.02, 0.03, 0.07)),
        Scale::Reactions => (1, Color::srgb(0.05, 0.03, 0.08)),
        Scale::Neurons => (2, Color::srgb(0.03, 0.03, 0.08)),
        Scale::Enzymes => (0, Color::srgb(0.03, 0.07, 0.06)),
        Scale::Axon => (2, Color::srgb(0.06, 0.04, 0.07)),
        Scale::Brain => (1, Color::srgb(0.04, 0.03, 0.07)),
    };
    if material.0 != retro.skies[index] {
        material.0 = retro.skies[index].clone();
    }
    let radius = orbit.radius.unwrap_or(100.0);
    let size = extent(&world);
    commands.entity(camera).insert(DistanceFog {
        color: fog,
        falloff: FogFalloff::Linear {
            start: radius,
            end: radius + size * 3.5,
        },
        ..default()
    });
}

/// Recent positions of cells and atoms.
#[derive(Resource, Default)]
pub struct Trails {
    paths: Vec<VecDeque<Vec3>>,
    scale: Option<Scale>,
    last_s: f64,
}

const TRAIL_POINTS: usize = 40;

impl Trails {
    fn record(&mut self, world: &World) {
        let now = world.elapsed_s();
        if self.scale != Some(world.scale) || now < self.last_s {
            self.paths.clear();
            self.scale = Some(world.scale);
            self.last_s = f64::NEG_INFINITY;
        }
        let interval = match world.scale {
            Scale::Microbes => 0.08,
            Scale::Dna
            | Scale::Reactions
            | Scale::Neurons
            | Scale::Enzymes
            | Scale::Axon
            | Scale::Brain => return,
            Scale::Atoms => 0.02e-12,
        };
        if now - self.last_s < interval {
            return;
        }
        self.last_s = now;
        let points: Vec<Vec3> = match world.scale {
            Scale::Atoms => {
                let all = world.atoms.atoms.iter();
                all.map(|a| to_display(a.position_m, world.scale)).collect()
            }
            _ => {
                let all = world.microbes.cells.iter();
                all.map(|c| to_display(c.position_m, world.scale)).collect()
            }
        };
        self.paths.resize_with(points.len(), VecDeque::new);
        // A jump this big means it wrapped round the box: start a new trail.
        let jump = extent(world);
        for (path, p) in self.paths.iter_mut().zip(points) {
            if path.back().is_some_and(|last| last.distance(p) > jump) {
                path.clear();
            }
            path.push_back(p);
            if path.len() > TRAIL_POINTS {
                path.pop_front();
            }
        }
    }
}

/// Trails, flagella, the box, and lines between neighbouring atoms.
pub fn draw_lines(
    world: Res<SimWorld>,
    vs: Res<ViewState>,
    mut trails: ResMut<Trails>,
    mut gizmos: Gizmos,
) {
    let scale = world.scale;
    trails.record(&world);
    if vs.show_trails {
        let color = match scale {
            Scale::Atoms => species_look(world.env().atoms.species).color(),
            _ => Look::Cell.color(),
        };
        for path in &trails.paths {
            let n = path.len().max(1) as f32;
            let faded = path
                .iter()
                .enumerate()
                .map(|(i, p)| (*p, color.with_alpha(0.4 * i as f32 / n)));
            gizmos.linestrip_gradient(faded);
        }
    }
    let box_color = Color::srgba(0.5, 0.7, 0.8, 0.35);
    match scale {
        Scale::Microbes => {
            let t = world.microbes.elapsed_s;
            for (i, c) in world.microbes.cells.iter().enumerate() {
                let back = -to_heading(c.heading);
                let tail = to_display(c.position_m, scale) + back * 1.2;
                let u = back.any_orthonormal_vector();
                let w = back.cross(u);
                // A rotating corkscrew; it flies apart during a tumble.
                let tumbling = t - c.tumbled_at_s < 0.15;
                let spin = (t * 25.0 + i as f64).rem_euclid(f64::from(TAU)) as f32;
                for k in 0..3 {
                    let splay = if tumbling { 0.7 } else { 0.06 };
                    let side = Quat::from_axis_angle(back, TAU * k as f32 / 3.0) * u;
                    let flagellum = (0..=10).map(|j| {
                        let s = j as f32 * 0.4;
                        let a = s * 2.5 - spin;
                        let coil = (u * a.cos() + w * a.sin()) * 0.3 * (s / 1.0).min(1.0);
                        tail + back * s + coil + side * s * splay
                    });
                    gizmos.linestrip(flagellum, Color::srgba(0.8, 1.0, 0.85, 0.6));
                }
            }
            if vs.show_box {
                let h = world.env().microbes.half_size_um.map(|x| x as f32 * 2.0);
                draw_box(&mut gizmos, Vec3::from_array(h), box_color);
            }
        }
        Scale::Dna => {}
        Scale::Neurons => {
            // Axons light up for a moment after their cell fires.
            let n = &world.neurons;
            for c in &n.cells {
                if n.elapsed_s - c.last_spike_s < neurons::FLASH_S {
                    let from = to_display(c.position_m, scale);
                    let color = if c.kind.inhibitory() {
                        Color::srgba(1.0, 0.5, 0.6, 0.5)
                    } else {
                        Color::srgba(0.6, 0.8, 1.0, 0.5)
                    };
                    for &(t, _) in &c.targets {
                        gizmos.line(from, to_display(n.cells[t].position_m, scale), color);
                    }
                }
            }
            if vs.show_box {
                let width = world.env().neurons.half_size_um as f32 * 2.0;
                draw_box(&mut gizmos, Vec3::splat(width), box_color);
            }
        }
        Scale::Axon => {}
        Scale::Brain => {
            let b = &world.brain;
            // The pathways, brighter the more spikes they carry.
            for (i, p) in PATHWAYS.iter().enumerate() {
                let rate = b.pathway_rate(i) as f32;
                let alpha = (0.12 + rate / 60.0).min(0.9);
                let (from, to) = (cm(p.from.info().centre_cm), cm(p.to.info().centre_cm));
                gizmos.line(from, to, Color::srgba(1.0, 0.95, 0.75, alpha));
            }
            // Nerves from the sense organs.
            for sense in Sense::ALL {
                let to = sense.routes()[0].0.info().centre_cm;
                let route = body::route(sense, to);
                gizmos.linestrip(
                    route.iter().map(|p| cm(*p)),
                    Color::srgba(0.9, 0.85, 0.6, 0.35),
                );
            }
            if vs.show_box {
                // Outline of the whole brain (both halves; the model is the left one).
                let centre = Vec3::new(0.0, 0.6, -0.6);
                let half = Vec3::new(7.0, 5.6, 9.0);
                let ring = |u: Vec3, w: Vec3| {
                    (0..=48).map(move |k| {
                        let a = TAU * k as f32 / 48.0;
                        centre + (u * a.cos() + w * a.sin()) * half
                    })
                };
                let color = Color::srgba(0.7, 0.6, 0.8, 0.3);
                gizmos.linestrip(ring(Vec3::X, Vec3::Y), color);
                gizmos.linestrip(ring(Vec3::Y, Vec3::Z), color);
                gizmos.linestrip(ring(Vec3::X, Vec3::Z), color);
            }
        }
        Scale::Enzymes => {
            if vs.show_box {
                let width = (world.enzymes.half_m() / super::unit_m(scale)) as f32 * 2.0;
                draw_box(&mut gizmos, Vec3::splat(width), box_color);
            }
        }
        Scale::Reactions => {
            if vs.show_box {
                let width = (world.reactions.half_m() / super::unit_m(scale)) as f32 * 2.0;
                draw_box(&mut gizmos, Vec3::splat(width), box_color);
            }
        }
        Scale::Atoms => {
            let near = atoms::params(world.env().atoms.species).rest_distance_m() * 1.25;
            let all = &world.atoms.atoms;
            for (i, a) in all.iter().enumerate() {
                for b in &all[i + 1..] {
                    if (a.position_m - b.position_m).length() < near {
                        gizmos.line(
                            to_display(a.position_m, scale),
                            to_display(b.position_m, scale),
                            Color::srgba(0.7, 0.8, 1.0, 0.3),
                        );
                    }
                }
            }
            if vs.show_box && world.env().atoms.boundary != Boundary::Open {
                let width = (world.atoms.half_m / super::unit_m(scale)) as f32 * 2.0;
                draw_box(&mut gizmos, Vec3::splat(width), box_color);
            }
        }
    }
}

fn draw_box(gizmos: &mut Gizmos, size: Vec3, color: Color) {
    let h = size / 2.0;
    for (axis, u, w) in [(0, 1, 2), (1, 0, 2), (2, 0, 1)] {
        for (su, sw) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let mut a = Vec3::ZERO;
            a[axis] = -h[axis];
            a[u] = h[u] * su;
            a[w] = h[w] * sw;
            let mut b = a;
            b[axis] = h[axis];
            gizmos.line(a, b, color);
        }
    }
}

/// Clickable names for placed objects.
pub fn draw_labels(
    mut contexts: EguiContexts,
    mut editor: ResMut<Editor>,
    vs: Res<ViewState>,
    world: Res<SimWorld>,
    cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
) -> Result {
    if !vs.show_labels {
        return Ok(());
    }
    let ctx = contexts.ctx_mut()?;
    let Ok((camera, eye)) = cam.single() else {
        return Ok(());
    };
    if world.scale == Scale::Brain {
        for area in Area::ALL {
            let info = area.info();
            let Ok(at) = camera.world_to_viewport(eye, cm(info.centre_cm)) else {
                continue;
            };
            egui::Area::new(egui::Id::new(("area", info.short)))
                .fixed_pos(egui::pos2(at.x + 6.0, at.y - 6.0))
                .order(egui::Order::Background)
                .interactable(false)
                .show(ctx, |ui| {
                    let text = egui::RichText::new(info.short)
                        .color(egui::Color32::from_rgb(230, 225, 240))
                        .size(11.0)
                        .monospace();
                    ui.label(text);
                });
        }
    }
    let mut clicked = None;
    for p in world.env().props(world.scale) {
        let Ok(at) = camera.world_to_viewport(eye, prop_position(p)) else {
            continue; // behind the camera
        };
        let c = prop_look(p.kind).color().to_srgba();
        let color = egui::Color32::from_rgb(
            (c.red * 255.0) as u8,
            (c.green * 255.0) as u8,
            (c.blue * 255.0) as u8,
        );
        egui::Area::new(egui::Id::new(("prop", p.id)))
            .fixed_pos(egui::pos2(at.x + 8.0, at.y - 8.0))
            .order(egui::Order::Background)
            .show(ctx, |ui| {
                let text = egui::RichText::new(format!("{} {}", p.kind.label(), p.id))
                    .color(color)
                    .size(12.0)
                    .monospace();
                let label = egui::Label::new(text).sense(egui::Sense::click());
                if ui.add(label).clicked() {
                    clicked = Some(p.id);
                }
            });
    }
    if clicked.is_some() {
        editor.selected = clicked;
        editor.building = true;
    }
    Ok(())
}
