//! Build mode: click an object to select it, drag its coloured handles to move or
//! resize it. Same feel as Ad Astra's builder.
//!
//! Dragging projects the mouse ray onto the handle's axis (closest point between
//! two lines) and snaps the change to the grid.

use super::micro::{prop_position, prop_radius};
use super::settings::{Action, Mods, Settings, Windows, just_pressed};
use super::{Editor, MainCamera, SimWorld, Tool};
use ad_atomos::sim::environment::{Prop, PropKind, Scale};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::EguiContexts;
use bevy_panorbit_camera::PanOrbitCamera;

const AXES: [(Vec3, Color); 3] = [
    (Vec3::X, Color::srgb(1.0, 0.25, 0.25)),
    (Vec3::Y, Color::srgb(0.3, 1.0, 0.3)),
    (Vec3::Z, Color::srgb(0.3, 0.5, 1.0)),
];

/// Radius that the Scale tool changes (a source's reach, an obstacle's size).
fn edge_radius(p: &Prop, tool: Tool) -> f32 {
    match tool {
        Tool::Scale if p.kind.resizable() => p.radius as f32,
        _ => prop_radius(p),
    }
}

/// Handles as (axis, start, end, colour).
fn handles(p: &Prop, tool: Tool, eye: Vec3) -> Vec<(Vec3, Vec3, Vec3, Color)> {
    if tool == Tool::Scale && !p.kind.resizable() {
        return Vec::new();
    }
    let c = prop_position(p);
    let len = (c.distance(eye) * 0.1).max(0.5);
    let mut out = Vec::new();
    for (axis, color) in AXES {
        for axis in [axis, -axis] {
            let a = c + axis * edge_radius(p, tool);
            let b = a + axis * if tool == Tool::Scale { len * 0.6 } else { len };
            out.push((axis, a, b, color));
        }
    }
    out
}

/// Distance along a ray to a sphere.
fn ray_sphere(o: Vec3, d: Vec3, centre: Vec3, radius: f32) -> Option<f32> {
    let t = (centre - o).dot(d);
    let miss2 = (o + d * t).distance_squared(centre);
    let inside = radius * radius - miss2;
    (t > 0.0 && inside >= 0.0).then(|| t - inside.sqrt())
}

/// Distance from a point to a segment, on screen.
fn segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// Where on the line `c + s·axis` the ray `o + u·d` passes closest (unit vectors).
fn line_param(c: Vec3, axis: Vec3, o: Vec3, d: Vec3) -> Option<f32> {
    let w = c - o;
    let b = axis.dot(d);
    let denom = 1.0 - b * b;
    (denom > 1e-5).then(|| (b * d.dot(w) - axis.dot(w)) / denom)
}

fn snap(x: f64, step: f64) -> f64 {
    if step > 0.0 {
        (x / step).round() * step
    } else {
        x
    }
}

pub struct Drag {
    prop: u32,
    scale: Scale,
    tool: Tool,
    axis: Vec3,
    start_s: f32,
    start: Prop,
}

fn find(editor: &Editor, scale: Scale, id: u32) -> Option<&Prop> {
    editor.env.props(scale).iter().find(|p| p.id == id)
}

pub fn delete_selected(editor: &mut Editor, scale: Scale) {
    if let (Some(id), Some(props)) = (editor.selected.take(), editor.env.props_mut(scale)) {
        props.retain(|p| p.id != id);
    }
}

pub fn duplicate_selected(editor: &mut Editor, scale: Scale) {
    let Some(source) = editor
        .selected
        .and_then(|id| find(editor, scale, id))
        .cloned()
    else {
        return;
    };
    let mut position = source.position;
    position[0] += f64::from(prop_radius(&source)) * 2.5;
    match editor.env.add_prop(scale, source.kind, position) {
        Some(id) => {
            if let Some(p) = editor.env.props_mut(scale).and_then(|v| v.last_mut()) {
                p.radius = source.radius;
                p.strength = source.strength;
            }
            editor.selected = Some(id);
        }
        None => editor.message = "This environment can't hold any more objects.".into(),
    }
}

/// Add an object near the centre, away from the ones already there.
pub fn add(editor: &mut Editor, scale: Scale, kind: PropKind) {
    let n = editor.env.props(scale).len() as f64;
    let spread = if scale == Scale::Atoms { 6.0 } else { 12.0 };
    let angle = n * 2.4; // golden-angle spiral
    let r = spread * n.sqrt();
    let position = [r * angle.cos(), 0.0, r * angle.sin()];
    match editor.env.add_prop(scale, kind, position) {
        Some(id) => {
            editor.selected = Some(id);
            editor.building = true;
            editor.message.clear();
        }
        None => editor.message = "This environment can't hold any more objects.".into(),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn input(
    mut editor: ResMut<Editor>,
    world: Res<SimWorld>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut cam: Query<(&Camera, &GlobalTransform, &mut PanOrbitCamera), With<MainCamera>>,
    mut contexts: EguiContexts,
    settings: Res<Settings>,
    windows: Res<Windows>,
    mut drag: Local<Option<Drag>>,
) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let over_ui = ctx.is_pointer_over_egui() || ctx.egui_wants_pointer_input();
    let typing = ctx.egui_wants_keyboard_input();
    let Ok((camera, eye, mut orbit)) = cam.single_mut() else {
        return;
    };
    let scale = world.scale;

    if !typing && windows.rebinding.is_none() {
        let m = Mods::read(&keys);
        let hit = |a| just_pressed(&settings, a, &keys, m);
        if drag.is_none() {
            if hit(Action::Undo) {
                editor.undo();
            }
            if hit(Action::Redo) {
                editor.redo();
            }
        }
        if hit(Action::Build) {
            editor.building = !editor.building;
        }
        if hit(Action::ToolMove) {
            editor.tool = Tool::Move;
        }
        if hit(Action::ToolScale) {
            editor.tool = Tool::Scale;
        }
        if hit(Action::Delete) {
            delete_selected(&mut editor, scale);
        }
        if hit(Action::Duplicate) {
            duplicate_selected(&mut editor, scale);
        }
    }
    // Undo, presets and opening files can remove the selected object.
    if editor
        .selected
        .is_some_and(|id| find(&editor, scale, id).is_none())
    {
        editor.selected = None;
    }

    let ray = window
        .single()
        .ok()
        .and_then(|w| w.cursor_position())
        .and_then(|c| Some((c, camera.viewport_to_world(eye, c).ok()?)));

    // ---- a drag in progress ----
    if let Some(d) = drag.as_ref() {
        let ok =
            mouse.pressed(MouseButton::Left) && d.scale == scale && editor.selected == Some(d.prop);
        if !ok {
            *drag = None;
            editor.dragging = false;
            orbit.enabled = true;
            return;
        }
        let step = editor.snap;
        let Some((_, ray)) = ray else { return };
        let Some(s) = line_param(prop_position(&d.start), d.axis, ray.origin, *ray.direction)
        else {
            return;
        };
        let delta = snap(f64::from(s - d.start_s), step);
        let moved = editor
            .env
            .props_mut(scale)
            .and_then(|v| v.iter_mut().find(|p| p.id == d.prop));
        if let Some(p) = moved {
            match d.tool {
                Tool::Move => {
                    for k in 0..3 {
                        p.position[k] = d.start.position[k] + f64::from(d.axis[k]) * delta;
                    }
                }
                Tool::Scale => p.radius = d.start.radius + delta,
            }
        }
        return;
    }

    if !editor.building || over_ui || !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Some((cursor, ray)) = ray else { return };
    let (o, dir) = (ray.origin, *ray.direction);

    // ---- start dragging a handle? ----
    if let Some(p) = editor
        .selected
        .and_then(|id| find(&editor, scale, id))
        .cloned()
    {
        let screen = |v| camera.world_to_viewport(eye, v).ok();
        let nearest = handles(&p, editor.tool, eye.translation())
            .into_iter()
            .filter_map(|(axis, a, b, _)| {
                Some((segment_distance(cursor, screen(a)?, screen(b)?), axis))
            })
            .min_by(|x, y| x.0.total_cmp(&y.0));
        if let Some((distance, axis)) = nearest
            && distance < 10.0
        {
            *drag = Some(Drag {
                prop: p.id,
                scale,
                tool: editor.tool,
                axis,
                start_s: line_param(prop_position(&p), axis, o, dir).unwrap_or(0.0),
                start: p,
            });
            editor.dragging = true;
            orbit.enabled = false;
            return;
        }
    }

    // ---- otherwise select what was clicked ----
    let hit = editor
        .env
        .props(scale)
        .iter()
        .filter_map(|p| {
            Some((
                ray_sphere(o, dir, prop_position(p), prop_radius(p) * 1.2)?,
                p.id,
            ))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, id)) = hit {
        editor.selected = Some(id);
    }
}

pub fn draw_handles(
    editor: Res<Editor>,
    world: Res<SimWorld>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    mut gizmos: Gizmos,
) {
    let Ok(eye) = cam.single() else { return };
    if !editor.building {
        return;
    }
    let Some(p) = editor
        .selected
        .and_then(|id| find(&editor, world.scale, id))
    else {
        return;
    };
    for (_, a, b, color) in handles(p, editor.tool, eye.translation()) {
        match editor.tool {
            Tool::Move => {
                gizmos.arrow(a, b, color);
            }
            Tool::Scale => gizmos.line(a, b, color),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rays_hit_spheres_in_front_only() {
        let hit = |o: Vec3| ray_sphere(o, Vec3::Z, Vec3::ZERO, 1.0);
        assert!((hit(Vec3::NEG_Z * 5.0).unwrap() - 4.0).abs() < 1e-5);
        assert!(hit(Vec3::Z * 5.0).is_none());
        assert!(hit(Vec3::new(2.0, 0.0, -5.0)).is_none());
    }

    #[test]
    fn dragging_follows_the_axis() {
        // Looking straight down −Z at a point 3 along X.
        let s = line_param(Vec3::ZERO, Vec3::X, Vec3::new(3.0, 0.0, 10.0), Vec3::NEG_Z).unwrap();
        assert!((s - 3.0).abs() < 1e-5);
        assert!(line_param(Vec3::ZERO, Vec3::X, Vec3::ZERO, Vec3::X).is_none());
        assert_eq!(snap(2.4, 0.5), 2.5);
        assert_eq!(snap(2.4, 0.0), 2.4);
    }
}
