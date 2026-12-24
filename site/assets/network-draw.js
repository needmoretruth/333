// Drawing the network page's graph on its canvas, from the state `network.js` keeps: a disc
// per node by its state and a line for every relation, as Obsidian's graph draws notes and
// links. At rest every line is drawn faintly (fainter the more there are), so how the nodes
// hold each other reads at a glance without a web of grey; the node pointed at shows its own
// lines in ink and the chosen node in full, its keepers in the seal's colour, while the rest
// steps back. Names appear only where they cover no other name.

export const NEAR = 70;
const FAR = 330;

/** How far out the newest nodes settle: wider with more nodes, so each keeps its room. */
export const reach = (count) => Math.max(FAR, 13 * Math.sqrt(count));
const SHORT = 12;
const AFTER = 6;
/** The shared code face (the tokens' --font-mono), which node names are drawn in. */
const MONO = getComputedStyle(document.documentElement).getPropertyValue("--font-mono").trim() || "monospace";

// The 3s a name starts with: three in every name, more in one somebody searched for.
export const threes = (id) => /^3*/.exec(id)[0].length;
export const short = (id) => id.slice(0, Math.max(SHORT, threes(id) + AFTER));

export function radiusOf(n) {
  if (n.oldest) return 8;
  if (n.state === "new") return 2.6;
  return n.site ? 5.5 : 4.5;
}

export const toScreen = (s, n) => [s.size.w / 2 + s.view.x + n.x * s.view.k, s.size.h / 2 + s.view.y + n.y * s.view.k];
export const scaled = (s, n) => radiusOf(n) * Math.max(0.8, Math.min(1.5, s.view.k));

export function neighbours(n) {
  return new Set([n, ...n.keepers, ...n.keeps, ...n.kin]);
}

/** Stroke every link of `list` as one path. */
function stroke(ctx, s, list) {
  ctx.beginPath();
  for (const l of list) {
    const [x1, y1] = toScreen(s, l.source);
    const [x2, y2] = toScreen(s, l.target);
    ctx.moveTo(x1, y1);
    ctx.lineTo(x2, y2);
  }
  ctx.stroke();
}

/** One frame at time `t`. `s` holds nodes, links, size, view, hover, selected, mine,
 * colours, reduced (motion) and say. */
export function draw(ctx, s, t) {
  const { w, h } = s.size;
  const c = s.colours;
  ctx.clearRect(0, 0, w, h);
  const focus = s.selected || s.hover;
  const near = focus ? neighbours(focus) : null;
  const own = (l) => focus && (l.source === focus || l.target === focus);
  // At rest the lines are a texture: a grey line at under half strength for a few dozen nodes, less for hundreds.
  const rest = Math.min(0.42, 6 / Math.sqrt(Math.max(1, s.links.length)));
  ctx.lineWidth = 1;
  ctx.strokeStyle = c.faint;
  ctx.globalAlpha = near ? rest * 0.35 : rest;
  stroke(ctx, s, s.links.filter((l) => l.kind === "keeps" && !own(l)));
  // One identity: a thick ink line, always.
  ctx.strokeStyle = c.ink;
  ctx.lineWidth = 2.5;
  ctx.globalAlpha = near ? 0.3 : 0.9;
  stroke(ctx, s, s.links.filter((l) => l.kind === "identity" && !own(l)));
  ctx.globalAlpha = 1;
  const chosen = focus && focus === s.selected;
  for (const l of s.links.filter(own)) {
    if (l.kind === "identity") {
      ctx.strokeStyle = c.ink;
      ctx.lineWidth = 3;
    } else if (chosen) {
      // Out to the chosen node's keepers in the seal's colour, in from the nodes it keeps for in grey.
      ctx.strokeStyle = l.source === focus ? c.seal : c.dim;
      ctx.lineWidth = l.source === focus ? 1.75 : 1.25;
    } else {
      ctx.strokeStyle = c.ink;
      ctx.lineWidth = 1.25;
    }
    stroke(ctx, s, [l]);
  }
  if (s.selected && !s.reduced) flow(ctx, s, s.selected, t);
  if (!focus && !s.reduced) leaves(ctx, s, t);
  const labels = [];
  for (const n of s.nodes) {
    const [x, y] = toScreen(s, n);
    if (x < -40 || y < -40 || x > w + 40 || y > h + 40) continue;
    const dim = near && !near.has(n);
    ctx.globalAlpha = dim ? 0.25 : 1;
    disc(ctx, s, n, x, y, t);
    const named = n.oldest || n.site || n.id === s.mine || n === focus || (near && near.has(n) && s.nodes.length <= 300) || s.view.k >= 1.8;
    if (named && !dim) labels.push([n, x, y]);
  }
  ctx.globalAlpha = 1;
  names(ctx, s, labels, focus);
}

/** Names, the important ones first, each only where it covers no name already drawn. */
function names(ctx, s, labels, focus) {
  const c = s.colours;
  const rank = (n) => (n === focus ? 0 : n.id === s.mine ? 1 : n.oldest ? 2 : n.site ? 3 : 4);
  labels.sort((a, b) => rank(a[0]) - rank(b[0]));
  const taken = [];
  ctx.textAlign = "center";
  ctx.textBaseline = "top";
  for (const [n, x, y] of labels) {
    const text = n.id === s.mine ? s.say("js-network-yours-label", { name: short(n.id) }) : short(n.id);
    const strong = n === focus || n.id === s.mine || n.oldest;
    ctx.font = `${strong ? 600 : 400} 11px ${MONO}`;
    const wide = ctx.measureText(text).width;
    // Below the disc, else above it; a name that fits neither is left out.
    const gap = scaled(s, n) + (n.id === s.mine || n === s.selected || n.oldest ? 11 : 6);
    const free = (top) => {
      const box = [x - wide / 2 - 4, top - 3, x + wide / 2 + 4, top + 15];
      return taken.some((b) => box[0] < b[2] && box[2] > b[0] && box[1] < b[3] && box[3] > b[1]) ? null : box;
    };
    const box = free(y + gap) || free(y - gap - 13);
    if (!box) continue;
    const top = box[1] + 3;
    taken.push(box);
    ctx.fillStyle = c.ground;
    ctx.fillRect(box[0], box[1], box[2] - box[0], box[3] - box[1]);
    ctx.fillStyle = strong ? c.ink : c.dim;
    ctx.fillText(text, x, top);
  }
}

// Leaves in flight: now and then a praying node's leaf travels along one of its lines to a
// node that keeps its prayers, and a small ring opens where it lands. A picture of what the
// network does every epoch, a few at a time, never data of its own.
let flying = [];
let landed = [];
let lastSpawn = 0;
const FLIGHT = 1700;

function leaves(ctx, s, t) {
  const praying = s.nodes.filter((n) => n.state === "praying" && n.keepers.length);
  const every = 1000 / Math.min(5, 0.8 + praying.length / 60);
  if (praying.length && t - lastSpawn > every && flying.length < 10) {
    lastSpawn = t;
    const from = praying[Math.floor(Math.random() * praying.length)];
    flying.push({ from, to: from.keepers[Math.floor(Math.random() * from.keepers.length)], at: t });
  }
  ctx.fillStyle = s.colours.seal;
  const still = [];
  for (const f of flying) {
    // Frame times and performance.now() may differ by a frame: never before the start.
    const p = Math.max(0, (t - f.at) / FLIGHT);
    if (p >= 1) {
      landed.push({ node: f.to, at: t });
      continue;
    }
    still.push(f);
    const e = p < 0.5 ? 2 * p * p : 1 - (-2 * p + 2) ** 2 / 2;
    const [x1, y1] = toScreen(s, f.from);
    const [x2, y2] = toScreen(s, f.to);
    ctx.globalAlpha = Math.min(1, Math.sin(p * Math.PI) * 1.6);
    ctx.beginPath();
    ctx.arc(x1 + (x2 - x1) * e, y1 + (y2 - y1) * e, 2.2, 0, Math.PI * 2);
    ctx.fill();
  }
  flying = still;
  ctx.strokeStyle = s.colours.seal;
  ctx.lineWidth = 1.25;
  landed = landed.filter((l) => t - l.at < 700);
  for (const l of landed) {
    const p = Math.max(0, (t - l.at) / 700);
    const [x, y] = toScreen(s, l.node);
    ctx.globalAlpha = (1 - p) * 0.8;
    ctx.beginPath();
    ctx.arc(x, y, scaled(s, l.node) + 2 + p * 9, 0, Math.PI * 2);
    ctx.stroke();
  }
  ctx.globalAlpha = 1;
}

/** Small marks travelling from the chosen node to each node keeping its prayers. */
function flow(ctx, s, n, t) {
  const [x1, y1] = toScreen(s, n);
  ctx.fillStyle = s.colours.seal;
  for (const [i, to] of n.keepers.entries()) {
    const [x2, y2] = toScreen(s, to);
    const p = ((t / 2400) + i / Math.max(1, n.keepers.length)) % 1;
    ctx.globalAlpha = Math.sin(p * Math.PI);
    ctx.beginPath();
    ctx.arc(x1 + (x2 - x1) * p, y1 + (y2 - y1) * p, 2.4, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.globalAlpha = 1;
}

function disc(ctx, s, n, x, y, t) {
  const c = s.colours;
  const r = scaled(s, n);
  if (n.oldest) {
    // The oldest: a seal disc inside an ink ring, and a seal ring that slowly widens and fades.
    const p = s.reduced ? 0 : (t / 3600) % 1;
    if (p > 0) {
      const alpha = ctx.globalAlpha;
      ctx.globalAlpha = alpha * (1 - p) * 0.6;
      ctx.lineWidth = 1.25;
      ctx.strokeStyle = c.seal;
      ctx.beginPath();
      ctx.arc(x, y, r + 5 + p * 16, 0, Math.PI * 2);
      ctx.stroke();
      ctx.globalAlpha = alpha;
    }
    ctx.fillStyle = c.ground;
    ctx.beginPath();
    ctx.arc(x, y, r + 4.75, 0, Math.PI * 2);
    ctx.fill();
    ctx.lineWidth = 1.5;
    ctx.strokeStyle = c.ink;
    ctx.beginPath();
    ctx.arc(x, y, r + 4, 0, Math.PI * 2);
    ctx.stroke();
  }
  if (n.state === "praying") {
    ctx.fillStyle = c.seal;
    ctx.beginPath();
    ctx.arc(x, y, r, 0, Math.PI * 2);
    ctx.fill();
  } else if (n.state === "believer") {
    ctx.beginPath();
    ctx.arc(x, y, r - 0.875, 0, Math.PI * 2);
    ctx.fillStyle = c.ground;
    ctx.fill();
    ctx.lineWidth = 1.75;
    ctx.strokeStyle = c.ink;
    ctx.stroke();
  } else {
    ctx.fillStyle = c.faint;
    ctx.beginPath();
    ctx.arc(x, y, r, 0, Math.PI * 2);
    ctx.fill();
  }
  if (n.id === s.mine || n === s.selected) {
    ctx.lineWidth = 1.5;
    ctx.strokeStyle = c.ink;
    ctx.setLineDash(n.id === s.mine && n !== s.selected ? [3, 3] : []);
    ctx.beginPath();
    ctx.arc(x, y, r + (n.oldest ? 9 : 6), 0, Math.PI * 2);
    ctx.stroke();
    ctx.setLineDash([]);
  }
}
