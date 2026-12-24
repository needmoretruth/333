// Makes a 333 worker for Cloudflare Workers' free plan: a new identity, and the kit it
// prays with for about three years (kit.json, kit.bin), in a folder ready for
// `npx wrangler deploy`. Run it with Node.js 18 or later: `node worker.mjs`.
//
// It takes the node a tab would run from the site (the same WebAssembly), makes the
// identity here, on this computer, and shows its backup. The backup also stays in the
// folder, in backup.txt: worker.js does not import it, so Wrangler does not upload it,
// and the worker never holds it or any key. The kit holds the identity's
// address records and every epoch's prayer, signed and hashed ahead.
//
// Options: --out DIR (default 333-worker), --site URL (default https://the333.dev),
// --contact IP:PORT (a node to pray to; again for a second; default the site's node),
// --epochs N (how many epochs the kit holds; default 4736, about three years).
import { mkdir, writeFile, access } from "node:fs/promises";
import { join } from "node:path";

const args = process.argv.slice(2);
const option = (name, fallback) => {
  const at = args.indexOf(`--${name}`);
  return at >= 0 && args[at + 1] ? args[at + 1] : fallback;
};
const all = (name) => args.flatMap((a, i) => (a === `--${name}` && args[i + 1] ? [args[i + 1]] : []));
const site = option("site", "https://the333.dev").replace(/\/$/, "");
const out = option("out", "333-worker");
const epochs = Number(option("epochs", "4736"));

async function get(path, kind) {
  const answer = await fetch(`${site}${path}`, { cache: "no-store" });
  if (!answer.ok) throw new Error(`${site}${path}: ${answer.status}`);
  return kind === "bytes" ? new Uint8Array(await answer.arrayBuffer()) : answer.text();
}

async function main() {
  try {
    await access(out);
    console.error(`${out} is already there. Remove it or choose another folder with --out.`);
    process.exit(1);
  } catch {}
  // The node behind the site's gateway: its address, the epoch length, the genesis.
  const lines = (await get("/gateway")).trim().split("\n");
  const said = Object.fromEntries(lines.slice(1).map((l) => l.split(" ")));
  const contacts = all("contact");
  if (contacts.length === 0) contacts.push(lines[0].split("@")[1]);
  const [glue, wasm, worker, words] = await Promise.all([
    get("/assets/web/n333_web.js"),
    get("/assets/web/n333_web_bg.wasm", "bytes"),
    get("/worker/worker.js"),
    get("/worker/words.json"),
  ]);
  const engine = await import(`data:text/javascript;base64,${Buffer.from(glue).toString("base64")}`);
  engine.initSync({ module: wasm });
  const kit = engine.makeKit(Number(said.net), said.genesis, contacts, Date.now(), epochs);
  // The eight characters after a name's 3s tell workers apart.
  const name = `n333-${kit.identity.replace(/^3+/, "").slice(0, 8)}`;
  await mkdir(out, { recursive: true });
  await writeFile(join(out, "kit.json"), kit.json);
  await writeFile(join(out, "kit.bin"), kit.bin);
  await writeFile(join(out, "backup.txt"), `${kit.backup}\n`, { mode: 0o600 });
  await writeFile(join(out, "worker.js"), worker);
  await writeFile(join(out, "words.json"), words);
  await writeFile(
    join(out, "wrangler.toml"),
    [
      `name = "${name}"`,
      `main = "worker.js"`,
      `compatibility_date = "2025-10-01"`,
      `workers_dev = true`,
      ``,
      `# The Durable Object whose alarm wakes the worker once an epoch (free on the SQLite backend).`,
      `[[durable_objects.bindings]]`,
      `name = "NODE"`,
      `class_name = "Node"`,
      ``,
      `[[migrations]]`,
      `tag = "v1"`,
      `new_sqlite_classes = ["Node"]`,
      ``,
      `# Once a day, only to check the alarm is set.`,
      `[triggers]`,
      `crons = ["33 3 * * *"]`,
      ``,
    ].join("\n"),
  );
  console.log(`Made ${out}/ for ${kit.identity}.`);
  console.log(`It prays to ${contacts.join(", ")} for ${epochs} epochs.`);
  console.log("");
  console.log("Your backup (keep it to yourself):");
  console.log(kit.backup);
  console.log(`It is in ${join(out, "backup.txt")} too. Keep a copy somewhere other than this computer.`);
  console.log("");
  console.log("With it, 333 Standard or `333-nano restore` runs this identity later under the same name.");
  console.log(`Next: cd ${out} && npx wrangler deploy, then open the address it gives once.`);
  kit.free();
}

main().catch((e) => {
  console.error(String(e && e.message ? e.message : e));
  process.exit(1);
});
