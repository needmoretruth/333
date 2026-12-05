// Drawing the network page's graph on its canvas, from the state `network.js` keeps:
// faint rings for age, a thin line from each node to the nearest node keeping its
// prayers (to every keeper for the node pointed at or chosen), a thick one between the
// nodes of one identity, a disc per node by its state, and names only where they do not
// cover one another.

export const NEAR = 70;
const FAR = 330;

/** How far out the newest nodes settle: wider with more nodes, so each keeps its room. */
export const reach = (count) => Math.max(FAR, 13 * Math.sqrt(count));
const SHORT = 12;

export const short = (id) => id.slice(0, SHORT);

export function radiusOf(n) {
  if (n.oldest) return 9;
  if (n.state === "new") return 3.2;
  return n.site ? 6 : 5;
}

export const toScreen = (s, n) => [s.size.w / 2 + s.view.x + n.x * s.view.k, s.size.h / 2 + s.view.y + n.y * s.view.k];
export const scaled = (s, n) => radiusOf(n) * Math.max(0.75, Math.min(1.5, s.view.k));

export function neighbours(n) {
  return new Set([n, ...n.keepers, ...n.keeps, ...n.kin]);
}

/** One frame at time `t`. `s` holds nodes, links, size, view, hover, selected, mine,
 * colours, reduced (motion) and say. */
export function draw(ctx, s, t) {
  const { w, h } = s.size;
  const c = s.colours;
  ctx.clearRect(0, 0, w, h);
  const focus = s.hover || s.selected;
  const near = focus ? neighbours(focus) : null;
  // Faint rings at the near and far distance, so outwards reads as newer.
  ctx.lineWidth = 1;
  ctx.strokeStyle = c.edge;
  ctx.setLineDash([2, 7]);
  const far = reach(s.nodes.length);
  for (const r of [NEAR, (NEAR + far) / 2, far]) {
    ctx.globalAlpha = 0.4;
    ctx.beginPath();
    ctx.arc(w / 2 + s.view.x, h / 2 + s.view.y, r * s.view.k, 0, Math.PI * 2);
    ctx.stroke();
  }
  ctx.setLineDash([]);
  const quiet = s.nodes.length > 400 ? 0.12 : 0.2;
  for (const l of s.links) {
    const lit = focus && (l.source === focus || l.target === focus);
    if (l.kind === "keeps" && !l.main && !lit) continue;
    const [x1, y1] = toScreen(s, l.source);
    const [x2, y2] = toScreen(s, l.target);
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
  if (s.selected && !s.reduced) flow(ctx, s, s.selected, t);
  const labels = [];
  for (const n of s.nodes) {
    const [x, y] = toScreen(s, n);
    if (x < -40 || y < -40 || x > w + 40 || y > h + 40) continue;
    const dim = near && !near.has(n);
    ctx.globalAlpha = dim ? 0.22 : 1;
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
    ctx.font = `${strong ? 600 : 500} 12px "JetBrains Mono", monospace`;
    const wide = ctx.measureText(text).width;
    // Below the disc, else above it; a name that fits neither is left out.
    const gap = scaled(s, n) + (n.id === s.mine || n === s.selected || n.oldest ? 12 : 6);
    const free = (top) => {
      const box = [x - wide / 2 - 3, top - 2, x + wide / 2 + 3, top + 16];
      return taken.some((b) => box[0] < b[2] && box[2] > b[0] && box[1] < b[3] && box[3] > b[1]) ? null : box;
    };
    const box = free(y + gap) || free(y - gap - 14);
    if (!box) continue;
    const top = box[1] + 2;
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
function flow(ctx, s, n, t) {
  const [x1, y1] = toScreen(s, n);
  ctx.fillStyle = s.colours.ink;
  for (const [i, to] of n.keepers.entries()) {
    const [x2, y2] = toScreen(s, to);
    const p = ((t / 2400) + i / Math.max(1, n.keepers.length)) % 1;
    ctx.globalAlpha = Math.sin(p * Math.PI) * 0.9;
    ctx.beginPath();
    ctx.arc(x1 + (x2 - x1) * p, y1 + (y2 - y1) * p, 2.2, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.globalAlpha = 1;
}

function disc(ctx, s, n, x, y, t) {
  const c = s.colours;
  const r = scaled(s, n);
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
    const phase = s.reduced ? 0.5 : (Math.sin(t / 1300 + (n.index || 0) * 1.7) + 1) / 2;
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
  if (n.id === s.mine || n === s.selected) {
    ctx.lineWidth = 1.5;
    ctx.strokeStyle = c.ink;
    ctx.setLineDash(n.id === s.mine && n !== s.selected ? [3, 3] : []);
    ctx.beginPath();
    ctx.arc(x, y, r + 7, 0, Math.PI * 2);
    ctx.stroke();
    ctx.setLineDash([]);
  }
}
