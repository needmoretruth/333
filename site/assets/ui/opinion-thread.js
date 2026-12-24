// Generated from the shared look of the NMT sites (needmoretruth.com). Do not edit this copy.
import { readKeys } from "./opinion-send.js";
import { el, icon } from "./opinion-edit.js";

                       
             
             
                  
               
               
                                      
                        
                              
                 
                    
 
                        
                        
             
               
                
 
                                      
                   
 
                              
                                                                                                                                                     
 

const isSent = (v         )            =>
  typeof v === "object" && v !== null && "id" in v && typeof v.id === "string" && "text" in v && typeof v.text === "string" && "at" in v && typeof v.at === "string" && "step" in v && "unread" in v;
const isThread = (v         )              => isSent(v) && "entries" in v && Array.isArray(v.entries);

async function ask(url        , body                         )                                   {
  const r = await fetch(url, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ ...body, keys: readKeys() }), credentials: "same-origin" });
  if (!r.ok) throw new Error(String(r.status));
  const v          = await r.json();
  return typeof v === "object" && v !== null ? Object.fromEntries(Object.entries(v)) : {};
}

export async function mine(endpoint        , lang        )                  {
  const { items } = await ask(`${endpoint}/mine`, { lang });
  return Array.isArray(items) ? items.filter(isSent) : [];
}

export async function thread(endpoint        , id        , lang        )                  {
  const { thread: t } = await ask(`${endpoint}/thread`, { id, lang });
  if (!isThread(t)) throw new Error("no thread");
  return t;
}

const when = (at        , lang        )         => {
  const d = new Date(at);
  const now = new Date();
  const day                             = d.getFullYear() === now.getFullYear() ? { month: "short", day: "numeric" } : { year: "numeric", month: "short", day: "numeric" };
  return new Intl.DateTimeFormat(lang || undefined, { ...day, hour: "numeric", minute: "2-digit" }).format(d);
};

export const standing = (s      , w             )         => (s.unread > 0 ? w.answered : s.step === "fixed" ? w.fixed : s.answered ? w.hasAnswer : s.step === "read" ? w.read : w.received);

export function drawList(items        , w             , lang        , open                      )              {
  const list = el("ul", { class: "nmt-opinion-sent" });
  for (const s of items) {
    const b = el("button", { type: "button", class: "nmt-opinion-item" });
    const line = el("span", { class: "nmt-opinion-meta" });
    const state = el("span", s.unread > 0 ? { class: "nmt-opinion-state", "data-new": "" } : { class: "nmt-opinion-state" }, standing(s, w));
    line.append(el("span", {}, s.name), el("time", { datetime: s.at }, when(s.at, lang)), state);
    b.append(el("span", { class: "nmt-opinion-line" }, s.text), line);
    b.addEventListener("click", () => open(s.id));
    const li = el("li");
    li.append(b);
    list.append(li);
  }
  return list;
}

function linked(text        )         {
  return text.split(/(https:\/\/[^\s<>"']+[^\s<>"'.,)\]])/).map((part, i) => (i % 2 ? el("a", { href: part, target: "_blank", rel: "noopener noreferrer" }, part) : document.createTextNode(part)));
}

export function drawThread(t        , w             , lang        )              {
  const log = el("ol", { class: "nmt-opinion-log", tabindex: "0" });
  for (const e of t.entries) {
    const li = el("li", { "data-by": e.by });
    const text = el("p", { class: "nmt-opinion-say" });
    text.append(...(e.by === "operator" ? linked(e.text) : [document.createTextNode(e.text)]));
    const line = el("p", { class: "nmt-opinion-meta" });
    line.append(el("span", {}, e.by === "operator" ? w.operator : w.me), el("time", { datetime: e.at }, when(e.at, lang)));
    if (e.shot) {
      const pic = el("span", { class: "nmt-opinion-with", role: "img", "aria-label": w.withShot, title: w.withShot });
      pic.append(icon("image"));
      line.append(pic);
    }
    li.append(line, text);
    log.append(li);
  }
  if (t.step === "fixed") log.append(el("li", { "data-by": "step" }, t.doneIn ? `${w.fixed} ${t.doneIn}` : w.fixed));
  return log;
}
