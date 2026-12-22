//! Window / taskbar icon.
//!
//! The `.exe` also carries the icon (build.rs), which is what Explorer, the
//! Start menu and a pinned taskbar button show. This sets the icon on the open
//! window itself (title bar, Alt+Tab, the running taskbar button), and on
//! Linux, where executables have no embedded icons.

use bevy::prelude::*;
use bevy::winit::WINIT_WINDOWS;

/// Built into the binary so it works wherever the app is installed.
const ICON_PNG: &[u8] = include_bytes!("../../assets/icon/ad-atomos-256.png");

/// Runs every frame until the window exists, then sets the icon once.
///
/// `WINIT_WINDOWS` is thread-local and only filled on the main thread;
/// `NonSendMarker` makes Bevy run this system there.
pub fn set_window_icon(_main_thread: bevy::ecs::system::NonSendMarker, mut done: Local<bool>) {
    if *done {
        return;
    }
    WINIT_WINDOWS.with_borrow(|ww| {
        if ww.windows.is_empty() {
            return; // not created yet
        }
        *done = true;
        let Some(icon) = decode() else {
            warn!("could not decode the window icon");
            return;
        };
        for w in ww.windows.values() {
            w.set_window_icon(Some(icon.clone()));
            #[cfg(windows)]
            {
                use winit::platform::windows::WindowExtWindows;
                w.set_taskbar_icon(Some(icon.clone()));
            }
        }
    });
}

/// On a screen too small for the default window (many laptops, or any screen with
/// display scaling), shrink the window to fit, centre it and maximise it, instead of
/// leaving its edges off-screen. Waits a few frames so the window exists and the
/// change sticks, then runs once.
pub fn fit_small_screen(
    mut window: Single<&mut Window, With<bevy::window::PrimaryWindow>>,
    primary: Query<&bevy::window::Monitor, With<bevy::window::PrimaryMonitor>>,
    monitors: Query<&bevy::window::Monitor>,
    mut frames: Local<u32>,
    mut done: Local<bool>,
) {
    if *done {
        return;
    }
    *frames += 1;
    if *frames < 3 {
        return;
    }
    let Some(m) = primary.iter().next().or_else(|| monitors.iter().next()) else {
        // No monitor reported after ~5 s: leave the window as it is.
        *done = *frames > 300;
        return;
    };
    *done = true;
    let scale = (m.scale_factor as f32).max(0.5);
    let (w, h) = (
        m.physical_width as f32 / scale,
        m.physical_height as f32 / scale,
    );
    // 80: room for the title bar and a taskbar / dock / menu bar.
    if needs_fitting(window.width(), window.height(), w, h) {
        let (fit_w, fit_h) = fitted(w, h);
        window.resolution.set(fit_w, fit_h);
        window.position = WindowPosition::Centered(MonitorSelection::Current);
        window.set_maximized(true);
    }
}

fn needs_fitting(width: f32, height: f32, screen_w: f32, screen_h: f32) -> bool {
    width > screen_w || height + 80.0 > screen_h
}

/// A window size that fits the screen with room for the title bar and taskbar.
fn fitted(screen_w: f32, screen_h: f32) -> (f32, f32) {
    (
        (screen_w * 0.95).min(1600.0),
        ((screen_h - 80.0) * 0.95).min(900.0),
    )
}

fn decode() -> Option<winit::window::Icon> {
    use bevy::asset::RenderAssetUsages;
    use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
    let img = Image::from_buffer(
        ICON_PNG,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::Default,
        RenderAssetUsages::default(),
    )
    .ok()?;
    let rgba = img.try_into_dynamic().ok()?.to_rgba8();
    let (w, h) = rgba.dimensions();
    winit::window::Icon::from_rgba(rgba.into_raw(), w, h).ok()
}

#[cfg(test)]
mod fit_tests {
    use super::*;

    #[test]
    fn small_and_scaled_screens_get_a_window_that_fits() {
        // 1920×1080 at 125% scaling is 1536×864: the 1600×900 window does not fit.
        assert!(needs_fitting(1600.0, 900.0, 1536.0, 864.0));
        let (w, h) = fitted(1536.0, 864.0);
        assert!(w <= 1536.0 && h + 80.0 <= 864.0, "{w}×{h}");
        // A large screen keeps the default size.
        assert!(!needs_fitting(1600.0, 900.0, 2560.0, 1440.0));
    }
}
