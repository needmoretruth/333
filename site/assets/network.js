// The network page's graph, card and table. The oldest node sits fixed at the centre and
// every other node settles around it as network-layout.js pulls it (towards the nodes that
// keep its prayers, out by how new it is); network-draw.js draws every relation, faintly at
// rest and in full for the chosen node.
// Everything drawn comes from the site node's observation; nothing here guesses.

const version = new URL(import.meta.url).search;
const { start, say, lang, intlLang, number } = await import(`./live.js${version}`);
const { copyText } = await import(`./ui/behave.js${version}`);
const paint = await import(`./network-draw.js${version}`);
const look = await import(`./look.js${version}`);
const layout = await import(`./network-layout.js${version}`);
const epoch = await import(`./network-epoch.js${version}`);
const { NEAR, short, threes, radiusOf, scaled: scaledIn, toScreen: toScreenIn } = paint;

const d3 = window.d3;
const canvas = document.querySelector(".sky-canvas");
const frame = document.querySelector(".stage");
const rail = document.querySelector(".rail");
const side = document.querySelector(".side");
const run = document.querySelector(".epoch-run");
const card = document.querySelector(".node-card");
const empty = document.querySelector("[data-sky-empty]");
const said = document.getElementById("find-said");
const range = document.querySelector('[data-zoom="range"]');
const reduced = matchMedia("(prefers-reduced-motion: reduce)");
const ctx = canvas.getContext("2d");
const MY_KEY = "333-my-node";

let net = null;
let nodes = [];
let links = [];
let byId = new Map();
let sim = null;
let view = { x: 0, y: 0, k: 1 };
let size = { w: 0, h: 0 };
let hover = null;
let selected = null;
let mine = remembered();
let colours = tokens();
let firstFit = true;
let touched = false;
let visible = true;

function remembered() {
  try {
    return localStorage.getItem(MY_KEY);
  } catch {
    return null;
  }
}

function remember(id) {
  mine = id;
  try {
    localStorage.setItem(MY_KEY, id);
  } catch {
    // A private window keeps it for this page only.
  }
}

function tokens() {
  return look.colours("ground", "rule", "rule-strong", "ink", "dim", "faint", "seal");
}

const esc = (v) => String(v).replace(/[&<>"']/g, (m) => `&#${m.charCodeAt(0)};`);

/** A country's name in the page's language, or its code where the browser has none. */
const countryNames = (() => {
  try {
    return new Intl.DisplayNames([intlLang(Intl.DisplayNames)], { type: "region" });
  } catch {
    return null;
  }
})();
const countryName = (code) => {
  try {
    return (countryNames && countryNames.of(code)) || code;
  } catch {
    return code;
  }
};
function nameCountries(root) {
  for (const el of root.querySelectorAll("[data-c]")) el.textContent = countryName(el.dataset.c);
}

/** What one node is now: praying, a believer not praying now, or not yet a believer. */
const stateOf = (d) => (d.praying ? "praying" : d.believer ? "believer" : "new");
const STATE_WORDS = {
  praying: say("js-network-state-praying"),
  believer: say("js-network-state-believer"),
  new: say("js-network-state-new"),
};
const REACH_WORDS = {
  direct: say("js-network-reach-direct"),
  door: say("js-network-reach-door"),
  tor: say("js-network-reach-tor"),
  none: say("js-network-reach-none"),
};

/** Turn an observation into simulation nodes and links, keeping positions already settled. */
function build(next) {
  net = next;
  const old = byId;
  byId = new Map();
  const list = Array.isArray(next.nodes) ? next.nodes : [];
  const created = list.map((d) => d.created).filter((c) => typeof c === "number");
  const first = created.length ? Math.min(...created) : null;
  const last = created.length ? Math.max(...created) : null;
  // The genesis node where the observation names it; two nodes may share the first epoch.
  const oldest = list.find((d) => d.id === next.genesis) || list.find((d) => d.created === first) || list[0];
  nodes = list.map((data, i) => {
    const n = old.get(data.id) || { id: data.id };
    n.data = data;
    n.state = stateOf(data);
    n.site = !!data.site;
    n.oldest = data === oldest;
    // How new it is, 0 for the oldest and 1 for the newest; unknown stands outside.
    n.age = typeof data.created === "number" && last > first ? (data.created - first) / (last - first) : typeof data.created === "number" ? 0 : 1.15;
    n.keepers = [];
    n.keeps = [];
    n.kin = [];
    if (n.oldest) {
      n.fx = 0;
      n.fy = 0;
    } else if (n.fx === 0 && n.fy === 0) {
      n.fx = null;
      n.fy = null;
    }
    if (n.x === undefined) {
      // Everything starts at the centre and unfolds outwards.
      const a = i * 2.399963;
      n.x = Math.cos(a) * 4;
      n.y = Math.sin(a) * 4;
    }
    byId.set(n.id, n);
    return n;
  });
  links = [];
  const groups = new Map();
  for (const n of nodes) {
    for (const h of n.data.holders || []) {
      const to = byId.get(h);
      if (!to || to === n) continue;
      links.push({ source: n, target: to, kind: "keeps" });
      n.keepers.push(to);
      to.keeps.push(n);
    }
    if (n.data.group) {
      if (!groups.has(n.data.group)) groups.set(n.data.group, []);
      groups.get(n.data.group).push(n);
    }
  }
  for (const members of groups.values()) {
    for (const n of members) n.kin = members.filter((m) => m !== n);
    for (let i = 1; i < members.length; i++) links.push({ source: members[0], target: members[i], kind: "identity" });
  }
  restart();
}

function restart() {
  if (!sim) sim = d3.forceSimulation().on("tick", schedule);
  layout.settle(sim, nodes, links, size.w ? room() : { w: 1, h: 1 });
  if (reduced.matches) {
    sim.stop();
    for (let i = 0; i < 300; i++) sim.tick();
    schedule();
  } else {
    sim.alpha(firstFit ? 1 : 0.3).restart();
  }
}

// Drawing ----------------------------------------------------------------------------------
let queued = false;
function schedule() {
  if (queued) return;
  queued = true;
  requestAnimationFrame(() => {
    queued = false;
    draw(performance.now());
  });
}

/** Praying nodes breathe and a chosen node's prayers travel to its keepers: a slow loop,
 * only while the graph is on screen and motion is welcome. */
let looping = false;
function loop() {
  if (looping || reduced.matches) return;
  looping = true;
  let lastFrame = 0;
  const step = (t) => {
    if (!visible || document.hidden || reduced.matches) {
      looping = false;
      return;
    }
    if (t - lastFrame > 40) {
      lastFrame = t;
      draw(t);
    }
    requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}

function resize() {
  const r = canvas.getBoundingClientRect();
  const ratio = Math.min(devicePixelRatio || 1, 2);
  canvas.width = Math.round(r.width * ratio);
  canvas.height = Math.round(r.height * ratio);
  ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
  size = { w: r.width, h: r.height };
  if (!touched) fit();
  schedule();
}

/** What the drawing reads. */
const scene = () => ({ nodes, links, size, view, hover, selected, mine, colours, reduced: reduced.matches, say });
const toScreen = (n) => toScreenIn({ size, view }, n);
const scaled = (n) => scaledIn({ view }, n);

function draw(t) {
  follow();
  paint.draw(ctx, scene(), t);
  epoch.draw(net, colours);
}

/** The box every node lies in, with room for its disc and name. */
function bounds() {
  const b = { x0: -NEAR, x1: NEAR, y0: -NEAR, y1: NEAR };
  for (const n of nodes) {
    b.x0 = Math.min(b.x0, n.x - 40);
    b.x1 = Math.max(b.x1, n.x + 40);
    b.y0 = Math.min(b.y0, n.y - 16);
    b.y1 = Math.max(b.y1, n.y + 24);
  }
  return b;
}

/** The part of the stage the graph has to itself: between the rail of counts on the left and
 * the side (or an open card) on the right, above the running epoch. On a phone nothing lies
 * over it. */
function room() {
  if (getComputedStyle(rail).position !== "absolute") return { w: size.w, h: size.h, x: 0, y: 0 };
  const at = canvas.getBoundingClientRect();
  const left = rail.getBoundingClientRect().right - at.left + 32;
  // The side's words stand at its right edge; the graph may come up to the widest of them.
  const words = Math.max(...[...side.children].filter((e) => e.offsetWidth && !e.matches(".zoom")).map((e) => e.offsetWidth), 0);
  // A card drawn wider than it comes lies over the graph, which would otherwise shrink to a dot.
  const over = card.getBoundingClientRect();
  const right = (card.hidden ? side.getBoundingClientRect().right - words : over.right - Math.min(over.width, 440)) - at.left - 32;
  const top = 32;
  const bottom = run.getBoundingClientRect().top - at.top - 16;
  return { w: right - left, h: bottom - top, x: (left + right) / 2 - size.w / 2, y: (top + bottom) / 2 - size.h / 2 };
}

/** The view in which every node fills the room: the scale and where the box's middle goes. */
function fitted(r) {
  const b = bounds();
  const k = Math.max(0.25, Math.min(2.6, Math.min((r.w - 48) / (b.x1 - b.x0), (r.h - 24) / (b.y1 - b.y0))));
  return { k, x: r.x - ((b.x0 + b.x1) / 2) * k, y: r.y - ((b.y0 + b.y1) / 2) * k };
}

/** Until the reader moves the view, it follows the graph: every node in frame, filling it. */
function follow() {
  if (touched || !nodes.length) return;
  const to = fitted(room());
  const step = reduced.matches ? 1 : 0.2;
  view.k += (to.k - view.k) * step;
  view.x += (to.x - view.x) * step;
  view.y += (to.y - view.y) * step;
  range.value = String(Math.round(view.k * 100));
}

// Moving around ------------------------------------------------------------------------------

function setZoom(k, cx = size.w / 2, cy = size.h / 2) {
  touched = true;
  const next = Math.max(0.25, Math.min(4, k));
  const wx = (cx - size.w / 2 - view.x) / view.k;
  const wy = (cy - size.h / 2 - view.y) / view.k;
  view.k = next;
  view.x = cx - size.w / 2 - wx * next;
  view.y = cy - size.h / 2 - wy * next;
  range.value = String(Math.round(next * 100));
  schedule();
}

/** Every node in frame, filling the room. */
function fit() {
  if (!nodes.length) return;
  Object.assign(view, fitted(room()));
  range.value = String(Math.round(view.k * 100));
  schedule();
}

/** Glide the view so `n` is at the centre of the room the graph has. */
function centreOn(n) {
  touched = true;
  const r = room();
  const from = { ...view };
  const to = { x: r.x - n.x * view.k, y: r.y - n.y * view.k };
  if (reduced.matches) {
    Object.assign(view, to);
    schedule();
    return;
  }
  const began = performance.now();
  const step = (t) => {
    const p = Math.min(1, (t - began) / 450);
    const e = 1 - Math.pow(1 - p, 3);
    view.x = from.x + (to.x - from.x) * e;
    view.y = from.y + (to.y - from.y) * e;
    draw(t);
    if (p < 1) requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}

function nodeAt(px, py) {
  let best = null;
  let bestD = Infinity;
  for (const n of nodes) {
    const [x, y] = toScreen(n);
    const d = Math.hypot(px - x, py - y);
    if (d < scaled(n) + 10 && d < bestD) {
      best = n;
      bestD = d;
    }
  }
  return best;
}

const pointers = new Map();
let gesture = null;

canvas.addEventListener("pointerdown", (e) => {
  canvas.setPointerCapture(e.pointerId);
  const r = canvas.getBoundingClientRect();
  const p = { x: e.clientX - r.left, y: e.clientY - r.top };
  pointers.set(e.pointerId, p);
  if (pointers.size === 2) {
    const [a, b] = [...pointers.values()];
    gesture = { pinch: Math.hypot(a.x - b.x, a.y - b.y), k: view.k };
    return;
  }
  const n = nodeAt(p.x, p.y);
  gesture = { start: p, last: p, node: n, moved: false };
  if (n && !n.oldest) {
    n.fx = n.x;
    n.fy = n.y;
    if (!reduced.matches) sim.alphaTarget(0.2).restart();
  }
  canvas.classList.add("dragging");
});

canvas.addEventListener("pointermove", (e) => {
  const r = canvas.getBoundingClientRect();
  const p = { x: e.clientX - r.left, y: e.clientY - r.top };
  if (pointers.has(e.pointerId)) pointers.set(e.pointerId, p);
  if (gesture && gesture.pinch && pointers.size === 2) {
    const [a, b] = [...pointers.values()];
    setZoom(gesture.k * (Math.hypot(a.x - b.x, a.y - b.y) / gesture.pinch), (a.x + b.x) / 2, (a.y + b.y) / 2);
    return;
  }
  if (gesture && gesture.start) {
    const dx = p.x - gesture.last.x;
    const dy = p.y - gesture.last.y;
    if (Math.hypot(p.x - gesture.start.x, p.y - gesture.start.y) > 4) gesture.moved = true;
    gesture.last = p;
    if (gesture.node && !gesture.node.oldest) {
      gesture.node.fx += dx / view.k;
      gesture.node.fy += dy / view.k;
      if (reduced.matches) {
        gesture.node.x = gesture.node.fx;
        gesture.node.y = gesture.node.fy;
      }
    } else {
      view.x += dx;
      view.y += dy;
      touched = true;
    }
    schedule();
    return;
  }
  const n = nodeAt(p.x, p.y);
  if (n !== hover) {
    hover = n;
    canvas.classList.toggle("pointing", !!n);
    schedule();
  }
});

function release(e) {
  pointers.delete(e.pointerId);
  canvas.classList.remove("dragging");
  if (!gesture) return;
  if (gesture.start && !gesture.moved) select(gesture.node, false);
  if (gesture.node && !gesture.node.oldest) {
    gesture.node.fx = null;
    gesture.node.fy = null;
    sim.alphaTarget(0);
  }
  gesture = null;
}
canvas.addEventListener("pointerup", release);
canvas.addEventListener("pointercancel", release);
canvas.addEventListener("pointerleave", () => {
  if (!gesture && hover) {
    hover = null;
    schedule();
  }
});
canvas.addEventListener("wheel", (e) => {
  e.preventDefault();
  const r = canvas.getBoundingClientRect();
  setZoom(view.k * Math.exp(-e.deltaY * 0.0015), e.clientX - r.left, e.clientY - r.top);
}, { passive: false });

document.querySelector('[data-zoom="in"]').addEventListener("click", () => setZoom(view.k * 1.25));
document.querySelector('[data-zoom="out"]').addEventListener("click", () => setZoom(view.k / 1.25));
document.querySelector('[data-zoom="fit"]').addEventListener("click", () => {
  touched = false;
  fit();
});
range.addEventListener("input", () => setZoom(Number(range.value) / 100));

// Finding your node -------------------------------------------------------------------------

document.querySelector(".find").addEventListener("submit", (e) => {
  e.preventDefault();
  const typed = e.target.elements.node.value.replace(/\s+/g, "").toLowerCase();
  const wrong = !typed.startsWith("333") ? say("js-network-find-start")
    : /[^0-9a-f]/.test(typed) ? say("js-network-find-letter")
    : typed.length < 6 ? say("js-network-find-short")
    : typed.length > 64 ? say("js-network-find-long", { count: typed.length }) : "";
  if (wrong) {
    said.textContent = wrong;
    return;
  }
  const found = nodes.filter((n) => n.id.toLowerCase().startsWith(typed));
  if (found.length === 0) {
    said.textContent = say("js-network-find-none");
  } else if (found.length > 1) {
    said.textContent = say("js-network-find-many", { count: found.length });
  } else {
    remember(found[0].id);
    said.textContent = say("js-network-find-marked");
    select(found[0], true);
    renderTable();
  }
});

// The card for one node --------------------------------------------------------------------

function select(n, centre) {
  selected = n;
  renderCard();
  if (n && centre) centreOn(n);
  schedule();
  if (n) loop();
}

function chips(list) {
  if (!list.length) return "—";
  const first = list.slice(0, 16);
  const more = list.length > first.length ? `<span class="muted">${esc(say("js-network-more", { count: list.length - first.length }))}</span>` : "";
  return `<span class="links">${first.map((m) => `<button class="nmt-btn" data-variant="outline" data-size="sm" type="button" data-pick="${esc(m.id)}">${esc(short(m.id))}</button>`).join("")}${more}</span>`;
}

function stateLine(n) {
  return `<span class="state"><i class="k ${n.state}"></i>${esc(STATE_WORDS[n.state])}</span>`;
}

function prayed(d) {
  const present = d.present || 0;
  return esc(say("js-network-prayed", { present, marked: present + (d.absent || 0) }));
}

function renderCard() {
  const n = selected;
  card.hidden = !n;
  if (!n) {
    card.innerHTML = "";
    return;
  }
  const d = n.data;
  const roles = [];
  if (n.oldest) roles.push(say("js-network-role-oldest"));
  if (n.site) roles.push(say("js-network-role-site"));
  if (n.id === mine) roles.push(say("js-network-role-yours"));
  const rows = [
    [say("js-network-col-state"), stateLine(n)],
    [say("js-network-col-created"), typeof d.created === "number" ? esc(say("js-network-epoch", { epoch: number(d.created) })) : "—"],
    [say("js-network-col-prayed"), prayed(d)],
    [say("js-network-col-reach"), esc(REACH_WORDS[d.reach] || REACH_WORDS.none)],
    [say("js-network-col-country"), d.country ? esc(countryName(d.country)) : "—"],
    [say("js-network-row-keepers"), chips(n.keepers), "names"],
    [say("js-network-row-keeps-for"), chips(n.keeps), "names"],
  ];
  if (n.kin.length) rows.push([say("js-network-row-identity"), chips(n.kin), "names"]);
  card.innerHTML = `
    <span class="edge" role="separator" aria-orientation="vertical" aria-label="${esc(say("js-network-widen"))}" title="${esc(say("js-network-widen"))}" tabindex="0"></span>
    <button class="nmt-icon-btn close" data-size="sm" type="button" data-close aria-label="${esc(say("js-network-close"))}"><svg aria-hidden="true" focusable="false"><use href="/assets/ui/icons.svg#x"></use></svg></button>
    <h3 class="name-fit" title="${esc(n.id)}">${esc(n.id)}</h3>
    <p class="role">${esc(roles.join(", ") || say("js-network-role-none"))}</p>
    <p class="full">${nameLine(n.id)}</p>
    <dl>${rows.map(([k, v, is = ""]) => `<dt class="${is}">${esc(k)}</dt><dd class="${is}">${v}</dd>`).join("")}</dl>
    <div class="actions">
      <button class="nmt-btn" data-variant="secondary" data-size="sm" type="button" data-copy-name>${esc(say("js-network-copy-name"))}</button>
      ${n.id === mine ? "" : `<button class="nmt-btn" data-variant="secondary" data-size="sm" type="button" data-mine>${esc(say("js-network-mine"))}</button>`}
    </div>`;
  const button = card.querySelector("[data-copy-name]");
  button.addEventListener("click", async () => {
    const copied = await copyText(n.id);
    button.textContent = copied ? say("js-copied") : say("js-network-select-name");
  });
  const markMine = card.querySelector("[data-mine]");
  if (markMine) markMine.addEventListener("click", () => {
    remember(n.id);
    renderCard();
    renderTable();
    schedule();
  });
}

card.addEventListener("click", (e) => {
  if (e.target.closest && e.target.closest("[data-close]")) {
    select(null, false);
    return;
  }
  const id = e.target.getAttribute && e.target.getAttribute("data-pick");
  if (id && byId.has(id)) select(byId.get(id), true);
});
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && selected) select(null, false);
});

// The card's left edge is drawn with the pointer or the arrow keys; pressed twice, the card has its own width again.
const widen = (to) => card.style.setProperty("--card", `${Math.round(Math.max(300, to))}px`);
const onEdge = (e) => e.target.closest && e.target.closest(".edge");
card.addEventListener("pointerdown", (e) => {
  const edge = onEdge(e);
  if (!edge) return;
  e.preventDefault();
  const from = e.clientX;
  const width = card.offsetWidth;
  const move = (m) => widen(width + from - m.clientX);
  const done = () => {
    removeEventListener("pointermove", move);
    removeEventListener("pointerup", done);
    removeEventListener("pointercancel", done);
  };
  addEventListener("pointermove", move);
  addEventListener("pointerup", done);
  addEventListener("pointercancel", done);
});
card.addEventListener("dblclick", (e) => {
  if (onEdge(e)) card.style.removeProperty("--card");
});
card.addEventListener("keydown", (e) => {
  if (!onEdge(e) || (e.key !== "ArrowLeft" && e.key !== "ArrowRight")) return;
  e.preventDefault();
  widen(card.offsetWidth + (e.key === "ArrowLeft" ? 32 : -32));
});

// The table ---------------------------------------------------------------------------------

// A cell carries its column's name, which a phone shows above the value.
const cell = (column, inner) => `<td data-l="${esc(say(`js-network-col-${column}`))}">${inner}</td>`;

// A name that starts with six 3s or more shows them stronger (spec/stable.md 4.4): they
// took a search to find, and give no power.
const nameLine = (id) => (threes(id) >= 6 ? `<b>${"3".repeat(threes(id))}</b>${esc(id.slice(threes(id)))}` : esc(id));

function renderTable() {
  const body = document.querySelector(".nodes tbody");
  body.innerHTML = nodes.map((n) => {
    const d = n.data;
    const tags = [n.site ? say("js-network-tag-site") : "", d.group ? say("js-network-tag-group") : "", n.id === mine ? say("js-network-tag-yours") : ""].filter(Boolean);
    return `<tr data-id="${esc(n.id)}"${n.id === mine ? ' class="mine"' : ""}>`
      + `<td><span class="who"><button class="name name-fit" type="button" data-pick="${esc(n.id)}">${nameLine(n.id)}</button>${tags.length ? `<span class="nmt-badge">${esc(tags.join(", "))}</span>` : ""}</span></td>`
      + `<td>${stateLine(n)}</td>`
      + cell("created", typeof d.created === "number" ? esc(say("js-network-epoch", { epoch: number(d.created) })) : "—")
      + cell("prayed", prayed(d))
      + cell("reach", esc(REACH_WORDS[d.reach] || REACH_WORDS.none))
      + cell("country", d.country ? `<span data-c="${esc(d.country)}">${esc(countryName(d.country))}</span>` : "—") + "</tr>";
  }).join("");
}

document.querySelector(".nodes").addEventListener("click", (e) => {
  const id = e.target.getAttribute && e.target.getAttribute("data-pick");
  if (id && byId.has(id)) {
    select(byId.get(id), true);
    frame.scrollIntoView({ behavior: reduced.matches ? "auto" : "smooth", block: "start" });
  }
});

// Wiring ----------------------------------------------------------------------------------------

function apply(next) {
  build(next);
  if (empty) {
    empty.hidden = nodes.length > 1;
    empty.textContent = nodes.length <= 1 ? say("js-network-empty") : "";
  }
  if (selected) selected = byId.get(selected.id) || null;
  if (firstFit) {
    firstFit = false;
    const wanted = new URLSearchParams(location.search).get("node");
    const pick = (wanted && nodes.find((n) => n.id.startsWith(wanted.toLowerCase()))) || (mine && byId.get(mine)) || null;
    fit();
    if (pick) select(pick, false);
  }
  renderCard();
  renderTable();
  if (nodes.some((n) => n.state === "praying")) loop();
}

nameCountries(document);
// The running epoch moves on a minute at a time, also while nothing else is drawn.
setInterval(() => epoch.draw(net, colours), 15000);
new IntersectionObserver((entries) => {
  visible = entries.some((e) => e.isIntersecting);
  if (visible) loop();
}).observe(frame);
document.addEventListener("visibilitychange", () => {
  if (!document.hidden) loop();
});
look.onTheme(() => {
  colours = tokens();
  schedule();
});
new ResizeObserver(resize).observe(canvas);
resize();
start(apply);
