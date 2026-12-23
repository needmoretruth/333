// The first screen: the mark's numerals 333 made of points, and around them the nodes this site's
// node has actually seen, as lights on an orbit. Nothing here is invented: an empty network
// draws an empty orbit. Scrolling gathers every point into one light, which the story below
// picks up as its first picture.

import * as THREE from "/assets/vendor/three-0.186.1/three.module.js";

const look = await import(`./look.js${new URL(import.meta.url).search}`);

const VERTEX = /* glsl */ `
  attribute float seed;
  attribute float size;
  attribute float bright;
  uniform float time;
  uniform float gather;
  uniform float ratio;
  uniform float still;
  varying float vBright;
  void main() {
    float delay = seed * 0.35;
    float g = clamp((gather - delay) / (1.0 - delay * 0.9), 0.0, 1.0);
    g = g * g * (3.0 - 2.0 * g);
    vec3 drift = vec3(sin(time * 0.55 + seed * 40.0), cos(time * 0.43 + seed * 31.0), sin(time * 0.37 + seed * 17.0)) * 0.018 * (1.0 - still);
    vec3 p = mix(position + drift, vec3(0.0), g);
    vec4 mv = modelViewMatrix * vec4(p, 1.0);
    gl_Position = projectionMatrix * mv;
    gl_PointSize = size * ratio * (9.0 / -mv.z) * (1.0 + g * 1.5);
    vBright = bright;
  }
`;

const FRAGMENT = /* glsl */ `
  uniform vec3 colour;
  uniform float opacity;
  varying float vBright;
  void main() {
    float d = length(gl_PointCoord - 0.5);
    // A flat disc with an antialiased edge: no glow.
    float a = 1.0 - smoothstep(0.42, 0.5, d);
    gl_FragColor = vec4(colour, a * opacity * vBright);
  }
`;

const reduced = matchMedia("(prefers-reduced-motion: reduce)");

/** The name 333 in the header's letters: the path of the shared mark's `name-en.svg`, 157.62 wide, its letters from 30 to 94. */
const MARK =
  "M3.2 84.15V74.09H15.63V80.4L18.65 83.41H35.11L38.13 80.4V70.07L35.2 67.14H16.91V56.53H35.2L38.13 53.61V43.64L35.11 40.63H19.2L16.18 43.64V49.95H3.75V39.89L13.62 30.02H40.69L50.56 39.89V57.27L45.9 61.84L50.56 66.5V84.15L40.69 94.02H13.07ZM58.33 84.15V74.09H70.77V80.4L73.78 83.41H90.24L93.26 80.4V70.07L90.33 67.14H72.05V56.53H90.33L93.26 53.61V43.64L90.24 40.63H74.33L71.31 43.64V49.95H58.88V39.89L68.75 30.02H95.82L105.69 39.89V57.27L101.03 61.84L105.69 66.5V84.15L95.82 94.02H68.21ZM113.46 84.15V74.09H125.9V80.4L128.91 83.41H145.37L148.39 80.4V70.07L145.46 67.14H127.18V56.53H145.46L148.39 53.61V43.64L145.37 40.63H129.46L126.45 43.64V49.95H114.01V39.89L123.89 30.02H150.95L160.82 39.89V57.27L156.16 61.84L160.82 66.5V84.15L150.95 94.02H123.34Z";

/** Sample the inked pixels of the mark, drawn large. */
async function numeralPoints(count) {
  const w = 1400;
  const h = 560;
  const canvas = document.createElement("canvas");
  canvas.width = w;
  canvas.height = h;
  const ctx = canvas.getContext("2d", { willReadFrequently: true });
  const k = 8;
  ctx.setTransform(k, 0, 0, k, (w - 164 * k) / 2, (h - 124 * k) / 2);
  ctx.fillStyle = "#fff";
  ctx.fill(new Path2D(MARK));
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  const data = ctx.getImageData(0, 0, w, h).data;
  const filled = [];
  for (let y = 0; y < h; y += 1) {
    for (let x = 0; x < w; x += 1) {
      if (data[(y * w + x) * 4 + 3] > 140) filled.push(x, y);
    }
  }
  const pairs = filled.length / 2;
  // Scale by the drawn digits themselves, so the numerals are WIDTH units wide wherever they are set.
  let x0 = w, x1 = 0, y0 = h, y1 = 0;
  for (let k = 0; k < filled.length; k += 2) {
    x0 = Math.min(x0, filled[k]);
    x1 = Math.max(x1, filled[k]);
    y0 = Math.min(y0, filled[k + 1]);
    y1 = Math.max(y1, filled[k + 1]);
  }
  const scale = WIDTH / Math.max(1, x1 - x0);
  const mx = (x0 + x1) / 2;
  const my = (y0 + y1) / 2;
  const out = new Float32Array(count * 3);
  for (let i = 0; i < count; i++) {
    const k = Math.floor(Math.random() * pairs) * 2;
    out[i * 3] = (filled[k] - mx + Math.random()) * scale;
    out[i * 3 + 1] = -(filled[k + 1] - my + Math.random()) * scale;
    out[i * 3 + 2] = (Math.random() - 0.5) * 0.22;
  }
  return { points: out, height: (y1 - y0) * scale };
}

/** The theme's colours for the drawing: the numerals in ink, the nodes in the seal's colour. */
function paints() {
  const c = look.colours("ink", "seal", "rule-strong");
  return { ink: new THREE.Color(c.ink), seal: new THREE.Color(c.seal), rule: new THREE.Color(c["rule-strong"]) };
}

function material(ratio, colour) {
  return new THREE.ShaderMaterial({
    vertexShader: VERTEX,
    fragmentShader: FRAGMENT,
    transparent: true,
    depthWrite: false,
    blending: THREE.NormalBlending,
    uniforms: {
      time: { value: 0 },
      gather: { value: 0 },
      ratio: { value: ratio },
      still: { value: reduced.matches ? 1 : 0 },
      opacity: { value: 1 },
      colour: { value: colour },
    },
  });
}

function cloud(positions, sizeOf, brightOf, mat) {
  const n = positions.length / 3;
  const seed = new Float32Array(n);
  const size = new Float32Array(n);
  const bright = new Float32Array(n);
  for (let i = 0; i < n; i++) {
    seed[i] = Math.random();
    size[i] = sizeOf(i);
    bright[i] = brightOf(i);
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  geometry.setAttribute("seed", new THREE.BufferAttribute(seed, 1));
  geometry.setAttribute("size", new THREE.BufferAttribute(size, 1));
  geometry.setAttribute("bright", new THREE.BufferAttribute(bright, 1));
  return new THREE.Points(geometry, mat);
}

const ORBIT = 4.3;
/** How wide the numerals are, in scene units. */
const WIDTH = 4.6;

/** Lights for the nodes this site's node has seen, on one tilted orbit. */
function nodeLights(net, mat) {
  const nodes = (net && Array.isArray(net.nodes) ? net.nodes : []).slice(0, 333);
  const n = nodes.length;
  const positions = new Float32Array(Math.max(n, 1) * 3);
  nodes.forEach((node, i) => {
    const a = (i / Math.max(n, 1)) * Math.PI * 2 + 0.6;
    positions[i * 3] = Math.cos(a) * ORBIT;
    positions[i * 3 + 1] = Math.sin(a) * ORBIT * 0.32;
    positions[i * 3 + 2] = Math.sin(a) * ORBIT * 0.5;
  });
  const points = cloud(
    positions.subarray(0, n * 3),
    (i) => (i === 0 ? 30 : 18),
    (i) => (nodes[i].praying || i === 0 ? 1 : 0.35),
    mat,
  );
  points.userData.count = n;
  return points;
}

function orbitLine(colour) {
  const curve = [];
  for (let i = 0; i <= 160; i++) {
    const a = (i / 160) * Math.PI * 2;
    curve.push(new THREE.Vector3(Math.cos(a) * ORBIT, Math.sin(a) * ORBIT * 0.32, Math.sin(a) * ORBIT * 0.5));
  }
  const geometry = new THREE.BufferGeometry().setFromPoints(curve);
  const lineMat = new THREE.LineBasicMaterial({
    color: colour,
    transparent: true,
    opacity: 1,
  });
  return new THREE.Line(geometry, lineMat);
}

/** Start the first screen. Returns false when this device cannot draw it. */
export async function vigil(canvas, hero, net) {
  let renderer;
  try {
    renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true, powerPreference: "low-power" });
  } catch {
    return false;
  }
  const small = matchMedia("(max-width: 760px)").matches;
  const ratio = Math.min(devicePixelRatio || 1, 2);
  renderer.setPixelRatio(ratio);
  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(32, 1, 0.1, 100);
  camera.position.set(0, 0, small ? 15.5 : 12);

  // The numerals only lean towards the pointer; the orbit and its lights turn around them.
  const world = new THREE.Group();
  const orbit = new THREE.Group();
  orbit.rotation.x = 0.08;
  world.add(orbit);
  scene.add(world);
  const digits = await numeralPoints(small ? 12000 : 24000);
  let paint = paints();
  const digitMat = material(ratio, paint.ink.clone());
  world.add(cloud(digits.points, () => 1.3 + Math.random() * 1.5, () => 0.5 + Math.random() * 0.5, digitMat));
  const ring = orbitLine(paint.rule.clone());
  orbit.add(ring);
  const nodeMat = material(ratio, paint.seal.clone());
  look.onTheme(() => {
    paint = paints();
    digitMat.uniforms.colour.value.copy(paint.ink);
    nodeMat.uniforms.colour.value.copy(paint.seal);
    ring.material.color.copy(paint.rule);
    requestAnimationFrame(frame);
  });
  let lights = nodeLights(net, nodeMat);
  orbit.add(lights);
  document.documentElement.classList.add("has-3d");

  const mark = hero.querySelector(".hero-mark");
  const resize = () => {
    const w = canvas.clientWidth;
    const h = canvas.clientHeight;
    renderer.setSize(w, h, false);
    camera.aspect = w / h;
    camera.updateProjectionMatrix();
    // Put the numerals where the heading's box is, so they never sit on the sentence below.
    const box = mark.getBoundingClientRect();
    const own = canvas.getBoundingClientRect();
    const perPixel = (2 * Math.tan((camera.fov * Math.PI) / 360) * camera.position.z) / h;
    world.position.y = (own.top + h / 2 - (box.top + box.height / 2)) * perPixel;
    // Sized by the numerals: on a phone the orbit, wider than them, runs past the screen's sides on purpose,
    // since a scale that showed all of it would leave the numerals too small to read as 333.
    const fit = Math.min(1.25, (Math.min(w * 0.62, 560) * perPixel) / WIDTH, (box.height * 0.82 * perPixel) / digits.height);
    world.scale.setScalar(fit);
  };
  resize();
  addEventListener("resize", resize);

  let aimX = 0;
  let aimY = 0;
  let spin = 0;
  let pull = 0;
  let dragging = null;
  canvas.addEventListener("pointermove", (e) => {
    const r = canvas.getBoundingClientRect();
    aimX = ((e.clientX - r.left) / r.width - 0.5) * 2;
    aimY = ((e.clientY - r.top) / r.height - 0.5) * 2;
    if (dragging !== null) {
      pull = (e.clientX - dragging) * 0.004;
      dragging = e.clientX;
    }
  });
  canvas.addEventListener("pointerdown", (e) => {
    if (e.pointerType === "mouse") dragging = e.clientX;
  });
  addEventListener("pointerup", () => {
    dragging = null;
  });

  const text = hero.querySelector(".hero-text");
  const foot = hero.querySelector(".hero-foot");
  let gathered = 0;
  let visible = true;
  const onScroll = () => {
    const span = hero.offsetHeight * 0.85;
    gathered = Math.min(1, Math.max(0, scrollY / span));
    const fade = String(Math.max(0, 1 - gathered * 1.6));
    text.style.opacity = fade;
    foot.style.opacity = fade;
    if (reduced.matches && visible) requestAnimationFrame(frame);
  };
  addEventListener("scroll", onScroll, { passive: true });
  onScroll();

  new IntersectionObserver(([entry]) => {
    visible = entry.isIntersecting;
    if (visible) requestAnimationFrame(frame);
  }).observe(hero);

  const clock = new THREE.Timer();
  function frame() {
    clock.update();
    const t = clock.getElapsed();
    const still = reduced.matches;
    if (!still) {
      spin += 0.0016 + pull;
      pull *= 0.92;
    }
    world.rotation.y += ((still ? 0 : aimX * 0.22) - world.rotation.y) * 0.06;
    world.rotation.x += ((still ? 0 : aimY * 0.12) - world.rotation.x) * 0.06;
    orbit.rotation.y = spin;
    const gone = 1 - Math.min(1, Math.max(0, (gathered - 0.5) / 0.25));
    for (const m of [digitMat, nodeMat]) {
      m.uniforms.time.value = still ? 0 : t;
      m.uniforms.gather.value = gathered;
    }
    digitMat.uniforms.opacity.value = gone;
    nodeMat.uniforms.opacity.value = gone * (still ? 1 : 0.82 + Math.sin(t * 3.1) * 0.18);
    ring.material.opacity = 1 - gathered;
    renderer.render(scene, camera);
    if (visible && !still) requestAnimationFrame(frame);
  }
  requestAnimationFrame(frame);
  reduced.addEventListener("change", () => requestAnimationFrame(frame));

  return {
    update(next) {
      orbit.remove(lights);
      lights.geometry.dispose();
      lights = nodeLights(next, nodeMat);
      orbit.add(lights);
      if (reduced.matches) requestAnimationFrame(frame);
    },
  };
}
