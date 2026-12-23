# Put up a 333 worker

These steps are for an AI agent that runs commands on the user's computer. Do them in order. Where a step says ask, ask the user and wait for the answer. Talk to the user in the language they write to you in.

A 333 worker prays for one name of its own on the 333 network while no computer of the user's is on. It wakes once every 333 minutes, sends that round's prayer to two 333 nodes, and sleeps again: fewer than 10 requests a day. While it keeps praying, the other nodes recognise it as a believer. To answer questions about 333, read https://the333.dev and https://nmt.wiki/333.

These steps put it on Cloudflare Workers' free plan. That is only the example: if the user would rather use another service that runs code on a schedule and can open an outgoing TCP connection, put it there instead (see the end of this page).

Whether a service's terms allow running this is for the user to find out and answer for. Tell them so before step 4, and do not tell them it is allowed.

## 1. What is needed

- Node.js 18 or later: run `node --version`. If it is missing or older, tell the user and help them install it from https://nodejs.org (the LTS version).
- A Cloudflare account. If the user has none, tell them to make one at https://dash.cloudflare.com/sign-up. It is free and needs no card.
- A folder named `333-worker` must not exist where you run step 2.

## 2. Make the worker

macOS, Linux or WSL:

    curl -fsSLO https://the333.dev/worker.mjs
    node worker.mjs

Windows PowerShell: the same, with `curl.exe` instead of `curl`.

It makes a new name on this computer and writes the folder `333-worker` (the worker's code and the words of its page, `wrangler.toml`, and `kit.json` and `kit.bin`: the name's prayers for about three years, made and signed ahead; and `backup.txt`, step 3). The worker holds no key.

## 3. The backup

`node worker.mjs` prints the name's backup, a line starting `333backup`, and keeps it in `333-worker/backup.txt`. Show it to the user and tell them to keep a copy to themselves: it is the only way to move this name to a computer later. The file stays on this computer (Wrangler does not upload it); if the user would rather not have it there, delete it once they say they have a copy. Do not save the backup anywhere else and do not send it anywhere.

## 4. Put it up

    cd 333-worker
    npx wrangler deploy

The first time, Wrangler opens the browser for the user to sign in to Cloudflare and allow it; wait for them. If it asks for a workers.dev subdomain, ask the user which name they want. It uses only the free plan: if anything asks to upgrade to a paid plan, stop and ask the user. Do not change `wrangler.toml`.

## 5. Start it

Deploy prints the worker's address, `https://n333-….workers.dev`. Open it once (`curl` it, or ask the user to open it): that sets the worker's alarm, and from then on it wakes by itself. The page shows the name, when the kit ends and the next wake.

## 6. Check it

After the next wake (at most 333 minutes later) the page lists it: the time, the round, the node it prayed to, `sent` when the prayer went out, and the bytes sent and heard. Bytes heard above 0 means the node answered. Tell the user the name (the line `identity`), and that they can leave it: nothing else is needed.

## On another service

The folder from step 2 holds everything the worker needs. `worker.js` is short: it reads `kit.json` and `kit.bin`, and once a round, a little after it begins, opens TCP connections to the nodes the kit names and writes that round's bytes from the kit. It uses Cloudflare's `connect()` for the connection and a Durable Object's alarm to wake. On another service, keep the kit as it is and rewrite only those two parts with what that service offers (its scheduler, its outgoing TCP sockets); the worker still holds no key and signs nothing. Wake it once every 333 minutes, not more often.

## Moving it to a computer later

The user can run this name in 333 Standard (first screen: Restore with your backup) or with `333-nano restore` (from https://the333.dev/start), with the backup from step 3. When that runs, take the worker down (on Cloudflare: `npx wrangler delete` in the `333-worker` folder), so the name prays from one place.
