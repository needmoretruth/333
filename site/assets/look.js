// The colours of tokens.css, resolved for what is shown now, for scripts that draw on a canvas
// or in WebGL. A custom property holds `light-dark(...)` unresolved, so each one is read back
// through a probe element's computed colour.

/** Whether the page shows its dark theme now. */
export function isDark() {
  const set = document.documentElement.getAttribute("data-theme");
  return set ? set === "dark" : matchMedia("(prefers-color-scheme: dark)").matches;
}

/** `{ name: "rgb(...)" }` for each token name (without the leading dashes). */
export function colours(...names) {
  const probe = document.createElement("i");
  probe.setAttribute("aria-hidden", "true");
  probe.hidden = true;
  document.body.append(probe);
  const out = {};
  for (const name of names) {
    probe.style.color = `var(--${name})`;
    out[name] = getComputedStyle(probe).color;
  }
  probe.remove();
  return out;
}

/** Call `then` whenever the theme shown changes (the system's, or the switch). */
export function onTheme(then) {
  document.addEventListener("333-theme", () => then(isDark()));
}
