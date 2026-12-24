// Generated from the shared look of the NMT sites (needmoretruth.com). Do not edit this copy.
const ICON_SET = {"icons":{"message-square":"<path d=\"M22 17a2 2 0 0 1-2 2H6.828a2 2 0 0 0-1.414.586l-2.202 2.202A.71.71 0 0 1 2 21.286V5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2z\" />","x":"<path d=\"M18 6 6 18\" /><path d=\"m6 6 12 12\" />","circle-check":"<circle cx=\"12\" cy=\"12\" r=\"10\" /><path d=\"m16 9-5.5 5.5L8 12\" />","circle":"<circle cx=\"12\" cy=\"12\" r=\"10\" />","arrow-up-right":"<path d=\"M7 7h10v10\" /><path d=\"M7 17 17 7\" />","highlighter":"<path d=\"m9 11-6 6v3h9l3-3\" /><path d=\"m22 12-4.6 4.6a2 2 0 0 1-2.8 0l-5.2-5.2a2 2 0 0 1 0-2.8L14 4\" />","type":"<path d=\"M12 4v16\" /><path d=\"M4 7V5a1 1 0 0 1 1-1h14a1 1 0 0 1 1 1v2\" /><path d=\"M9 20h6\" />","undo-2":"<path d=\"M9 14 4 9l5-5\" /><path d=\"M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5 5.5 5.5 0 0 1-5.5 5.5H11\" />","zoom-in":"<circle cx=\"11\" cy=\"11\" r=\"8\" /><line x1=\"21\" x2=\"16.65\" y1=\"21\" y2=\"16.65\" /><line x1=\"11\" x2=\"11\" y1=\"8\" y2=\"14\" /><line x1=\"8\" x2=\"14\" y1=\"11\" y2=\"11\" />","trash-2":"<path d=\"M10 11v6\" /><path d=\"M14 11v6\" /><path d=\"M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6\" /><path d=\"M3 6h18\" /><path d=\"M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2\" />","image-plus":"<path d=\"M16 5h6\" /><path d=\"M19 2v6\" /><path d=\"M21 11.5V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h7.5\" /><path d=\"m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21\" /><circle cx=\"9\" cy=\"9\" r=\"2\" />","image":"<rect width=\"18\" height=\"18\" x=\"3\" y=\"3\" rx=\"2\" ry=\"2\" /><circle cx=\"9\" cy=\"9\" r=\"2\" /><path d=\"m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21\" />","arrow-left":"<path d=\"m12 19-7-7 7-7\" /><path d=\"M19 12H5\" />"}};
import { compose, coverAt, draw, takePage,                                                } from "./opinion-shot.js";

export const ICON_NAMES = ["message-square", "x", "circle-check", "circle", "arrow-up-right", "highlighter", "type", "undo-2", "zoom-in", "trash-2", "image-plus", "image", "arrow-left"];

                            
                                                                                                                      
                                                                                                                                                      
 

export function icon(name        )                {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("class", "nmt-icon");
  const frame                     = [["fill", "none"], ["stroke", "currentColor"], ["stroke-width", "2"], ["stroke-linecap", "round"], ["stroke-linejoin", "round"], ["focusable", "false"]];
  for (const [k, v] of frame) svg.setAttribute(k, v);
  const set                                     = ICON_SET.icons;
  for (const [, tag = "path", attrs = ""] of (set[name] ?? "").matchAll(/<([a-z]+)((?:\s+[a-z][a-z0-9-]*="[^"<>]*")*)\s*\/>/g)) {
    const shape = document.createElementNS("http://www.w3.org/2000/svg", tag);
    for (const [, k = "", v = ""] of attrs.matchAll(/([a-z][a-z0-9-]*)="([^"<>]*)"/g)) shape.setAttribute(k, v);
    svg.append(shape);
  }
  return svg;
}

export function el                                       (tag   , attrs                         = {}, text         )                           {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  if (text !== undefined) e.textContent = text;
  return e;
}

                         
                    
                                                                                                 
                                                  
                                                                                                                                  
                           
                                                                                                 
                             
                                                                         
                                  
 

const TOOLS                                    = [["circle", "circle", "circle"], ["arrow", "arrow-up-right", "arrow"], ["paint", "highlighter", "paint"], ["text", "type", "text"]];

export function makeEditor(w           )         {
  let page              = null;
  let marks         = [];
  let tool              = null;
  let zoom = false;
  let removed = false;
  let quiet = false;
  let failed                = null;
  let k = 1;
  const count                         = {};
  const add = (key        ) => (count[key] = (count[key] ?? 0) + 1);
  const root = el("div", { class: "nmt-opinion-pic" });
  const box = el("div", { class: "nmt-opinion-shot", hidden: "" });
  const canvas = el("canvas", { role: "img", "aria-label": w.shotAlt });
  box.append(canvas);
  const status = el("p", { class: "nmt-help", role: "status" });
  const hint = el("p", { class: "nmt-help", hidden: "" }, w.covered);
  const bar = el("div", { class: "nmt-opinion-marks", role: "toolbar", "aria-label": w.marks, hidden: "" });
  const iconBtn = (name        , label        , onClick            ) => {
    const b = el("button", { type: "button", class: "nmt-icon-btn", "data-size": "sm", "aria-label": label, title: label });
    b.append(icon(name));
    b.addEventListener("click", onClick);
    return b;
  };
  const toolBtns = TOOLS.map(([t, name, word]) => {
    const b = iconBtn(name, w[word], () => {
      tool = tool === t ? null : t;
      for (const x of toolBtns) x.setAttribute("aria-pressed", String(x === b && tool !== null));
      canvas.style.touchAction = tool ? "none" : "";
    });
    b.setAttribute("aria-pressed", "false");
    return b;
  });
  const undo = iconBtn("undo-2", w.undo, () => {
    if (!marks.length) return;
    marks = marks.slice(0, -1);
    add("undo");
    paint();
  });
  const zoomBtn = iconBtn("zoom-in", w.zoomIn, () => {
    zoom = !zoom;
    if (zoom) add("zoom");
    zoomBtn.setAttribute("aria-pressed", String(zoom));
    zoomBtn.setAttribute("aria-label", zoom ? w.zoomOut : w.zoomIn);
    zoomBtn.title = zoom ? w.zoomOut : w.zoomIn;
    paint();
  });
  zoomBtn.setAttribute("aria-pressed", "false");
  const drop = iconBtn("trash-2", w.remove, () => {
    removed = true;
    add("removed");
    show();
  });
  const back = el("button", { type: "button", class: "nmt-btn", "data-variant": "ghost", "data-size": "sm", hidden: "" });
  const backWord = document.createTextNode(w.restore);
  back.append(icon("image-plus"), backWord);
  back.addEventListener("click", () => {
    removed = false;
    add("restored");
    show();
  });
  const sep = el("span", { class: "nmt-opinion-marks-gap" });
  bar.append(...toolBtns, sep, undo, zoomBtn, drop);
  root.append(status, box, bar, hint, back);

  const filling = () => getComputedStyle(root).getPropertyValue("--nmt-opinion-fill").trim() === "1";

  function show()       {
    const ready = page !== null && !removed;
    status.hidden = page !== null || removed || quiet;
    backWord.data = quiet && !count.removed ? w.attach : w.restore;
    box.hidden = !ready;
    bar.hidden = !ready;
    back.hidden = !(removed && page !== null);
    hint.hidden = !ready || !page?.masks.some((m) => m.kind === "private");
    if (ready) paint();
  }

  function paint()       {
    if (!page) return;
    let room = box.clientWidth || root.clientWidth || 320;
    let tall = Math.min(innerHeight * 0.42, 420);
    if (filling()) {
      const s = getComputedStyle(box);
      const shown = [...root.children].filter((c) => c.getClientRects().length > 0);
      const others = shown.filter((c) => c !== box).reduce((sum, c) => sum + c.getBoundingClientRect().height, 0);
      const gaps = (parseFloat(getComputedStyle(root).rowGap) || 0) * (shown.length - 1);
      room = root.clientWidth - parseFloat(s.borderLeftWidth) - parseFloat(s.borderRightWidth);
      tall = Math.floor(root.clientHeight - others - gaps - parseFloat(s.borderTopWidth) - parseFloat(s.borderBottomWidth));
    }
    const fit = Math.min(room / page.w, tall / page.h);
    k = zoom ? Math.max(fit * 2.5, Math.min(1, room / page.w)) : fit;
    const dpr = Math.min(2, devicePixelRatio || 1);
    canvas.width = Math.round(page.w * k * dpr);
    canvas.height = Math.round(page.h * k * dpr);
    canvas.style.width = `${Math.round(page.w * k)}px`;
    canvas.style.height = `${Math.round(page.h * k)}px`;
    box.dataset.zoom = String(zoom);
    const g = canvas.getContext("2d");
    if (g) draw(g, page, marks, k * dpr, root, true);
  }

  let live              = null;
  let downAt                                  = null;
  const at = (e              ) => ({ x: e.offsetX / k, y: e.offsetY / k });
  canvas.addEventListener("pointerdown", (e) => {
    if (!page) return;
    downAt = at(e);
    if (!tool || tool === "text") return;
    canvas.setPointerCapture(e.pointerId);
    const p = downAt;
    live = tool === "paint" ? { tool, pts: [p.x, p.y] } : tool === "circle" ? { tool, x0: p.x, y0: p.y, x1: p.x, y1: p.y } : { tool, x0: p.x, y0: p.y, x1: p.x, y1: p.y };
    marks = [...marks, live];
    paint();
  });
  canvas.addEventListener("pointermove", (e) => {
    if (!live) return;
    const p = at(e);
    if (live.tool === "paint") live.pts.push(p.x, p.y);
    else if (live.tool !== "text") {
      live.x1 = p.x;
      live.y1 = p.y;
    }
    paint();
  });
  canvas.addEventListener("pointerup", (e) => {
    if (!page || !downAt) return;
    const p = at(e);
    const tap = Math.hypot((p.x - downAt.x) * k, (p.y - downAt.y) * k) < 6;
    const drawn = live;
    live = null;
    downAt = null;
    if (tap) {
      const m = coverAt(page, p.x, p.y);
      if (drawn) marks = marks.filter((x) => x !== drawn);
      if (m) {
        m.shown = !m.shown;
        add(m.shown ? "opened" : "closed");
      } else if (tool === "text") write(p.x, p.y, e.offsetX, e.offsetY);
      else if (drawn?.tool === "paint") marks = [...marks, drawn];
      paint();
      return;
    }
    if (drawn) add(drawn.tool);
    paint();
  });

  function write(x        , y        , left        , top        )       {
    const input = el("input", { type: "text", class: "nmt-input nmt-opinion-write", maxlength: "80", placeholder: w.textPlaceholder, "aria-label": w.text });
    input.style.left = `${left}px`;
    input.style.top = `${top}px`;
    box.append(input);
    input.focus();
    let done = false;
    const end = (keep         ) => {
      if (done) return;
      done = true;
      const text = input.value.trim();
      input.remove();
      if (keep && text) {
        marks = [...marks, { tool: "text", x, y, text }];
        add("text");
        paint();
      }
    };
    input.addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        e.preventDefault();
        end(true);
      } else if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        end(false);
      }
    });
    input.addEventListener("blur", () => end(true));
  }

  addEventListener("resize", () => {
    if (!box.hidden) paint();
  });
  let seen = "";
  new ResizeObserver(() => {
    const size = `${root.clientWidth}x${root.clientHeight}`;
    if (box.hidden || size === seen || !filling()) return;
    seen = size;
    paint();
  }).observe(root);

  return {
    root,
    async load(lib, skip) {
      page = null;
      marks = [];
      removed = quiet;
      failed = null;
      zoom = false;
      for (const key of Object.keys(count)) delete count[key];
      status.textContent = w.taking;
      show();
      try {
        page = await takePage(lib, skip);
      } catch (e) {
        failed = e instanceof Error ? e.message.slice(0, 120) : "failed";
        status.textContent = w.shotFailed;
      }
      show();
    },
    quiet(on) {
      if (on === quiet) return;
      quiet = on;
      removed = on;
      show();
    },
    picture: () => (page && !removed ? compose(page, marks, root) : null),
    meta: () => ({
      from: "page",
      failed,
      ms: page?.ms ?? null,
      w: page?.w ?? null,
      h: page?.h ?? null,
      ratio: page?.ratio ?? null,
      covers: page?.masks.filter((m) => m.kind === "private").length ?? 0,
      secrets: page?.masks.filter((m) => m.kind === "secret").length ?? 0,
      opened: page?.masks.filter((m) => m.shown).length ?? 0,
      marks: marks.length,
      removed,
      quiet,
      did: { ...count },
    }),
  };
}
