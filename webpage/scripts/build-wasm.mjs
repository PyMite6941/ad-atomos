// Compile the Rust simulation library (src/sim) to public/ad_atomos.wasm.
// Needs Rust with: rustup target add wasm32-unknown-unknown
// The .wasm is committed, so the page (and Vercel) builds without Rust.
import { execFileSync } from "node:child_process";
import { copyFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const crate = join(here, "..", "wasm");
const target = process.env.CARGO_TARGET_DIR || join(crate, "target");
execFileSync(
  "cargo",
  ["build", "--release", "--locked", "--target", "wasm32-unknown-unknown"],
  { cwd: crate, stdio: "inherit", env: { ...process.env, CARGO_TARGET_DIR: target } },
);
const built = join(target, "wasm32-unknown-unknown", "release", "ad_atomos_web.wasm");
const out = join(here, "..", "public", "ad_atomos.wasm");
copyFileSync(built, out);
console.log(`wrote ${out} (${Math.round(statSync(out).size / 1024)} KiB)`);
