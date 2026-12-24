// Generated from the shared look of the NMT sites (needmoretruth.com). Do not edit this copy.
const WORDS = {"en":{"action":{"retry":"Try again","reload":"Reload","back":"Back","home":"Home","close":"Close","cancel":"Cancel","save":"Save","delete":"Delete","copy":"Copy","copied":"Copied","copyFailed":"That did not copy. Press and hold the text to copy it.","show":"Show","hide":"Hide","share":"Share","search":"Search","clear":"Clear","more":"More","menu":"Menu","next":"Next","previous":"Previous","showPassword":"Show password","hidePassword":"Hide password","signIn":"Sign in","signOut":"Sign out","openInNew":"Opens in a new tab","details":"Details","resize":"Drag to change the width, double-click to reset"},"opinion":{"open":"Feedback","title":"Send feedback","label":"Your feedback","placeholder":"What worked, what didn't, what you'd like","attached":"A picture of this screen, the page address and device details go with it, and your account if you're signed in.","attachedPlay":"A picture of this screen, the page address, device details and where you are in the game go with it, and your account if you're signed in.","shotAlt":"Picture of the screen that goes with it","marks":"Mark up","circle":"Circle","arrow":"Arrow","paint":"Paint","text":"Text","textPlaceholder":"Type here","undo":"Undo","zoomIn":"Zoom in","zoomOut":"Zoom out","remove":"Remove picture","restore":"Add the picture back","taking":"Taking the screen","covered":"Covered parts show when you tap them.","shotFailed":"Couldn't take the screen. Your words still go.","send":"Send","sending":"Sending","done":"Received","number":"Number {n}","doneBody":"The team reads them and picks what to fix.","follow":"Follow it","empty":"Write something first.","tooLong":"Up to 2,000 characters.","failed":"Couldn't send. Try again in a moment.","offline":"You're offline. Check your connection.","copyLink":"Copy link","copiedLink":"Copied","doneAccount":"The operator reads it. If there's an answer, the Feedback button shows it.","doneLink":"The operator reads it. If there's an answer, the Feedback button shows it here, and the link shows it on your other devices.","askTitle":"Contact us","askLabel":"Your question","askPlaceholder":"What you want to know, or what isn't working","mail":"Send an email instead","sent":"Sent","back":"Back","write":"Write a new one","operator":"Operator","me":"You","answered":"New answer","hasAnswer":"Answered","replyPlaceholder":"Write back","attach":"Add a picture of this screen","withShot":"Sent with a picture","received":"Received","read":"Read","fixed":"Fixed","loading":"Loading","threadFailed":"Couldn't load this. Open it again in a moment."}},"ko":{"action":{"retry":"다시 시도","reload":"새로고침","back":"뒤로","home":"처음으로","close":"닫기","cancel":"취소","save":"저장","delete":"삭제","copy":"복사","copied":"복사했어요","copyFailed":"복사가 안 됐어요. 글자를 길게 눌러 복사해 주세요.","show":"보기","hide":"가리기","share":"공유","search":"검색","clear":"지우기","more":"더보기","menu":"메뉴","next":"다음","previous":"이전","showPassword":"비밀번호 보기","hidePassword":"비밀번호 숨기기","signIn":"로그인","signOut":"로그아웃","openInNew":"새 탭에서 열려요","details":"자세히","resize":"끌어서 너비를 바꿔요. 두 번 누르면 처음 너비로 돌아가요"},"opinion":{"open":"의견","title":"의견 보내기","label":"의견","placeholder":"좋았던 점, 불편한 점, 바라는 점","attached":"이 화면 사진과 주소, 기기 정보가 함께 가요. 로그인했다면 계정도 함께 가요.","attachedPlay":"이 화면 사진과 주소, 기기 정보, 게임 상황이 함께 가요. 로그인했다면 계정도 함께 가요.","shotAlt":"함께 가는 화면 사진","marks":"표시","circle":"동그라미","arrow":"화살표","paint":"칠하기","text":"글 쓰기","textPlaceholder":"글 입력","undo":"되돌리기","zoomIn":"확대","zoomOut":"축소","remove":"사진 빼기","restore":"사진 다시 넣기","taking":"화면 담는 중","covered":"가린 칸은 누르면 보여요.","shotFailed":"화면을 담지 못했어요. 글은 그대로 가요.","send":"보내기","sending":"보내는 중","done":"받았어요","number":"접수 번호 {n}","doneBody":"운영자가 읽고 고칠 것을 골라요.","follow":"진행 보기","empty":"내용을 적어 주세요.","tooLong":"2,000자까지 보낼 수 있어요.","failed":"보내지 못했어요. 잠시 뒤에 다시 보내 주세요.","offline":"인터넷 연결을 확인해 주세요.","copyLink":"링크 복사","copiedLink":"복사했어요","doneAccount":"운영자가 읽어요. 답이 오면 화면 위 의견 버튼에 점이 생겨요.","doneLink":"운영자가 읽어요. 답이 오면 화면 위 의견 버튼에 점이 생기고, 다른 기기에서는 링크로 볼 수 있어요.","askTitle":"문의하기","askLabel":"문의","askPlaceholder":"궁금한 점, 안 되는 점","mail":"메일로 보내기","sent":"보낸 의견","back":"뒤로","write":"새로 쓰기","operator":"운영자","me":"나","answered":"답이 왔어요","hasAnswer":"답 있음","replyPlaceholder":"이어서 쓰기","attach":"지금 화면 사진 넣기","withShot":"사진 함께 보냄","received":"받음","read":"읽음","fixed":"고침에 반영","loading":"불러오는 중","threadFailed":"불러오지 못했어요. 잠시 뒤에 다시 열어 주세요."}}};
import { el, icon, makeEditor,             } from "./opinion-edit.js";
import { device, post, readKeys, remember, solve,            } from "./opinion-send.js";
import { drawList, drawThread, mine, thread,           } from "./opinion-thread.js";

                               
                                                                                                         
                  
                               
                                                      
                                
     
                                                                                                                 
                                                             
     
                              
                                                                                                       
                           
                                                                                                        
                            
     
                                                                                                                   
                                                                                                                     
                                               
     
                                 
     
                                                                                                                     
                                                                                                                
                                                                             
     
                                                               
                                                                                                           
                            
 

                         
                                                         
                
                                                                                                         
                            
 

                                             
                                                            
                 
                  
                  
                   
                 
              
               
                                
                                   
               
 
const TEXT_MOST = 2000;

let setup               = null;
let moment                                 = null;
let sheet                           = null;
let editor                = null;
let work                        = null;
let as         = {};
let target                = null;
let sentItems         = [];
const drafts = new Map                ();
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
  setup = { product: s.product, version: s.version ?? "", endpoint: s.endpoint ?? "/_nmt/fb", hashwx: s.hashwx ?? "/_nmt/fb/hashwx/", lib: s.lib ?? "/_nmt/fb/lib/", lang: s.lang ?? "", words: s.words, context: s.context, mail: s.mail ?? "needmoretruth@needmoretruth.com" };
  if (!first && was !== setup.lang && sheet && !sheet.open) {
    sheet.remove();
    sheet = null;
    editor = null;
  }
  if (!first) return;
  document.addEventListener("click", (e) => {
    const t = e.target instanceof Element ? e.target.closest             ("[data-nmt-opinion]") : null;
    if (!t) return;
    e.preventDefault();
    openOpinion({ ask: t.dataset.nmtOpinion === "ask", note: t.dataset.note });
  });
}

export function openOpinion(how         = {})       {
  if (!setup) return;
  as = how;
  const d = sheet ?? build();
  reset(d);
  toWrite(d);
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
  const waits = !as.ask && document.querySelector(".nmt-opinion-open[data-unread]") !== null;
  if (waits) show(d, "list");
  d.showModal();
  if (!waits) d.querySelector("textarea")?.focus();
  void known(d, s.endpoint, waits);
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

                                        

function show(d                   , view      )       {
  const w = words();
  d.dataset.view = view;
  const q =                        (s        )           => d.querySelector   (s);
  const h = q("#nmt-opinion-title");
  if (h) h.textContent = view === "write" ? (as.ask ? w.askTitle : w.title) : w.sent;
  const form = q("form");
  if (form) form.hidden = view === "list";
  const past = q(".nmt-opinion-past");
  if (past) past.hidden = view === "write";
  const back = q(".nmt-opinion-back");
  if (back) back.hidden = view === "write";
  const list = q(".nmt-opinion-mine");
  if (list) list.hidden = view !== "write" || sentItems.length === 0;
  const note = q(".nmt-opinion-note");
  if (note) note.hidden = view === "thread";
  const mail = q             (".nmt-opinion-mail");
  if (mail) mail.hidden = view !== "write" || !as.ask;
  q(".nmt-error")?.setAttribute("hidden", "");
}

function aim(d                   , to               )       {
  const area = d.querySelector("textarea");
  if (!area) return;
  drafts.set(target ?? "", area.value);
  target = to;
  const w = words();
  area.value = drafts.get(to ?? "") ?? "";
  area.placeholder = to !== null ? w.replyPlaceholder : as.ask ? w.askPlaceholder : w.placeholder;
  area.setAttribute("aria-label", to !== null ? w.replyPlaceholder : as.ask ? w.askLabel : w.label);
  editor?.quiet(to !== null);
}

function toWrite(d                   )       {
  aim(d, null);
  show(d, "write");
}

const tellUnread = (n        )          => document.dispatchEvent(new CustomEvent("nmt-opinion-unread", { detail: n }));

async function known(d                   , endpoint        , open         )                {
  const past = d.querySelector             (".nmt-opinion-past");
  if (open) past?.replaceChildren(el("p", { class: "nmt-help", role: "status" }, words().loading));
  try {
    sentItems = await mine(endpoint, pageLang());
  } catch {
    if (open) past?.replaceChildren(el("p", { class: "nmt-help", role: "status" }, words().threadFailed));
    return;
  }
  const waiting = sentItems.filter((s) => s.unread > 0);
  tellUnread(waiting.reduce((n, s) => n + s.unread, 0));
  if (!open) {
    if (d.dataset.view === "write") show(d, "write");
    return;
  }
  if (d.dataset.view !== "list") return;
  const only = waiting.length === 1 ? waiting[0] : undefined;
  if (only) await toThread(d, only.id);
  else if (sentItems.length) toList(d);
  else toWrite(d);
}

function toList(d                   )       {
  aim(d, null);
  show(d, "list");
  d.querySelector(".nmt-opinion-past")?.replaceChildren(drawList(sentItems, words(), pageLang(), (id) => void toThread(d, id)));
  d.querySelector             (".nmt-opinion-item")?.focus();
}

async function toThread(d                   , id        )                {
  if (!setup) return;
  const past = d.querySelector             (".nmt-opinion-past");
  try {
    const t = await thread(setup.endpoint, id, pageLang());
    sentItems = sentItems.map((s) => (s.id === id ? { ...t, unread: 0 } : s));
    if (target !== id) aim(d, id);
    show(d, "thread");
    const h = d.querySelector("#nmt-opinion-title");
    if (h) h.textContent = words().number.replace("{n}", id);
    const log = drawThread(t, words(), pageLang());
    past?.replaceChildren(log);
    log.scrollTop = log.scrollHeight;
    log.focus({ preventScroll: true });
    tellUnread(sentItems.reduce((n, s) => n + s.unread, 0));
  } catch {
    past?.replaceChildren(el("p", { class: "nmt-help", role: "status" }, words().threadFailed));
  }
}

function build()                    {
  const w = words();
  const d = el("dialog", { class: "nmt-dialog nmt-opinion", "aria-labelledby": "nmt-opinion-title" });
  const form = el("form", { class: "nmt-opinion-form", novalidate: "" });
  const h = el("h2", { id: "nmt-opinion-title" }, w.title);
  const closeWord = setup?.words?.close ?? WORDS[ko() ? "ko" : "en"].action.close;
  const close = el("button", { type: "button", class: "nmt-icon-btn nmt-opinion-close", "aria-label": closeWord });
  close.append(icon("x"));
  close.addEventListener("click", () => d.close());
  const back = el("button", { type: "button", class: "nmt-icon-btn nmt-opinion-back", "aria-label": w.back, hidden: "" });
  back.append(icon("arrow-left"));
  back.addEventListener("click", () => {
    if (d.dataset.view === "thread" && sentItems.length > 1) return toList(d);
    toWrite(d);
    d.querySelector("textarea")?.focus();
  });
  const list = el("button", { type: "button", class: "nmt-btn nmt-opinion-mine", "data-variant": "ghost", "data-size": "sm", hidden: "" }, w.sent);
  list.addEventListener("click", () => toList(d));
  const past = el("div", { class: "nmt-opinion-past", hidden: "" });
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
  const note = el("p", { class: "nmt-help nmt-opinion-note" }, setup?.context ? w.attachedPlay : w.attached);
  const error = el("p", { class: "nmt-error", role: "alert", hidden: "" });
  const send = el("button", { type: "submit", class: "nmt-btn nmt-opinion-send" }, w.send);
  const mail = el("a", { class: "nmt-btn nmt-opinion-mail", "data-variant": "ghost", href: `mailto:${setup?.mail ?? ""}`, hidden: "" }, w.mail);
  const act = el("div", { class: "nmt-dialog-act" });
  act.append(mail, send);
  form.append(text, editor.root, note, error, act);
  form.addEventListener("submit", (e) => {
    e.preventDefault();
    void submit(d);
  });
  const done = el("div", { class: "nmt-opinion-done", role: "status", hidden: "" });
  const follow = el("a", { class: "nmt-btn nmt-opinion-follow", "data-variant": "ghost", target: "_blank", rel: "noopener" }, w.follow);
  const copy = el("button", { type: "button", class: "nmt-btn nmt-opinion-copy", "data-variant": "secondary" }, w.copyLink);
  copy.addEventListener("click", () => {
    navigator.clipboard.writeText(follow.href).then(
      () => (copy.textContent = w.copiedLink),
      () => follow.focus(),
    );
  });
  const ok = el("button", { type: "button", class: "nmt-btn" }, closeWord);
  ok.addEventListener("click", () => d.close());
  const doneAct = el("div", { class: "nmt-dialog-act" });
  doneAct.append(follow, copy, ok);
  done.append(icon("circle-check"), el("strong", {}, w.done), el("p", { class: "nmt-opinion-number" }), el("p", { class: "nmt-opinion-next" }), doneAct);
  const head = el("div", { class: "nmt-opinion-head" });
  head.append(back, h, list, close);
  d.append(head, past, form, done);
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
  const done = d.querySelector             (".nmt-opinion-done");
  if (done) done.hidden = true;
  const copy = d.querySelector(".nmt-opinion-copy");
  if (copy) copy.textContent = words().copyLink;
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
  const to = target;
  const proof = await (work ?? solve(setup));
  work = null;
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
    context: as.note ? { ...moment, note: as.note } : moment,
    kind: as.ask ? "ask" : "opinion",
    ...(to !== null && { to, keys: readKeys() }),
  };
  try {
    const got = await post(setup.endpoint, body, proof);
    area.value = "";
    drafts.delete(to ?? "");
    if (to !== null) {
      editor?.quiet(false);
      editor?.quiet(true);
      work = solve(setup);
      await toThread(d, to);
      return;
    }
    remember(got.account ? null : (got.link?.split("/").pop() ?? null));
    d.dataset.view = "done";
    const q =                        (s        )           => d.querySelector   (s);
    for (const s of ["form", ".nmt-opinion-mine"]) q(s)?.setAttribute("hidden", "");
    const done = q(".nmt-opinion-done");
    if (done) done.hidden = false;
    const no = q(".nmt-opinion-number");
    if (no) no.textContent = got.number === null ? "" : w.number.replace("{n}", String(got.number));
    const next = q(".nmt-opinion-next");
    if (next) next.textContent = got.account ? w.doneAccount : w.doneLink;
    const follow = q                   (".nmt-opinion-follow");
    const copy = q(".nmt-opinion-copy");
    if (follow) follow.hidden = got.account || got.link === null;
    if (copy) copy.hidden = got.account || got.link === null;
    if (follow && got.link !== null) follow.href = got.link;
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
