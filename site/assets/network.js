// The network page's graph, card and table. The oldest node sits fixed at the centre and
// every other node settles at a distance that grows with how new it is. A thin line joins
// a node to each node that keeps its prayers (the nodes nearest its key in the DHT, the
// ones its leaves go to first); a thick one joins the nodes of one identity. Everything
// drawn comes from the site node's observation; nothing here guesses.

const { start, say, lang } = await import(`./live.js${new URL(import.meta.url).search}`);

const d3 = window.d3;
const canvas = document.querySelector(".sky-canvas");
const frame = document.querySelector(".sky-frame");
const card = document.querySelector(".card");
const empty = document.querySelector(".sky-empty");
const said = document.getElementById("find-said");
const range = document.querySelector('[data-zoom="range"]');
const reduced = matchMedia("(prefers-reduced-motion: reduce)");
const ctx = canvas.getContext("2d");

const NEAR = 70;
const FAR = 330;
const MY_KEY = "333-my-node";
const SHORT = 12;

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
  const css = getComputedStyle(document.documentElement);
  const v = (n) => css.getPropertyValue(n).trim();
  return { ink: v("--ink"), dim: v("--dim"), faint: v("--faint"), edge: v("--edge-strong"), ground: v("--surface-flat") };
}

const short = (id) => id.slice(0, SHORT);
const esc = (v) => String(v).replace(/[&<>"']/g, (m) => `&#${m.charCodeAt(0)};`);

/** A country's name in the page's language, or its code where the browser has none. */
const countryNames = (() => {
  try {
    return new Intl.DisplayNames([lang], { type: "region" });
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

function radiusOf(n) {
  if (n.oldest) return 9;
  if (n.state === "new") return 3.2;
  return n.site ? 6 : 5;
}

/** Turn an observation into simulation nodes and links, keeping positions already settled. */
function build(next) {
  net = next;
  const old = byId;
  byId = new Map();
  const list = Array.isArray(next.nodes) ? next.nodes : [];
  const created = list.map((d) => d.created).filter((c) => typeof c === "number");
  const first = created.length ? Math.min(...created) : null;
  const last = created.length ? Math.max(...created) : null;
  const oldest = list.find((d) => d.created === first) || list.find((d) => d.site) || list[0];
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
  sim
    .nodes(nodes)
    .force("link", d3.forceLink(links)
      .distance((l) => (l.kind === "identity" ? 24 : 110))
      .strength((l) => (l.kind === "identity" ? 0.7 : 0.6 / Math.max(4, l.source.keepers.length + l.target.keeps.length))))
    .force("charge", d3.forceManyBody().strength(-70).distanceMax(420))
    .force("collide", d3.forceCollide((n) => radiusOf(n) + 5))
    .force("age", d3.forceRadial((n) => NEAR + n.age * (FAR - NEAR), 0, 0).strength((n) => (n.oldest ? 0 : 0.12)));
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

const toScreen = (n) => [size.w / 2 + view.x + n.x * view.k, size.h / 2 + view.y + n.y * view.k];
const scaled = (n) => radiusOf(n) * Math.max(0.75, Math.min(1.5, view.k));

function neighbours(n) {
  return new Set([n, ...n.keepers, ...n.keeps, ...n.kin]);
}

function farthest() {
  let far = NEAR;
  for (const n of nodes) far = Math.max(far, Math.hypot(n.x, n.y) + 24);
  return far;
}

/** Until the reader moves the view, it follows the graph: the oldest centred, all in frame. */
function follow() {
  if (touched || !nodes.length) return;
  const target = Math.max(0.25, Math.min(1.8, (Math.min(size.w, size.h) / 2 - 36) / farthest()));
  view.k += (target - view.k) * (reduced.matches ? 1 : 0.2);
  view.x = 0;
  view.y = 0;
  range.value = String(Math.round(view.k * 100));
}

function draw(t) {
  follow();
  const { w, h } = size;
  const c = colours;
  ctx.clearRect(0, 0, w, h);
  const focus = hover || selected;
  const near = focus ? neighbours(focus) : null;
  // Faint rings at the near and far distance, so outwards reads as newer.
  ctx.lineWidth = 1;
  ctx.strokeStyle = c.edge;
  ctx.setLineDash([2, 7]);
  for (const r of [NEAR, (NEAR + FAR) / 2, FAR]) {
    ctx.globalAlpha = 0.4;
    ctx.beginPath();
    ctx.arc(w / 2 + view.x, h / 2 + view.y, r * view.k, 0, Math.PI * 2);
    ctx.stroke();
  }
  ctx.setLineDash([]);
  const quiet = nodes.length > 120 ? 0.07 : 0.13;
  for (const l of links) {
    const [x1, y1] = toScreen(l.source);
    const [x2, y2] = toScreen(l.target);
    const lit = focus && (l.source === focus || l.target === focus);
    if (l.kind === "identity") {
      ctx.globalAlpha = near && !lit ? 0.12 : 0.7;
      ctx.strokeStyle = c.ink;
      ctx.lineWidth = 3;
    } else {
      ctx.globalAlpha = lit ? 0.6 : near ? quiet / 2 : quiet;
      ctx.strokeStyle = lit ? c.ink : c.dim;
      ctx.lineWidth = lit ? 1.4 : 1;
    }
    ctx.beginPath();
    ctx.moveTo(x1, y1);
    ctx.lineTo(x2, y2);
    ctx.stroke();
  }
  if (selected && !reduced.matches) flow(selected, t, c);
  const labels = [];
  for (const n of nodes) {
    const [x, y] = toScreen(n);
    if (x < -40 || y < -40 || x > w + 40 || y > h + 40) continue;
    const dim = near && !near.has(n);
    ctx.globalAlpha = dim ? 0.22 : 1;
    disc(n, x, y, scaled(n), c, t);
    const named = n.oldest || n.site || n.id === mine || n === focus || (near && near.has(n) && nodes.length <= 300) || view.k >= 1.8;
    if (named && !dim) labels.push([n, x, y]);
  }
  ctx.globalAlpha = 1;
  // Names only where they do not cover one another, the important ones first.
  const rank = (n) => (n === focus ? 0 : n.id === mine ? 1 : n.oldest ? 2 : n.site ? 3 : 4);
  labels.sort((a, b) => rank(a[0]) - rank(b[0]));
  const taken = [];
  ctx.textAlign = "center";
  ctx.textBaseline = "top";
  for (const [n, x, y] of labels) {
    const text = n.id === mine ? say("js-network-yours-label", { name: short(n.id) }) : short(n.id);
    const strong = n === focus || n.id === mine || n.oldest;
    ctx.font = `${strong ? 600 : 500} 12px "JetBrains Mono", monospace`;
    const wide = ctx.measureText(text).width;
    const top = y + scaled(n) + (n.id === mine || n === selected || n.oldest ? 12 : 6);
    const box = [x - wide / 2 - 3, top - 2, x + wide / 2 + 3, top + 16];
    if (taken.some((b) => box[0] < b[2] && box[2] > b[0] && box[1] < b[3] && box[3] > b[1])) continue;
    taken.push(box);
    ctx.globalAlpha = 0.85;
    ctx.fillStyle = c.ground;
    ctx.fillRect(box[0], box[1], box[2] - box[0], box[3] - box[1]);
    ctx.globalAlpha = 1;
    ctx.fillStyle = strong ? c.ink : c.dim;
    ctx.fillText(text, x, top);
  }
}

/** Small lights travelling from the chosen node to each node keeping its prayers. */
function flow(n, t, c) {
  const [x1, y1] = toScreen(n);
  ctx.fillStyle = c.ink;
  for (const [i, to] of n.keepers.entries()) {
    const [x2, y2] = toScreen(to);
    const p = ((t / 2400) + i / Math.max(1, n.keepers.length)) % 1;
    ctx.globalAlpha = Math.sin(p * Math.PI) * 0.9;
    ctx.beginPath();
    ctx.arc(x1 + (x2 - x1) * p, y1 + (y2 - y1) * p, 2.2, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.globalAlpha = 1;
}

function disc(n, x, y, r, c, t) {
  const alpha = ctx.globalAlpha;
  if (n.oldest) {
    ctx.fillStyle = c.ink;
    ctx.globalAlpha = alpha * 0.14;
    ctx.beginPath();
    ctx.arc(x, y, r * 2.2, 0, Math.PI * 2);
    ctx.fill();
    ctx.globalAlpha = alpha;
  }
  if (n.state === "praying") {
    // Breathing, each node at its own phase, so the praying read as alive.
    const phase = reduced.matches ? 0.5 : (Math.sin(t / 1300 + (n.index || 0) * 1.7) + 1) / 2;
    ctx.fillStyle = c.ink;
    ctx.globalAlpha = alpha * (0.1 + 0.12 * phase);
    ctx.beginPath();
    ctx.arc(x, y, r + 3 + 3 * phase, 0, Math.PI * 2);
    ctx.fill();
    ctx.globalAlpha = alpha;
    ctx.beginPath();
    ctx.arc(x, y, r, 0, Math.PI * 2);
    ctx.fill();
  } else if (n.state === "believer") {
    ctx.beginPath();
    ctx.arc(x, y, r - 0.75, 0, Math.PI * 2);
    ctx.fillStyle = c.ground;
    ctx.fill();
    ctx.lineWidth = 1.5;
    ctx.strokeStyle = c.ink;
    ctx.stroke();
  } else {
    ctx.fillStyle = c.faint;
    ctx.beginPath();
    ctx.arc(x, y, r, 0, Math.PI * 2);
    ctx.fill();
  }
  if (n.id === mine || n === selected) {
    ctx.lineWidth = 1.5;
    ctx.strokeStyle = c.ink;
    ctx.setLineDash(n.id === mine && n !== selected ? [3, 3] : []);
    ctx.beginPath();
    ctx.arc(x, y, r + 7, 0, Math.PI * 2);
    ctx.stroke();
    ctx.setLineDash([]);
  }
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

/** The oldest node at the exact centre, scaled so the farthest node still fits. */
function fit() {
  if (!nodes.length) return;
  view.k = Math.max(0.25, Math.min(1.8, (Math.min(size.w, size.h) / 2 - 36) / farthest()));
  view.x = 0;
  view.y = 0;
  range.value = String(Math.round(view.k * 100));
  schedule();
}

/** Glide the view so `n` is at the centre. */
function centreOn(n) {
  touched = true;
  const from = { ...view };
  const to = { x: -n.x * view.k, y: -n.y * view.k };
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
  if (!/^[0-9a-z]{6,}$/.test(typed)) {
    said.textContent = say("js-network-find-bad");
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
  if (n && centre) centreOn(n);
  renderCard();
  schedule();
  if (n) loop();
}

function chips(list) {
  if (!list.length) return "—";
  const first = list.slice(0, 16);
  const more = list.length > first.length ? `<span class="dim">${esc(say("js-network-more", { count: list.length - first.length }))}</span>` : "";
  return `<span class="links">${first.map((m) => `<button class="chip" type="button" data-pick="${esc(m.id)}">${esc(short(m.id))}</button>`).join("")}${more}</span>`;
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
  if (!n) {
    card.innerHTML = `<p class="card-none">${esc(say("js-network-select"))}</p>`;
    return;
  }
  const d = n.data;
  const roles = [];
  if (n.oldest) roles.push(say("js-network-role-oldest"));
  if (n.site) roles.push(say("js-network-role-site"));
  if (n.id === mine) roles.push(say("js-network-role-yours"));
  const rows = [
    [say("js-network-col-state"), stateLine(n)],
    [say("js-network-col-created"), typeof d.created === "number" ? esc(say("js-network-epoch", { epoch: String(d.created) })) : "—"],
    [say("js-network-col-prayed"), prayed(d)],
    [say("js-network-col-reach"), esc(REACH_WORDS[d.reach] || REACH_WORDS.none)],
    [say("js-network-col-country"), d.country ? esc(countryName(d.country)) : "—"],
    [say("js-network-row-keepers"), chips(n.keepers)],
    [say("js-network-row-keeps-for"), chips(n.keeps)],
  ];
  if (n.kin.length) rows.push([say("js-network-row-identity"), chips(n.kin)]);
  card.innerHTML = `
    <h3>${esc(short(n.id))}</h3>
    <p class="role">${esc(roles.join(", ") || say("js-network-role-none"))}</p>
    <p class="full">${esc(n.id)}</p>
    <dl>${rows.map(([k, v]) => `<dt>${esc(k)}</dt><dd>${v}</dd>`).join("")}</dl>
    <div class="row">
      <button class="button" type="button" data-copy-name>${esc(say("js-network-copy-name"))}</button>
      ${n.id === mine ? "" : `<button class="button" type="button" data-mine>${esc(say("js-network-mine"))}</button>`}
    </div>`;
  card.querySelector("[data-copy-name]").addEventListener("click", async (e) => {
    try {
      await navigator.clipboard.writeText(n.id);
      e.target.textContent = say("js-copied");
    } catch {
      e.target.textContent = say("js-network-select-name");
    }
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
  const id = e.target.getAttribute && e.target.getAttribute("data-pick");
  if (id && byId.has(id)) select(byId.get(id), true);
});

// The table ---------------------------------------------------------------------------------

function renderTable() {
  const body = document.querySelector(".nodes tbody");
  body.innerHTML = nodes.map((n) => {
    const d = n.data;
    const tags = [n.site ? say("js-network-tag-site") : "", d.group ? say("js-network-tag-group") : "", n.id === mine ? say("js-network-tag-yours") : ""].filter(Boolean);
    return `<tr data-id="${esc(n.id)}"${n.id === mine ? ' class="mine"' : ""}>`
      + `<td><button class="name" type="button" data-pick="${esc(n.id)}">${esc(short(n.id))}</button>${tags.length ? `<span class="tag">${esc(tags.join(", "))}</span>` : ""}</td>`
      + `<td>${stateLine(n)}</td>`
      + `<td>${typeof d.created === "number" ? esc(say("js-network-epoch", { epoch: String(d.created) })) : "—"}</td>`
      + `<td>${prayed(d)}</td>`
      + `<td>${esc(REACH_WORDS[d.reach] || REACH_WORDS.none)}</td>`
      + `<td>${d.country ? `<span data-c="${esc(d.country)}">${esc(countryName(d.country))}</span>` : "—"}</td></tr>`;
  }).join("");
}

document.querySelector(".nodes").addEventListener("click", (e) => {
  const id = e.target.getAttribute && e.target.getAttribute("data-pick");
  if (id && byId.has(id)) {
    select(byId.get(id), true);
    frame.scrollIntoView({ behavior: reduced.matches ? "auto" : "smooth", block: "center" });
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
new IntersectionObserver((entries) => {
  visible = entries.some((e) => e.isIntersecting);
  if (visible) loop();
}).observe(frame);
document.addEventListener("visibilitychange", () => {
  if (!document.hidden) loop();
});
matchMedia("(prefers-color-scheme: light)").addEventListener("change", () => {
  colours = tokens();
  schedule();
});
new ResizeObserver(resize).observe(canvas);
resize();
start(apply);
