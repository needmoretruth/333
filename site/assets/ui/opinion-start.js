// Generated from the shared look of the NMT sites (needmoretruth.com). Do not edit this copy.
                                                          

                                              

                                        

let setup                      = null;
let coming                        = null;
let sheet               = null;

const button = (e       )                 => (e.target instanceof Element ? e.target.closest("[data-nmt-opinion]") : null);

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
  if (sheet || !button(e)) return;
  e.preventDefault();
  load().then((m) => m.openOpinion(), () => {});
}

function near(e       )       {
  if (!sheet && button(e)) load().catch(() => {});
}

export function startOpinion(s              )       {
  const first = setup === null;
  setup = { ...s };
  if (sheet) {
    sheet.startOpinion(setup);
    return;
  }
  if (!first) return;
  document.addEventListener("click", press);
  document.addEventListener("pointerdown", near, { passive: true });
  document.addEventListener("focusin", near);
}

export function openOpinion()       {
  if (setup) load().then((m) => m.openOpinion(), () => {});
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
