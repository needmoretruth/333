// Generated from the shared look of the NMT sites (needmoretruth.com). Do not edit this copy.
                                            
                                                                                                    
                                                         
                  
                                                                      
                                                                     
                                    
                                                         
                                                                                                                
                                                                               
                                                                                                           

const SECRET = '[data-private="secret"], input[type="password"], input[autocomplete="one-time-code"], input[autocomplete^="cc-"], input[autocomplete="current-password"], input[autocomplete="new-password"]';
const PRIVATE = '[data-private]:not([data-private="secret"])';
const EDGE = 1600;
const UNDRAWN = new Set(["SCRIPT", "NOSCRIPT", "TEMPLATE", "SOURCE"]);

export const SANDBOX_PAGE = '<!DOCTYPE html><meta charset="UTF-8"><title></title><body>';

async function sandbox()                             {
  const f = document.createElement("iframe");
  f.width = "0";
  f.height = "0";
  f.tabIndex = -1;
  f.setAttribute("aria-hidden", "true");
  f.style.visibility = "hidden";
  f.style.position = "fixed";
  document.body.append(f);
  try {
    const loaded = new Promise((ok) => f.addEventListener("load", ok, { once: true }));
    f.srcdoc = SANDBOX_PAGE;
    await Promise.race([loaded, new Promise((ok) => setTimeout(ok, 1000))]);
  } catch {
  }
  return f;
}

function setAside(h        )             {
  const kept                                                     = [];
  for (const img of document.querySelectorAll("img")) {
    if (img.complete || img.loading !== "lazy") continue;
    const r = img.getBoundingClientRect();
    if (img.getClientRects().length > 0 && r.top <= h + 64 && r.bottom >= 0) continue;
    kept.push([img, img.getAttribute("src"), img.getAttribute("srcset")]);
    img.removeAttribute("srcset");
    img.removeAttribute("src");
  }
  return () => {
    for (const [img, src, srcset] of kept) {
      if (srcset !== null) img.setAttribute("srcset", srcset);
      if (src !== null) img.setAttribute("src", src);
    }
  };
}

function holdPlaces()             {
  const kept                                                                    = [];
  const hold = (e             , prop                                          , value        ) => {
    kept.push([e, prop, e.style[prop]]);
    e.style[prop] = value;
  };
  for (const e of document.body.querySelectorAll             ("*")) {
    if (!(e instanceof HTMLElement)) continue;
    const s = getComputedStyle(e);
    if (/flex$/.test(s.display) && s.flexWrap === "wrap" && s.flexDirection.startsWith("row") && e.children.length) {
      const box = e.getBoundingClientRect();
      const items = [...e.children].filter((c) => c.getClientRects().length).map((c) => c.getBoundingClientRect());
      const oneRow = Math.max(...items.map((r) => r.top)) < Math.min(box.bottom, ...items.map((r) => r.bottom));
      if (items.length && box.height > 0 && oneRow) hold(e, "flexWrap", "nowrap");
    }
    if (!e.parentElement || !("computedStyleMap" in e) || !/grid$/.test(getComputedStyle(e.parentElement).display)) continue;
    const map = e.computedStyleMap();
    const auto = (side        ) => map.get(`margin-${side}`)?.toString() === "auto";
    for (const [prop, a, b] of [["justifySelf", "left", "right"], ["alignSelf", "top", "bottom"]]         ) {
      const [from, to] = [auto(a), auto(b)];
      if (from || to) hold(e, prop, from && to ? "center" : from ? "end" : "start");
    }
  }
  return () => {
    for (const [e, prop, was] of kept) e.style[prop] = was;
  };
}

const isLib = (m         )               => typeof m === "object" && m !== null && "domToCanvas" in m && typeof m.domToCanvas === "function";

async function fontCss()                  {
  const fetched = new Set(performance.getEntriesByType("resource").map((e) => e.name).filter((u) => /\.(woff2?|ttf|otf)(\?|$)/i.test(u)));
  if (!fetched.size) return "";
  const faces                                    = [];
  const walk = (rules             , base        ) => {
    for (const r of rules) {
      if (r instanceof CSSFontFaceRule) {
        const urls = [...r.style.getPropertyValue("src").matchAll(/url\(\s*["']?([^"')]+)["']?\s*\)/g)].map((m) => new URL(m[1] ?? "", base).href);
        const got = urls.find((u) => fetched.has(u));
        if (got) faces.push({ css: r.cssText.replace(/src\s*:[^;]+;?/, `src: url("${got}");`), urls: [got] });
      } else if ("cssRules" in r && r.cssRules instanceof CSSRuleList) walk(r.cssRules, base);
    }
  };
  for (const sheet of document.styleSheets) {
    try {
      walk(sheet.cssRules, sheet.href ?? location.href);
    } catch {
    }
  }
  const inline = async (u        ) => {
    const blob = await (await fetch(u, { cache: "force-cache" })).blob();
    return await new Promise        ((ok, no) => {
      const r = new FileReader();
      r.onload = () => (typeof r.result === "string" ? ok(r.result) : no(new Error("font")));
      r.onerror = () => no(new Error("font"));
      r.readAsDataURL(blob);
    });
  };
  const out = await Promise.all(faces.map(async (f) => {
    try {
      const u = f.urls[0] ?? "";
      return f.css.replace(u, await inline(u));
    } catch {
      return "";
    }
  }));
  return out.join("\n");
}

                                                      

const canvasData = (c                   )         => {
  try {
    return c.toDataURL();
  } catch {
    return ""; // a canvas holding another origin's picture cannot be read
  }
};

function visibleCanvases(skip                , w        , h        )                      {
  return [...document.querySelectorAll("canvas")]
    .filter((c) => !skip?.contains(c))
    .filter((c) => {
      const r = c.getBoundingClientRect();
      return r.width > 1 && r.height > 1 && r.bottom > 0 && r.right > 0 && r.top < h && r.left < w;
    })
    .slice(0, 6);
}

async function canvasFrames(list                     )                   {
  if (!list.length) return [];
  const read = (c                   )         => (c.dispatchEvent(new Event("nmt:draw")), canvasData(c));
  const drawn = await new Promise          ((ok) => requestAnimationFrame(() => ok(list.map(read))));
  await new Promise((ok) => setTimeout(ok, 0));
  return list.flatMap((c, i) => {
    const data = drawn[i] ?? "";
    return data && data !== "data:," && data !== canvasData(c) ? [{ c, data }] : [];
  });
}

function lendFrames(frames         )             {
  for (const { c, data } of frames) Object.defineProperty(c, "toDataURL", { value: () => data, configurable: true });
  return () => {
    for (const { c } of frames) Reflect.deleteProperty(c, "toDataURL");
  };
}

const below = (e         , h        )          => e !== document.body && e.getBoundingClientRect().top > h + 64;

export async function takePage(lib        , skip                )                {
  const t0 = performance.now();
  const w = innerWidth;
  const h = innerHeight;
  const masks         = [];
  const cover = (q        , kind          ) => {
    for (const e of document.querySelectorAll(q)) {
      if (skip?.contains(e)) continue;
      const r = e.getBoundingClientRect();
      if (r.width < 1 || r.height < 1 || r.bottom < 0 || r.right < 0 || r.top > h || r.left > w) continue;
      if (masks.some((m) => r.left >= m.x && r.top >= m.y && r.right <= m.x + m.w && r.bottom <= m.y + m.h)) continue;
      masks.push({ x: Math.max(0, r.left), y: Math.max(0, r.top), w: Math.min(w, r.right) - Math.max(0, r.left), h: Math.min(h, r.bottom) - Math.max(0, r.top), kind, shown: false });
    }
  };
  cover(SECRET, "secret");
  cover(PRIVATE, "private");
  const canvases = visibleCanvases(skip, w, h);
  const sticky = new Map                                    ();
  let n = 0;
  for (const e of document.body.querySelectorAll             ("*")) {
    if (getComputedStyle(e).position !== "sticky") continue;
    const now = e.getBoundingClientRect();
    const was = e.style.position;
    e.style.position = "static";
    const flat = e.getBoundingClientRect();
    e.style.position = was;
    if (now.top === flat.top && now.left === flat.left) continue;
    const key = String(n++);
    sticky.set(key, { dx: now.left - flat.left, dy: now.top - flat.top });
    e.dataset.nmtShotPin = key;
  }
  const ratio = Math.min(2, devicePixelRatio || 1);
  const bg = getComputedStyle(document.body).backgroundColor;
  let giveBack = ()       => {};
  let frame                           = null;
  const unwaited = setAside(h);
  const unheld = holdPlaces();
  try {
    const m          = await import(/* webpackIgnore: true */ /* turbopackIgnore: true */ /* @vite-ignore */ `${lib}shot.js`);
    if (!isLib(m)) throw new Error("shot.js");
    const [css, frames] = await Promise.all([fontCss(), canvasFrames(canvases)]);
    giveBack = lendFrames(frames);
    frame = await sandbox();
    const raw = await m.domToCanvas(document.documentElement, {
      sandbox: frame,
      width: w,
      height: h,
      scale: ratio,
      timeout: 8000,
      font: css ? { cssText: css } : false,
      backgroundColor: bg === "rgba(0, 0, 0, 0)" ? getComputedStyle(document.documentElement).backgroundColor : bg,
      style: { marginTop: `${-scrollY}px`, marginLeft: `${-scrollX}px` },
      filter: (node      ) => !(node instanceof Element && (node === skip || UNDRAWN.has(node.tagName) || below(node, h))),
      onCloneEachNode: (c      ) => {
        if (c instanceof HTMLInputElement && c.matches(SECRET)) {
          c.value = "";
          c.setAttribute("value", "");
        }
        if (c instanceof HTMLElement && c.dataset.nmtShotPin) {
          const p = sticky.get(c.dataset.nmtShotPin);
          if (p) {
            c.style.position = "relative";
            c.style.top = `${p.dy}px`;
            c.style.left = `${p.dx}px`;
          }
          delete c.dataset.nmtShotPin;
        }
      },
    });
    return { raw, ratio, w, h, masks, ms: Math.round(performance.now() - t0) };
  } finally {
    unwaited();
    unheld();
    frame?.remove();
    giveBack();
    for (const e of document.querySelectorAll             ("[data-nmt-shot-pin]")) delete e.dataset.nmtShotPin;
  }
}

function colours(host         ) {
  const s = getComputedStyle(host);
  const v = (name        , or        ) => s.getPropertyValue(name).trim() || or;
  return { mark: v("--n-red", "#e5484d"), page: v("--page", COVER), cover: v("--fill-strong", COVER), ink: v("--fg-muted", "#666"), white: "#fff" };
}

const COVER = "#8a8a8a";

function hide(g                          , x        , y        , w        , h        , c                                 )       {
  const x0 = Math.floor(x);
  const y0 = Math.floor(y);
  const box = [x0, y0, Math.ceil(x + w) - x0, Math.ceil(y + h) - y0]         ;
  g.clearRect(...box);
  for (const paint of [COVER, c.page, c.cover]) {
    g.fillStyle = paint;
    g.fillRect(...box);
  }
}

function arrow(g                          , x0        , y0        , x1        , y1        , lw        )       {
  const a = Math.atan2(y1 - y0, x1 - x0);
  const head = lw * 4;
  g.beginPath();
  g.moveTo(x0, y0);
  g.lineTo(x1, y1);
  g.moveTo(x1 - head * Math.cos(a - 0.45), y1 - head * Math.sin(a - 0.45));
  g.lineTo(x1, y1);
  g.lineTo(x1 - head * Math.cos(a + 0.45), y1 - head * Math.sin(a + 0.45));
  g.stroke();
}

export function draw(g                          , p      , marks        , k        , host         , preview         )       {
  const c = colours(host);
  g.drawImage(p.raw, 0, 0, p.w * k, p.h * k);
  for (const m of p.masks) {
    if (m.shown && m.kind === "private") {
      if (!preview) continue;
      g.save();
      g.setLineDash([4, 4]);
      g.strokeStyle = c.ink;
      g.lineWidth = 1;
      g.strokeRect(m.x * k + 0.5, m.y * k + 0.5, m.w * k - 1, m.h * k - 1);
      g.restore();
      continue;
    }
    hide(g, m.x * k, m.y * k, m.w * k, m.h * k, c);
  }
  const lw = Math.max(2, Math.round(Math.max(p.w, p.h) / 320)) * k;
  g.lineCap = "round";
  g.lineJoin = "round";
  for (const m of marks) {
    g.strokeStyle = c.mark;
    g.fillStyle = c.mark;
    if (m.tool === "circle" || m.tool === "arrow") {
      g.lineWidth = lw;
      if (m.tool === "arrow") arrow(g, m.x0 * k, m.y0 * k, m.x1 * k, m.y1 * k, lw);
      else {
        g.beginPath();
        g.ellipse(((m.x0 + m.x1) / 2) * k, ((m.y0 + m.y1) / 2) * k, (Math.abs(m.x1 - m.x0) / 2) * k, (Math.abs(m.y1 - m.y0) / 2) * k, 0, 0, Math.PI * 2);
        g.stroke();
      }
    } else if (m.tool === "paint") {
      g.lineWidth = lw * 5;
      g.beginPath();
      const [x0 = 0, y0 = 0] = m.pts;
      g.moveTo(x0 * k, y0 * k);
      for (let i = 2; i + 1 < m.pts.length; i += 2) g.lineTo((m.pts[i] ?? x0) * k, (m.pts[i + 1] ?? y0) * k);
      if (m.pts.length === 2) g.lineTo(x0 * k + 0.1, y0 * k);
      g.stroke();
    } else {
      const size = Math.max(14, Math.round(p.w / 40)) * k;
      g.font = `600 ${size}px system-ui, sans-serif`;
      g.textBaseline = "middle";
      g.lineWidth = size / 4;
      g.strokeStyle = c.white;
      g.strokeText(m.text, m.x * k, m.y * k);
      g.fillText(m.text, m.x * k, m.y * k);
    }
  }
}

export function compose(p      , marks        , host         )           {
  const k = Math.min(p.ratio, EDGE / Math.max(p.w, p.h));
  const c = document.createElement("canvas");
  c.width = Math.round(p.w * k);
  c.height = Math.round(p.h * k);
  const g = c.getContext("2d");
  if (g) draw(g, p, marks, k, host, false);
  let data = c.toDataURL("image/webp", 0.85);
  if (!data.startsWith("data:image/webp")) data = c.toDataURL("image/jpeg", 0.85);
  return { data, w: c.width, h: c.height, bytes: Math.round(((data.length - data.indexOf(",") - 1) * 3) / 4) };
}

export function coverAt(p      , x        , y        )              {
  for (const m of [...p.masks].reverse()) {
    if (m.kind === "private" && x >= m.x && x <= m.x + m.w && y >= m.y && y <= m.y + m.h) return m;
  }
  return null;
}
