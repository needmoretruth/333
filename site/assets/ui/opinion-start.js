// Generated from the shared look of the NMT sites (needmoretruth.com). Do not edit this copy.
const WORDS = {"en":{"told":{"title":"You have an answer to your feedback","open":"Read it"}},"ko":{"told":{"title":"보낸 의견에 답이 왔어요","open":"보기"}}};
                                                                  

                                                      

                                        

let setup                      = null;
let coming                        = null;
let sheet               = null;

const button = (e       )                     => (e.target instanceof Element ? e.target.closest             ("[data-nmt-opinion]") : null);
const asOf = (b             )         => ({ ask: b.dataset.nmtOpinion === "ask", note: b.dataset.note });

function load()                 {
  coming ??= import("./opinion.js").then(
    (m) => {
      sheet = m;
      document.removeEventListener("click", press);
      if (setup) m.startOpinion(setup);
      return m;
    },
    (e         ) => {
      coming = null;
      throw e;
    },
  );
  return coming;
}

function press(e       )       {
  const b = button(e);
  if (sheet || !b) return;
  e.preventDefault();
  load().then((m) => m.openOpinion(asOf(b)), () => {});
}

function near(e       )       {
  if (!sheet && button(e)) load().catch(() => {});
}

export function startOpinion(s              )       {
  const first = setup === null;
  setup = { ...s };
  mark(unread);
  if (sheet) {
    sheet.startOpinion(setup);
    return;
  }
  if (!first) return;
  document.addEventListener("click", press);
  document.addEventListener("pointerdown", near, { passive: true });
  document.addEventListener("focusin", near);
  document.addEventListener("nmt-opinion-unread", (e) => {
    if (e instanceof CustomEvent && typeof e.detail === "number") found(e.detail);
  });
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "visible") void answers();
  });
  const go = ()       => void answers();
  if (typeof requestIdleCallback === "function") requestIdleCallback(go, { timeout: 4000 });
  else setTimeout(go, 1500);
}

export function openOpinion(as         )       {
  if (setup) load().then((m) => m.openOpinion(as), () => {});
}

const EVERY_MS = 2 * 60_000;
const SEEN = "nmt-opinion-unread";
const TOLD = "nmt-opinion-told";
let unread = 0;
let asking = false;

const langOf = ()              => ((setup?.lang || document.documentElement.lang).startsWith("ko") ? "ko" : "en");

function mayHave()          {
  return (localStorage.getItem("nmt-account-in") ?? localStorage.getItem("nmt-opinion-asked") ?? localStorage.getItem("nmt-feedback-keys")) !== null;
}

async function answers()                {
  if (!setup || asking || document.visibilityState !== "visible") return;
  asking = true;
  try {
    const [at, n] = (sessionStorage.getItem(SEEN) ?? "").split(":").map(Number);
    if (at !== undefined && n !== undefined && Date.now() - at < EVERY_MS) return found(n, false);
    if (!mayHave()) return;
    const keys          = JSON.parse(localStorage.getItem("nmt-feedback-keys") ?? "[]");
    const r = await fetch(`${setup.endpoint ?? "/_nmt/fb"}/mine`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ keys, count: true }), credentials: "same-origin" });
    const got          = r.ok ? await r.json() : null;
    if (typeof got !== "object" || got === null || !("unread" in got) || typeof got.unread !== "number") return;
    found(got.unread);
    if (document.querySelector("[data-nmt-opinion-reading]")) return;
    const last = "last" in got && typeof got.last === "string" ? got.last : "";
    if (got.unread > 0 && last && localStorage.getItem(TOLD) !== last) {
      localStorage.setItem(TOLD, last);
      tell();
    }
  } catch {
  } finally {
    asking = false;
  }
}

function found(n        , keep = true)       {
  unread = n;
  if (keep) {
    try {
      sessionStorage.setItem(SEEN, `${Date.now()}:${n}`);
    } catch {
    }
  }
  mark(n);
  if (n === 0) document.querySelector(".nmt-opinion-told")?.remove();
}

function mark(n        )       {
  for (const b of document.querySelectorAll             (".nmt-opinion-open")) {
    const was = b.dataset.unread !== undefined;
    if (n > 0 === was) continue;
    if (n > 0) {
      b.dataset.name = b.getAttribute("aria-label") ?? "";
      b.dataset.unread = String(n);
      b.setAttribute("aria-label", WORDS[langOf()].told.title);
    } else {
      delete b.dataset.unread;
      if (b.dataset.name) b.setAttribute("aria-label", b.dataset.name);
    }
  }
}

function tell()       {
  const at = [...document.querySelectorAll             ("button.nmt-opinion-open")].find((b) => b.getClientRects().length > 0);
  if (!at || document.querySelector("dialog[open]")) return;
  const w = WORDS[langOf()].told;
  const line = document.createElement("div");
  line.className = "nmt-opinion-told";
  line.setAttribute("role", "status");
  const words = document.createElement("span");
  words.textContent = w.title;
  const open = document.createElement("button");
  open.type = "button";
  open.className = "nmt-btn";
  open.dataset.size = "sm";
  open.textContent = w.open;
  line.append(words, open);
  const place = ()       => {
    const r = at.getBoundingClientRect();
    if (!at.isConnected || r.bottom < 0) return away();
    line.style.top = `${Math.round(r.bottom + 10)}px`;
    const width = document.documentElement.clientWidth;
    line.style.right = `${Math.round(Math.max(12, Math.min(width - r.right - 8, width - line.offsetWidth - 12)))}px`;
  };
  const away = ()       => {
    line.remove();
    removeEventListener("scroll", place);
    removeEventListener("resize", place);
  };
  open.addEventListener("click", () => {
    away();
    openOpinion();
  });
  document.body.append(line);
  place();
  addEventListener("scroll", place, { passive: true });
  addEventListener("resize", place);
  setTimeout(away, 12_000);
}

function wordsOf(b             )                         {
  try {
    return b.dataset.words ? (JSON.parse(b.dataset.words)              ) : undefined;
  } catch {
    return undefined;
  }
}

if (typeof document !== "undefined") {
  const boot = () => {
    const b = document.querySelector             ("[data-nmt-opinion][data-product]");
    if (b?.dataset.product && setup === null) startOpinion({ product: b.dataset.product, version: b.dataset.version, lang: b.dataset.lang, lib: b.dataset.lib, hashwx: b.dataset.hashwx, words: wordsOf(b) });
  };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", boot, { once: true });
  else boot();
}
