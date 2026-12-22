// The guided tour. Its steps come from the simulation library (src/sim/tutorial.rs),
// so the desktop app and this page tell the same story.

const DONE_KEY = "ad-atomos-tutorial-done";

function el(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}

export function createTutorial({ steps, openPreset }) {
  let at = -1;
  const ring = el("div", { className: "tour-ring", hidden: true });
  const title = el("h3");
  const body = el("p");
  const extra = el("p", { className: "small" });
  const count = el("span", { className: "small" });
  const back = el("button", { textContent: "◀ Back" });
  const showMe = el("button", { textContent: "Show me" });
  const next = el("button", { textContent: "Next ▶", className: "primary" });
  const skip = el("button", { textContent: "Skip the tour" });
  const card = el(
    "section",
    { className: "tour-card panel", hidden: true, role: "dialog", ariaLabel: "Tutorial" },
    count,
    title,
    body,
    extra,
    el("div", { className: "row" }, back, showMe, next, skip),
  );
  document.body.append(ring, card);

  function place() {
    if (at < 0) return;
    const step = steps[at];
    const target = step.target && step.target !== "scene" ? document.getElementById(step.target) : null;
    const gap = 10;
    const width = card.offsetWidth;
    const height = card.offsetHeight;
    const [vw, vh] = [window.innerWidth, window.innerHeight];
    if (!target) {
      ring.hidden = true;
      card.style.left = `${(vw - width) / 2}px`;
      card.style.top = `${Math.max(gap, vh * 0.62 - height / 2)}px`;
      return;
    }
    const r = target.getBoundingClientRect();
    ring.hidden = false;
    Object.assign(ring.style, {
      left: `${r.left - 4}px`,
      top: `${r.top - 4}px`,
      width: `${r.width + 8}px`,
      height: `${r.height + 8}px`,
    });
    // Beside a tall panel, else below the target, else above it.
    let left;
    let top;
    if (r.height > vh * 0.5) {
      left = r.right + gap + width < vw ? r.right + gap : r.left - gap - width;
      top = r.top + 40;
    } else {
      left = r.left + r.width / 2 - width / 2;
      top = r.bottom + gap + height < vh ? r.bottom + gap : r.top - gap - height;
    }
    card.style.left = `${Math.min(Math.max(gap, left), vw - width - gap)}px`;
    card.style.top = `${Math.min(Math.max(gap, top), vh - height - gap)}px`;
  }

  function show(i) {
    at = i;
    const step = steps[i];
    const last = i === steps.length - 1;
    count.textContent = `Tutorial — ${i + 1} of ${steps.length}`;
    title.textContent = step.title;
    body.textContent = step.body;
    extra.textContent = step.web;
    extra.hidden = !step.web;
    back.hidden = i === 0;
    showMe.hidden = !step.preset;
    next.textContent = last ? "Finish" : "Next ▶";
    skip.hidden = last;
    card.hidden = false;
    place();
    next.focus();
  }

  function close() {
    at = -1;
    card.hidden = true;
    ring.hidden = true;
    localStorage.setItem(DONE_KEY, "1");
  }

  back.addEventListener("click", () => show(at - 1));
  next.addEventListener("click", () => (at === steps.length - 1 ? close() : show(at + 1)));
  skip.addEventListener("click", close);
  showMe.addEventListener("click", () => {
    openPreset(steps[at].preset);
    place();
  });
  window.addEventListener("resize", place);
  window.addEventListener("keydown", (e) => {
    if (at >= 0 && e.key === "Escape") close();
  });

  return {
    start: () => show(0),
    /// Open by itself the first time someone visits.
    autoStart: () => {
      if (!localStorage.getItem(DONE_KEY)) show(0);
    },
  };
}
