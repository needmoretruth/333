// Generated from the shared look of the NMT sites (needmoretruth.com). Do not edit this copy.
                                                            

const LEAST = 280;
const STEP = 32;
const key = (p             )         => `nmt:panel:${p.dataset.name || p.id}`;

const since = new WeakMap                     ();
function used(p             , act          )       {
  const ms = Math.round(performance.now() - (since.get(p) ?? performance.now()));
  document.dispatchEvent(new CustomEvent("nmt:panel", { detail: { name: p.dataset.name || p.id, act, width: p.offsetWidth, ms } }));
}

function widen(p             , to               )       {
  if (to === null) p.style.removeProperty("--nmt-panel-width");
  else p.style.setProperty("--nmt-panel-width", `${Math.round(Math.max(LEAST, to))}px`);
  p.querySelector(".nmt-panel-edge")?.setAttribute("aria-valuenow", String(p.offsetWidth));
}

function keep(p             , act                   )       {
  try {
    if (act === "reset") localStorage.removeItem(key(p));
    else localStorage.setItem(key(p), String(p.offsetWidth));
  } catch {
  }
  used(p, act);
}

function reset(p             )       {
  widen(p, null);
  keep(p, "reset");
}

export function fitPanel(p             )       {
  let kept = 0;
  try {
    kept = Number(localStorage.getItem(key(p))) || 0;
  } catch {
  }
  p.querySelector(".nmt-panel-edge")?.setAttribute("aria-valuemin", String(LEAST));
  widen(p, kept || null);
}

const openers = new WeakMap                          ();

export function openPanel(p             , from                     )       {
  const was = p.hidden;
  p.hidden = false;
  if (was) since.set(p, performance.now());
  if (from) openers.set(p, from);
  fitPanel(p);
  if (was) used(p, "open");
  if (getComputedStyle(p).position === "relative") {
    const room = innerHeight - (parseFloat(getComputedStyle(document.documentElement).scrollPaddingTop) || 0);
    p.scrollIntoView({ block: p.offsetHeight > room ? "start" : "nearest", behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" });
  }
}

export function closePanel(p             )       {
  if (p.hidden) return;
  if (!p.dispatchEvent(new CustomEvent("nmt:close", { bubbles: true, cancelable: true }))) return;
  used(p, "close");
  const held = p.contains(document.activeElement);
  p.hidden = true;
  if (held) openers.get(p)?.focus();
}

const edgeOf = (e       )                     => (e.target instanceof Element ? e.target.closest             (".nmt-panel-edge") : null);
const panelOf = (el                )                     => el?.closest             (".nmt-panel") ?? null;
const outward = (p             )         => (getComputedStyle(p).direction === "rtl" ? -1 : 1);

function onDown(e              )       {
  const edge = edgeOf(e);
  const p = panelOf(edge);
  if (!edge || !p || e.button !== 0) return;
  e.preventDefault(); // no text is picked while the edge is drawn
  const [x, width, way] = [e.clientX, p.offsetWidth, outward(p)];
  let moved = false;
  edge.dataset.held = "";
  edge.setPointerCapture(e.pointerId);
  const move = (m              )       => {
    if (!moved && Math.abs(m.clientX - x) < 3) return; // a press is not a pull
    moved = true;
    widen(p, width + (x - m.clientX) * way);
  };
  const done = ()       => {
    edge.removeEventListener("pointermove", move);
    edge.removeEventListener("lostpointercapture", done);
    delete edge.dataset.held;
    if (moved) keep(p, "widen");
  };
  edge.addEventListener("pointermove", move);
  edge.addEventListener("lostpointercapture", done);
}

function onPanelKey(e               )       {
  if (e.defaultPrevented) return;
  const edge = edgeOf(e);
  const p = panelOf(edge);
  if (edge && p) {
    const step = e.key === "ArrowLeft" ? STEP : e.key === "ArrowRight" ? -STEP : 0;
    if (step) {
      widen(p, p.offsetWidth + step * outward(p));
      keep(p, "widen");
    } else if (e.key === "Home" || e.key === "Enter") reset(p);
    else if (e.key !== "Escape") return;
    if (e.key !== "Escape") return e.preventDefault();
  }
  if (e.key !== "Escape" || document.querySelector("dialog[open], :popover-open")) return;
  const at = panelOf(e.target instanceof Element ? e.target : null) ?? [...document.querySelectorAll             (".nmt-panel:not([hidden])")].pop();
  if (at && (at.contains(e.target        ) || !(e.target           ).matches?.("input, textarea, select, [contenteditable]"))) closePanel(at);
}

let wired = false;
export function panels()       {
  if (wired) return;
  wired = true;
  document.addEventListener("pointerdown", onDown);
  document.addEventListener("keydown", onPanelKey);
  document.addEventListener("dblclick", (e) => {
    const p = panelOf(edgeOf(e));
    if (p) reset(p);
  });
  document.addEventListener("click", (e) => {
    const t = e.target instanceof Element ? e.target : null;
    const closer = t?.closest("[data-nmt-close]");
    if (closer && !closer.closest("dialog")) {
      const p = panelOf(closer);
      if (p) closePanel(p);
    }
    const opener = t?.closest             ("[data-nmt-open]");
    const p = opener ? document.getElementById(opener.dataset.nmtOpen ?? "") : null;
    if (opener && p?.classList.contains("nmt-panel")) openPanel(p, opener);
  });
}
