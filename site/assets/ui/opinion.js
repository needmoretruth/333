// Generated from the shared look of the NMT sites (needmoretruth.com). Do not edit this copy.
const WORDS = {"en":{"action":{"retry":"Try again","reload":"Reload","back":"Back","home":"Home","close":"Close","cancel":"Cancel","save":"Save","delete":"Delete","copy":"Copy","copied":"Copied","copyFailed":"That did not copy. Press and hold the text to copy it.","show":"Show","hide":"Hide","share":"Share","search":"Search","clear":"Clear","more":"More","menu":"Menu","next":"Next","previous":"Previous","showPassword":"Show password","hidePassword":"Hide password","signIn":"Sign in","signOut":"Sign out","openInNew":"Opens in a new tab","details":"Details","resize":"Drag to change the width, double-click to reset"},"opinion":{"open":"Feedback","title":"Send feedback","label":"Your feedback","placeholder":"What worked, what didn't, what you'd like","attached":"A picture of this screen, the page address and device details go with it, and your account if you're signed in.","attachedPlay":"A picture of this screen, the page address, device details and where you are in the game go with it, and your account if you're signed in.","shotAlt":"Picture of the screen that goes with it","marks":"Mark up","circle":"Circle","arrow":"Arrow","paint":"Paint","text":"Text","textPlaceholder":"Type here","undo":"Undo","zoomIn":"Zoom in","zoomOut":"Zoom out","remove":"Remove picture","restore":"Add the picture back","taking":"Taking the screen","covered":"Covered parts show when you tap them.","shotFailed":"Couldn't take the screen. Your words still go.","send":"Send","sending":"Sending","done":"Received","number":"Number {n}","doneBody":"The team reads them and picks what to fix.","follow":"Follow it","empty":"Write something first.","tooLong":"Up to 2,000 characters.","failed":"Couldn't send. Try again in a moment.","offline":"You're offline. Check your connection."}},"ko":{"action":{"retry":"다시 시도","reload":"새로고침","back":"뒤로","home":"처음으로","close":"닫기","cancel":"취소","save":"저장","delete":"삭제","copy":"복사","copied":"복사했어요","copyFailed":"복사가 안 됐어요. 글자를 길게 눌러 복사해 주세요.","show":"보기","hide":"가리기","share":"공유","search":"검색","clear":"지우기","more":"더보기","menu":"메뉴","next":"다음","previous":"이전","showPassword":"비밀번호 보기","hidePassword":"비밀번호 숨기기","signIn":"로그인","signOut":"로그아웃","openInNew":"새 탭에서 열려요","details":"자세히","resize":"끌어서 너비를 바꿔요. 두 번 누르면 처음 너비로 돌아가요"},"opinion":{"open":"의견","title":"의견 보내기","label":"의견","placeholder":"좋았던 점, 불편한 점, 바라는 점","attached":"이 화면 사진과 주소, 기기 정보가 함께 가요. 로그인했다면 계정도 함께 가요.","attachedPlay":"이 화면 사진과 주소, 기기 정보, 게임 상황이 함께 가요. 로그인했다면 계정도 함께 가요.","shotAlt":"함께 가는 화면 사진","marks":"표시","circle":"동그라미","arrow":"화살표","paint":"칠하기","text":"글 쓰기","textPlaceholder":"글 입력","undo":"되돌리기","zoomIn":"확대","zoomOut":"축소","remove":"사진 빼기","restore":"사진 다시 넣기","taking":"화면 담는 중","covered":"가린 칸은 누르면 보여요.","shotFailed":"화면을 담지 못했어요. 글은 그대로 가요.","send":"보내기","sending":"보내는 중","done":"받았어요","number":"접수 번호 {n}","doneBody":"운영자가 읽고 고칠 것을 골라요.","follow":"진행 보기","empty":"내용을 적어 주세요.","tooLong":"2,000자까지 보낼 수 있어요.","failed":"보내지 못했어요. 잠시 뒤에 다시 보내 주세요.","offline":"인터넷 연결을 확인해 주세요."}}};
import { el, icon, makeEditor,             } from "./opinion-edit.js";

                               
                                                                                                         
                  
                               
                                                      
                                
     
                                                                                                                 
                                                             
     
                              
                                                                                                       
                           
                                                                                                        
                            
     
                                                                                                                   
                                                                                                                     
                                               
     
                                 
     
                                                                                                                     
                                                                                                                
                                                                             
     
                                                               
 

                                             
                                                            
                 
                  
                  
                   
                 
              
               
                                
                                   
 
               
                               
                          
 
                        
                                         
                                                                                                                                    
 

const TEXT_MOST = 2000;
const PER_SEED = 65536;

let setup               = null;
let moment                                 = null;
let sheet                           = null;
let editor                = null;
let work                        = null;
let openedAt = 0;
let firstKeyAt = 0;
let edits = 0;
let pastes = 0;

const pageLang = () => setup?.lang || document.documentElement.lang;
const ko = () => pageLang().startsWith("ko");
const words = ()        => ({ ...(ko() ? WORDS.ko : WORDS.en).opinion, ...setup?.words });

function wordsOf(b             )                         {
  try {
    return b.dataset.words ? (JSON.parse(b.dataset.words)              ) : undefined;
  } catch {
    return undefined;
  }
}

export function startOpinion(s              )       {
  const first = setup === null;
  const was = setup?.lang;
  setup = { product: s.product, version: s.version ?? "", endpoint: s.endpoint ?? "/_nmt/fb", hashwx: s.hashwx ?? "/_nmt/fb/hashwx/", lib: s.lib ?? "/_nmt/fb/lib/", lang: s.lang ?? "", words: s.words, context: s.context };
  if (!first && was !== setup.lang && sheet && !sheet.open) {
    sheet.remove();
    sheet = null;
    editor = null;
  }
  if (!first) return;
  document.addEventListener("click", (e) => {
    const t = e.target instanceof Element ? e.target.closest("[data-nmt-opinion]") : null;
    if (!t) return;
    e.preventDefault();
    openOpinion();
  });
}

export function openOpinion()       {
  if (!setup) return;
  const d = sheet ?? build();
  reset(d);
  openedAt = performance.now();
  const s = setup;
  try {
    moment = s.context?.() ?? null;
  } catch {
    moment = null;
  }
  const taking = editor?.load(s.lib, d) ?? Promise.resolve();
  fit(d);
  visualViewport?.addEventListener("resize", refit);
  visualViewport?.addEventListener("scroll", refit);
  d.showModal();
  d.querySelector("textarea")?.focus();
  work ??= taking.then(() => solve(s));
}

const TIGHT = 320;

function fit(d                   )       {
  const v = visualViewport;
  const top = v ? v.offsetTop : 0;
  const room = v ? v.height : innerHeight;
  d.style.setProperty("--nmt-opinion-top", `${Math.round(top)}px`);
  d.style.setProperty("--nmt-opinion-below", `${Math.max(0, Math.round(innerHeight - top - room))}px`);
  d.style.setProperty("--nmt-opinion-room", `${Math.round(room)}px`);
  d.toggleAttribute("data-tight", room < TIGHT);
}

const refit = () => {
  if (sheet?.open) fit(sheet);
};

function build()                    {
  const w = words();
  const d = el("dialog", { class: "nmt-dialog nmt-opinion", "aria-labelledby": "nmt-opinion-title" });
  const form = el("form", { class: "nmt-opinion-form", novalidate: "" });
  const h = el("h2", { id: "nmt-opinion-title" }, w.title);
  const closeWord = setup?.words?.close ?? WORDS[ko() ? "ko" : "en"].action.close;
  const close = el("button", { type: "button", class: "nmt-icon-btn nmt-opinion-close", "aria-label": closeWord });
  close.append(icon("x"));
  close.addEventListener("click", () => d.close());
  const text = el("textarea", { class: "nmt-input", rows: "3", maxlength: String(TEXT_MOST), placeholder: w.placeholder, "aria-label": w.label, name: "text" });
  text.addEventListener("input", (e) => {
    firstKeyAt ||= performance.now();
    if (e instanceof InputEvent && e.inputType.startsWith("delete")) edits++;
    form.querySelector(".nmt-error")?.setAttribute("hidden", "");
  });
  text.addEventListener("paste", () => pastes++);
  text.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) form.requestSubmit();
  });
  editor = makeEditor(w);
  const note = el("p", { class: "nmt-help" }, setup?.context ? w.attachedPlay : w.attached);
  const error = el("p", { class: "nmt-error", role: "alert", hidden: "" });
  const send = el("button", { type: "submit", class: "nmt-btn nmt-opinion-send" }, w.send);
  const act = el("div", { class: "nmt-dialog-act" });
  act.append(send);
  form.append(text, editor.root, note, error, act);
  form.addEventListener("submit", (e) => {
    e.preventDefault();
    void submit(d);
  });
  const done = el("div", { class: "nmt-opinion-done", role: "status", hidden: "" });
  const follow = el("a", { class: "nmt-btn", "data-variant": "ghost", target: "_blank", rel: "noopener" }, w.follow);
  const ok = el("button", { type: "button", class: "nmt-btn" }, closeWord);
  ok.addEventListener("click", () => d.close());
  const doneAct = el("div", { class: "nmt-dialog-act" });
  doneAct.append(follow, ok);
  done.append(icon("circle-check"), el("strong", {}, w.done), el("p", { class: "nmt-opinion-number" }), el("p", {}, w.doneBody), doneAct);
  const head = el("div", { class: "nmt-opinion-head" });
  head.append(h, close);
  d.append(head, form, done);
  d.addEventListener("click", (e) => {
    if (e.target !== d) return;
    const r = d.getBoundingClientRect();
    if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) d.close();
  });
  d.addEventListener("close", () => {
    visualViewport?.removeEventListener("resize", refit);
    visualViewport?.removeEventListener("scroll", refit);
  });
  document.body.append(d);
  sheet = d;
  return d;
}

function reset(d                   )       {
  const form = d.querySelector("form");
  const done = d.querySelector             (".nmt-opinion-done");
  if (!form || !done) return;
  if (!done.hidden) form.reset();
  form.hidden = false;
  done.hidden = true;
  d.querySelector(".nmt-opinion-head")?.removeAttribute("hidden");
  firstKeyAt = 0;
  edits = 0;
  pastes = 0;
}

function fail(d                   , message        )       {
  const e = d.querySelector             (".nmt-error");
  if (!e) return;
  e.textContent = message;
  e.hidden = false;
}

                                                                                                

async function solve(s                                      )                 {
  const t0 = performance.now();
  let step = "work";
  try {
    const r = await fetch(`${s.endpoint}/work`, { cache: "no-store", credentials: "same-origin" });
    const { challenge } = (await r.json())                          ;
    if (typeof challenge !== "string" || !challenge.startsWith("v3.")) throw new Error("no challenge");
    const [, , perText, kText] = challenge.split(".");
    const per = Number(perText);
    const k = Number(kText);
    step = "load";
    const mod = (await import(/* webpackIgnore: true */ /* turbopackIgnore: true */ `${s.hashwx}hashwx.js`))                ;
    const wasm = new Uint8Array(await (await fetch(`${s.hashwx}hashwx.wasm`)).arrayBuffer());
    const lib = await mod.load(wasm);
    step = "solve";
    const seeds = new Map                    ();
    const seedOf = (i        , g        ) => seeds.get(`${i}:${g}`) ?? new Uint8Array(32);
    const enc = new TextEncoder();
    const answer           = [];
    for (let i = 0; i < k; i++) {
      let n = 0;
      for (;;) {
        const g = Math.floor(n / PER_SEED);
        const key = `${i}:${g}`;
        if (!seeds.has(key)) seeds.set(key, new Uint8Array(await crypto.subtle.digest("SHA-256", enc.encode(`${challenge}:${key}`))));
        const end = Math.min(n + 2048, (g + 1) * PER_SEED);
        const found = mod.search(lib, seedOf, i, per, n, end - n);
        if (found >= 0) {
          answer.push(found);
          break;
        }
        n = end;
        await new Promise((r) => setTimeout(r, 0));
      }
    }
    return { challenge, answer: answer.join(" "), ms: Math.round(performance.now() - t0) };
  } catch (e) {
    return { failed: `${step}: ${e instanceof Error ? e.message : "unknown"}`.slice(0, 200), ms: Math.round(performance.now() - t0) };
  }
}

function device()                          {
                                                                                                       
                                                                                              
  const nav = navigator                                                                                    ;
  const root = document.documentElement;
  return {
    ua: navigator.userAgent,
    platform: nav.userAgentData?.platform ?? null,
    mobile: nav.userAgentData?.mobile ?? null,
    brands: nav.userAgentData?.brands?.map((b) => `${b.brand} ${b.version}`) ?? null,
    languages: [...navigator.languages],
    tz: Intl.DateTimeFormat().resolvedOptions().timeZone,
    tzOffset: new Date().getTimezoneOffset(),
    screen: [screen.width, screen.height],
    window: [innerWidth, innerHeight],
    dpr: devicePixelRatio,
    coarse: matchMedia("(pointer: coarse)").matches,
    dark: matchMedia("(prefers-color-scheme: dark)").matches,
    theme: root.dataset.theme ?? (root.classList.contains("dark") ? "dark" : null),
    reducedMotion: matchMedia("(prefers-reduced-motion: reduce)").matches,
    online: navigator.onLine,
    connection: nav.connection ? { type: nav.connection.effectiveType, down: nav.connection.downlink, rtt: nav.connection.rtt, save: nav.connection.saveData } : null,
    memory: nav.deviceMemory ?? null,
    cores: navigator.hardwareConcurrency ?? null,
  };
}

async function submit(d                   )                {
  if (!setup) return;
  const w = words();
  const area = d.querySelector("textarea");
  const send = d.querySelector                   (".nmt-opinion-send");
  const text = area?.value.trim() ?? "";
  if (!area || !send || send.getAttribute("aria-busy") === "true") return;
  if (!text) {
    fail(d, w.empty);
    area.focus();
    return;
  }
  if (text.length > TEXT_MOST) return fail(d, w.tooLong);
  if (!navigator.onLine) return fail(d, w.offline);
  send.setAttribute("aria-busy", "true");
  send.textContent = w.sending;
  const now = performance.now();
  const proof = await (work ?? solve(setup));
  work = null;
  const solved = "answer" in proof ? proof : null;
  const pic = editor?.picture() ?? null;
  const body = {
    text,
    product: setup.product,
    version: setup.version || null,
    page: { url: location.origin + location.pathname + location.search, hash: location.hash !== "", title: document.title, referrer: document.referrer || null, lang: pageLang() || null },
    device: device(),
    timing: { pageMs: Math.round(now), writeMs: Math.round(now - openedAt), firstKeyMs: firstKeyAt ? Math.round(firstKeyAt - openedAt) : null, edits, pastes, workMs: proof.ms, workFailed: "failed" in proof ? proof.failed : null },
    shot: pic ? { data: pic.data, w: pic.w, h: pic.h, from: "page", bytes: pic.bytes } : null,
    shotMeta: editor?.meta() ?? null,
    context: moment,
    work: solved ? { challenge: solved.challenge, answer: solved.answer } : null,
  };
  try {
    const r = await fetch(setup.endpoint, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body), credentials: "same-origin" });
    if (!r.ok) throw new Error(String(r.status));
    const got          = await r.json().catch(() => null);
    const number = typeof got === "object" && got !== null && "number" in got && typeof got.number === "number" ? got.number : null;
    const link = typeof got === "object" && got !== null && "link" in got && typeof got.link === "string" ? got.link : null;
    const form = d.querySelector             ("form");
    const done = d.querySelector             (".nmt-opinion-done");
    const no = d.querySelector             (".nmt-opinion-number");
    const follow = d.querySelector                   (".nmt-opinion-done a");
    if (form && done) {
      form.hidden = true;
      done.hidden = false;
    }
    if (no) no.textContent = number === null ? "" : w.number.replace("{n}", String(number));
    if (follow) {
      follow.hidden = link === null;
      if (link !== null) follow.href = link;
    }
  } catch {
    fail(d, navigator.onLine ? w.failed : w.offline);
    work = solve(setup);
  } finally {
    send.removeAttribute("aria-busy");
    send.textContent = w.send;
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
