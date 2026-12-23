//! The guided tour, shared by the desktop app and the web page so they never drift.

use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Step {
    pub title: &'static str,
    pub body: &'static str,
    /// Extra words for the desktop app only, and for the web page only.
    pub app: &'static str,
    pub web: &'static str,
    /// The web page element to point at (an id), if any.
    pub target: Option<&'static str>,
    /// "Show me": open this preset (by name), if any.
    pub preset: Option<&'static str>,
}

pub fn steps() -> Vec<Step> {
    vec![
        Step {
            title: "Welcome to Ad Atomos",
            body: "Eight small worlds, from atoms to a working brain. Each runs a real scientific model with measured numbers, and you can set up and change anything. This tour takes about two minutes; you can leave it at any time.",
            app: "",
            web: "",
            target: None,
            preset: None,
        },
        Step {
            title: "Eight worlds",
            body: "The top bar switches between microbes, DNA, atoms, reactions, neurons, enzymes, an axon and a brain. Keys 1 to 8 do the same. Each world keeps its own clock, so switching away pauses nothing you set up.",
            app: "",
            web: "",
            target: Some("worlds"),
            preset: None,
        },
        Step {
            title: "Look around",
            body: "Drag to orbit, right-drag to pan and scroll to zoom. Home reframes the view.",
            app: "Hold Shift for fine moves and Alt for fast ones. The Navigate window shows the zoom and has Focus and Reset.",
            web: "",
            target: Some("scene"),
            preset: None,
        },
        Step {
            title: "Control time",
            body: "Pause (Space), restart (R) and change the speed (, and .). Run for jumps ahead by an exact amount of simulated time, even while paused. Each world runs at its own natural pace: hours for microbes, picoseconds for atoms.",
            app: "",
            web: "",
            target: Some("top"),
            preset: None,
        },
        Step {
            title: "Start from a preset",
            body: "Presets are ready-made experiments. Press Show me to open a growing bacterial colony in time-lapse: watch the cells eat the sugar, divide, and slow down as it runs out.",
            app: "They are under Presets in the Environment window.",
            web: "They are in the Presets list of the Environment panel.",
            target: Some("presets"),
            preset: Some("Colony growth (37 °C, time-lapse)"),
        },
        Step {
            title: "Change anything",
            body: "Every setting in the Environment panel takes effect at once. Some keep the world running (like temperature); others start it again. Try warming the colony past 47 °C and watch the cells die.",
            app: "Ctrl+Z and Ctrl+Y undo and redo. Save writes your environment to a file; drop a saved file on the window to open it again.",
            web: "Your environment is kept in this browser. Save downloads it as a file; Open or drag a file onto the page to load one.",
            target: Some("controls"),
            preset: None,
        },
        Step {
            title: "Build",
            body: "Microbes and atoms take objects: sugar and repellent crystals, obstacles and pinned atoms. Add them from the Environment panel.",
            app: "Build mode (B) lets you click an object and drag its arrows: T moves, Y resizes, Delete removes it, Ctrl+D duplicates.",
            web: "Each object's position and size have their own sliders.",
            target: Some("controls"),
            preset: None,
        },
        Step {
            title: "Read the results",
            body: "The Inspector shows live measurements and charts. Press Show me for enzymes: the measured rate sits next to the Michaelis–Menten prediction, which is not built in but emerges from single molecules.",
            app: "",
            web: "",
            target: Some("inspector"),
            preset: Some("Acetylcholinesterase (nerve synapse)"),
        },
        Step {
            title: "A network of neurons",
            body: "The neurons world has cells from the cortex, thalamus and brainstem. Show me opens a patch of cortex: blue cells excite, pink ones inhibit, and white ones are firing now.",
            app: "",
            web: "",
            target: Some("worlds"),
            preset: Some("Cortex: pyramidal and basket cells"),
        },
        Step {
            title: "Along a nerve",
            body: "The axon world sends impulses down a nerve fibre. Show me opens a myelinated motor fibre, where the impulse jumps from node to node at about 50 m/s; compare the squid giant axon and a slow pain fibre in the presets.",
            app: "",
            web: "",
            target: Some("inspector"),
            preset: Some("Motor nerve fibre (myelinated, 10 µm)"),
        },
        Step {
            title: "A working brain",
            body: "The brain world joins sixteen real areas made of spiking neurons. Show me flashes a light: watch the signal travel from the eye to the visual cortex, up to the parietal and premotor areas, and out to the hand, which presses the button about 180 ms later, close to real people.",
            app: "",
            web: "",
            target: Some("inspector"),
            preset: Some("Reaction time: press when the light flashes"),
        },
        Step {
            title: "Point at anything",
            body: "Hold the pointer over anything in the view, such as a brain area, a cell or a molecule, to see what it is and what it is doing right now. In the brain world it also says which stimulus reached each area and how long it took.",
            app: "Turn this off with explain in the top bar.",
            web: "",
            target: Some("scene"),
            preset: None,
        },
        Step {
            title: "Learn more",
            body: "Help (F1) lists every world and key. Each model's equations, sources and limits are in docs/models.md. These are teaching models: close to real measurements, but not for research or medical decisions. Enjoy!",
            app: "Settings lets you rebind every key and tune the camera. Reopen this tour from the Tutorial button.",
            web: "Reopen this tour from the Tutorial button in the top bar.",
            target: Some("help-button"),
            preset: None,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_show_me_preset_exists() {
        let names: Vec<String> = super::super::presets::all()
            .into_iter()
            .map(|p| p.name)
            .collect();
        for step in steps() {
            if let Some(p) = step.preset {
                assert!(names.iter().any(|n| n == p), "missing preset {p}");
            }
        }
    }
}
