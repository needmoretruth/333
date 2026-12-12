// The node of /tab, in a worker of its own: a hidden tab slows the page's timers, and
// this keeps the node's. It keeps the identity in this browser (IndexedDB), reaches the
// network only through the gateway the page names (a WebSocket per connection, sealed
// end to end with the node behind it) and tells the page what it sees each second.
// Named by the page's version, as the page names this file: /assets/ is kept for ever.
const version = new URL(import.meta.url).search;
const engine = import(`./web/n333_web.js${version}`);

const DB = "333-tab";
const STORE = "node";
// The journal is written at each new epoch and at least this often.
const SAVE_EVERY = 5 * 60 * 1000;

let tab = null;
let socket = null;
const sockets = new Map();
let saved = 0;
let epoch = -1;

function store(mode) {
  return new Promise((ok, no) => {
    const open = indexedDB.open(DB, 1);
    open.onupgradeneeded = () => open.result.createObjectStore(STORE);
    open.onerror = () => no(open.error);
    open.onsuccess = () => ok(open.result.transaction(STORE, mode).objectStore(STORE));
  });
}

async function read(key) {
  const s = await store("readonly");
  return new Promise((ok, no) => {
    const got = s.get(key);
    got.onsuccess = () => ok(got.result);
    got.onerror = () => no(got.error);
  });
}

async function save() {
  if (!tab) return;
  const s = await store("readwrite");
  s.put(tab.kept(), "kept");
  s.put(tab.journal(), "journal");
  await new Promise((ok, no) => {
    s.transaction.oncomplete = ok;
    s.transaction.onerror = () => no(s.transaction.error);
  });
  saved = Date.now();
}

// The gateway's plain answer: the node behind it, the epoch length, the genesis.
async function ask(gateway) {
  const answer = await fetch(gateway, { cache: "no-store" });
  if (!answer.ok) throw new Error(`gateway ${answer.status}`);
  const lines = (await answer.text()).trim().split("\n");
  const said = Object.fromEntries(lines.slice(1).map((l) => l.split(" ")));
  return { node: lines[0], net: Number(said.net), genesis: said.genesis };
}

function drain() {
  for (let a = tab.next(); a; a = tab.next()) {
    const { kind, conn, text, bytes } = a;
    a.free();
    if (kind === "open") open(conn);
    else if (kind === "send") {
      sockets.get(conn)?.send(bytes);
      tab.written(conn);
    } else if (kind === "close") {
      const ws = sockets.get(conn);
      sockets.delete(conn);
      ws?.close();
    } else if (kind === "log") postMessage({ kind: "log", text, at: Date.now() });
  }
}

function open(conn) {
  const ws = new WebSocket(socket);
  ws.binaryType = "arraybuffer";
  sockets.set(conn, ws);
  ws.onopen = () => {
    tab.opened(conn);
    drain();
  };
  ws.onmessage = (e) => {
    tab.data(conn, new Uint8Array(e.data));
    drain();
  };
  ws.onclose = () => {
    if (sockets.get(conn) !== ws) return;
    sockets.delete(conn);
    tab.failed(conn);
    drain();
  };
}

function step() {
  const now = Date.now();
  tab.tick(now);
  drain();
  const v = tab.view();
  const seen = {
    epoch: v.epoch, into: v.into, length: v.length, neighbours: v.neighbours,
    believers: v.believers, praying: v.praying, present: v.present, absent: v.absent,
    standing: v.standing, now: v.now,
  };
  v.free();
  postMessage({ kind: "view", view: seen, at: now });
  if (seen.epoch !== epoch || now - saved > SAVE_EVERY) {
    epoch = seen.epoch;
    save().catch(() => postMessage({ kind: "error", error: "store" }));
  }
}

async function start(gateway) {
  const { default: init, Tab } = await engine;
  await init({ module_or_path: new URL(`./web/n333_web_bg.wasm${version}`, import.meta.url) });
  let told;
  try {
    told = await ask(gateway);
  } catch {
    postMessage({ kind: "error", error: "gateway" });
    return;
  }
  const url = new URL(gateway, self.location.href);
  url.protocol = url.protocol === "https:" ? "wss:" : "ws:";
  socket = url.href;
  const [kept, journal] = await Promise.all([read("kept"), read("journal")]);
  try {
    tab = kept
      ? Tab.open(kept, journal, [told.node], Date.now())
      : Tab.create(told.net, told.genesis, [told.node], Date.now());
  } catch {
    postMessage({ kind: "error", error: "gateway" });
    return;
  }
  if (!kept) await save();
  postMessage({ kind: "started", name: tab.identity(), again: Boolean(kept), at: Date.now() });
  step();
  setInterval(step, 1000);
}

self.onmessage = (e) => {
  const m = e.data;
  if (m.kind === "start") start(m.gateway);
  else if (m.kind === "backup" && tab) postMessage({ kind: "backup", text: tab.backup() });
  else if (m.kind === "save") save();
};
