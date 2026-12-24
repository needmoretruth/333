# Start in a tab: a node in this browser tab, moved later to the program by its backup,
# and a free Worker that prays every 333 minutes.

tab-meta-title = Start in a tab | 333
tab-meta-description = Run a 333 node in this browser tab with nothing to install. Later, move it to 333 Standard or 333-nano under the same name.
tab-heading = Start in a tab
tab-lede = This tab becomes a node, with nothing to install. While it stays open it prays, and if it keeps praying the other nodes recognize it as a believer.
tab-start = Start
tab-closed = Closing the tab rests the node. Open this page again in this browser and it goes on under the same name.
tab-error-browser = This browser cannot run it. Open the page in a recent Chrome, Edge, Firefox or Safari.
tab-error-gateway = The network cannot be reached right now. Try again in a moment.
tab-error-twice = This node already runs in another tab of this browser.
tab-state = State
tab-state-connecting = Connecting
tab-state-praying = Praying
tab-state-believer = Believer
tab-name = Name
tab-neighbours = Nodes connected
tab-present = Rounds prayed
tab-believers = Believers this tab sees
tab-move-title = Move to the program
tab-move-p = Restore this tab's backup in 333 Standard or 333-nano and the same name goes on, with every prayer so far. Close this tab once it has moved.
tab-backup-show = Show backup
tab-backup = Backup
tab-backup-note = Anyone with the backup can take this name. Show it to no one.
tab-move-standard = On the first screen, choose <b>Restore with your backup</b> and type the backup.
tab-move-nano = Run the command below and paste the backup. Within a few minutes it finds the same name and goes on.
tab-move-get = Get the program from <a href="/start">Take the program</a>.
tab-worker-title = Keep praying with a free service
tab-worker-p = To pray while no tab is open, put a 333 worker on a service that runs code on a schedule. The steps below use Cloudflare Workers' free plan as the example; any similar service that can run it will do. It wakes once every 333 minutes, sends its prayer and sleeps again. It prays under a new name of its own, which its backup can move to the program at any time.
tab-worker-step-account = Make a <a href="https://dash.cloudflare.com/sign-up">Cloudflare account</a>. It is free.
tab-worker-step-make = Make the worker in a terminal on a computer with Node.js.
tab-worker-step-backup = Write down the backup it shows. It is also in <code>backup.txt</code> in the worker's folder.
tab-worker-step-deploy = Put the worker up. The first time, a Cloudflare sign-in window opens. Open the address it gives once, and it starts praying.
tab-worker-terms = Whether the service's terms allow this is for you to find out and answer for.
tab-worker-ai-title = Let an AI do it
tab-worker-ai-p = Paste the text below into an AI agent that can run commands (Claude Code, Codex and the like).
tab-worker-ai-prompt = Read https://the333.dev/ai/worker.md and follow it to put a 333 worker on my Cloudflare account. Show the backup only to me.

# The page a 333 worker shows at its own address (site/worker/worker.js), in the
# visitor's language: the kit carries these words (/worker/words.json).
worker-page-title = 333 worker
worker-page-lede = This worker prays under the name below once every 333 minutes, with none of your computers on.
worker-page-name = Name
worker-page-next = Next prayer
worker-page-ends = Prays until
worker-page-wakes = Recent prayers
worker-page-none = No prayer yet. The first goes out at the time above.
worker-page-sent = Sent
worker-page-failed = Not sent
# Why a prayer was not sent, said for what the worker's connection reported (kept beside it).
worker-page-why-unreachable = The node at this address did not answer.
worker-page-why-lost = The connection broke before the prayer went out.
worker-page-why-other = It could not be sent.
