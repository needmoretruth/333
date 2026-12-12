// A 333 worker (spec/stable.md 13.2): prays for one identity once an epoch, from the
// kit worker.mjs (the site's /worker.mjs) made (kit.json, kit.bin). It holds no key and signs nothing: the kit
// holds the address records and every epoch's prayer, framed, and a wake only sends
// bytes. A Durable Object's alarm wakes it a little after each epoch begins, so it
// runs about 4.3 times a day; a daily cron only checks that the alarm is set.
import { connect } from "cloudflare:sockets";
import { DurableObject } from "cloudflare:workers";
import kit from "./kit.json";
import bin from "./kit.bin";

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

  async status() {
    const next = await this.arm();
    const rows = this.ctx.storage.sql.exec("SELECT * FROM wakes ORDER BY at DESC LIMIT 12").toArray();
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

export default {
  async fetch(request, env) {
    if (new URL(request.url).pathname !== "/") return new Response("not found\n", { status: 404 });
    return new Response(await node(env).status(), {
      headers: { "content-type": "text/plain; charset=utf-8", "cache-control": "no-store" },
    });
  },
  async scheduled(event, env) {
    await node(env).arm();
  },
};
