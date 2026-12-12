// A 333 worker (spec/stable.md 13.2): prays for one identity once an epoch, from the
// kit worker.mjs (the site's /worker.mjs) made (kit.json, kit.bin). It holds no key and signs nothing: the kit
// holds the address records and every epoch's prayer, framed, and a wake only sends
// bytes. A Durable Object's alarm wakes it a little after each epoch begins, so it
// runs about 4.3 times a day; a daily cron only checks that the alarm is set.
import { connect } from "cloudflare:sockets";
import { DurableObject } from "cloudflare:workers";
import kit from "./kit.json";
import bin from "./kit.bin";
// The page's words in every language of the333.dev (/worker/words.json, taken by the kit).
import words from "./words.json";

const data = new Uint8Array(bin);
const view = new DataView(bin);
const LENGTH = kit.net * 1000;
// Each identity wakes at its own moment of the epoch, 30 to 300 seconds into one of
// 333 minutes (the same share of a shorter one), so that workers made apart do not
// all knock at once.
const INTO = Math.round(((30 + (parseInt(kit.identity.slice(-6), 36) % 271)) / 19980) * LENGTH);
// What one wake may do at most: these are the calls the plan counts.
const CONTACTS = 2;
const ATTEMPTS = 3;
const WAIT = 3000;

function epochAt(ms) {
  return Math.floor(ms / LENGTH);
}

function frames(epoch) {
  const i = epoch - kit.first;
  if (i < 0 || i >= kit.count) return null;
  const at = (k) => kit.frames + view.getUint32(kit.table + 4 * k);
  const cut = (from, to) => data.subarray(at(from), at(to));
  const record = kit.records.filter(([e]) => e <= epoch).pop();
  const [, start, length] = record;
  const parts = [
    cut(2 * i, 2 * i + 1),
    data.subarray(start, start + length),
    // The leaf of the epoch before, but in the kit's first, which has none before it.
    i > 0 ? cut(2 * i - 1, 2 * i) : data.subarray(0, 0),
    cut(2 * i + 1, 2 * i + 2),
    data.subarray(kit.bye[0], kit.bye[0] + kit.bye[1]),
  ];
  const all = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let n = 0;
  for (const p of parts) {
    all.set(p, n);
    n += p.length;
  }
  return all;
}

function place(contact) {
  const colon = contact.lastIndexOf(":");
  return { hostname: contact.slice(0, colon).replace(/^\[|\]$/g, ""), port: Number(contact.slice(colon + 1)) };
}

// One connection: write the prayer, read what the node says until it closes or WAIT.
async function pray(contact, bytes) {
  const began = Date.now();
  const socket = connect(place(contact));
  let heard = 0;
  try {
    await socket.opened;
    const writer = socket.writable.getWriter();
    await writer.write(bytes);
    const reader = socket.readable.getReader();
    // One timer for the whole wait, cleared when the node closes first: a timer left
    // running keeps the Durable Object awake, and its time is what the plan counts.
    let stop;
    const late = new Promise((ok) => {
      stop = setTimeout(() => ok({ done: true }), WAIT);
    });
    try {
      for (;;) {
        const got = await Promise.race([reader.read(), late]);
        if (got.done) break;
        heard += got.value.length;
      }
    } finally {
      clearTimeout(stop);
    }
    return { outcome: "sent", heard, ms: Date.now() - began };
  } catch (e) {
    return { outcome: String(e && e.message ? e.message : e).slice(0, 120), heard, ms: Date.now() - began };
  } finally {
    socket.close().catch(() => {});
  }
}

export class Node extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    ctx.storage.sql.exec(
      "CREATE TABLE IF NOT EXISTS wakes (at INTEGER, epoch INTEGER, contact TEXT, outcome TEXT, sent INTEGER, heard INTEGER, ms INTEGER)",
    );
  }

  // Sets the alarm to the next wake unless one is set. Returns when it rings. A worker
  // that never woke prays at once, so the person who opened its page sees it work.
  async arm() {
    const set = await this.ctx.storage.getAlarm();
    if (set) return set;
    const never = this.ctx.storage.sql.exec("SELECT count(*) AS n FROM wakes").one().n === 0;
    const next = never ? Date.now() + 1000 : (epochAt(Date.now()) + 1) * LENGTH + INTO;
    await this.ctx.storage.setAlarm(next);
    return next;
  }

  async alarm() {
    const now = Date.now();
    const epoch = epochAt(now);
    // The next wake first: whatever happens below, it comes.
    await this.ctx.storage.setAlarm((epoch + 1) * LENGTH + INTO);
    const bytes = frames(epoch);
    if (!bytes) {
      this.note(now, epoch, "", "the kit has no prayer for this epoch: make a new one", 0, 0, 0);
      return;
    }
    let attempts = 0;
    for (const contact of kit.contacts.slice(0, CONTACTS)) {
      // A contact that failed is tried once more while attempts are left.
      for (let tries = 0; tries < 2 && attempts < ATTEMPTS; tries++) {
        attempts++;
        const r = await pray(contact, bytes);
        this.note(now, epoch, contact, r.outcome, bytes.length, r.heard, r.ms);
        if (r.outcome === "sent") break;
      }
    }
  }

  note(at, epoch, contact, outcome, sent, heard, ms) {
    this.ctx.storage.sql.exec("INSERT INTO wakes VALUES (?, ?, ?, ?, ?, ?, ?)", at, epoch, contact, outcome, sent, heard, ms);
  }

  // What the worker's address shows: its name, the next wake, when the kit ends and
  // the last wakes.
  async state() {
    const next = await this.arm();
    const rows = this.ctx.storage.sql.exec("SELECT * FROM wakes ORDER BY at DESC LIMIT 12").toArray();
    return { next, rows, ends: (kit.first + kit.count) * LENGTH };
  }

  async status() {
    const { next, rows } = await this.state();
    const lines = [
      "333 worker",
      `identity  ${kit.identity}`,
      `kit       epochs ${kit.first} to ${kit.first + kit.count - 1}, ends ${new Date((kit.first + kit.count) * LENGTH).toISOString()}`,
      `next wake ${new Date(next).toISOString()}`,
      "",
      "last wakes (time, epoch, node, outcome, bytes sent, bytes heard, ms)",
      ...rows.map((r) => `${new Date(r.at).toISOString()}  ${r.epoch}  ${r.contact}  ${r.outcome}  ${r.sent}  ${r.heard}  ${r.ms}`),
    ];
    return lines.join("\n") + "\n";
  }
}

function node(env) {
  return env.NODE.get(env.NODE.idFromName("node"));
}

// The language of the page: the first of the visitor's that the333.dev speaks.
function language(accept) {
  const asked = (accept || "").split(",").map((p) => p.split(";")[0].trim().toLowerCase());
  const have = Object.keys(words);
  for (const a of asked) {
    const found =
      have.find((h) => h.toLowerCase() === a) ||
      (a.startsWith("zh") && (/(tw|hk|mo|hant)/.test(a) ? "zh-Hant" : "zh-Hans")) ||
      have.find((h) => h.toLowerCase() === a.split("-")[0]);
    if (found && words[found]) return found;
  }
  return "en";
}

const esc = (t) => String(t).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const SITE = "https://the333.dev";

// The page in the look of the333.dev: its shared stylesheets and fonts, taken from
// there. Times are written in UTC, as every NMT page writes them.
function page(lang, { next, rows, ends }) {
  const w = (k) => esc(words[lang][`worker-page-${k}`]);
  // As the shared look writes times in a list (lang/format.ts): `2026-12-13 14:00 UTC`, a
  // day whose hour means nothing `2029-12-16 UTC`. A time with no zone beside it is no value.
  const when = (ms, day) => `<time datetime="${new Date(ms).toISOString()}">${new Date(ms).toISOString().slice(0, day ? 10 : 16).replace("T", " ")} UTC</time>`;
  const row = (title, end) => `<div class="nmt-row"><dt class="nmt-row-title">${title}</dt><dd class="nmt-row-end">${end}</dd></div>`;
  // What the connection reported is in English and technical: the row says it in the
  // visitor's words and keeps the report itself as the row's title.
  const reason = (said) =>
    /refused|cannot connect|unreachable|timed? ?out|timeout|no route/i.test(said) ? "unreachable" : /lost|reset|closed|aborted|broken/i.test(said) ? "lost" : "other";
  const wake = (r) => {
    const ok = r.outcome === "sent";
    const badge = `<span class="nmt-badge" data-tone="${ok ? "green" : "red"}"><span class="nmt-dot"></span>${ok ? w("sent") : w("failed")}</span>`;
    const why = ok ? "" : `<span class="nmt-row-desc" title="${esc(r.outcome)}">${w(`why-${reason(r.outcome)}`)}</span>`;
    return `<div class="nmt-row"><div class="nmt-row-text"><span class="nmt-row-title">${when(r.at)}</span>${why}</div><span class="nmt-row-end">${badge}</span></div>`;
  };
  const css = ["ui/tokens.css", "ui/base.css", "ui/chrome.css", "ui/components.css", "site.css"].map((f) => `<link rel="stylesheet" href="${SITE}/assets/${f}">`).join("");
  return `<!doctype html>
<html lang="${lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="robots" content="noindex">
<title>${w("title")}</title>
<link rel="stylesheet" href="${SITE}/assets/fonts/plex/ui-font.css">${css}
</head>
<body class="nmt-body">
${words[lang]["worker-page-top"] || ""}
<main class="nmt-page worker-page" data-layout="stack">
<header class="nmt-page-head">
<h1>${w("title")}</h1>
<p>${w("lede")}</p>
</header>
<div class="nmt-page-main status-pair">
<dl class="nmt-list facts">
${row(w("name"), `<code class="name-fit">${esc(kit.identity)}</code>`)}
${row(w("next"), when(next))}
${row(w("ends"), when(ends, true))}
</dl>
<section>
<header class="nmt-head"><h2>${w("wakes")}</h2></header>
${rows.length ? `<div class="nmt-list wakes">${rows.map(wake).join("")}</div>` : `<p class="muted">${w("none")}</p>`}
</section>
</div>
</main>
${words[lang]["worker-page-foot"] || ""}
</body>
</html>
`;
}

export default {
  async fetch(request, env) {
    if (new URL(request.url).pathname !== "/") return new Response("not found\n", { status: 404 });
    // A browser gets the page; curl and an agent get the same facts as text.
    if ((request.headers.get("accept") || "").includes("text/html")) {
      return new Response(page(language(request.headers.get("accept-language")), await node(env).state()), {
        headers: { "content-type": "text/html; charset=utf-8", "cache-control": "no-store" },
      });
    }
    return new Response(await node(env).status(), {
      headers: { "content-type": "text/plain; charset=utf-8", "cache-control": "no-store" },
    });
  },
  async scheduled(event, env) {
    await node(env).arm();
  },
};
