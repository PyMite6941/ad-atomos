//! Hover explanations: what the pointer is over, and what it is doing right now.
//! The words come from `sim::explain`, shared with the web page.

use super::shot::ShotConfig;
use super::{Editor, MainCamera, SimWorld, ViewState, micro};
use ad_atomos::sim::explain::explain;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::{EguiContexts, egui};

const TITLE: egui::Color32 = egui::Color32::from_rgb(120, 230, 200);

#[allow(clippy::too_many_arguments)]
pub fn hover(
    mut contexts: EguiContexts,
    world: Res<SimWorld>,
    editor: Res<Editor>,
    vs: Res<ViewState>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Query<&Window, With<PrimaryWindow>>,
    cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    shot: Option<Res<ShotConfig>>,
) -> Result {
    if !vs.show_explain {
        return Ok(());
    }
    let ctx = contexts.ctx_mut()?.clone();
    let busy = mouse.any_pressed([MouseButton::Left, MouseButton::Right, MouseButton::Middle]);
    if busy || editor.dragging || (ctx.is_pointer_over_egui() && shot.is_none()) {
        return Ok(());
    }
    let pretend = shot.and_then(|s| s.hover);
    let Some(cursor) = pretend.or_else(|| window.single().ok().and_then(Window::cursor_position))
    else {
        return Ok(());
    };
    let Ok((camera, eye)) = cam.single() else {
        return Ok(());
    };
    let Ok(ray) = camera.viewport_to_world(eye, cursor) else {
        return Ok(());
    };
    let Some(e) = micro::pick(&world.0, ray.origin, *ray.direction)
        .and_then(|target| explain(&world.0, target))
    else {
        return Ok(());
    };
    // Beside the pointer, kept on screen.
    let screen = ctx.content_rect();
    let width = 300.0;
    let mut at = egui::pos2(cursor.x + 18.0, cursor.y + 18.0);
    if at.x + width > screen.right() - 8.0 {
        at.x = cursor.x - width - 18.0;
    }
    egui::Area::new(egui::Id::new("hover_explanation"))
        .fixed_pos(at)
        .order(egui::Order::Tooltip)
        .interactable(false)
        .constrain(true)
        .show(&ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_max_width(width);
                ui.label(egui::RichText::new(&e.title).strong().color(TITLE));
                for line in &e.now {
                    ui.label(format!("• {line}"));
                }
                if !e.about.is_empty() {
                    ui.separator();
                    ui.label(egui::RichText::new(&e.about).small().weak());
                }
            });
        });
    Ok(())
}
