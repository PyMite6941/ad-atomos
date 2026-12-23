// The simulation: the Rust library (src/sim) compiled to WebAssembly.
// Data crosses as JSON; see webpage/wasm/src/lib.rs for the other side.

export function connect(instance) {
  const x = instance.exports;
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();
  const read = (n) => decoder.decode(new Uint8Array(x.memory.buffer, x.out_ptr(), n));
  const send = (fn, value) => {
    const bytes = encoder.encode(JSON.stringify(value));
    const ptr = x.alloc(bytes.length);
    new Uint8Array(x.memory.buffer, ptr, bytes.length).set(bytes);
    const error = fn(ptr, bytes.length);
    if (error) throw new Error(read(error));
  };
  return {
    frame: () => JSON.parse(read(x.frame())),
    environment: () => JSON.parse(read(x.environment())),
    presets: () => JSON.parse(read(x.preset_list())),
    tutorial: () => JSON.parse(read(x.tutorial())),
    apply: (env) => send(x.apply, env),
    open: (env) => send(x.open, env),
    usePreset: (i) => x.use_preset(i),
    setScale: (i) => x.set_scale(i),
    setPaused: (paused) => x.set_paused(paused ? 1 : 0),
    setWarp: (warp) => x.set_warp(warp),
    restart: () => x.restart(),
    runFor: (seconds) => {
      const error = x.run_for(seconds);
      if (error) throw new Error(read(error));
    },
    advance: (wallSeconds, budgetMs) => x.advance(wallSeconds, budgetMs),
    // 0 light, 1 sound, 2 touch, 3 pinprick.
    trigger: (sense) => x.trigger(sense),
    // What a thing is and what it is doing; codes are in src/sim/explain.rs.
    explain: (kind, index) => JSON.parse(read(x.explain(kind, index))),
  };
}

export async function loadSim(url) {
  const imports = { env: { now_ms: () => performance.now() } };
  const { instance } = await WebAssembly.instantiateStreaming(fetch(url), imports);
  return connect(instance);
}
