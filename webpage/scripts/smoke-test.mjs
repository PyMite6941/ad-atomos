// Load the WebAssembly simulation in Node and run every preset for a moment.
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { connect } from "../src/sim.js";

const here = dirname(fileURLToPath(import.meta.url));
const bytes = readFileSync(join(here, "..", "public", "ad_atomos.wasm"));
const { instance } = await WebAssembly.instantiate(bytes, { env: { now_ms: () => performance.now() } });
const sim = connect(instance);

const presets = sim.presets();
if (presets.length < 10) throw new Error(`only ${presets.length} presets`);
presets.forEach((p, i) => {
  sim.usePreset(i);
  for (let k = 0; k < 10; k++) sim.advance(1 / 30, 20);
  const f = sim.frame();
  if (f.scale !== p.scale) throw new Error(`${p.name}: shows ${f.scale}`);
  if (!(f.elapsed_s > 0)) throw new Error(`${p.name}: time did not move`);
  console.log(`ok  ${p.scale.padEnd(9)} ${p.name}`);
});
const env = sim.environment();
env.microbes.population = 99999;
sim.apply(env);
if (sim.environment().microbes.population !== 256) throw new Error("not sanitized");
let refused = false;
try { sim.apply({ dna: { sequence: 5 } }); } catch { refused = true; }
if (!refused) throw new Error("a bad environment was accepted");
console.log("all good");
