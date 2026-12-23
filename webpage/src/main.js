// Ad Atomos web page: draws what the WebAssembly simulation computes and edits its
// environment. Like the desktop app, nothing here computes physics.
import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { loadSim } from "./sim.js";
import { createTutorial } from "./tutorial.js";

const SCALES = ["Microbes", "Dna", "Atoms", "Reactions", "Neurons", "Enzymes", "Axon", "Brain"];
const SCALE_LABEL = { Microbes: "Microbes", Dna: "DNA", Atoms: "Atoms", Reactions: "Reactions", Neurons: "Neurons", Enzymes: "Enzymes", Axon: "Axon", Brain: "Brain" };
const WARPS = [0.1, 0.5, 1, 10, 100];
const STORAGE_KEY = "ad-atomos-environment";
/// Molecules are drawn larger than life; real ones would be specks in their box.
const MOLECULE_ZOOM = 4;

const $ = (id) => document.getElementById(id);

/// Runs once the page's markup is in place (the Next.js page calls it).
export async function start() {
const sim = await loadSim("/ad_atomos.wasm");

// ---------------------------------------------------------------------------
// Scene
// ---------------------------------------------------------------------------

const canvas = $("scene");
const renderer = new THREE.WebGLRenderer({ canvas, antialias: false });
const scene = new THREE.Scene();
const camera = new THREE.PerspectiveCamera(50, 1, 0.05, 5000);
const controls = new OrbitControls(camera, canvas);
controls.enableDamping = true;
scene.add(new THREE.HemisphereLight(0xcfeff0, 0x203038, 1.6));
const sun = new THREE.DirectionalLight(0xffffff, 1.8);
sun.position.set(3, 5, 2);
scene.add(sun);

const BACKDROP = { Microbes: 0x05191d, Dna: 0x120a24, Atoms: 0x050812, Reactions: 0x0d0814, Neurons: 0x060716, Enzymes: 0x071210, Axon: 0x0d0a12, Brain: 0x0a0812 };

function resize() {
  const w = window.innerWidth;
  const h = window.innerHeight;
  // Render at reduced resolution and let CSS enlarge it with hard pixels.
  renderer.setPixelRatio(Math.min(window.devicePixelRatio, 1) * 0.6);
  renderer.setSize(w, h, false);
  camera.aspect = w / h;
  camera.updateProjectionMatrix();
}
window.addEventListener("resize", resize);
resize();

const flat = (color, extra = {}) =>
  new THREE.MeshLambertMaterial({ color, flatShading: true, ...extra });
const white = () => flat(0xffffff);

/// A fixed-capacity instanced mesh with per-instance colours.
function instanced(geometry, material, capacity) {
  const mesh = new THREE.InstancedMesh(geometry, material, capacity);
  mesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
  mesh.setColorAt(0, new THREE.Color());
  mesh.count = 0;
  mesh.frustumCulled = false;
  scene.add(mesh);
  return mesh;
}

const geo = {
  capsule: new THREE.CapsuleGeometry(0.5, 1.0, 2, 6),
  ball: new THREE.IcosahedronGeometry(1, 1),
  rod: new THREE.CylinderGeometry(1, 1, 1, 6),
  cube: new THREE.BoxGeometry(1, 1, 1),
  crystal: new THREE.OctahedronGeometry(1, 0),
  rock: new THREE.DodecahedronGeometry(1, 0),
};

const meshes = {
  cells: instanced(geo.capsule, white(), 256),
  balls: instanced(geo.ball, white(), 4100),
  rods: instanced(geo.rod, white(), 450),
  field: instanced(geo.cube, new THREE.MeshBasicMaterial({ transparent: true, opacity: 0.06, depthWrite: false }), 3500),
  crystals: instanced(geo.crystal, white(), 64),
  rocks: instanced(geo.rock, flat(0x8c7a6b), 64),
  halos: instanced(geo.ball, new THREE.MeshBasicMaterial({ transparent: true, opacity: 0.08, depthWrite: false }), 64),
};
// Brain areas: see-through, glowing brighter as they fire.
const regions = instanced(geo.ball, new THREE.MeshBasicMaterial({ transparent: true, opacity: 0.4, depthWrite: false }), 16);
meshes.regions = regions;
// Lines whose brightness varies (the brain's pathways).
const glowLines = new THREE.LineSegments(
  new THREE.BufferGeometry(),
  new THREE.LineBasicMaterial({ vertexColors: true, transparent: true, opacity: 0.8 }),
);
glowLines.frustumCulled = false;
scene.add(glowLines);
const SYSTEM_COLOR = {
  Vision: [0.45, 0.55, 1.0],
  Hearing: [0.35, 0.9, 0.55],
  Touch: [1.0, 0.65, 0.3],
  Pain: [1.0, 0.35, 0.35],
  Movement: [0.95, 0.85, 0.35],
  Memory: [0.4, 0.85, 0.95],
};
const regionColor = new THREE.Color();
const SKIN = new THREE.Color(0xd99e85);
const NERVE = new THREE.Color(0xe6d99e);
const BUTTON = new THREE.Color(0xbf2626);
const LAMP = new THREE.Color(0xd9cc8c);
/// A point `t` (0..1) of the way along a polyline.
function along(route, t) {
  const pts = route.map((p) => new THREE.Vector3(...p));
  const lengths = pts.slice(1).map((p, i) => p.distanceTo(pts[i]));
  let left = lengths.reduce((x, y) => x + y, 0) * t;
  for (let i = 0; i < lengths.length; i++) {
    if (left <= lengths[i]) return pts[i].clone().lerp(pts[i + 1], lengths[i] ? left / lengths[i] : 0);
    left -= lengths[i];
  }
  return pts[pts.length - 1];
}
function setGlowLines(points, colors) {
  glowLines.geometry.setAttribute("position", new THREE.Float32BufferAttribute(points, 3));
  glowLines.geometry.setAttribute("color", new THREE.Float32BufferAttribute(colors, 3));
}

const lines = new THREE.LineSegments(
  new THREE.BufferGeometry(),
  new THREE.LineBasicMaterial({ color: 0x9fb8ff, transparent: true, opacity: 0.35 }),
);
lines.frustumCulled = false;
scene.add(lines);
const box = new THREE.LineSegments(
  new THREE.EdgesGeometry(new THREE.BoxGeometry(1, 1, 1)),
  new THREE.LineBasicMaterial({ color: 0x80b3cc, transparent: true, opacity: 0.4 }),
);
scene.add(box);

const COLORS = {
  cell: new THREE.Color(0x4dd999),
  tumbling: new THREE.Color(0xffd94d),
  base: { A: new THREE.Color(0xf26652), T: new THREE.Color(0x59a6f2), G: new THREE.Color(0xf7bf4d), C: new THREE.Color(0x73d180) },
  backbone: [new THREE.Color(0xbfb8f2), new THREE.Color(0xf2b8d1)],
  species: { Neon: 0xff734d, Argon: 0xa68cfa, Krypton: 0xbfe6fa, Xenon: 0x5999ff },
  element: { H: new THREE.Color(0xf2f2eb), N: new THREE.Color(0x4d73ff), O: new THREE.Color(0xff4038), I: new THREE.Color(0x9440b8) },
  sugar: new THREE.Color(0x8cff59),
  repellent: new THREE.Color(0xff5973),
  pinned: new THREE.Color(0xd9cc8c),
  excitatory: new THREE.Color(0x5999ff),
  inhibitory: new THREE.Color(0xff738c),
  firing: new THREE.Color(0xffffcc),
  // Enzymes: free, holding substrate, blocked; then substrate, product, inhibitor.
  enzyme: [new THREE.Color(0x73b380), new THREE.Color(0xd9ff8c), new THREE.Color(0x734d8c)],
  small: [new THREE.Color(0xffb340), new THREE.Color(0x66d9ff), new THREE.Color(0xd959f2)],
};
const a2 = new THREE.Vector3();
const b2 = new THREE.Vector3();
const voltage = new THREE.Color();
/// Resting blue (−80 mV) through red to firing yellow-white (+40 mV), in 8 steps
/// like the desktop app.
function voltageColor(mv) {
  const t = Math.round(Math.min(7, Math.max(0, ((mv + 80) / 120) * 7))) / 7;
  return voltage.setRGB(0.2 + 0.8 * t, 0.3 + 0.7 * t * t, 0.75 - 0.35 * t, THREE.SRGBColorSpace);
}
const ELEMENT_RADIUS = { H: 0.32, N: 0.55, O: 0.55, I: 1.05 };
const COMPLEMENT = { A: "T", T: "A", G: "C", C: "G" };

const m4 = new THREE.Matrix4();
const q = new THREE.Quaternion();
const v = new THREE.Vector3();
const s = new THREE.Vector3();
const UP = new THREE.Vector3(0, 1, 0);

function put(mesh, i, position, quaternion, scale, color) {
  m4.compose(position, quaternion, scale);
  mesh.setMatrixAt(i, m4);
  if (color) mesh.setColorAt(i, color);
}
function ball(mesh, i, x, y, z, r, color) {
  put(mesh, i, v.set(x, y, z), q.identity(), s.setScalar(r), color);
}
const a = new THREE.Vector3();
const b = new THREE.Vector3();
function rod(mesh, i, from, to, r, color) {
  const dir = b.subVectors(to, from);
  const length = dir.length();
  q.setFromUnitVectors(UP, length > 0 ? dir.clone().divideScalar(length) : UP);
  put(mesh, i, a.addVectors(from, to).multiplyScalar(0.5), q, s.set(r, length, r), color);
}
function finish(mesh, count) {
  mesh.count = count;
  mesh.instanceMatrix.needsUpdate = true;
  if (mesh.instanceColor) mesh.instanceColor.needsUpdate = true;
}

function drawProps(props, editingScale) {
  let crystals = 0;
  let rocks = 0;
  let halos = 0;
  const t = performance.now() / 1000;
  for (const p of props) {
    const [x, y, z] = p.position;
    const picked = p.id === selected;
    if (p.kind === "Food" || p.kind === "Repellent") {
      const color = picked ? COLORS.tumbling : p.kind === "Food" ? COLORS.sugar : COLORS.repellent;
      q.setFromAxisAngle(UP, t);
      put(meshes.crystals, crystals++, v.set(x, y, z), q, s.setScalar(3.5), color);
      ball(meshes.halos, halos++, x, y, z, Math.min(p.radius, 6) * (1 + 0.05 * Math.sin(t * 2)), color);
    } else if (p.kind === "Obstacle") {
      put(meshes.rocks, rocks++, v.set(x, y, z), q.identity(), s.setScalar(p.radius));
    } else if (p.kind === "PinnedAtom" && editingScale === "Atoms") {
      // Pinned atoms are drawn with the others; mark the selected one.
      if (picked) ball(meshes.halos, halos++, x, y, z, 2.2, COLORS.tumbling);
    }
  }
  finish(meshes.crystals, crystals);
  finish(meshes.rocks, rocks);
  finish(meshes.halos, halos);
}

function setLines(points) {
  lines.geometry.setAttribute("position", new THREE.Float32BufferAttribute(points, 3));
  lines.geometry.computeBoundingSphere();
}

function showBox(half) {
  box.visible = Boolean(half);
  if (half) box.scale.set(half[0] * 2, half[1] * 2, half[2] * 2);
}

const fieldColor = new THREE.Color();
function drawField(scene_, used) {
  const [nx, ny, nz] = scene_.grid;
  const half = scene_.half;
  const size = [0, 1, 2].map((k) => (2 * half[k]) / scene_.grid[k]);
  const most = Math.max(1e-9, ...scene_.glucose, ...scene_.repellent);
  let n = used;
  for (const [values, color] of [[scene_.glucose, COLORS.sugar], [scene_.repellent, COLORS.repellent]]) {
    for (let i = 0; i < values.length; i++) {
      const share = values[i] / most;
      if (share < 0.08) continue;
      const x = i % nx;
      const y = Math.floor(i / nx) % ny;
      const z = Math.floor(i / (nx * ny));
      fieldColor.copy(color).multiplyScalar(0.4 + 0.6 * share);
      const k = Math.cbrt(share) * 0.55;
      put(
        meshes.field,
        n++,
        v.set(-half[0] + (x + 0.5) * size[0], -half[1] + (y + 0.5) * size[1], -half[2] + (z + 0.5) * size[2]),
        q.identity(),
        s.set(size[0] * k, size[1] * k, size[2] * k),
        fieldColor,
      );
    }
  }
  finish(meshes.field, n);
}

function draw(frame) {
  const sc = frame.scene;
  for (const mesh of Object.values(meshes)) mesh.count = 0;
  setLines([]);
  setGlowLines([], []);
  scene.background = new THREE.Color(BACKDROP[frame.scale]);
  scene.fog = new THREE.Fog(BACKDROP[frame.scale], camera.position.length(), camera.position.length() + extent(frame) * 4);
  if (frame.scale === "Microbes") {
    const c = sc.cells;
    let n = 0;
    for (let i = 0; i < c.length; i += 8) {
      v.set(c[i + 3], c[i + 4], c[i + 5]);
      q.setFromUnitVectors(UP, v);
      // Cells lengthen as they grow, then divide.
      put(meshes.cells, n++, v.set(c[i], c[i + 1], c[i + 2]), q, s.set(1, 0.6 + 0.4 * c[i + 6], 1), c[i + 7] ? COLORS.tumbling : COLORS.cell);
    }
    finish(meshes.cells, n);
    if (view.field) drawField(sc, 0);
    drawProps(env.microbes.props, "Microbes");
    showBox(sc.half);
  } else if (frame.scale === "Dna") {
    const p = sc.pairs;
    const seq = sc.sequence;
    let balls = 0;
    let rods = 0;
    const strand = [new THREE.Vector3(), new THREE.Vector3()];
    const prev = [new THREE.Vector3(), new THREE.Vector3()];
    for (let i = 0; i * 7 < p.length; i++) {
      const o = i * 7;
      strand[0].set(p[o], p[o + 1], p[o + 2]);
      strand[1].set(p[o + 3], p[o + 4], p[o + 5]);
      const mid = strand[0].clone().add(strand[1]).multiplyScalar(0.5);
      const reach = 1 - 0.6 * p[o + 6];
      const letters = [seq[i], COMPLEMENT[seq[i]]];
      for (const k of [0, 1]) {
        const at = strand[k];
        ball(meshes.balls, balls++, at.x, at.y, at.z, 0.16, COLORS.backbone[k]);
        rod(meshes.rods, rods++, at, at.clone().lerp(mid, reach), 0.09, COLORS.base[letters[k]]);
        if (i > 0) rod(meshes.rods, rods++, prev[k], at, 0.07, COLORS.backbone[k]);
        prev[k].copy(at);
      }
    }
    finish(meshes.balls, balls);
    finish(meshes.rods, rods);
    showBox(null);
  } else if (frame.scale === "Atoms") {
    const p = sc.positions;
    const color = new THREE.Color(COLORS.species[sc.species]);
    const pinned = env.atoms.props.length;
    let n = 0;
    for (let i = 0; i < p.length; i += 3) {
      const isPinned = n >= p.length / 3 - pinned;
      ball(meshes.balls, n++, p[i], p[i + 1], p[i + 2], sc.sigma_a * 0.32, isPinned ? COLORS.pinned : color);
    }
    finish(meshes.balls, n);
    const near = sc.bond_a;
    const segments = [];
    for (let i = 0; i < p.length; i += 3) {
      for (let j = i + 3; j < p.length; j += 3) {
        const dx = p[i] - p[j];
        const dy = p[i + 1] - p[j + 1];
        const dz = p[i + 2] - p[j + 2];
        if (dx * dx + dy * dy + dz * dz < near * near) segments.push(p[i], p[i + 1], p[i + 2], p[j], p[j + 1], p[j + 2]);
      }
    }
    setLines(segments);
    drawProps(env.atoms.props, "Atoms");
    showBox(sc.boxed ? [sc.half_a, sc.half_a, sc.half_a] : null);
  } else if (frame.scale === "Neurons") {
    const c = sc.cells;
    let n = 0;
    for (let i = 0; i < c.length; i += 6) {
      const firing = c[i + 5];
      const color = firing ? COLORS.firing : c[i + 3] ? COLORS.inhibitory : COLORS.excitatory;
      // A cell body is 10–20 µm across; firing cells swell slightly.
      ball(meshes.balls, n++, c[i], c[i + 1], c[i + 2], firing ? 9 : 7, color);
    }
    finish(meshes.balls, n);
    setLines(sc.links);
    showBox([sc.half, sc.half, sc.half]);
  } else if (frame.scale === "Brain") {
    sc.areas.forEach((a, i) => {
      const level = Math.min(4, Math.max(0, Math.round((a.rate - a.rest) / 15))) / 4;
      const [cr, cg, cb] = SYSTEM_COLOR[a.system];
      const k = 0.5 + 0.5 * level;
      regionColor.setRGB(cr * k, cg * k, cb * k, THREE.SRGBColorSpace);
      put(regions, i, v.set(...a.centre), q.identity(), s.set(...a.half), regionColor);
    });
    finish(regions, sc.areas.length);
    const c = sc.cells;
    let balls = 0;
    for (let i = 0; i < c.length; i += 5) {
      const firing = c[i + 4];
      ball(meshes.balls, balls++, c[i], c[i + 1], c[i + 2], firing ? 0.16 : 0.09, firing ? COLORS.firing : COLORS.excitatory);
    }
    sc.sources.forEach((src, i) => {
      const lit = src.active ? COLORS.firing : LAMP;
      if (i === 1 || i === 3) put(meshes.crystals, i === 1 ? 0 : 1, v.set(...src.at), q.identity(), s.setScalar(i === 1 ? 0.8 : 0.35), lit);
      else ball(meshes.balls, balls++, ...src.at, i === 0 ? 0.8 : 0.35, lit);
    });
    finish(meshes.crystals, 2);
    for (const sig of sc.signals) {
      if (sig.progress >= 1) continue;
      const at = along(sig.route, sig.progress);
      ball(meshes.balls, balls++, at.x, at.y, at.z, 0.3, sig.slow ? COLORS.repellent : COLORS.firing);
    }
    finish(meshes.balls, balls);
    put(meshes.rocks, 0, v.set(...sc.ear), q.identity(), s.setScalar(0.8), SKIN);
    put(meshes.rocks, 1, v.set(...sc.hand), q.identity(), s.set(1.7, 0.7, 2.3), SKIN);
    finish(meshes.rocks, 2);
    let rods = 0;
    a2.set(...sc.button).y -= 0.25;
    b2.set(...sc.button).y += 0.25;
    rod(meshes.rods, rods++, a2, b2, 1.0, sc.pressed ? COLORS.firing : BUTTON);
    rod(meshes.rods, rods++, a2.set(...sc.spine[0]), b2.set(...sc.spine[1]), 0.5, NERVE);
    finish(meshes.rods, rods);
    // Pathways, brighter the more spikes they carry; nerves from the senses.
    const points = [];
    const colors = [];
    for (const [from, to, rate] of sc.pathways) {
      const k = Math.min(0.9, 0.15 + rate / 60);
      points.push(...sc.areas[from].centre, ...sc.areas[to].centre);
      colors.push(k, k * 0.95, k * 0.75, k, k * 0.95, k * 0.75);
    }
    setGlowLines(points, colors);
    showBox(null);
  } else if (frame.scale === "Axon") {
    // The fibre is drawn thicker than life; colour shows the membrane voltage.
    const r = Math.max(sc.diameter_mm / 2, sc.length_mm * 0.015);
    const p = sc.parts;
    let balls = 0;
    let rods = 0;
    for (let i = 0; i < p.length; i += 4) {
      const color = voltageColor(p[i + 3]);
      if (p[i + 2]) {
        ball(meshes.balls, balls++, p[i], 0, 0, r * 1.15, color);
      } else {
        a2.set(p[i] - p[i + 1] / 2, 0, 0);
        b2.set(p[i] + p[i + 1] / 2, 0, 0);
        rod(meshes.rods, rods++, a2, b2, r, color);
      }
    }
    finish(meshes.balls, balls);
    finish(meshes.rods, rods);
    setLines([]);
    showBox(null);
  } else if (frame.scale === "Enzymes") {
    // Real enzymes are 5–10 nm across and substrates under 1 nm: small molecules
    // are drawn larger than life so they show in the box.
    const big = Math.max(3, sc.half * 0.035);
    const tiny = Math.max(0.8, sc.half * 0.012);
    let n = 0;
    for (let i = 0; i < sc.enzymes.length; i += 4) {
      const e = sc.enzymes;
      ball(meshes.balls, n++, e[i], e[i + 1], e[i + 2], big, COLORS.enzyme[e[i + 3]]);
    }
    for (let i = 0; i < sc.molecules.length && n < 4100; i += 4) {
      const m = sc.molecules;
      ball(meshes.balls, n++, m[i], m[i + 1], m[i + 2], tiny, COLORS.small[m[i + 3]]);
    }
    finish(meshes.balls, n);
    setLines([]);
    showBox([sc.half, sc.half, sc.half]);
  } else {
    const m = sc.molecules;
    let n = 0;
    const axis = new THREE.Vector3();
    const offset = new THREE.Vector3();
    for (let i = 0; i < m.length; i += 8) {
      const kind = sc.kinds[m[i]];
      axis.set(m[i + 4], m[i + 5], m[i + 6]).normalize();
      q.setFromAxisAngle(axis, m[i + 7]);
      for (const [element, x, y, z] of kind.atoms) {
        offset.set(x, y, z).applyQuaternion(q).multiplyScalar(MOLECULE_ZOOM);
        ball(meshes.balls, n++, m[i + 1] + offset.x, m[i + 2] + offset.y, m[i + 3] + offset.z, ELEMENT_RADIUS[element] * MOLECULE_ZOOM, COLORS.element[element]);
      }
    }
    finish(meshes.balls, n);
    showBox([sc.half_a, sc.half_a, sc.half_a]);
  }
}

/// Half the size of what is shown, in display units.
function extent(frame) {
  const sc = frame.scene;
  switch (frame.scale) {
    case "Microbes":
      return Math.max(...sc.half);
    case "Dna":
      return Math.max(3, sc.stats.length_nm / 2);
    case "Atoms": {
      if (sc.boxed) return sc.half_a;
      let far = 6;
      for (let i = 0; i < sc.positions.length; i += 3) {
        far = Math.max(far, Math.hypot(sc.positions[i], sc.positions[i + 1], sc.positions[i + 2]));
      }
      return Math.min(far, 60);
    }
    case "Neurons":
    case "Enzymes":
      return sc.half;
    case "Axon":
      return sc.length_mm / 2;
    case "Brain":
      return 8;
    default:
      return sc.half_a;
  }
}

function frameCamera(frame) {
  const r = extent(frame) * 3.4;
  const brain = frame.scale === "Brain";
  // The brain is seen from the left (the modelled half), a little in front.
  const pitch = frame.scale === "Dna" ? 0.1 : brain ? 0.2 : 0.4;
  const yaw = brain ? -1.15 : 0.6;
  const focus = brain ? new THREE.Vector3(-1, -2.5, 0.5) : new THREE.Vector3();
  camera.position.set(Math.sin(yaw) * Math.cos(pitch) * r, Math.sin(pitch) * r, Math.cos(yaw) * Math.cos(pitch) * r).add(focus);
  camera.near = r / 500;
  camera.far = r * 20;
  camera.updateProjectionMatrix();
  controls.target.copy(focus);
  controls.update();
}

// ---------------------------------------------------------------------------
// Environment editing
// ---------------------------------------------------------------------------

let env = sim.environment();
let selected = null;
const view = { field: true };

try {
  const saved = localStorage.getItem(STORAGE_KEY);
  if (saved) {
    sim.open(JSON.parse(saved));
    env = sim.environment();
  }
} catch {
  // A broken saved copy: start from the default.
}

function say(text) {
  $("message").textContent = text;
}

/// Send the edited environment to the simulation and remember it.
function commit() {
  try {
    sim.apply(env);
    localStorage.setItem(STORAGE_KEY, JSON.stringify(env));
    say("");
  } catch (e) {
    say(e.message);
  }
}

const get = (path) => path.reduce((o, k) => o[k], env);
function set(path, value) {
  const last = path[path.length - 1];
  path.slice(0, -1).reduce((o, k) => o[k], env)[last] = value;
}

const el = (tag, props = {}, ...children) => {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
};

function format(x) {
  if (x === 0) return "0";
  const a = Math.abs(x);
  if (a >= 1e4 || a < 1e-2) return x.toExponential(1);
  return Number(x.toFixed(a >= 100 ? 0 : a >= 10 ? 1 : 2)).toString();
}

/// A slider. `log` sliders move by factors; `zero` lets their far left mean 0.
function slider(label, path, lo, hi, { unit = "", step, log = false, zero = false, int = false, after } = {}) {
  const value = el("span", { className: "value" });
  const input = el("input", { type: "range", min: 0, max: 1000, step: 1 });
  const toSlider = (x) => (log ? (x <= lo ? 0 : (1000 * Math.log(x / lo)) / Math.log(hi / lo)) : (1000 * (x - lo)) / (hi - lo));
  const fromSlider = (t) => {
    let x = log ? lo * Math.pow(hi / lo, t / 1000) : lo + ((hi - lo) * t) / 1000;
    if (zero && t == 0) x = 0;
    if (int) x = Math.round(x);
    else if (step) x = Math.round(x / step) * step;
    return x;
  };
  const show = () => (value.textContent = `${format(get(path))}${unit}`);
  input.value = toSlider(get(path));
  show();
  input.addEventListener("input", () => {
    set(path, fromSlider(Number(input.value)));
    show();
    commit();
    after?.();
  });
  return el("div", { className: "control" }, el("span", {}, label), value, input);
}

function choice(label, path, options, after) {
  const select = el("select");
  for (const [value, text] of options) select.append(el("option", { value, textContent: text }));
  select.value = get(path);
  select.addEventListener("change", () => {
    set(path, select.value);
    commit();
    after?.();
  });
  return el("div", { className: "control" }, el("span", {}, label), el("span"), select);
}

function checkbox(label, path) {
  const box_ = el("input", { type: "checkbox", checked: get(path) });
  box_.addEventListener("change", () => {
    set(path, box_.checked);
    commit();
  });
  return el("label", { className: "row" }, box_, label);
}

function seed(path) {
  const input = el("input", { type: "number", min: 0, value: get(path), className: "seed" });
  input.addEventListener("change", () => {
    set(path, Math.max(0, Math.floor(Number(input.value) || 0)));
    commit();
  });
  const again = el("button", { textContent: "New", title: "Another random start" });
  again.addEventListener("click", () => {
    set(path, Math.floor(Math.random() * 1e9));
    input.value = get(path);
    commit();
  });
  return el("div", { className: "row" }, el("span", {}, "Random start"), input, again);
}

const heading = (text) => el("h3", { textContent: text });
const small = (text) => el("p", { className: "small", textContent: text });

const PROP_KINDS = {
  Microbes: [["Food", "Sugar crystal"], ["Repellent", "Repellent crystal"], ["Obstacle", "Obstacle"]],
  Atoms: [["PinnedAtom", "Pinned atom"]],
};

function objects(scale) {
  const key = scale === "Microbes" ? "microbes" : "atoms";
  const props = env[key].props;
  const half = scale === "Microbes" ? env.microbes.half_size_um : [env.atoms.half_size_a, env.atoms.half_size_a, env.atoms.half_size_a];
  const unit = scale === "Microbes" ? " µm" : " Å";
  const out = [heading("Objects")];
  const buttons = el("div", { className: "row" });
  for (const [kind, label] of PROP_KINDS[scale]) {
    const add = el("button", { textContent: `+ ${label}` });
    add.addEventListener("click", () => {
      if (props.length >= 32) return say("That's the most objects a box can hold.");
      let id = 1;
      while (props.some((p) => p.id === id)) id++;
      const spread = scale === "Atoms" ? 6 : 0.6;
      const position = half.map((h) => (scale === "Atoms" ? (Math.random() - 0.5) * 2 * spread : (Math.random() - 0.5) * 2 * h * spread));
      const radius = { Food: 18, Repellent: 18, Obstacle: 10, PinnedAtom: 1.5 }[kind];
      props.push({ id, kind, position, radius, strength: 1 });
      selected = id;
      commit();
      buildControls();
    });
    buttons.append(add);
  }
  out.push(buttons);
  props.forEach((p, index) => {
    const path = [key, "props", index];
    const label = Object.fromEntries(PROP_KINDS[scale])[p.kind];
    const remove = el("button", { textContent: "Delete" });
    remove.addEventListener("click", () => {
      props.splice(index, 1);
      commit();
      buildControls();
    });
    const head = el("div", { className: "object-head" }, el("b", { textContent: `${label} ${p.id}` }), remove);
    const box_ = el("div", { className: "object" }, head);
    box_.addEventListener("pointerenter", () => (selected = p.id));
    box_.addEventListener("pointerleave", () => (selected = null));
    ["X", "Y", "Z"].forEach((axis, k) => box_.append(slider(axis, [...path, "position", k], -half[k], half[k], { unit, step: 0.5 })));
    if (p.kind !== "PinnedAtom") box_.append(slider(p.kind === "Obstacle" ? "Radius" : "Reach", [...path, "radius"], 0.5, 100, { unit: " µm", step: 0.5 }));
    if (p.kind === "Food" || p.kind === "Repellent") box_.append(slider("Holds", [...path, "strength"], 0.001, 100, { unit: " mM", log: true, zero: true }));
    out.push(box_);
  });
  return out;
}

function buildControls() {
  const c = $("controls");
  c.replaceChildren();
  $("env-name").value = env.name;
  const scale = current.scale;
  if (scale === "Microbes") {
    const m = ["microbes"];
    c.append(
      heading("Liquid"),
      slider("Temperature", [...m, "temperature_c"], 1, 60, { unit: " °C", step: 0.5 }),
      slider("Thickness", [...m, "viscosity"], 0.5, 100, { unit: "× water", log: true }),
      ...["X", "Y", "Z"].map((axis, k) => slider(`Flow ${axis}`, [...m, "flow_um_s", k], -100, 100, { unit: " µm/s", step: 1 })),
      heading("Box"),
      ...["Half width", "Half height", "Half depth"].map((label, k) => slider(label, [...m, "half_size_um", k], 10, 200, { unit: " µm", step: 1 })),
      choice("Edges", [...m, "boundary"], [["Walls", "Walls (fresh liquid beyond)"], ["Wrap", "Wrap around"]]),
      heading("Cells"),
      slider("How many at the start", [...m, "population"], 1, 256, { int: true }),
      slider("Speed in water", [...m, "swim_speed_um_s"], 0, 100, { unit: " µm/s", step: 1 }),
      slider("Tumbles", [...m, "tumble_rate_hz"], 0, 20, { unit: " /s", step: 0.1 }),
      slider("Sense of smell", [...m, "sensitivity"], 0, 20, { step: 0.1 }),
      seed([...m, "seed"]),
      heading("Food and growth"),
      slider("Sugar everywhere", [...m, "glucose_mm"], 0.001, 100, { unit: " mM", log: true, zero: true }),
      checkbox("Cells eat, grow, divide and die", [...m, "growth"]),
      slider("Growth time-lapse", [...m, "fast_forward"], 1, 3600, { unit: "×", log: true, int: true }),
      small("Growth takes tens of minutes, so it runs this many times faster than swimming."),
      ...objects("Microbes"),
    );
    const show = el("input", { type: "checkbox", checked: view.field });
    show.addEventListener("change", () => (view.field = show.checked));
    c.append(el("label", { className: "row" }, show, "Show dissolved sugar and repellent"));
  } else if (scale === "Dna") {
    const text = el("textarea", { rows: 3, value: env.dna.sequence, spellcheck: false });
    text.addEventListener("input", () => {
      const clean = text.value.replace(/\s/g, "").toUpperCase();
      if (!clean || clean.length > 64) return say("A sequence needs 1 to 64 bases.");
      const bad = [...clean].find((ch) => !"ATGC".includes(ch));
      if (bad) return say(`"${bad}" is not a DNA base; use A, T, G and C.`);
      env.dna.sequence = clean;
      commit();
    });
    c.append(
      heading("Sequence"),
      text,
      heading("Conditions"),
      slider("Temperature", ["dna", "temperature_c"], 0, 110, { unit: " °C", step: 0.5 }),
      slider("Salt", ["dna", "salt_mm"], 1, 2000, { unit: " mM", log: true }),
      choice("Helix form", ["dna", "form"], [["A", "A (dry, wide)"], ["B", "B (in cells)"], ["Z", "Z (left-handed)"]]),
      small("Heat it past the melting point and the strands come apart from the ends."),
    );
  } else if (scale === "Atoms") {
    const p = ["atoms"];
    c.append(
      heading("Atoms"),
      choice("Element", [...p, "species"], ["Neon", "Argon", "Krypton", "Xenon"].map((x) => [x, x])),
      slider("How many", [...p, "count"], 1, 128, { int: true }),
      choice("Start as", [...p, "lattice"], [["Cubic", "Cubes"], ["Fcc", "Close-packed"]]),
      slider("Spacing", [...p, "spacing"], 0.95, 5, { unit: "×", step: 0.01 }),
      seed([...p, "seed"]),
      heading("Heat"),
      slider("Temperature", [...p, "temperature_k"], 1, 1000, { unit: " K", log: true }),
      checkbox("Hold this temperature", [...p, "thermostat"]),
      heading("Box"),
      choice("Box", [...p, "boundary"], [["Open", "None"], ["Walls", "Walls"], ["Wrap", "Wrap around"]], buildControls),
      ...(env.atoms.boundary !== "Open" ? [slider("Half width", [...p, "half_size_a"], 8, 80, { unit: " Å", step: 0.5 })] : []),
      small("Changes other than temperature start the atoms again."),
      ...objects("Atoms"),
    );
  } else if (scale === "Axon") {
    const x = ["axon"];
    const fibre = (myelinated) => {
      // Switching kind starts from that kind's own preset.
      const p = presets.find((p) => p.scale === "Axon" && p.axon.myelinated === myelinated);
      if (p) env.axon = { ...p.axon };
      commit();
      env = sim.environment();
      current = sim.frame();
      buildControls();
    };
    c.append(
      heading("Fibre"),
      checkbox("Myelinated (nodes of Ranvier)", [...x, "myelinated"]),
      ...(env.axon.myelinated ? [] : [checkbox("Mammalian channels (else squid)", [...x, "mammalian"])]),
      slider("Diameter", [...x, "diameter_um"], 0.2, env.axon.myelinated ? 25 : 1000, { unit: " µm", log: true }),
      slider("Length", [...x, "length_mm"], 1, 200, { unit: " mm", log: true }),
      slider("Axoplasm resistivity", [...x, "resistivity"], 10, 300, { unit: " Ω·cm", step: 0.1 }),
      heading("Conditions"),
      slider("Temperature", [...x, "temperature_c"], 0, 45, { unit: " °C", step: 0.1 }),
      slider("Stimulus (1 ≈ weakest that fires)", [...x, "stimulus"], 0, 20, { step: 0.1 }),
      slider("Stimulus every", [...x, "interval_ms"], 1, 1000, { unit: " ms", log: true }),
      slider("Time per second", [...x, "time_scale"], 1e-6, 0.1, { unit: " s", log: true }),
      small("Temperature, stimulus and speed change the running fibre; anything else builds a new one. Squid channels stop working near 30 °C; mammalian ones are adapted to body heat."),
    );
    // Re-start from a preset when the fibre kind flips.
    c.querySelector("input[type=checkbox]")?.addEventListener("change", () => fibre(env.axon.myelinated));
  } else if (scale === "Brain") {
    const b = ["brain"];
    const senses = [
      ["light", "Light", 0],
      ["sound", "Sound", 1],
      ["touch", "Touch", 2],
      ["pain", "Pinprick", 3],
    ];
    c.append(
      heading("Person"),
      choice("State", [...b, "state"], [["Awake", "Awake, eyes open"], ["EyesClosed", "Awake, eyes closed"], ["Asleep", "Deep sleep"]]),
      checkbox("Press the button when something happens", [...b, "respond"]),
      heading("Stimuli"),
    );
    for (const [key, label, code] of senses) {
      const now = el("button", { textContent: "Now", title: "Present it once, now" });
      now.addEventListener("click", () => sim.trigger(code));
      const pattern = choice(label, [...b, key, "pattern"], [["Off", "Off"], ["Repeat", "Repeat"], ["Steady", "Steady"]], buildControls);
      pattern.append(now);
      c.append(pattern);
      const st = env.brain[key];
      if (st.pattern !== "Off") c.append(slider("Strength", [...b, key, "strength"], 0, 2, { step: 0.05 }));
      if (st.pattern === "Repeat") {
        c.append(
          slider("Every", [...b, key, "every_s"], 0.2, 10, { unit: " s", step: 0.1 }),
          slider("Lasting", [...b, key, "duration_ms"], 5, 1000, { unit: " ms", log: true }),
        );
      }
    }
    c.append(
      heading("Model"),
      slider("Time per second", [...b, "time_scale"], 0.005, 1, { unit: " s", log: true }),
      slider("Cells per area", [...b, "cells_per_area"], 5, 80, { int: true }),
      slider("Background noise", [...b, "noise"], 0, 10, { step: 0.1 }),
      small("The left half of a brain: it feels the right hand and moves it. Each area is a small population of spiking neurons, and signals take real times to travel. Hover over anything to see what it is doing."),
    );
  } else if (scale === "Enzymes") {
    const z = ["enzymes"];
    const st = current.scene.stats ?? {};
    c.append(
      heading("Enzyme"),
      choice(
        "Enzyme",
        [...z, "enzyme"],
        [
          ["Acetylcholinesterase", "Acetylcholinesterase"],
          ["CarbonicAnhydrase", "Carbonic anhydrase"],
          ["Fumarase", "Fumarase"],
          ["BetaLactamase", "β-Lactamase"],
        ],
        () => {
          // Start from that enzyme's own preset: substrate at twice its K_M.
          const p = presets.find((p) => p.scale === "Enzymes" && p.enzymes.enzyme === env.enzymes.enzyme && p.enzymes.inhibitor_um === 0);
          if (p) env.enzymes = { ...p.enzymes };
          commit();
          env = sim.environment();
          current = sim.frame();
          buildControls();
        },
      ),
      small(st.name ? `${st.substrate} → ${st.product}: ${st.role}. k_cat ${format(st.kcat)} per second, K_M ${format(st.km_um)} µM.` : ""),
      heading("Mixture"),
      slider("Enzyme molecules", [...z, "enzymes"], 1, 40, { int: true }),
      slider("Enzyme", [...z, "enzyme_um"], 1e-4, 1000, { unit: " µM", log: true }),
      slider("Substrate", [...z, "substrate_mm"], 1e-4, 1000, { unit: " mM", log: true, zero: true }),
      slider("Inhibitor", [...z, "inhibitor_um"], 1e-3, 1e6, { unit: " µM", log: true, zero: true }),
      slider("Inhibitor K_i", [...z, "ki_um"], 1e-3, 1e5, { unit: " µM", log: true }),
      slider("Time per second", [...z, "time_scale"], 1e-9, 10, { unit: " s", log: true }),
      seed([...z, "seed"]),
      small("Speed changes the running mixture; anything else starts again. At most 4000 small molecules fit, so the substrate is capped. The inhibitor competes with the substrate for the active site. Molecules are drawn larger and slower than life."),
    );
  } else if (scale === "Neurons") {
    const n = ["neurons"];
    const types = [
      ["RegularSpiking", "Regular spiking (cortex, pyramidal)"],
      ["IntrinsicallyBursting", "Bursting (cortex layer 5, pyramidal)"],
      ["Chattering", "Chattering (cortex layer 2/3, pyramidal)"],
      ["FastSpiking", "Fast spiking (cortex, basket cell)"],
      ["LowThreshold", "Low-threshold spiking (cortex, interneuron)"],
      ["Thalamocortical", "Relay cell (thalamus)"],
      ["Resonator", "Resonator (brainstem)"],
      ["SquidAxon", "Squid giant axon (Hodgkin–Huxley)"],
    ];
    c.append(
      heading("Cells (brain area)"),
      choice("Main cells", [...n, "excitatory"], types),
      choice("Second group (usually inhibitory)", [...n, "inhibitory"], types),
      slider("How many", [...n, "count"], 1, 300, { int: true }),
      slider("Second group share", [...n, "inhibitory_share"], 0, 1, { step: 0.01 }),
      slider("Synapses per cell", [...n, "connections"], 0, 100, { int: true }),
      slider("Region half-width", [...n, "half_size_um"], 20, 1000, { unit: " µm", step: 5 }),
      seed([...n, "seed"]),
      heading("Signals"),
      slider("Excitatory synapse", [...n, "excitatory_weight"], 0, 50, { step: 0.1 }),
      slider("Inhibitory synapse", [...n, "inhibitory_weight"], 0, 50, { step: 0.1 }),
      slider("Background input", [...n, "noise"], 0, 30, { step: 0.1 }),
      slider("Injected current", [...n, "current"], -20, 50, { step: 0.1 }),
      slider("Axon speed", [...n, "conduction_m_s"], 0.05, 100, { unit: " m/s", log: true }),
      slider("Temperature (squid axon)", [...n, "temperature_c"], 0, 40, { unit: " °C", step: 0.1 }),
      small("Shown in slow motion: 50 ms per second at 1×. Cells flash when they fire and their axons light up. Blue: excitatory; pink: inhibitory."),
    );
  } else {
    const r = ["reactions"];
    const kinds = current.scene.kinds ?? [];
    c.append(
      heading("Reaction"),
      choice(
        "Reaction",
        [...r, "reaction"],
        [
          ["HydrogenIodide", "H₂ + I₂ ⇌ 2 HI"],
          ["NitrogenDioxide", "N₂O₄ ⇌ 2 NO₂"],
          ["OzoneNitricOxide", "NO + O₃ ⇌ NO₂ + O₂"],
        ],
        () => {
          // An empty list makes the simulation fill in this reaction's own start.
          env.reactions.amounts = [];
          commit();
          env = sim.environment();
          current = sim.frame();
          buildControls();
        },
      ),
      heading("Starting molecules"),
      ...env.reactions.amounts.map((_, i) => slider(kinds[i]?.formula ?? `#${i + 1}`, [...r, "amounts", i], 0, 400, { int: true })),
      heading("Conditions"),
      slider("Temperature", [...r, "temperature_k"], 200, 1500, { unit: " K", log: true }),
      slider("Starting pressure", [...r, "pressure_bar"], 0.01, 100, { unit: " bar", log: true }),
      slider("Time per second", [...r, "time_scale"], 1e-9, 1e4, { unit: " s", log: true }),
      seed([...r, "seed"]),
      small(`Temperature and speed change the running mixture; anything else starts it again. Molecules are drawn ${MOLECULE_ZOOM}× larger and drifting slowly: real ones move a million times faster.`),
    );
  }
}

$("env-name").addEventListener("change", (e) => {
  env.name = e.target.value;
  commit();
});

const presets = sim.presets();
presets.forEach((p, i) => $("presets").append(el("option", { value: i, textContent: `${SCALE_LABEL[p.scale]}: ${p.name}` })));
function usePreset(i) {
  sim.usePreset(i);
  env = sim.environment();
  localStorage.setItem(STORAGE_KEY, JSON.stringify(env));
  changedScale();
}
$("presets").addEventListener("change", (e) => {
  if (e.target.value === "") return;
  usePreset(Number(e.target.value));
  e.target.value = "";
});

const tour = createTutorial({
  steps: sim.tutorial(),
  openPreset: (name) => {
    const i = presets.findIndex((p) => p.name === name);
    if (i >= 0) usePreset(i);
  },
});
$("tutorial-button").addEventListener("click", () => tour.start());
$("help-tutorial").addEventListener("click", () => {
  $("help").close();
  tour.start();
});

$("save").addEventListener("click", () => {
  const blob = new Blob([JSON.stringify(env, null, 2)], { type: "application/json" });
  const link = el("a", { href: URL.createObjectURL(blob), download: `${env.name.replace(/[^\w\- ]/g, "_") || "environment"}.json` });
  link.click();
  URL.revokeObjectURL(link.href);
});

async function openFile(file) {
  try {
    sim.open(JSON.parse(await file.text()));
    env = sim.environment();
    localStorage.setItem(STORAGE_KEY, JSON.stringify(env));
    changedScale();
    say(`Opened ${file.name}.`);
  } catch (e) {
    say(`Could not open ${file.name}: ${e.message}`);
  }
}
$("open").addEventListener("change", (e) => e.target.files[0] && openFile(e.target.files[0]));
window.addEventListener("dragover", (e) => e.preventDefault());
window.addEventListener("drop", (e) => {
  e.preventDefault();
  if (e.dataTransfer.files[0]) openFile(e.dataTransfer.files[0]);
});

// ---------------------------------------------------------------------------
// Top bar, inspector and charts
// ---------------------------------------------------------------------------

let current = sim.frame();
const history = [];

for (const [i, scale] of SCALES.entries()) {
  const button = el("button", { textContent: SCALE_LABEL[scale], title: `Key ${i + 1}` });
  button.dataset.scale = scale;
  button.addEventListener("click", () => showScale(i));
  $("worlds").append(button);
}
for (const w of WARPS) $("warp").append(el("option", { value: w, textContent: `${w}×` }));
$("warp").value = "1";
$("warp").addEventListener("change", (e) => sim.setWarp(Number(e.target.value)));

function showScale(i) {
  sim.setScale(i);
  changedScale();
}

function changedScale() {
  current = sim.frame();
  window.history.replaceState(null, "", `#${current.scale.toLowerCase()}`);
  history.length = 0;
  selected = null;
  for (const button of $("worlds").children) button.classList.toggle("on", button.dataset.scale === current.scale);
  $("run-for").value = { Microbes: "10", Dna: "10", Atoms: "1e-12", Reactions: "1", Neurons: "0.1", Enzymes: "0.01", Axon: "0.01", Brain: "0.5" }[current.scale];
  buildControls();
  frameCamera(current);
}

function togglePause() {
  sim.setPaused(!current.paused);
}
function stepWarp(direction) {
  const i = WARPS.indexOf(Number($("warp").value));
  const next = WARPS[Math.min(WARPS.length - 1, Math.max(0, i + direction))];
  $("warp").value = String(next);
  sim.setWarp(next);
}
$("pause").addEventListener("click", togglePause);
$("restart").addEventListener("click", () => sim.restart());
$("run").addEventListener("click", () => {
  try {
    sim.runFor(Number($("run-for").value));
    say("");
  } catch (e) {
    say(e.message);
  }
});
$("help-button").addEventListener("click", () => $("help").showModal());

window.addEventListener("keydown", (e) => {
  if (e.target.closest("input, textarea, select") || e.ctrlKey || e.metaKey || e.altKey) return;
  const actions = {
    " ": togglePause,
    ",": () => stepWarp(-1),
    ".": () => stepWarp(1),
    r: () => sim.restart(),
    Home: () => frameCamera(current),
    F1: () => $("help").showModal(),
    1: () => showScale(0),
    2: () => showScale(1),
    3: () => showScale(2),
    4: () => showScale(3),
    5: () => showScale(4),
    6: () => showScale(5),
    7: () => showScale(6),
    8: () => showScale(7),
  };
  const action = actions[e.key];
  if (action) {
    e.preventDefault();
    action();
  }
});

function formatTime(seconds) {
  const a = Math.abs(seconds);
  const [k, unit] =
    a === 0 || a >= 1 ? [1, "s"] : a < 1e-12 ? [1e15, "fs"] : a < 1e-9 ? [1e12, "ps"] : a < 1e-6 ? [1e9, "ns"] : a < 1e-3 ? [1e6, "µs"] : [1e3, "ms"];
  return `${(seconds * k).toFixed(2)} ${unit}`;
}

/// Inspector rows and two charted readings for a frame.
function readings(frame) {
  const st = frame.scene.stats;
  switch (frame.scale) {
    case "Microbes":
      return {
        rows: [
          ["Cells", st.cells],
          ["Swimming speed", `${st.speed_um_s.toFixed(1)} µm/s`],
          ["Viscosity", `${st.viscosity_mpa_s.toFixed(2)} mPa·s`],
          ["Average sugar", `${st.glucose_mm.toFixed(3)} mM`],
          ["Born, died", `${st.births}, ${st.deaths}`],
          ["Fastest doubling", st.doubling_min ? `${st.doubling_min.toFixed(0)} min (real)` : "no growth here"],
          ["Growth time-lapse", `${st.fast_forward}×`],
        ],
        charts: [["Cells", st.cells, ""], ["Average sugar", st.glucose_mm, " mM"]],
        note: "Cells flash yellow when they tumble and lengthen as they grow. Green and red clouds are dissolved sugar and repellent.",
      };
    case "Dna":
      return {
        rows: [
          ["Base pairs", st.pairs],
          ["Length", `${st.length_nm.toFixed(2)} nm`],
          ["Width", `${st.width_nm.toFixed(2)} nm`],
          ["Twist per pair", `${st.twist_deg.toFixed(1)}°`],
          ["G and C", `${st.gc_percent.toFixed(0)} %`],
          ["Melts near", `${st.melting_c.toFixed(1)} °C`],
          ["Come apart", `${st.open_percent.toFixed(1)} %`],
        ],
        charts: [["Come apart", st.open_percent, " %"]],
        note: "Bases: A red, T blue, G yellow, C green.",
      };
    case "Atoms":
      return {
        rows: [
          ["Atoms", st.atoms],
          ["Temperature", `${st.temperature_k.toFixed(1)} K`],
          ["Motion energy", `${st.kinetic_zj.toFixed(2)} zJ`],
          ["Bond energy", `${st.potential_zj.toFixed(2)} zJ`],
          ["Total energy", `${st.total_zj.toFixed(2)} zJ`],
        ],
        charts: [["Temperature", st.temperature_k, " K"], ["Bond energy", st.potential_zj, " zJ"]],
        note: "Lines join neighbouring atoms; they are not chemical bonds.",
      };
    case "Axon":
      return {
        rows: [
          ["Conduction speed", st.velocity == null ? "—" : `${st.velocity.toFixed(2)} m/s`],
          ["Impulses", `${st.impulses} sent, ${st.arrivals} arrived`],
          ["Peak at the middle", `${st.peak_mv.toFixed(1)} mV`],
          ["Voltage at the middle", `${st.middle_mv.toFixed(1)} mV`],
          ...(st.nodes ? [["Nodes of Ranvier", st.nodes]] : []),
          ["Compartments", st.compartments],
        ],
        charts: [["Conduction speed", st.velocity ?? 0, " m/s"], ["Voltage at the middle", st.middle_mv, " mV"]],
        note: "Blue: resting membrane. Yellow-white: firing. Myelinated impulses jump from node to node. Hodgkin–Huxley (1952) membrane; speeds compare with Hursh (1939).",
      };
    case "Brain": {
      const ms = (x) => (x == null ? "—" : `${x.toFixed(0)} ms`);
      const area = (short) => frame.scene.areas.find((a) => a.short === short);
      return {
        rows: [
          ["State", st.state],
          ["Button presses", st.presses],
          ["Last reaction time", ms(st.last_rt_ms)],
          ["Average", ms(st.mean_rt_ms)],
          ...(st.false_starts ? [["False starts", st.false_starts]] : []),
          ...(st.last_stimulus ? [["Last stimulus", `${st.last_stimulus[0]} ${st.last_stimulus[1].toFixed(0)} ms ago`]] : []),
          ...["V1", "A1", "S1", "Insula", "M1"].map((s) => [`${s} answered`, ms(area(s).latency_ms)]),
          ["Strongest EEG rhythm", st.eeg_peak_hz == null ? "—" : `${st.eeg_peak_hz.toFixed(1)} Hz`],
        ],
        charts: [
          ["EEG, last 2 s", frame.scene.eeg[frame.scene.eeg.length - 1] ?? 0, "", frame.scene.eeg],
          ["Reaction time", st.last_rt_ms ?? 0, " ms"],
        ],
        note: "Areas glow as they fire above their resting rate; dots are model neurons (white: firing). Real people answer a sound in about 150 ms and a light in about 190 ms.",
      };
    }
    case "Enzymes":
      return {
        rows: [
          ["Enzyme", st.name],
          ["Substrate left", `${st.substrates} (${st.substrate_um.toFixed(1)} µM)`],
          ["Product made", st.products],
          ["Busy enzymes", `${st.busy} of ${st.enzymes}`],
          ["Blocked enzymes", st.blocked],
          ["Rate", `${format(st.rate)} /s (${((st.rate / st.vmax) * 100).toFixed(0)}% of top speed)`],
          ["Michaelis–Menten", `${format(st.predicted)} /s`],
        ],
        charts: [["Rate", st.rate, " /s"], ["Substrate", st.substrate_um, " µM"]],
        note: "Green: free enzyme. Lime: holding substrate. Purple: blocked. Orange: substrate. Blue: product. Pink: inhibitor. k_cat and K_M from Lehninger's tables.",
      };
    case "Neurons":
      return {
        rows: [
          ["Neurons", st.neurons],
          ["Synapses", st.synapses],
          ["Firing rate", `${st.rate_hz.toFixed(1)} spikes/s per cell`],
          ["Average potential", `${st.mean_v.toFixed(1)} mV`],
          ["Spikes so far", st.spikes],
        ],
        charts: [["Firing rate", st.rate_hz, " Hz"], ["Cell 1 membrane potential", st.first_v, " mV"]],
        note: `Cell 1: ${st.first_type}. Izhikevich (2003) cell types; the squid axon is Hodgkin–Huxley (1952).`,
      };
    default: {
      const kinds = frame.scene.kinds;
      return {
        rows: [
          ["Reaction", st.equation],
          ...kinds.map((k) => [`${k.formula} (${k.name})`, k.count]),
          ["Pressure", `${st.pressure_bar.toFixed(3)} bar`],
          ["Box", `${st.box_nm.toFixed(1)} nm wide`],
          ["Q / K", format(st.q_over_k)],
          ["ΔH°", `${st.enthalpy_kj.toFixed(1)} kJ/mol`],
          ["Reactions", `${st.forward_events} forward, ${st.reverse_events} back`],
        ],
        charts: [
          [kinds[0].formula, kinds[0].count, ""],
          [kinds[kinds.length - 1].formula, kinds[kinds.length - 1].count, ""],
        ],
        note: `Q / K below 1: the reaction runs forward; above 1: backward; at 1: equilibrium. Rates: ${st.source}.`,
      };
    }
  }
}

let lastInspector = 0;
function inspect(frame) {
  const r = readings(frame);
  if (!history.length || frame.elapsed_s > history[history.length - 1].t) {
    history.push({ t: frame.elapsed_s, v: r.charts.map((c) => c[1]) });
    if (history.length > 600) history.shift();
  }
  const now = performance.now();
  if (now - lastInspector < 200) return;
  lastInspector = now;
  $("inspector-title").textContent = `Inspector — ${SCALE_LABEL[frame.scale]}`;
  $("stats").replaceChildren(...r.rows.flatMap(([k, val]) => [el("dt", { textContent: k }), el("dd", { textContent: String(val) })]));
  const charts = $("charts");
  while (charts.children.length < r.charts.length * 2) charts.append(el("div", { className: "small" }), el("canvas", { className: "chart", width: 280, height: 56 }));
  while (charts.children.length > r.charts.length * 2) charts.lastChild.remove();
  r.charts.forEach(([label, value, unit, series], i) => {
    charts.children[i * 2].textContent = series ? label : `${label}: ${format(value)}${unit}`;
    sparkline(charts.children[i * 2 + 1], series ?? history.map((h) => h.v[i]));
  });
  $("note").textContent = r.note;
  const status = frame.queued ? ` · running ${frame.queued} steps` : frame.limited ? " · computer at its limit" : "";
  $("clock").textContent = `${formatTime(frame.elapsed_s)}${frame.paused ? " · paused" : ""}${status}`;
  $("pause").textContent = frame.paused ? "▶" : "⏸";
}

function sparkline(chart, values) {
  const g = chart.getContext("2d");
  g.clearRect(0, 0, chart.width, chart.height);
  if (values.length < 2) return;
  let lo = Math.min(...values);
  let hi = Math.max(...values);
  if (hi - lo < 1e-12) {
    lo -= 1;
    hi += 1;
  }
  g.strokeStyle = "#6ee1be";
  g.lineWidth = 1.5;
  g.beginPath();
  values.forEach((x, i) => {
    const px = (i / (values.length - 1)) * chart.width;
    const py = chart.height - 4 - ((x - lo) / (hi - lo)) * (chart.height - 8);
    if (i) g.lineTo(px, py);
    else g.moveTo(px, py);
  });
  g.stroke();
}

// ---------------------------------------------------------------------------
// Hover explanations (the words come from src/sim/explain.rs)
// ---------------------------------------------------------------------------

/// Things that can be pointed at in a frame: [kind, index, x, y, z, rx, ry, rz].
/// Kinds match `Target::from_code`.
function pickables(frame) {
  const sc = frame.scene;
  const out = [];
  const add = (kind, i, x, y, z, rx, ry = rx, rz = rx) => out.push([kind, i, x, y, z, rx, ry, rz]);
  const props = (list) =>
    list.forEach((p, i) => add(1, i, ...p.position, p.kind === "Obstacle" ? p.radius : p.kind === "PinnedAtom" ? 1.4 : 4));
  switch (frame.scale) {
    case "Microbes":
      for (let i = 0; i < sc.cells.length; i += 8) add(0, i / 8, sc.cells[i], sc.cells[i + 1], sc.cells[i + 2], 1.2);
      props(env.microbes.props);
      break;
    case "Dna":
      for (let i = 0; i * 7 < sc.pairs.length; i++) {
        const o = i * 7;
        for (const k of [0, 3]) add(2, i, sc.pairs[o + k], sc.pairs[o + k + 1], sc.pairs[o + k + 2], 0.35);
        add(2, i, (sc.pairs[o] + sc.pairs[o + 3]) / 2, (sc.pairs[o + 1] + sc.pairs[o + 4]) / 2, (sc.pairs[o + 2] + sc.pairs[o + 5]) / 2, 0.35);
      }
      break;
    case "Atoms":
      for (let i = 0; i < sc.positions.length; i += 3) add(3, i / 3, sc.positions[i], sc.positions[i + 1], sc.positions[i + 2], sc.sigma_a * 0.36);
      break;
    case "Reactions":
      for (let i = 0; i < sc.molecules.length; i += 8) add(4, i / 8, sc.molecules[i + 1], sc.molecules[i + 2], sc.molecules[i + 3], 1.2 * MOLECULE_ZOOM);
      break;
    case "Neurons":
      for (let i = 0; i < sc.cells.length; i += 6) add(5, i / 6, sc.cells[i], sc.cells[i + 1], sc.cells[i + 2], 8);
      break;
    case "Enzymes": {
      const big = Math.max(3, sc.half * 0.035);
      const tiny = Math.max(0.8, sc.half * 0.012);
      for (let i = 0; i < sc.enzymes.length; i += 4) add(6, i / 4, sc.enzymes[i], sc.enzymes[i + 1], sc.enzymes[i + 2], big);
      for (let i = 0; i < sc.molecules.length; i += 4) add(7, i / 4, sc.molecules[i], sc.molecules[i + 1], sc.molecules[i + 2], tiny * 1.5);
      break;
    }
    case "Axon": {
      const every = sc.myelinated ? 1 : Math.ceil(sc.stats.compartments / 400);
      const r = Math.max(sc.diameter_mm / 2, sc.length_mm * 0.015) * 1.2;
      for (let i = 0; i < sc.parts.length; i += 4) add(8, (i / 4) * every, sc.parts[i], 0, 0, Math.max(r, sc.parts[i + 1] / 2), r, r);
      break;
    }
    case "Brain":
      sc.areas.forEach((a, i) => add(9, i, ...a.centre, ...a.half));
      for (let i = 0; i < sc.cells.length; i += 5) add(10, i / 5, sc.cells[i], sc.cells[i + 1], sc.cells[i + 2], 0.15);
      sc.sources.forEach((src, i) => add(11, i, ...src.at, i < 2 ? 0.9 : 0.45));
      add(11, 1, ...sc.ear, 0.9);
      add(11, 2, ...sc.hand, 1.7, 0.7, 2.3);
      add(12, 0, ...sc.button, 1.0, 0.4, 1.0);
      for (let t = 0; t <= 1; t += 0.1) {
        const p = new THREE.Vector3(...sc.spine[0]).lerp(new THREE.Vector3(...sc.spine[1]), t);
        add(13, 0, p.x, p.y, p.z, 0.6);
      }
      break;
  }
  return out;
}

const raycaster = new THREE.Raycaster();
const pointer = new THREE.Vector2();
const lo = new THREE.Vector3();
const ld = new THREE.Vector3();
let hoverAt = null;
canvas.addEventListener("pointermove", (e) => (hoverAt = e.buttons ? null : [e.clientX, e.clientY]));
canvas.addEventListener("pointerleave", () => (hoverAt = null));
canvas.addEventListener("pointerdown", () => (hoverAt = null));

/// The kind and index under the pointer. See-through brain areas give way to
/// anything inside them the ray touches.
function pick(frame, x, y) {
  const rect = canvas.getBoundingClientRect();
  pointer.set(((x - rect.left) / rect.width) * 2 - 1, -((y - rect.top) / rect.height) * 2 + 1);
  raycaster.setFromCamera(pointer, camera);
  const { origin, direction } = raycaster.ray;
  let best = null;
  for (const [kind, i, px, py, pz, rx, ry, rz] of pickables(frame)) {
    // Squash space so the ellipsoid becomes a unit sphere.
    lo.set((origin.x - px) / rx, (origin.y - py) / ry, (origin.z - pz) / rz);
    ld.set(direction.x / rx, direction.y / ry, direction.z / rz);
    const a = ld.dot(ld);
    const b = lo.dot(ld);
    const c = lo.dot(lo) - 1;
    const disc = b * b - a * c;
    if (disc < 0) continue;
    let t = (-b - Math.sqrt(disc)) / a;
    if (t <= 0) t = (-b + Math.sqrt(disc)) / a;
    if (t <= 0) continue;
    const area = kind === 9;
    if (!best || (best.area && !area) || (best.area === area && t < best.t)) best = { kind, i, t, area };
  }
  return best;
}

let lastHover = 0;
function hover(frame) {
  const box = $("hover");
  if (!hoverAt || document.querySelector("dialog[open]")) {
    box.hidden = true;
    return;
  }
  const now = performance.now();
  if (now - lastHover < 100) return;
  lastHover = now;
  const hit = pick(frame, ...hoverAt);
  const e = hit && sim.explain(hit.kind, hit.i);
  if (!e) {
    box.hidden = true;
    return;
  }
  box.replaceChildren(
    el("b", { textContent: e.title }),
    el("ul", {}, ...e.now.map((line) => el("li", { textContent: line }))),
    ...(e.about ? [el("p", { textContent: e.about })] : []),
  );
  box.hidden = false;
  const [x, y] = hoverAt;
  const w = box.offsetWidth;
  const h = box.offsetHeight;
  box.style.left = `${x + 18 + w > innerWidth - 8 ? x - w - 18 : x + 18}px`;
  box.style.top = `${Math.min(y + 18, innerHeight - h - 8)}px`;
}

// ---------------------------------------------------------------------------
// Main loop
// ---------------------------------------------------------------------------

// A link such as …/#reactions opens that world.
const linked = SCALES.findIndex((x) => x.toLowerCase() === location.hash.slice(1).toLowerCase());
if (linked >= 0) sim.setScale(linked);
changedScale();
let before = performance.now();
renderer.setAnimationLoop(() => {
  const now = performance.now();
  const dt = Math.min((now - before) / 1000, 0.1);
  before = now;
  sim.advance(dt, 10);
  current = sim.frame();
  draw(current);
  inspect(current);
  hover(current);
  controls.update();
  renderer.render(scene, camera);
});

tour.autoStart();
}
