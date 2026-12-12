// The colours of the shared tokens (assets/ui/tokens.css), resolved for what is shown now, for
// scripts that draw on a canvas or in WebGL. A custom property can hold color-mix() or a var()
// unresolved, so each one is read back through a probe element's computed colour.

/** What each drawing calls a colour, and the shared token it is: the ground, its lines, the ink at
 * three strengths, and the mark's orange for what is alive. */
const ROLES = {
  ground: "page",
  rule: "edge",
  "rule-strong": "edge-strong",
  ink: "fg-strong",
  dim: "fg-muted",
  faint: "fg-hint",
  seal: "facet-3",
};

/** Whether the page shows its dark theme now. */
export function isDark() {
  const set = document.documentElement.getAttribute("data-theme");
  return set ? set === "dark" : matchMedia("(prefers-color-scheme: dark)").matches;
}

/** `{ role: "rgb(...)" }` for each role of ROLES (or a token name, without the leading dashes). */
export function colours(...names) {
  const probe = document.createElement("i");
  probe.setAttribute("aria-hidden", "true");
  probe.hidden = true;
  document.body.append(probe);
  const out = {};
  for (const name of names) {
    probe.style.color = `var(--${ROLES[name] ?? name})`;
    out[name] = getComputedStyle(probe).color;
  }
  probe.remove();
  return out;
}

/** Call `then` whenever the theme shown changes (the system's, or the switch). */
export function onTheme(then) {
  document.addEventListener("333-theme", () => then(isDark()));
}
