#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Ad Atomos — entry point. The simulation lives in the `ad_atomos` library
//! (src/lib.rs → src/sim); this binary is the Bevy viewer/editor (src/app).

mod app;

fn main() {
    app::run();
}
