import Head from "next/head";
import { useEffect } from "react";

const WORLDS = [
  ["Microbes", "E. coli-like cells swim, sense sugar and repellent diffusing through the liquid, eat, grow, divide, and die when too hot."],
  ["DNA", "a helix of your sequence that melts apart when heated past its melting point."],
  ["Atoms", "noble-gas atoms pulling and pushing each other (Lennard-Jones), freezing and boiling."],
  ["Reactions", "gas molecules reacting one event at a time, settling at the equilibrium thermodynamics predicts."],
  ["Neurons", "spiking cells from the cortex, thalamus and brainstem wired into a network, and the Hodgkin–Huxley squid axon."],
  ["Enzymes", "real enzymes turning substrate into product one molecule at a time; Michaelis–Menten kinetics emerges, and a competitive inhibitor slows it."],
  ["Axon", "impulses travelling along a nerve fibre: the squid giant axon, a slow pain fibre, and myelinated fibres where the impulse jumps from node to node."],
  ["Brain", "sixteen real brain areas made of spiking neurons: light, sound, touch and pain travel in at their measured speeds, a decision becomes a button press, and you can close the eyes or fall asleep."],
];

// The simulation page. Markup only: src/main.js (three.js + the WebAssembly
// simulation) takes over once it is in the document.
let started = false;

export default function Home() {
  useEffect(() => {
    // Once per page load, even when React runs effects twice in development.
    if (started) return;
    started = true;
    import("../src/main.js").then((page) => page.start());
  }, []);

  return (
    <>
      <Head>
        <title>Ad Atomos</title>
        <meta name="viewport" content="width=device-width, initial-scale=1" />
      </Head>
      <canvas id="scene" aria-label="Simulation view" />

      <header id="top" className="panel">
        <strong className="brand">AD ATOMOS</strong>
        <nav id="worlds" aria-label="Worlds" />
        <span className="sep" />
        <button id="pause" title="Pause or run (Space)">⏸</button>
        <label>
          Speed <select id="warp" title="Slower or faster (, and .)" />
        </label>
        <button id="restart" title="Start this world again (R)">↺</button>
        <span className="sep" />
        <label>
          Run for <input id="run-for" size={6} defaultValue="10" /> s
        </label>
        <button id="run">Go</button>
        <span className="sep" />
        <span id="clock" className="mono" />
        <button id="tutorial-button" title="The guided tour">Tutorial</button>
        <button id="help-button" title="Help (F1)">?</button>
      </header>

      <aside id="environment" className="panel side left">
        <h2>Environment</h2>
        <div className="row">
          <select id="presets" aria-label="Presets" defaultValue="">
            <option value="">Presets…</option>
          </select>
        </div>
        <div className="row">
          <input id="env-name" aria-label="Environment name" />
          <button id="save" title="Download this environment as a file">Save</button>
          <label className="button" title="Open a saved environment file">
            Open
            <input id="open" type="file" accept=".json,application/json" hidden />
          </label>
        </div>
        <div id="controls" />
        <p id="message" className="message" role="status" />
      </aside>

      <aside id="inspector" className="panel side right">
        <h2 id="inspector-title">Inspector</h2>
        <dl id="stats" />
        <div id="charts" />
        <p id="note" className="small" />
      </aside>

      <div id="hover" className="panel hover" role="tooltip" hidden />

      <dialog id="help">
        <h2>Ad Atomos</h2>
        <p>
          Eight small worlds, each its own model with its own clock. Keys <kbd>1</kbd>–<kbd>8</kbd> switch between them.
          Hover over anything to see what it is and what it is doing.
        </p>
        <ul>
          {WORLDS.map(([name, text]) => (
            <li key={name}>
              <b>{name}</b>: {text}
            </li>
          ))}
        </ul>
        <p>
          Mouse: drag to orbit, right-drag to pan, scroll to zoom. <kbd>Space</kbd> pause, <kbd>,</kbd> <kbd>.</kbd> speed,{" "}
          <kbd>R</kbd> restart, <kbd>Home</kbd> reframe.
        </p>
        <p className="small">
          Simplified teaching models: not for research or medical decisions. Every formula, source and assumption is in the
          project&apos;s <code>docs/models.md</code>. Nothing you do here leaves your browser.
        </p>
        <div className="row">
          <button id="help-tutorial">Start the tutorial</button>
          <form method="dialog">
            <button>Close</button>
          </form>
        </div>
      </dialog>
    </>
  );
}
