// How the network page's graph settles: d3's forces, set for the size of the network and the
// shape of the stage. The oldest node is pinned at the centre by the caller.

const { NEAR, radiusOf, reach } = await import(`./network-draw.js${new URL(import.meta.url).search}`);

const d3 = window.d3;

/** Set `sim`'s forces for `nodes` and `links` in a room `r` ({ w, h }). */
export function settle(sim, nodes, links, r) {
  // Every relation pulls its two nodes together, the more lines a node has the weaker each,
  // so nodes that keep each other's prayers gather; the oldest stays pinned at the centre and
  // a light pull by age keeps the newest towards the outside. Lines grow longer and nodes push
  // harder apart as the network grows, so hundreds of nodes spread into the room instead of
  // packing into a ball; and the whole settles in an oval as wide as the stage.
  const n = nodes.length;
  const far = reach(n);
  const degree = (d) => d.keepers.length + d.keeps.length + d.kin.length || 1;
  const wide = Math.sqrt(Math.max(0.6, Math.min(2.6, r.w / Math.max(1, r.h))));
  sim
    .nodes(nodes)
    .force("link", d3.forceLink(links)
      .distance((l) => (l.kind === "identity" ? 22 : 50 + 3.5 * Math.sqrt(n)))
      .strength((l) => (l.kind === "identity" ? 0.8 : 0.7 / Math.min(degree(l.source), degree(l.target)))))
    .force("charge", d3.forceManyBody().strength(-(60 + 3 * Math.sqrt(n))).distanceMax(far * 1.5))
    .force("collide", d3.forceCollide((d) => radiusOf(d) + 4))
    .force("age", oval((d) => NEAR + d.age * (far - NEAR), wide, n > 100 ? 0.02 : 0.04))
    // The whole graph gathers around the oldest, which stays where it is pinned.
    .force("x", d3.forceX(0).strength(0.03 / wide ** 2))
    .force("y", d3.forceY(0).strength(0.03 * wide ** 2));
}

/** d3's radial force on an oval: each node drawn to the oval of its radius, stretched
 * `wide` times across and as much less down. */
function oval(radius, wide, strength) {
  let all = [];
  const force = (alpha) => {
    for (const d of all) {
      if (d.fx != null) continue;
      const x = d.x / wide;
      const y = d.y * wide;
      const e = Math.hypot(x, y) || 1e-6;
      const k = ((radius(d) - e) / e) * strength * alpha;
      d.vx += d.x * k;
      d.vy += d.y * k;
    }
  };
  force.initialize = (list) => {
    all = list;
  };
  return force;
}
