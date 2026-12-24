// Generated from the shared look of the NMT sites (needmoretruth.com). Do not edit this copy.
const WORDS = {"en":{"action":{"retry":"Try again","reload":"Reload","back":"Back","home":"Home","close":"Close","cancel":"Cancel","save":"Save","delete":"Delete","copy":"Copy","copied":"Copied","copyFailed":"That did not copy. Press and hold the text to copy it.","show":"Show","hide":"Hide","share":"Share","search":"Search","clear":"Clear","more":"More","menu":"Menu","next":"Next","previous":"Previous","showPassword":"Show password","hidePassword":"Hide password","signIn":"Sign in","signOut":"Sign out","openInNew":"Opens in a new tab","details":"Details","resize":"Drag to change the width, double-click to reset"},"state":{"loading":"Loading","opening":"Opening {name}","openingPage":"Opening the page","saving":"Saving","saved":"Saved","emptyTitle":"Nothing here yet","noResultsTitle":"No results","noResultsBody":"Try fewer words or a different spelling.","notFoundTitle":"This page isn't here","notFoundBody":"The address may be wrong, or the page has moved.","errorTitle":"The server ran into a problem","errorBody":"Try again in a moment. If it keeps happening, reload the page.","offlineTitle":"You're offline","offlineBody":"Check your connection. This page tries again when you're back.","timeoutTitle":"This is taking too long","timeoutBody":"The server didn't answer in time. Try again.","signInTitle":"Sign in to see this","signInBody":"This page belongs to an NMT Account.","forbiddenTitle":"You can't open this","forbiddenBody":"This account doesn't have access to this page."},"trust":{"howChecked":"How to check this","encrypted":"Encrypted","encryptedEnd":"End-to-end encrypted","keys":"Keys only you hold","pq":"Quantum-resistant","bruteForce":"Brute-force protection","openSource":"Open source","securityPolicy":"Security policy","onion":"Tor address","source":"Source","proof":"Proof"},"share":{"send":"Send in Messenger","copyLink":"Copy link","otherApps":"Other apps","person":"NMT card","post":"Community post","wiki":"Wiki article","file":"Shared file","play":"Play together","gone":"No longer available","message":"Message","sendTo":"Send to","sent":"Sent"}},"ko":{"action":{"retry":"다시 시도","reload":"새로고침","back":"뒤로","home":"처음으로","close":"닫기","cancel":"취소","save":"저장","delete":"삭제","copy":"복사","copied":"복사했어요","copyFailed":"복사가 안 됐어요. 글자를 길게 눌러 복사해 주세요.","show":"보기","hide":"가리기","share":"공유","search":"검색","clear":"지우기","more":"더보기","menu":"메뉴","next":"다음","previous":"이전","showPassword":"비밀번호 보기","hidePassword":"비밀번호 숨기기","signIn":"로그인","signOut":"로그아웃","openInNew":"새 탭에서 열려요","details":"자세히","resize":"끌어서 너비를 바꿔요. 두 번 누르면 처음 너비로 돌아가요"},"state":{"loading":"불러오는 중","opening":"{name} 여는 중","openingPage":"페이지 여는 중","saving":"저장하는 중","saved":"저장했어요","emptyTitle":"아직 아무것도 없어요","noResultsTitle":"결과가 없어요","noResultsBody":"검색어를 줄이거나 다른 말로 찾아 보세요.","notFoundTitle":"없는 페이지예요","notFoundBody":"주소가 틀렸거나 페이지가 옮겨졌어요.","errorTitle":"서버에 문제가 생겼어요","errorBody":"잠시 뒤에 다시 시도해 주세요. 계속 그러면 새로고침해 주세요.","offlineTitle":"인터넷에 연결되어 있지 않아요","offlineBody":"연결을 확인해 주세요. 연결되면 이 페이지가 다시 시도해요.","timeoutTitle":"응답이 너무 늦어요","timeoutBody":"서버가 제때 답하지 않았어요. 다시 시도해 주세요.","signInTitle":"로그인하면 볼 수 있어요","signInBody":"NMT 계정으로 여는 페이지예요.","forbiddenTitle":"열 수 없는 페이지예요","forbiddenBody":"이 계정에는 이 페이지를 볼 권한이 없어요."},"trust":{"howChecked":"확인하는 법","encrypted":"암호화","encryptedEnd":"종단간 암호화","keys":"나만 가진 키","pq":"양자 내성 암호","bruteForce":"무차별 대입 방어","openSource":"오픈 소스","securityPolicy":"보안 정책","onion":"토르 주소","source":"소스","proof":"근거"},"share":{"send":"메신저로 보내기","copyLink":"링크 복사","otherApps":"다른 앱","person":"NMT 카드","post":"커뮤니티 글","wiki":"위키 문서","file":"공유 파일","play":"같이 하기","gone":"볼 수 없어요","message":"메시지","sendTo":"보낼 대화","sent":"보냈어요"}}};
import { aheadLinks } from "./ahead.js";
import { panels } from "./panel.js";

                        
const lang = ()       => (document.documentElement.lang.startsWith("ko") ? "ko" : "en");
const word = (group                              , key        )         => {
  const table                                         = WORDS[lang()];
  return table[group]?.[key] ?? key;
};

                               
                                                   
                                              
              
 

export function toast(text        , opts               = {})       {
  let region = document.querySelector             (".nmt-toasts");
  if (!region) {
    region = document.createElement("div");
    region.className = "nmt-toasts";
    region.setAttribute("role", "status");
    region.setAttribute("aria-live", "polite");
    document.body.append(region);
  }
  const el = document.createElement("div");
  el.className = "nmt-toast";
  if (opts.tone) el.dataset.tone = opts.tone;
  const label = document.createElement("span");
  label.textContent = text;
  el.append(label);
  if (opts.action) {
    const b = document.createElement("button");
    b.type = "button";
    b.textContent = opts.action.label;
    const run = opts.action.run;
    b.addEventListener("click", () => {
      run();
      leave();
    });
    el.append(b);
  }
  region.append(el);
  const leave = () => {
    el.dataset.leaving = "";
    window.setTimeout(() => el.remove(), 300);
  };
  window.setTimeout(leave, opts.ms ?? 3200);
}

export async function copyText(text        )                   {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    const field = document.createElement("textarea");
    field.value = text;
    field.setAttribute("readonly", "");
    field.style.cssText = "position:fixed;inset:0 auto auto 0;opacity:0";
    const host = document.querySelector("dialog:modal") ?? document.body;
    const back = document.activeElement;
    host.append(field);
    field.select();
    let ok = false;
    try {
      ok = document.execCommand("copy");
    } catch {
      ok = false;
    }
    field.remove();
    if (back instanceof HTMLElement) back.focus({ preventScroll: true });
    return ok;
  }
}

                                                                
function used(box                    , act          )       {
  if (box) document.dispatchEvent(new CustomEvent("nmt:value", { detail: { name: box.dataset.name ?? "", act, secret: box.hasAttribute("data-secret") } }));
}

function textOf(el                            )         {
  if (!el) return "";
  const items = el.matches("ol, ul") ? [...el.children].map((li) => li.textContent?.trim() ?? "") : null;
  return items ? items.join(" ") : (el.textContent ?? "").trim();
}

let heard                     = null;
function hear(text        )       {
  if (!heard) {
    heard = document.createElement("span");
    heard.className = "nmt-value-said";
    heard.setAttribute("role", "status");
    document.body.append(heard);
  }
  heard.textContent = "";
  window.setTimeout(() => { if (heard) heard.textContent = text; }, 50);
}

function showValue(box             , open         )       {
  box.toggleAttribute("data-shown", open);
}

async function copy(trigger             )                {
  const spec = trigger.dataset.nmtCopy ?? "";
  const box = trigger.closest             (".nmt-value");
  const text = spec.startsWith("#") ? textOf(document.querySelector(spec)) : spec || textOf(box?.querySelector(".nmt-value-text"));
  if (await copyText(text.trim())) {
    trigger.dataset.done = "";
    window.setTimeout(() => delete trigger.dataset.done, 1600);
    if (trigger.querySelector(".nmt-value-face")) hear(word("action", "copied"));
    else toast(word("action", "copied"), { tone: "success", ms: 1800 });
    used(box, "copy");
    return;
  }
  if (box) showValue(box, true);
  toast(word("action", "copyFailed"), { tone: "danger" });
  used(box, "copy-failed");
}

async function share(trigger             )                {
  const url = trigger.dataset.nmtShare || location.href;
  const title = trigger.dataset.title ?? document.title;
  if (typeof navigator.share === "function") {
    try {
      await navigator.share({ title, url });
    } catch {
    }
    return;
  }
  trigger.dataset.nmtCopy = url;
  await copy(trigger);
}

function onConnection()       {
  const off = !navigator.onLine;
  document.documentElement.toggleAttribute("data-offline", off);
  if (off) toast(word("state", "offlineTitle"), { tone: "warning", ms: 6000 });
}

function onValue(e            )       {
  const t = e.target instanceof Element ? e.target : null;
  const copyBtn = t?.closest             ("[data-nmt-copy]");
  if (copyBtn) void copy(copyBtn);
  const box = t?.closest("[data-nmt-show]")?.closest             (".nmt-value");
  if (!box) return;
  showValue(box, !box.hasAttribute("data-shown"));
  used(box, box.hasAttribute("data-shown") ? "show" : "hide");
}

let valuesWired = false;
export function values()       {
  if (valuesWired) return;
  valuesWired = true;
  document.addEventListener("click", onValue);
}

function placeMenu(button             , menu             )       {
  const r = button.getBoundingClientRect();
  const w = menu.offsetWidth;
  const left = Math.max(16, Math.min(r.right - w, window.innerWidth - w - 16));
  menu.style.left = `${left}px`;
  menu.style.top = `${r.bottom + 6}px`;
}

function menuItems(menu             )                {
  return [...menu.querySelectorAll             (".nmt-menu-item:not([disabled])")];
}

function onClick(e            )       {
  const t = e.target instanceof Element ? e.target : null;
  if (!t) return;
  const copyBtn = t.closest             ("[data-nmt-copy]");
  const shareBtn = t.closest             ("[data-nmt-share]");
  if (shareBtn && !copyBtn) void share(shareBtn);
  const opener = t.closest             ("[data-nmt-open]");
  if (opener) document.getElementById(opener.dataset.nmtOpen ?? "")?.closest("dialog")?.showModal();
  const closer = t.closest             ("[data-nmt-close]");
  if (closer) closer.closest("dialog")?.close(closer.dataset.nmtClose || "");
  if (t instanceof HTMLDialogElement && t.classList.contains("nmt-dialog")) {
    const r = t.getBoundingClientRect();
    if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) t.close();
  }
  const menuBtn = t.closest             ("[data-nmt-menu]");
  if (menuBtn) {
    const menu = document.getElementById(menuBtn.dataset.nmtMenu ?? "");
    if (menu && "showPopover" in menu) {
      menu.togglePopover();
      if (menu.matches(":popover-open")) {
        placeMenu(menuBtn, menu);
        menuItems(menu)[0]?.focus();
      }
    }
  }
  const reveal = t.closest             ("[data-nmt-reveal]");
  const input = reveal?.closest(".nmt-input-wrap")?.querySelector                  ("input");
  if (reveal && input) {
    const show = input.type === "password";
    input.type = show ? "text" : "password";
    reveal.setAttribute("aria-pressed", String(show));
    reveal.setAttribute("aria-label", word("action", show ? "hidePassword" : "showPassword"));
  }
  const clear = t.closest             ("[data-nmt-clear]");
  const field = clear?.closest(".nmt-input-wrap")?.querySelector                  ("input, textarea");
  if (clear && field) {
    field.value = "";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    field.focus();
  }
  const seg = t.closest             (".nmt-seg > button");
  if (seg) for (const b of seg.parentElement?.children ?? []) b.setAttribute("aria-pressed", String(b === seg));
  const tab = t.closest             ("[data-nmt-tabs] > [role=tab]");
  if (tab) selectTab(tab);
}

function selectTab(tab             )       {
  const list = tab.parentElement;
  if (!list) return;
  for (const t of list.querySelectorAll             ("[role=tab]")) {
    const on = t === tab;
    t.setAttribute("aria-selected", String(on));
    t.tabIndex = on ? 0 : -1;
    const panel = document.getElementById(t.getAttribute("aria-controls") ?? "");
    if (panel) panel.hidden = !on;
  }
  tab.focus();
}

function onKey(e               )       {
  const t = e.target instanceof HTMLElement ? e.target : null;
  if (!t) return;
  const step = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 0;
  if (!step) return;
  const menu = t.closest             (".nmt-menu");
  if (menu && (e.key === "ArrowDown" || e.key === "ArrowUp")) {
    const items = menuItems(menu);
    items[(items.indexOf(t) + step + items.length) % items.length]?.focus();
    e.preventDefault();
    return;
  }
  if (t.matches("[data-nmt-tabs] > [role=tab]") && (e.key === "ArrowRight" || e.key === "ArrowLeft")) {
    const tabs = [...(t.parentElement?.querySelectorAll             ("[role=tab]") ?? [])];
    const next = tabs[(tabs.indexOf(t) + step + tabs.length) % tabs.length];
    if (next) selectTab(next);
    e.preventDefault();
  }
}

const SAID_MS = 2600;

function swapLive(next          , saved        )           {
  const ids           = [];
  for (const el of next.querySelectorAll             ("[data-nmt-live][id]")) {
    const here = document.getElementById(el.id);
    if (!here) continue;
    if (el.id !== saved && here.matches(".nmt-set") && here.querySelector("details[open]")) continue;
    here.replaceWith(document.importNode(el, true));
    ids.push(el.id);
  }
  return ids;
}

function letSaidGo()       {
  for (const s of document.querySelectorAll             (".nmt-set-said:not([data-leaving])")) {
    window.setTimeout(() => {
      s.dataset.leaving = "";
      window.setTimeout(() => s.remove(), 300);
    }, SAID_MS);
  }
}

async function saveSetting(form                 , submitter                    )                {
  const row = form.closest             (".nmt-set");
  const body = new URLSearchParams();
  for (const [k, v] of new FormData(form, submitter)) if (typeof v === "string") body.append(k, v);
  const before = submitter?.getAttribute("aria-checked") ?? null;
  if (submitter?.matches(".nmt-switch")) submitter.setAttribute("aria-checked", String(before !== "true"));
  form.setAttribute("aria-busy", "true");
  try {
    const r = await fetch(form.action, { method: "POST", body, credentials: "same-origin", headers: { "x-nmt-set": "1" } });
    const html = r.ok ? await r.text() : "";
    const next = new DOMParser().parseFromString(html, "text/html");
    if (!next.querySelector("[data-nmt-live]")) {
      location.assign(r.url || form.action);
      return;
    }
    const ids = swapLive(next, row?.id ?? "");
    const again = row?.id ? document.getElementById(row.id) : null;
    const focus = again?.querySelector             ("[aria-invalid=true]") ?? again?.querySelector             (submitter?.matches(".nmt-switch, .nmt-seg > button") ? `[name="${submitter.getAttribute("name")}"][aria-checked], .nmt-seg > [aria-pressed=true]` : "summary");
    focus?.focus({ preventScroll: true });
    letSaidGo();
    document.dispatchEvent(new CustomEvent("nmt:set", { detail: { ids, row: row?.id ?? "", doc: next } }));
  } catch {
    if (before !== null) submitter?.setAttribute("aria-checked", before);
    toast(word("state", "errorTitle"), { tone: "danger" });
  } finally {
    form.removeAttribute("aria-busy");
  }
}

function onSettingSubmit(e             )       {
  const form = e.target instanceof HTMLFormElement && e.target.matches("[data-nmt-set]") ? e.target : null;
  if (!form || e.defaultPrevented) return;
  e.preventDefault();
  if (form.getAttribute("aria-busy") === "true") return;
  void saveSetting(form, e.submitter instanceof HTMLElement ? e.submitter : null);
}

function onSettingToggle(e       )       {
  const d = e.target instanceof HTMLDetailsElement ? e.target : null;
  if (!d || d.open || !d.parentElement?.matches(".nmt-set")) return;
  for (const f of d.querySelectorAll                 ("form[data-nmt-set]")) {
    f.reset();
    for (const i of f.querySelectorAll("input, textarea")) {
      i.dispatchEvent(new Event("input", { bubbles: true }));
      i.dispatchEvent(new Event("change", { bubbles: true }));
    }
  }
}

function onSettingKey(e               )       {
  if (e.key !== "Escape" || !(e.target instanceof Element)) return;
  const d = e.target.closest                    (".nmt-set > details[open]");
  if (!d) return;
  d.open = false;
  d.querySelector             ("summary")?.focus();
}

let settingsWired = false;
export function settings()       {
  if (settingsWired) return;
  settingsWired = true;
  document.addEventListener("submit", onSettingSubmit);
  document.addEventListener("toggle", onSettingToggle, true);
  document.addEventListener("keydown", onSettingKey);
  letSaidGo();
}

function showCurrentPage()       {
  const here = document.querySelector             (".nmt-nav [aria-current=\"page\"]");
  const nav = here?.parentElement;
  if (!here || !nav || nav.scrollWidth <= nav.clientWidth) return;
  const left = nav.getBoundingClientRect().left - nav.scrollLeft;
  const at = (el         )         => el.getBoundingClientRect().left - left;
  const want = at(here) - (nav.clientWidth - here.offsetWidth) / 2;
  const end = at(here) + here.offsetWidth;
  const max = nav.scrollWidth - nav.clientWidth;
  const fits = [...nav.children].map(at).filter((x) => x <= max && end - x <= nav.clientWidth);
  nav.scrollLeft = fits.find((x) => x >= want) ?? fits.at(-1) ?? want;
  const mark = ()       => nav.toggleAttribute("data-scrolled", nav.scrollLeft > 1);
  mark();
  nav.addEventListener("scroll", mark, { passive: true });
}

let wired = false;
export function behave()       {
  if (wired) return;
  wired = true;
  values();
  settings();
  panels();
  document.addEventListener("click", onClick);
  document.addEventListener("keydown", onKey);
  window.addEventListener("offline", onConnection);
  window.addEventListener("online", onConnection);
  aheadLinks(document);
  showCurrentPage();
  if (typeof navigator.share === "function" && window.matchMedia("(pointer: coarse)").matches) {
    for (const b of document.querySelectorAll             ("[data-nmt-share][data-sheet-only]")) b.hidden = false;
  }
}
