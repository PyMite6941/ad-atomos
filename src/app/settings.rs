//! User settings: key bindings, camera speeds, mouse layout — saved to
//! `settings.json` in the user's data folder — plus the keyboard and camera system
//! that uses them. Works the same way as Ad Astra's.
//!
//! The camera orbits a *focus point* at a *distance*. Zoom multiplies the distance,
//! pan moves the focus, orbit turns around it. Hold Shift for fine control and Alt
//! for fast, with mouse and keys alike.

use super::micro::{prop_position, prop_radius};
use super::{Editor, MainCamera, SimWorld, ViewState, data_dir, show_scale};
use ad_atomos::sim::environment::Scale;
use ad_atomos::sim::world::WARPS;
use bevy::input::mouse::MouseButton;
use bevy::prelude::*;
use bevy_egui::EguiContexts;
use bevy_panorbit_camera::PanOrbitCamera;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub fn settings_path() -> std::path::PathBuf {
    data_dir().join("settings.json")
}

/// Declares every bindable action once: name, label, group, default key, needs Ctrl.
macro_rules! actions {
    ($($name:ident: $label:literal, $group:literal, $key:ident, $ctrl:literal;)*) => {
        /// Everything a key can be bound to.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        pub enum Action { $($name),* }

        impl Action {
            pub const ALL: &'static [Action] = &[$(Action::$name),*];

            pub fn label(self) -> &'static str {
                match self { $(Action::$name => $label),* }
            }
            pub fn group(self) -> &'static str {
                match self { $(Action::$name => $group),* }
            }
            fn default_bind(self) -> KeyBind {
                let (key, ctrl) = match self { $(Action::$name => (KeyCode::$key, $ctrl)),* };
                KeyBind { key: key_name(key), ctrl, shift: false }
            }
        }
    };
}

actions! {
    ShowMicrobes: "Show microbes", "View", Digit1, false;
    ShowDna: "Show DNA", "View", Digit2, false;
    ShowAtoms: "Show atoms", "View", Digit3, false;
    ShowReactions: "Show reactions", "View", Digit4, false;
    ShowNeurons: "Show neurons", "View", Digit5, false;
    ShowEnzymes: "Show enzymes", "View", Digit6, false;
    ShowAxon: "Show axon", "View", Digit7, false;
    ShowBrain: "Show brain", "View", Digit8, false;
    ToggleTrails: "Show/hide trails", "View", KeyO, false;
    ToggleLabels: "Show/hide labels", "View", KeyL, false;
    ToggleBox: "Show/hide the box", "View", KeyX, false;
    Settings: "Settings (show/hide)", "View", F10, false;
    Help: "Help (show/hide)", "View", F1, false;
    Pause: "Pause / run", "Simulation", Space, false;
    WarpFaster: "Faster", "Simulation", Period, false;
    WarpSlower: "Slower", "Simulation", Comma, false;
    Restart: "Restart this scale", "Simulation", KeyR, false;
    FocusSelection: "Focus on selection", "Camera", KeyF, false;
    ResetView: "Reset camera", "Camera", Home, false;
    ZoomIn: "Zoom in (hold)", "Camera", Equal, false;
    ZoomOut: "Zoom out (hold)", "Camera", Minus, false;
    PanForward: "Pan forward", "Camera", KeyW, false;
    PanBack: "Pan back", "Camera", KeyS, false;
    PanLeft: "Pan left", "Camera", KeyA, false;
    PanRight: "Pan right", "Camera", KeyD, false;
    PanUp: "Pan up", "Camera", KeyE, false;
    PanDown: "Pan down", "Camera", KeyQ, false;
    OrbitLeft: "Orbit left", "Camera", ArrowLeft, false;
    OrbitRight: "Orbit right", "Camera", ArrowRight, false;
    OrbitUp: "Orbit up", "Camera", ArrowUp, false;
    OrbitDown: "Orbit down", "Camera", ArrowDown, false;
    Build: "Build mode on/off", "Build", KeyB, false;
    ToolMove: "Move tool", "Build", KeyT, false;
    ToolScale: "Resize tool", "Build", KeyY, false;
    Delete: "Delete object", "Build", Delete, false;
    Duplicate: "Duplicate object", "Build", KeyD, true;
    Undo: "Undo", "Build", KeyZ, true;
    Redo: "Redo", "Build", KeyY, true;
}

/// A key plus required modifiers. Stored by key NAME (e.g. "KeyG", "F10") so
/// settings.json stays readable and hand-editable.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyBind {
    pub key: String,
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub shift: bool,
}

impl KeyBind {
    pub fn code(&self) -> Option<KeyCode> {
        BINDABLE_KEYS
            .iter()
            .copied()
            .find(|k| key_name(*k) == self.key)
    }
    pub fn display(&self) -> String {
        let mut s = String::new();
        if self.ctrl {
            s.push_str("Ctrl+");
        }
        if self.shift {
            s.push_str("Shift+");
        }
        s.push_str(
            &self
                .code()
                .map_or_else(|| format!("?{}", self.key), display_key),
        );
        s
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MouseScheme {
    /// Left-drag orbits, right-drag pans.
    LeftOrbit,
    /// Right-drag orbits, middle-drag pans (Roblox Studio style).
    RightOrbit,
}

#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub binds: BTreeMap<Action, KeyBind>,
    /// Multiplies scroll and keyboard zoom speed.
    pub zoom_speed: f32,
    /// Multiplies keyboard and mouse pan speed.
    pub pan_speed: f32,
    /// Multiplies keyboard and mouse orbit speed.
    pub orbit_speed: f32,
    /// Speed multiplier while Shift is held (fine control).
    pub fine_factor: f32,
    /// Speed multiplier while Alt is held (fast).
    pub fast_factor: f32,
    pub invert_zoom: bool,
    pub mouse: MouseScheme,
    /// How smooth (0 = instant, 0.9 = floaty) camera movement is.
    pub smoothness: f32,
    /// The guided tour has been finished or skipped (it opens on first launch).
    pub tutorial_done: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            binds: Action::ALL.iter().map(|a| (*a, a.default_bind())).collect(),
            zoom_speed: 1.0,
            pan_speed: 1.0,
            orbit_speed: 1.0,
            fine_factor: 0.2,
            fast_factor: 4.0,
            invert_zoom: false,
            mouse: MouseScheme::LeftOrbit,
            smoothness: 0.6,
            tutorial_done: false,
        }
    }
}

impl Settings {
    /// Load settings.json; missing file or missing entries fall back to defaults.
    pub fn load() -> Settings {
        let mut s: Settings = std::fs::read_to_string(settings_path())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        s.fill_missing();
        s
    }
    /// Give any action missing from the file (e.g. added in a newer version) its default key.
    pub fn fill_missing(&mut self) {
        for &a in Action::ALL {
            self.binds.entry(a).or_insert_with(|| a.default_bind());
        }
    }
    pub fn save(&self) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::create_dir_all(data_dir())?;
        std::fs::write(settings_path(), text)
    }
    pub fn bind(&self, a: Action) -> KeyBind {
        self.binds
            .get(&a)
            .cloned()
            .unwrap_or_else(|| a.default_bind())
    }
    pub fn key_label(&self, a: Action) -> String {
        self.bind(a).display()
    }
    /// Actions that share a binding with another action (shown as warnings).
    pub fn conflicts(&self) -> Vec<(Action, Action)> {
        let mut out = Vec::new();
        for (i, a) in Action::ALL.iter().enumerate() {
            for b in &Action::ALL[i + 1..] {
                if self.bind(*a) == self.bind(*b) {
                    out.push((*a, *b));
                }
            }
        }
        out
    }
}

/// Modifier state for one frame.
#[derive(Clone, Copy, Default)]
pub struct Mods {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Mods {
    pub fn read(keys: &ButtonInput<KeyCode>) -> Mods {
        Mods {
            ctrl: keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight])
                // Cmd does the same job on a Mac.
                || cfg!(target_os = "macos") && keys.any_pressed([KeyCode::SuperLeft, KeyCode::SuperRight]),
            shift: keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]),
            alt: keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]),
        }
    }
}

/// Does `bind` match? Ctrl must match exactly (so W and Ctrl+W differ). Shift is
/// only required when the binding asks for it — otherwise Shift is free to mean
/// "fine control" while a camera key is held.
fn mods_ok(bind: &KeyBind, m: Mods) -> bool {
    bind.ctrl == m.ctrl && (!bind.shift || m.shift)
}

pub fn just_pressed(s: &Settings, a: Action, keys: &ButtonInput<KeyCode>, m: Mods) -> bool {
    let b = s.bind(a);
    b.code().is_some_and(|k| keys.just_pressed(k)) && mods_ok(&b, m)
}

pub fn held(s: &Settings, a: Action, keys: &ButtonInput<KeyCode>, m: Mods) -> bool {
    let b = s.bind(a);
    b.code().is_some_and(|k| keys.pressed(k)) && mods_ok(&b, m)
}

/// Speed multiplier from the fine/fast modifiers.
pub fn speed_factor(s: &Settings, m: Mods) -> f32 {
    let mut f = 1.0;
    if m.shift {
        f *= s.fine_factor;
    }
    if m.alt {
        f *= s.fast_factor;
    }
    f
}

/// Window toggles driven by keys (read by the UI).
#[derive(Resource, Default)]
pub struct Windows {
    pub settings: bool,
    /// While Some, the Settings window is waiting for a key to bind to this action.
    pub rebinding: Option<Action>,
    /// The tutorial step on screen, if the tour is open.
    pub tutorial: Option<usize>,
}

/// Every keyboard shortcut that is not builder-specific, plus mouse/camera tuning.
#[allow(clippy::too_many_arguments)]
pub fn controls(
    settings: Res<Settings>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Real>>,
    mut contexts: EguiContexts,
    mut vs: ResMut<ViewState>,
    mut windows: ResMut<Windows>,
    mut world: ResMut<SimWorld>,
    mut editor: ResMut<Editor>,
    mut cam: Query<(&mut PanOrbitCamera, &Transform), With<MainCamera>>,
) {
    let Ok((mut c, tf)) = cam.single_mut() else {
        return;
    };
    let m = Mods::read(&keys);
    let f = speed_factor(&settings, m);

    // Mouse tuning is applied every frame, so Shift/Alt also affect mouse drags & scroll.
    c.zoom_sensitivity = settings.zoom_speed * f;
    c.pan_sensitivity = settings.pan_speed * f;
    c.orbit_sensitivity = settings.orbit_speed * f;
    c.reversed_zoom = settings.invert_zoom;
    c.zoom_smoothness = settings.smoothness;
    c.pan_smoothness = settings.smoothness;
    c.orbit_smoothness = settings.smoothness;
    let (orbit_btn, pan_btn) = match settings.mouse {
        MouseScheme::LeftOrbit => (MouseButton::Left, MouseButton::Right),
        MouseScheme::RightOrbit => (MouseButton::Right, MouseButton::Middle),
    };
    c.button_orbit = orbit_btn;
    c.button_pan = pan_btn;
    // Alt is our "fast" modifier, so don't let panorbit treat modifiers specially.
    c.modifier_orbit = None;
    c.modifier_pan = None;

    // While the Settings window is capturing a key, no shortcut fires.
    if windows.rebinding.is_some() {
        return;
    }
    // Typing in a text box must not move the camera.
    if contexts
        .ctx_mut()
        .is_ok_and(|ctx| ctx.egui_wants_keyboard_input())
    {
        return;
    }
    let dt = time.delta_secs();
    let jp = |a| just_pressed(&settings, a, &keys, m);
    let hd = |a| held(&settings, a, &keys, m);

    for (action, scale) in [
        (Action::ShowMicrobes, Scale::Microbes),
        (Action::ShowDna, Scale::Dna),
        (Action::ShowAtoms, Scale::Atoms),
        (Action::ShowReactions, Scale::Reactions),
        (Action::ShowNeurons, Scale::Neurons),
        (Action::ShowEnzymes, Scale::Enzymes),
        (Action::ShowAxon, Scale::Axon),
        (Action::ShowBrain, Scale::Brain),
    ] {
        if jp(action) {
            show_scale(&mut world, &mut editor, &mut vs, scale);
        }
    }
    if jp(Action::Settings) {
        windows.settings = !windows.settings;
    }
    if jp(Action::Help) {
        vs.show_help = !vs.show_help;
    }
    if jp(Action::ToggleTrails) {
        vs.show_trails = !vs.show_trails;
    }
    if jp(Action::ToggleLabels) {
        vs.show_labels = !vs.show_labels;
    }
    if jp(Action::ToggleBox) {
        vs.show_box = !vs.show_box;
    }
    if jp(Action::Pause) {
        world.paused = !world.paused;
    }
    if jp(Action::Restart) {
        world.restart();
    }
    let i = WARPS.iter().position(|w| *w >= world.warp).unwrap_or(0);
    if jp(Action::WarpFaster) {
        world.warp = WARPS[(i + 1).min(WARPS.len() - 1)];
    }
    if jp(Action::WarpSlower) {
        world.warp = WARPS[i.saturating_sub(1)];
    }
    if jp(Action::ResetView) {
        vs.reframe = true;
    }
    if jp(Action::FocusSelection) {
        focus_selection(&mut vs, &editor, &world, &mut c);
    }

    // ---- held keys: smooth continuous motion, scaled by distance ----
    let radius = c.target_radius.max(1e-6);
    // Zoom: e-folding rate of 1.6/s → about ×5 per second at speed 1.
    let zoom_rate = 1.6 * settings.zoom_speed * f * dt;
    if hd(Action::ZoomIn) {
        c.target_radius = (radius * (-zoom_rate).exp()).max(c.zoom_lower_limit);
    }
    if hd(Action::ZoomOut) {
        c.target_radius = (radius * zoom_rate.exp()).min(c.zoom_upper_limit.unwrap_or(f32::MAX));
    }
    // Pan: one camera-distance per second at speed 1.
    let step = radius * settings.pan_speed * f * dt;
    let up = Vec3::Y;
    let fwd = {
        let v = tf.forward().as_vec3();
        let h = v - up * v.dot(up);
        h.try_normalize().unwrap_or(v)
    };
    let right = fwd.cross(up).normalize_or_zero();
    let mut d = Vec3::ZERO;
    for (a, v) in [
        (Action::PanForward, fwd),
        (Action::PanBack, -fwd),
        (Action::PanRight, right),
        (Action::PanLeft, -right),
        (Action::PanUp, up),
        (Action::PanDown, -up),
    ] {
        if hd(a) {
            d += v;
        }
    }
    if d != Vec3::ZERO {
        c.target_focus += d.normalize() * step;
    }
    // Orbit: 90° per second at speed 1.
    let turn = std::f32::consts::FRAC_PI_2 * settings.orbit_speed * f * dt;
    if hd(Action::OrbitLeft) {
        c.target_yaw -= turn;
    }
    if hd(Action::OrbitRight) {
        c.target_yaw += turn;
    }
    if hd(Action::OrbitUp) {
        c.target_pitch = (c.target_pitch + turn).min(1.55);
    }
    if hd(Action::OrbitDown) {
        c.target_pitch = (c.target_pitch - turn).max(-1.55);
    }
}

/// Centre the camera on the selected object, or on everything.
pub fn focus_selection(
    vs: &mut ViewState,
    editor: &Editor,
    world: &SimWorld,
    c: &mut PanOrbitCamera,
) {
    let props = editor.env.props(world.scale);
    match props.iter().find(|p| editor.selected == Some(p.id)) {
        Some(p) => {
            c.target_focus = prop_position(p);
            c.target_radius = prop_radius(p) * 6.0;
        }
        None => vs.reframe = true,
    }
}

// ---------------------------------------------------------------------------
// Key names
// ---------------------------------------------------------------------------

/// Keys that may be bound. Modifier keys are excluded on purpose: Shift = fine,
/// Alt = fast, Ctrl = part of a combination.
pub const BINDABLE_KEYS: &[KeyCode] = &[
    KeyCode::KeyA,
    KeyCode::KeyB,
    KeyCode::KeyC,
    KeyCode::KeyD,
    KeyCode::KeyE,
    KeyCode::KeyF,
    KeyCode::KeyG,
    KeyCode::KeyH,
    KeyCode::KeyI,
    KeyCode::KeyJ,
    KeyCode::KeyK,
    KeyCode::KeyL,
    KeyCode::KeyM,
    KeyCode::KeyN,
    KeyCode::KeyO,
    KeyCode::KeyP,
    KeyCode::KeyQ,
    KeyCode::KeyR,
    KeyCode::KeyS,
    KeyCode::KeyT,
    KeyCode::KeyU,
    KeyCode::KeyV,
    KeyCode::KeyW,
    KeyCode::KeyX,
    KeyCode::KeyY,
    KeyCode::KeyZ,
    KeyCode::Digit0,
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
    KeyCode::F1,
    KeyCode::F2,
    KeyCode::F3,
    KeyCode::F4,
    KeyCode::F5,
    KeyCode::F6,
    KeyCode::F7,
    KeyCode::F8,
    KeyCode::F9,
    KeyCode::F10,
    KeyCode::F11,
    KeyCode::F12,
    KeyCode::ArrowUp,
    KeyCode::ArrowDown,
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
    KeyCode::Space,
    KeyCode::Tab,
    KeyCode::Enter,
    KeyCode::Backspace,
    KeyCode::Delete,
    KeyCode::Insert,
    KeyCode::Home,
    KeyCode::End,
    KeyCode::PageUp,
    KeyCode::PageDown,
    KeyCode::Minus,
    KeyCode::Equal,
    KeyCode::Comma,
    KeyCode::Period,
    KeyCode::Slash,
    KeyCode::Semicolon,
    KeyCode::Quote,
    KeyCode::BracketLeft,
    KeyCode::BracketRight,
    KeyCode::Backslash,
    KeyCode::Backquote,
    KeyCode::Numpad0,
    KeyCode::Numpad1,
    KeyCode::Numpad2,
    KeyCode::Numpad3,
    KeyCode::Numpad4,
    KeyCode::Numpad5,
    KeyCode::Numpad6,
    KeyCode::Numpad7,
    KeyCode::Numpad8,
    KeyCode::Numpad9,
    KeyCode::NumpadAdd,
    KeyCode::NumpadSubtract,
    KeyCode::NumpadMultiply,
    KeyCode::NumpadDivide,
    KeyCode::NumpadDecimal,
    KeyCode::NumpadEnter,
];

/// Stable name stored in settings.json ("KeyG", "F10", "ArrowUp" …).
pub fn key_name(k: KeyCode) -> String {
    format!("{k:?}")
}

/// Friendly name for the UI ("G", "F10", "↑", "=" …).
pub fn display_key(k: KeyCode) -> String {
    let n = key_name(k);
    let special = match k {
        KeyCode::ArrowUp => Some("↑"),
        KeyCode::ArrowDown => Some("↓"),
        KeyCode::ArrowLeft => Some("←"),
        KeyCode::ArrowRight => Some("→"),
        KeyCode::Minus => Some("-"),
        KeyCode::Equal => Some("="),
        KeyCode::Comma => Some(","),
        KeyCode::Period => Some("."),
        KeyCode::Slash => Some("/"),
        KeyCode::Semicolon => Some(";"),
        KeyCode::Quote => Some("'"),
        KeyCode::BracketLeft => Some("["),
        KeyCode::BracketRight => Some("]"),
        KeyCode::Backslash => Some("\\"),
        KeyCode::Backquote => Some("`"),
        _ => None,
    };
    if let Some(s) = special {
        return s.to_string();
    }
    n.strip_prefix("Key")
        .or_else(|| n.strip_prefix("Digit"))
        .unwrap_or(&n)
        .to_string()
}

/// While rebinding: capture the next bindable key (Escape cancels).
pub fn capture_rebind(
    keys: Res<ButtonInput<KeyCode>>,
    mut windows: ResMut<Windows>,
    mut settings: ResMut<Settings>,
) {
    let Some(action) = windows.rebinding else {
        return;
    };
    if keys.just_pressed(KeyCode::Escape) {
        windows.rebinding = None;
        return;
    }
    let m = Mods::read(&keys);
    if let Some(k) = BINDABLE_KEYS
        .iter()
        .copied()
        .find(|k| keys.just_pressed(*k))
    {
        settings.binds.insert(
            action,
            KeyBind {
                key: key_name(k),
                ctrl: m.ctrl,
                shift: m.shift,
            },
        );
        windows.rebinding = None;
        let _ = settings.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_have_no_conflicts_and_every_key_resolves() {
        let s = Settings::default();
        assert!(s.conflicts().is_empty(), "{:?}", s.conflicts());
        for &a in Action::ALL {
            assert!(
                s.bind(a).code().is_some(),
                "{a:?} has unknown key {}",
                s.bind(a).key
            );
        }
    }

    #[test]
    fn settings_round_trip_through_json() {
        let mut s = Settings::default();
        s.binds.insert(
            Action::Help,
            KeyBind {
                key: "F5".into(),
                ctrl: true,
                shift: false,
            },
        );
        s.zoom_speed = 2.5;
        let text = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(back, s);
        assert_eq!(back.key_label(Action::Help), "Ctrl+F5");
    }

    #[test]
    fn ctrl_combos_do_not_trigger_plain_keys() {
        let s = Settings::default();
        let plain = Mods::default();
        let ctrl = Mods {
            ctrl: true,
            ..default()
        };
        let d = s.bind(Action::PanRight);
        let dup = s.bind(Action::Duplicate);
        assert!(mods_ok(&d, plain) && !mods_ok(&d, ctrl));
        assert!(mods_ok(&dup, ctrl) && !mods_ok(&dup, plain));
        // Shift (fine control) does not block a plain binding.
        assert!(mods_ok(
            &d,
            Mods {
                shift: true,
                ..default()
            }
        ));
    }
}
