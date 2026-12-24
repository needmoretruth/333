// Generated from the shared look of the NMT sites (needmoretruth.com). Do not edit this copy.
const still = ()          => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

function settle(el         )                                       {
  const cs = getComputedStyle(el);
  const easing = cs.getPropertyValue("--settle").trim() || "cubic-bezier(0.16, 1, 0.3, 1)";
  const duration = Number.parseFloat(cs.getPropertyValue("--settle-dur")) || 470;
  return { easing, duration };
}

                                                          

export function attachGlide(container             , plateClass = "")             {
  const plate = document.createElement("span");
  plate.className = `ui-glide ${plateClass}`.trim();
  plate.setAttribute("aria-hidden", "true");
  container.prepend(plate);
  let current             = null;
  let anim                   = null;

  const boxOf = (item         )      => {
    const c = container.getBoundingClientRect();
    const r = item.getBoundingClientRect();
    return { x: r.left - c.left, y: r.top - c.top, w: r.width, h: r.height };
  };

  const moveTo = (item         ) => {
    const next = boxOf(item);
    const from = current;
    plate.style.width = `${next.w}px`;
    plate.style.height = `${next.h}px`;
    plate.style.transform = `translate(${next.x}px, ${next.y}px)`;
    const wasOn = plate.hasAttribute("data-on");
    plate.setAttribute("data-on", "");
    current = next;
    anim?.cancel();
    if (!from || !wasOn || still() || typeof plate.animate !== "function") return;
    const { easing, duration } = settle(container);
    anim = plate.animate(
      [
        { transform: `translate(${from.x}px, ${from.y}px) scale(${from.w / next.w}, ${from.h / next.h})` },
        { transform: `translate(${next.x}px, ${next.y}px)` },
      ],
      { duration: duration * 0.75, easing },
    );
  };

  const itemOf = (target                    )                 =>
    target instanceof Element ? target.closest("[data-glide-item]") : null;

  const onOver = (e       ) => {
    const item = itemOf(e.target);
    if (item && container.contains(item)) moveTo(item);
  };
  const onLeave = () => plate.removeAttribute("data-on");
  const onFocusOut = (e            ) => {
    if (!(e.relatedTarget instanceof Node) || !container.contains(e.relatedTarget)) onLeave();
  };
  const fine = window.matchMedia("(hover: hover)").matches;
  if (fine) {
    container.addEventListener("pointerover", onOver);
    container.addEventListener("pointerleave", onLeave);
  }
  container.addEventListener("focusin", onOver);
  container.addEventListener("focusout", onFocusOut);
  return () => {
    container.removeEventListener("pointerover", onOver);
    container.removeEventListener("pointerleave", onLeave);
    container.removeEventListener("focusin", onOver);
    container.removeEventListener("focusout", onFocusOut);
    anim?.cancel();
    plate.remove();
  };
}

export function attachTilt(container             )             {
  if (still() || !window.matchMedia("(hover: hover)").matches) return () => {};
                                                                                                                                             
  const states = new Map                ();
  let frame = 0;
  const tick = () => {
    frame = 0;
    let moving = false;
    for (const [row, s] of states) {
      s.vx = (s.vx + (s.tx - s.x) * 0.09) * 0.72;
      s.vy = (s.vy + (s.ty - s.y) * 0.09) * 0.72;
      s.vl = (s.vl + (s.tl - s.l) * 0.09) * 0.72;
      s.x += s.vx;
      s.y += s.vy;
      s.l += s.vl;
      const rest = Math.abs(s.tx - s.x) + Math.abs(s.ty - s.y) + Math.abs(s.tl - s.l) + Math.abs(s.vx) + Math.abs(s.vy) < 0.002;
      if (rest) {
        s.x = s.tx;
        s.y = s.ty;
        s.l = s.tl;
      } else moving = true;
      s.pic.style.setProperty("--tx", s.x.toFixed(4));
      s.pic.style.setProperty("--ty", s.y.toFixed(4));
      s.pic.style.setProperty("--lit", Math.max(0, s.l).toFixed(4));
      if (rest && s.tl === 0) states.delete(row);
    }
    if (moving) frame = requestAnimationFrame(tick);
  };
  const kick = () => {
    if (frame === 0) frame = requestAnimationFrame(tick);
  };
  const stateOf = (row         )               => {
    const known = states.get(row);
    if (known) return known;
    const pic = row.querySelector             (".ui-tilt");
    if (!pic) return null;
    const s        = { pic, x: 0, y: 0, l: 0, vx: 0, vy: 0, vl: 0, tx: 0, ty: 0, tl: 0 };
    states.set(row, s);
    return s;
  };
  const onMove = (e              ) => {
    const row = e.target instanceof Element ? e.target.closest("[data-tilt]") : null;
    for (const [other, s] of states) if (other !== row) s.tl = s.tx = s.ty = 0;
    if (row && container.contains(row)) {
      const s = stateOf(row);
      if (s) {
        const r = row.getBoundingClientRect();
        s.tx = Math.max(-1, Math.min(1, ((e.clientX - r.left) / r.width) * 2 - 1));
        s.ty = Math.max(-1, Math.min(1, ((e.clientY - r.top) / r.height) * 2 - 1));
        s.tl = 1;
      }
    }
    kick();
  };
  const onLeave = () => {
    for (const s of states.values()) s.tl = s.tx = s.ty = 0;
    kick();
  };
  container.addEventListener("pointermove", onMove);
  container.addEventListener("pointerleave", onLeave);
  return () => {
    container.removeEventListener("pointermove", onMove);
    container.removeEventListener("pointerleave", onLeave);
    cancelAnimationFrame(frame);
    for (const s of states.values()) {
      s.pic.style.removeProperty("--tx");
      s.pic.style.removeProperty("--ty");
      s.pic.style.removeProperty("--lit");
    }
  };
}

export function enterMain(main             )       {
  if (still()) return;
  main.classList.remove("ui-enter");
  void main.offsetWidth;
  main.classList.add("ui-enter");
  main.addEventListener("animationend", () => main.classList.remove("ui-enter"), { once: true });
}

export function themeSpread(from         , apply            )                {
  const root = document.documentElement;
  if (still() || typeof document.startViewTransition !== "function") {
    apply();
    return Promise.resolve();
  }
  const r = from.getBoundingClientRect();
  const x = r.left + r.width / 2;
  const y = r.top + r.height / 2;
  const far = Math.hypot(Math.max(x, window.innerWidth - x), Math.max(y, window.innerHeight - y));
  root.style.setProperty("--vt-x", `${x}px`);
  root.style.setProperty("--vt-y", `${y}px`);
  root.style.setProperty("--vt-r", `${Math.ceil(far)}px`);
  root.setAttribute("data-vt", "theme");
  const vt = document.startViewTransition(apply);
  return vt.finished.finally(() => root.removeAttribute("data-vt"));
}

                           
                  
               
 

const NAME_MAX = 20;

const VERB = /^(?:view|open|go to|see|read)\s+|\s*(?:보기|가기|열기|바로가기|더보기)$|\s*[→›>]$/i;

export function placeName(said                                        )                {
  for (const s of said) {
    const name = s?.replace(/\s+/g, " ").trim().replace(VERB, "").trim();
    if (name) return name.length <= NAME_MAX ? name : null;
  }
  return null;
}

const linkName = (a                   )                =>
  placeName([a.dataset.nmtWait, a.getAttribute("aria-label"), a.querySelector("h1, h2, h3, h4, strong")?.textContent, a.textContent]);

export function navWait(words          )             {
  let from = "";
  let card                     = null;
  let poll = 0;
  let cap = 0;
  let say = 0;
  const end = ()       => {
    from = "";
    clearInterval(poll);
    clearTimeout(cap);
    clearTimeout(say);
    card?.remove();
    card = null;
  };
  const opens = (e            )                           => {
    if (e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return null;
    const a = e.target instanceof Element ? e.target.closest("a[href]") : null;
    if (!(a instanceof HTMLAnchorElement) || a.hasAttribute("download") || a.hasAttribute("data-nmt-no-wait") || a.hasAttribute("data-nmt-opinion")) return null;
    if (a.target && a.target !== "_self") return null;
    const to = new URL(a.href, location.href);
    if (to.protocol !== "https:" && to.protocol !== "http:") return null;
    const here = new URL(location.href);
    if (to.origin === here.origin && to.pathname === here.pathname && to.search === here.search) return null;
    return a;
  };
  const press = (e            )       => {
    const a = opens(e);
    if (!a) return;
    const name = linkName(a);
    const label = name ? words.opening.replace("{name}", name) : words.page;
    end();
    from = location.href;
    card = document.createElement("div");
    card.className = "nmt-wait nmt-wait-nav";
    card.setAttribute("role", "status");
    card.dataset.run = "";
    const said = document.createElement("span");
    say = window.setTimeout(() => (said.textContent = label), 1000);
    const bar = document.createElement("span");
    bar.className = "nmt-wait-bar";
    bar.append(document.createElement("i"));
    card.append(said, bar);
    document.body.append(card);
    poll = window.setInterval(() => location.href !== from && end(), 100);
    cap = window.setTimeout(end, 10000);
  };
  document.addEventListener("click", press);
  window.addEventListener("popstate", end);
  window.addEventListener("pageshow", end);
  return () => {
    end();
    document.removeEventListener("click", press);
    window.removeEventListener("popstate", end);
    window.removeEventListener("pageshow", end);
  };
}
