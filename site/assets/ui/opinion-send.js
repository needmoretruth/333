// Generated from the shared look of the NMT sites (needmoretruth.com). Do not edit this copy.
               
                               
                          
 
                        
                                         
                                                                                                                                    
 

const PER_SEED = 65536;

                                                                                                       

export async function solve(s                                      )                 {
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

export function device()                          {
                                                                                                       
                                                                                              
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

export const KEYS = "nmt-feedback-keys";
const ASKED = "nmt-opinion-asked";

export function readKeys()           {
  try {
    const v          = JSON.parse(localStorage.getItem(KEYS) ?? "[]");
    return Array.isArray(v) ? v.filter((k)              => typeof k === "string" && /^[A-Za-z0-9_-]{24}$/.test(k)).slice(0, 50) : [];
  } catch {
    return [];
  }
}

export function remember(key               )       {
  try {
    if (key === null) localStorage.setItem(ASKED, "1");
    else localStorage.setItem(KEYS, JSON.stringify([key, ...readKeys().filter((k) => k !== key)].slice(0, 50)));
  } catch {
  }
}

                          
                        
                      
                                                                                         
                   
 

export async function post(endpoint        , body                         , proof       )                   {
  const solved = "answer" in proof ? { challenge: proof.challenge, answer: proof.answer } : null;
  const r = await fetch(endpoint, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ ...body, work: solved }), credentials: "same-origin" });
  if (!r.ok) throw new Error(String(r.status));
  const got          = await r.json().catch(() => null);
  const g = typeof got === "object" && got !== null ? got : {};
  return {
    number: "number" in g && typeof g.number === "number" ? g.number : null,
    link: "link" in g && typeof g.link === "string" ? g.link : null,
    account: "account" in g && g.account === true,
  };
}
