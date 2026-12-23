//! The retro (N64-era) look shared with Ad Astra:
//!
//!  * LOW-POLY, FLAT-SHADED MESHES — every triangle has its own three vertices and
//!    one normal, so each face is a single shade.
//!  * TINY 5-BIT TEXTURES — 16×16 patterns made in code, quantised to 32 levels per
//!    channel and sampled with NEAREST so texels stay crisp.
//!
//! Nothing here touches the simulation: meshes are visual only.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, Face, TextureDimension, TextureFormat};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

// ---------------------------------------------------------------------------
// Meshes
// ---------------------------------------------------------------------------

/// Collects triangles and turns them into a flat-shaded mesh.
#[derive(Default)]
struct TriBuilder {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
}

impl TriBuilder {
    /// Add a triangle of a convex shape around the origin, whichever way it winds.
    fn tri(&mut self, a: (Vec3, Vec2), b: (Vec3, Vec2), c: (Vec3, Vec2)) {
        let n = (b.0 - a.0).cross(c.0 - a.0);
        if n.length_squared() < 1e-12 {
            return; // degenerate (at a pole)
        }
        let outward = n.dot(a.0 + b.0 + c.0) >= 0.0;
        let n = if outward { n } else { -n }.normalize();
        let order = if outward { [a, b, c] } else { [a, c, b] };
        for (p, u) in order {
            self.pos.push(p.to_array());
            self.nrm.push(n.to_array());
            self.uv.push(u.to_array());
        }
    }

    fn build(self) -> Mesh {
        let n = self.pos.len() as u32;
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
        .with_inserted_indices(Indices::U32((0..n).collect()))
    }
}

/// Surface of revolution about Y. `profile` is (radius, y) from bottom to top.
fn lathe(profile: &[(f32, f32)], sides: usize) -> Mesh {
    let mut t = TriBuilder::default();
    let vertex = |i: usize, j: usize| {
        let a = TAU * j as f32 / sides as f32;
        let (r, y) = profile[i];
        let uv = Vec2::new(
            j as f32 / sides as f32 * 2.0,
            i as f32 / (profile.len() - 1) as f32,
        );
        (Vec3::new(r * a.cos(), y, r * a.sin()), uv)
    };
    for i in 0..profile.len() - 1 {
        for j in 0..sides {
            let (a, b) = (vertex(i, j), vertex(i, j + 1));
            let (c, d) = (vertex(i + 1, j + 1), vertex(i + 1, j));
            t.tri(a, b, c);
            t.tri(a, c, d);
        }
    }
    t.build()
}

/// Radius 1.
pub fn sphere(sides: usize, stacks: usize) -> Mesh {
    let profile: Vec<(f32, f32)> = (0..=stacks)
        .map(|i| {
            let lat = -FRAC_PI_2 + PI * i as f32 / stacks as f32;
            (lat.cos(), lat.sin())
        })
        .collect();
    lathe(&profile, sides)
}

/// Rod-shaped cell: radius 0.5, length 2.4, along Y.
pub fn capsule() -> Mesh {
    let cap = [(0.0, 0.5), (0.27, 0.42), (0.43, 0.25), (0.5, 0.0)];
    let mut profile: Vec<(f32, f32)> = cap.iter().map(|(r, y)| (*r, -0.7 - y)).collect();
    profile.extend(cap.iter().rev().map(|(r, y)| (*r, 0.7 + y)));
    lathe(&profile, 8)
}

/// Radius 1, height 1, along Y.
pub fn cylinder() -> Mesh {
    lathe(&[(0.0, -0.5), (1.0, -0.5), (1.0, 0.5), (0.0, 0.5)], 6)
}

/// Radius 1.
pub fn octahedron() -> Mesh {
    lathe(&[(0.0, -1.0), (1.0, 0.0), (0.0, 1.0)], 4)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    Sphere,
    Rock,
    Capsule,
    Cylinder,
    Octahedron,
}

// ---------------------------------------------------------------------------
// Textures
// ---------------------------------------------------------------------------

/// Round a 0..255 channel to 5 bits (32 levels).
pub fn quantize5(c: u8) -> u8 {
    let q = (u32::from(c) * 31 + 127) / 255;
    ((q * 255 + 15) / 31) as u8
}

/// Cheap repeatable noise, 0..1.
fn hash(x: u32, y: u32, seed: u32) -> f32 {
    let mut h = x.wrapping_mul(374_761_393)
        ^ y.wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

fn image(w: u32, h: u32, pixel: impl Fn(u32, u32) -> [f32; 3]) -> Image {
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let rgb = pixel(x, y).map(|v| quantize5((v.clamp(0.0, 1.0) * 255.0) as u8));
            data.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }
    let mut img = Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::nearest()
    });
    img
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Pattern {
    /// Grainy membrane with darker blotches.
    Membrane,
    /// Rough stone.
    Grain,
    /// Nearly plain, with a hint of banding.
    Smooth,
}

fn pattern(p: Pattern) -> Image {
    image(16, 16, |x, y| {
        let r = hash(x, y, p as u32 + 1);
        let v = match p {
            Pattern::Membrane if hash(x / 2, y / 2, 5) > 0.8 => 0.6,
            Pattern::Membrane => 0.85 + 0.15 * r,
            Pattern::Grain => 0.6 + 0.4 * r,
            Pattern::Smooth => 0.9 + 0.1 * hash(x / 4, y / 4, 9),
        };
        [v; 3]
    })
}

/// Backdrop: the colour of the surroundings with drifting specks, instead of stars.
fn backdrop(base: [f32; 3], speck: [f32; 3], density: f32) -> Image {
    image(512, 256, |x, y| {
        let blotch = hash(x / 64, y / 64, 3) * 0.3 + hash(x / 16, y / 16, 4) * 0.15;
        let bright = if hash(x, y, 11) < density {
            hash(x, y, 12)
        } else {
            0.0
        };
        std::array::from_fn(|i| base[i] * (0.75 + blotch) + speck[i] * bright)
    })
}

// ---------------------------------------------------------------------------
// Shared assets
// ---------------------------------------------------------------------------

/// Every surface used in the scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    Cell,
    /// A cell that has just tumbled.
    CellTumbling,
    /// DNA base A, T, G, C.
    Base(u8),
    Backbone(u8),
    Neon,
    Argon,
    Krypton,
    Xenon,
    /// Atoms in molecules, in the usual chemistry colours.
    Hydrogen,
    Nitrogen,
    Oxygen,
    Iodine,
    Pinned,
    Food,
    FoodHalo,
    Repellent,
    RepellentHalo,
    /// Dissolved sugar and repellent, added as glowing light.
    SugarCloud,
    RepellentCloud,
    Rock,
    /// Neurons: excitatory, inhibitory, and any cell firing right now.
    Excitatory,
    Inhibitory,
    Firing,
    /// Enzymes (free, holding substrate, blocked) and the small molecules.
    Enzyme,
    EnzymeBusy,
    EnzymeBlocked,
    Substrate,
    Product,
    Blocker,
    /// Membrane voltage in 8 steps from −80 mV (0) to +40 mV (7).
    Voltage(u8),
    /// A brain area: (system, activity level 0..=4). See-through.
    Region(u8, u8),
    Eye,
    Skin,
    Nerve,
    Button,
    Selected,
}

impl Look {
    const ALL: [Look; 76] = [
        Look::Cell,
        Look::CellTumbling,
        Look::Base(b'A'),
        Look::Base(b'T'),
        Look::Base(b'G'),
        Look::Base(b'C'),
        Look::Backbone(0),
        Look::Backbone(1),
        Look::Neon,
        Look::Argon,
        Look::Krypton,
        Look::Xenon,
        Look::Hydrogen,
        Look::Nitrogen,
        Look::Oxygen,
        Look::Iodine,
        Look::Pinned,
        Look::Food,
        Look::FoodHalo,
        Look::Repellent,
        Look::RepellentHalo,
        Look::SugarCloud,
        Look::RepellentCloud,
        Look::Rock,
        Look::Excitatory,
        Look::Inhibitory,
        Look::Firing,
        Look::Enzyme,
        Look::EnzymeBusy,
        Look::EnzymeBlocked,
        Look::Substrate,
        Look::Product,
        Look::Blocker,
        Look::Voltage(0),
        Look::Voltage(1),
        Look::Voltage(2),
        Look::Voltage(3),
        Look::Voltage(4),
        Look::Voltage(5),
        Look::Voltage(6),
        Look::Voltage(7),
        Look::Region(0, 0),
        Look::Region(0, 1),
        Look::Region(0, 2),
        Look::Region(0, 3),
        Look::Region(0, 4),
        Look::Region(1, 0),
        Look::Region(1, 1),
        Look::Region(1, 2),
        Look::Region(1, 3),
        Look::Region(1, 4),
        Look::Region(2, 0),
        Look::Region(2, 1),
        Look::Region(2, 2),
        Look::Region(2, 3),
        Look::Region(2, 4),
        Look::Region(3, 0),
        Look::Region(3, 1),
        Look::Region(3, 2),
        Look::Region(3, 3),
        Look::Region(3, 4),
        Look::Region(4, 0),
        Look::Region(4, 1),
        Look::Region(4, 2),
        Look::Region(4, 3),
        Look::Region(4, 4),
        Look::Region(5, 0),
        Look::Region(5, 1),
        Look::Region(5, 2),
        Look::Region(5, 3),
        Look::Region(5, 4),
        Look::Eye,
        Look::Skin,
        Look::Nerve,
        Look::Button,
        Look::Selected,
    ];

    pub fn color(self) -> Color {
        match self {
            Look::Cell => Color::srgb(0.30, 0.85, 0.60),
            Look::CellTumbling => Color::srgb(1.0, 0.85, 0.30),
            Look::Base(b'A') => Color::srgb(0.95, 0.40, 0.32),
            Look::Base(b'T') => Color::srgb(0.35, 0.65, 0.95),
            Look::Base(b'G') => Color::srgb(0.97, 0.75, 0.30),
            Look::Base(_) => Color::srgb(0.45, 0.82, 0.50),
            Look::Backbone(0) => Color::srgb(0.75, 0.72, 0.95),
            Look::Backbone(_) => Color::srgb(0.95, 0.72, 0.82),
            Look::Neon => Color::srgb(1.0, 0.45, 0.30),
            Look::Argon => Color::srgb(0.65, 0.55, 0.98),
            Look::Krypton => Color::srgb(0.75, 0.90, 0.98),
            Look::Xenon => Color::srgb(0.35, 0.60, 1.0),
            Look::Hydrogen => Color::srgb(0.95, 0.95, 0.92),
            Look::Nitrogen => Color::srgb(0.30, 0.45, 1.0),
            Look::Oxygen => Color::srgb(1.0, 0.25, 0.22),
            Look::Iodine => Color::srgb(0.58, 0.25, 0.72),
            Look::Pinned => Color::srgb(0.85, 0.80, 0.55),
            Look::Food => Color::srgb(0.55, 1.0, 0.35),
            Look::FoodHalo => Color::srgba(0.40, 1.0, 0.30, 0.10),
            Look::Repellent => Color::srgb(1.0, 0.35, 0.45),
            Look::RepellentHalo => Color::srgba(1.0, 0.25, 0.35, 0.10),
            Look::SugarCloud => Color::srgba(0.30, 0.85, 0.25, 0.11),
            Look::RepellentCloud => Color::srgba(0.85, 0.20, 0.30, 0.11),
            Look::Rock => Color::srgb(0.55, 0.48, 0.42),
            Look::Excitatory => Color::srgb(0.35, 0.60, 1.0),
            Look::Inhibitory => Color::srgb(1.0, 0.45, 0.55),
            Look::Firing => Color::srgb(1.0, 1.0, 0.80),
            Look::Enzyme => Color::srgb(0.45, 0.70, 0.50),
            Look::EnzymeBusy => Color::srgb(0.85, 1.0, 0.55),
            Look::EnzymeBlocked => Color::srgb(0.45, 0.30, 0.55),
            Look::Substrate => Color::srgb(1.0, 0.70, 0.25),
            Look::Product => Color::srgb(0.40, 0.85, 1.0),
            Look::Blocker => Color::srgb(0.85, 0.35, 0.95),
            Look::Voltage(k) => {
                // Resting blue through red to firing yellow-white.
                let t = k.min(7) as f32 / 7.0;
                Color::srgb(0.20 + 0.80 * t, 0.30 + 0.70 * t * t, 0.75 - 0.35 * t)
            }
            Look::Region(system, level) => {
                // Vision, hearing, touch, pain, movement, memory.
                let [r, g, b] = match system {
                    0 => [0.45, 0.55, 1.0],
                    1 => [0.35, 0.90, 0.55],
                    2 => [1.0, 0.65, 0.30],
                    3 => [1.0, 0.35, 0.35],
                    4 => [0.95, 0.85, 0.35],
                    _ => [0.40, 0.85, 0.95],
                };
                let l = f32::from(level.min(4)) / 4.0;
                let k = 0.5 + 0.5 * l;
                Color::srgba(r * k, g * k, b * k, 0.3 + 0.35 * l)
            }
            Look::Eye => Color::srgb(0.92, 0.92, 0.88),
            Look::Skin => Color::srgb(0.85, 0.62, 0.52),
            Look::Nerve => Color::srgb(0.90, 0.85, 0.62),
            Look::Button => Color::srgb(0.75, 0.15, 0.15),
            Look::Selected => Color::srgb(1.0, 0.95, 0.25),
        }
    }

    fn pattern(self) -> Pattern {
        match self {
            Look::Cell | Look::CellTumbling => Pattern::Membrane,
            Look::Rock | Look::Pinned => Pattern::Grain,
            _ => Pattern::Smooth,
        }
    }
}

#[derive(Resource)]
pub struct RetroAssets {
    pub meshes: HashMap<Shape, Handle<Mesh>>,
    pub looks: HashMap<Look, Handle<StandardMaterial>>,
    pub sky_mesh: Handle<Mesh>,
    /// Backdrop materials for microbes, DNA and atoms.
    pub skies: [Handle<StandardMaterial>; 3],
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let patterns: HashMap<Pattern, Handle<Image>> =
        [Pattern::Membrane, Pattern::Grain, Pattern::Smooth]
            .into_iter()
            .map(|p| (p, images.add(pattern(p))))
            .collect();
    let looks = Look::ALL
        .into_iter()
        .map(|look| {
            let halo = matches!(
                look,
                Look::FoodHalo | Look::RepellentHalo | Look::Region(..)
            );
            let cloud = matches!(look, Look::SugarCloud | Look::RepellentCloud);
            let glows = halo
                || cloud
                || matches!(
                    look,
                    Look::Food | Look::Repellent | Look::Selected | Look::Firing
                );
            let material = StandardMaterial {
                base_color: look.color(),
                base_color_texture: patterns.get(&look.pattern()).cloned(),
                perceptual_roughness: 1.0,
                reflectance: 0.1,
                unlit: glows,
                alpha_mode: if cloud {
                    AlphaMode::Add
                } else if halo {
                    AlphaMode::Blend
                } else {
                    AlphaMode::Opaque
                },
                ..default()
            };
            (look, materials.add(material))
        })
        .collect();
    let mut sky = |base, speck, density| {
        let texture = images.add(backdrop(base, speck, density));
        materials.add(StandardMaterial {
            base_color_texture: Some(texture),
            unlit: true,
            fog_enabled: false,
            cull_mode: Some(Face::Front),
            ..default()
        })
    };
    let skies = [
        sky([0.02, 0.11, 0.13], [0.15, 0.35, 0.28], 0.012),
        sky([0.07, 0.04, 0.14], [0.35, 0.25, 0.50], 0.008),
        sky([0.02, 0.03, 0.07], [0.30, 0.40, 0.65], 0.006),
    ];
    commands.insert_resource(RetroAssets {
        meshes: HashMap::from([
            (Shape::Sphere, meshes.add(sphere(10, 6))),
            (Shape::Rock, meshes.add(sphere(9, 5))),
            (Shape::Capsule, meshes.add(capsule())),
            (Shape::Cylinder, meshes.add(cylinder())),
            (Shape::Octahedron, meshes.add(octahedron())),
        ]),
        looks,
        sky_mesh: meshes.add(sphere(24, 12)),
        skies,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues as V;

    #[test]
    fn quantize_keeps_extremes_and_has_32_levels() {
        let mut levels: Vec<u8> = (0..=255).map(quantize5).collect();
        levels.dedup();
        assert_eq!((levels[0], levels[31], levels.len()), (0, 255, 32));
    }

    #[test]
    fn meshes_wind_outward() {
        for mesh in [sphere(10, 6), capsule(), cylinder(), octahedron()] {
            let Some(V::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
                panic!("no positions");
            };
            assert!(p.len() >= 24);
            for t in p.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(t[i]));
                assert!((b - a).cross(c - a).dot(a + b + c) > 0.0);
            }
        }
    }

    #[test]
    fn every_look_is_listed_once() {
        let unique: std::collections::HashSet<_> = Look::ALL.into_iter().collect();
        assert_eq!(unique.len(), Look::ALL.len());
    }
}
