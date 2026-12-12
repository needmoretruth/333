// Generated from the shared look of the NMT sites (needmoretruth.com). Do not edit this copy.
export function sameSite(url        )          {
  const site = (host        )         => host.split(".").slice(-2).join(".");
  try {
    const u = new URL(url, location.href);
    return u.origin === location.origin || site(u.hostname) === site(location.hostname);
  } catch {
    return false;
  }
}

export function prerender(url        , eagerness                          )       {
  if (typeof HTMLScriptElement.supports !== "function" || !HTMLScriptElement.supports("speculationrules")) return;
  const s = document.createElement("script");
  s.type = "speculationrules";
  const nonce = document.querySelector                   ("script[nonce]")?.nonce;
  if (nonce) s.nonce = nonce;
  s.textContent = JSON.stringify({ prerender: [{ urls: [url], eagerness }] });
  document.head.append(s);
}

export function preconnect(url        )       {
  try {
    const origin = new URL(url, location.href).origin;
    if (document.head.querySelector(`link[rel="preconnect"][href="${origin}"]`)) return;
    const l = document.createElement("link");
    l.rel = "preconnect";
    l.href = origin;
    document.head.append(l);
  } catch {
  }
}

const done = new Set        ();

export function aheadLinks(root             = document)             {
  const ready = (e       )       => {
    const a = e.target instanceof Element ? e.target.closest                   ("a[data-nmt-ahead]") : null;
    if (!a || !a.href || done.has(a.href)) return;
    done.add(a.href);
    if (sameSite(a.href)) prerender(a.href, "immediate");
    else preconnect(a.href);
  };
  const events = ["pointerover", "focusin", "touchstart"]         ;
  for (const ev of events) root.addEventListener(ev, ready, { passive: true });
  return () => {
    for (const ev of events) root.removeEventListener(ev, ready);
  };
}
