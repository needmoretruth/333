// /tab: starts the node of this tab (tab-node.js, in a worker) and shows what it sees.
// It reaches the network through the site's own gateway, /gateway.
const { start } = await import(`./live.js${new URL(import.meta.url).search}`);
start();

const page = document.querySelector("[data-tab]");
const all = (name) => page.querySelectorAll(`[data-${name}]`);
const one = (name) => page.querySelector(`[data-${name}]`);
const show = (name, on) => all(name).forEach((el) => { el.hidden = !on; });
const gateway = "/gateway";
let node = null;

function state(v) {
  const word = v.neighbours === 0 ? "connecting" : v.standing ? "believer" : "praying";
  page.querySelectorAll("[data-tab-word]").forEach((el) => { el.hidden = el.dataset.tabWord !== word; });
  // The shared badge: yellow while it looks for nodes, green once it prays.
  one("tab-dot").dataset.tone = word === "connecting" ? "yellow" : "green";
  page.dataset.state = word;
}

function view(v) {
  state(v);
  one("tab-neighbours").textContent = v.neighbours;
  one("tab-present").textContent = v.present;
  one("tab-believers").textContent = v.believers;
  one("tab-epoch").textContent = v.epoch;
}

function begin() {
  if (node) return;
  if (!("Worker" in window) || !("indexedDB" in window) || !("WebAssembly" in window)) {
    show("tab-error=browser", true);
    return;
  }
  // One tab runs the node: a second would run the same identity twice. The lock is
  // held while this page lives (only on https, where browsers offer it).
  if (navigator.locks) {
    navigator.locks.request("333-tab", { ifAvailable: true }, (lock) => {
      if (!lock) {
        show("tab-ready", false);
        show("tab-error=twice", true);
        return undefined;
      }
      run();
      return new Promise(() => {});
    });
  } else run();
}

function run() {
  node = new Worker(new URL(`./tab-node.js${new URL(import.meta.url).search}`, import.meta.url), { type: "module" });
  node.onmessage = (e) => {
    const m = e.data;
    if (m.kind === "started") {
      show("tab-ready", false);
      show("tab-on", true);
      // The name's first 16 characters, as an invitation shows it; all of it on hover.
      one("tab-name").textContent = `${m.name.slice(0, 16)}…`;
      one("tab-name").title = m.name;
      page.dataset.name = m.name;
    } else if (m.kind === "view") view(m.view);
    else if (m.kind === "backup") {
      one("tab-backup-text").textContent = m.text;
      show("tab-backup-ask", false);
      show("tab-backup-shown", true);
    } else if (m.kind === "error") {
      page.querySelector(`[data-tab-error="${m.error}"]`)?.removeAttribute("hidden");
      if (m.error !== "store") {
        node.terminate();
        node = null;
      }
    }
  };
  node.onerror = () => show("tab-error=browser", true);
  node.postMessage({ kind: "start", gateway });
}

one("tab-start").addEventListener("click", begin);
one("tab-backup").addEventListener("click", () => node?.postMessage({ kind: "backup" }));
addEventListener("pagehide", () => node?.postMessage({ kind: "save" }));
// A node made here before starts again by itself.
indexedDB.databases?.().then((dbs) => { if (dbs.some((d) => d.name === "333-tab")) begin(); });
