# Making a phone app

There is no 333 app for Android or iOS yet. Anybody can make one, and nobody has to be asked: a program that follows [the protocol](../../v3/spec/stable.md) is a node like any other, and the other nodes recognise it as a believer the same way they recognise the official programs. This page is what an app developer needs to begin.

The screens say *prayer*, *round* and *name*; the specification and the code call the same things *leaf*, *epoch* and *identity*.

- [What the app has to do](#what-the-app-has-to-do)
- [When a prayer is in time](#when-a-prayer-is-in-time)
- [Two ways to build it](#two-ways-to-build-it)
- [Using the Rust code](#using-the-rust-code)
- [Android in the background](#android-in-the-background)
- [iOS in the background](#ios-in-the-background)
- [Praying while the app is closed](#praying-while-the-app-is-closed)
- [Checking your work](#checking-your-work)
- [Names and backups](#names-and-backups)
- [Publishing it](#publishing-it)

## What the app has to do

A round is 333 minutes (19,980 seconds), and its number is the Unix time divided by 19,980. To be a believer, a name needs these, and the sections are those of [stable.md](../../v3/spec/stable.md):

1. **An identity**: a document made from a secret seed and a backup. Its hash is the name, and the network takes only a name that starts with three 3s, so the app tries numbers until it finds one (sections 4 and 12).
2. **A hash chain**: one value for each round, which only the seed can make and anybody can check (section 3).
3. **An address record**, signed and then renewed at least every 99 rounds. It can say that the node has no address, which is what a phone wants (section 7).
4. **Each round, that round's leaf**, sent to at least one node that passes it on. The connection is TCP: a Hello naming the main network's genesis, the record, the leaf, a Bye (sections 5 to 8). Sending to two nodes covers one of them being down.

Leave these out if you like. None of them changes whether the name is a believer:

- listening on a port, or being reachable at all
- passing other nodes' leaves on, the DHT, meeting points
- watching other names and showing the number of believers
- affiliations and messages (section 11), the Scripture, archives

Two rules are easy to break from a phone. No frame carries anything about the machine, such as its model or system (section 7), so do not add it. And a node you connect to sees the phone's IP address together with its name, and so does anybody on the way unless the connection is sealed (section 5.1). Say so in the app.

To find the first node, use any of the ways in [entry.md](../../v3/spec/entry.md). The simplest is an invitation, `PIN@IP:PORT`, which every 333-nano prints with `333-nano invite`. `https://the333.dev/gateway` answers with one node as `IDENTITY@IP:PORT`, the round length and the genesis. Learn more addresses from the nodes you meet, so that the app does not depend on one server.

## When a prayer is in time

A node takes the leaf of round *e* while its own clock is in round *e* or *e* + 1. So a leaf is in time for **666 minutes (11 hours 6 minutes)** from the start of its round, and a wake can send two: the round before and this one. A later leaf does not fill a round that has closed.

A name stays a believer while it is present in at least two thirds of the last 333 rounds other nodes marked, about 77 days. If the app wakes at an even interval, this is what it reaches:

| A wake every | Rounds present | Still a believer |
|---|---|---|
| 333 minutes | all | yes |
| up to 11 hours 6 minutes | all, with no time to spare at the limit | yes |
| 12 hours | about 92% | yes |
| 16 hours 39 minutes | two thirds | at the limit |
| 24 hours | about 46% | no |

Aim for one wake a round and let the system move it by a few hours. Leave about half an hour before a round closes: a leaf still has to travel from the node you sent it to. The phone's clock matters too: the other node refuses a leaf from a round it has not reached yet.

A phone that is off for a week loses about 30 rounds. A name watched for 77 days can miss 111 of its 333. A new name has fewer rounds behind it, so the same week weighs more.

## Two ways to build it

**A sender.** The app makes the name once and prepares its prayers for months or years ahead, with the seed used only then. Each wake reads about 30 KB from a file, writes them to a TCP connection and ends in seconds. This is what the [Cloudflare worker](../../site/worker.mjs) does, and section 13.2 describes the files. It fits what phones allow. It shows only whether the prayers went out.

**A node.** While the app is open it stays connected, checks other names' leaves and can show who is praying now. The browser tab at the333.dev does this with the same code. When the app is closed it is a sender again.

Start with the sender. The second can be added to it later with the same name.

## Using the Rust code

The official programs are written in Rust, and the crates below are in [v3/crates](../../v3/crates). Use them from a checkout of this repository, by path or by git. You may also write everything yourself in Kotlin, Swift or anything else, from the specification.

| Crate | What it gives |
|---|---|
| `n333-web` | `kit::make`: a new name and its prayers made ahead. `tab::Tab`: a small node without sockets. Written for the browser; it also builds for phones |
| `n333-zero` | `board::Board`, the node inside `Tab`. You give it bytes and the time, it gives back what to send, so the sockets stay in Kotlin or Swift |
| `n333-engine`, `n333-rules` | the whole node and the counting, without input or output |
| `n333-crypto`, `n333-presence`, `n333-wire`, `n333-seal` | hashes and signatures, chains, frames and records, sealed connections |
| `n333-run-std` | the complete node with sockets and files, on tokio |

Swift and Kotlin cannot call Rust directly. [UniFFI](https://mozilla.github.io/uniffi-rs/) writes both sides from one Rust crate of your own. Keep that crate outside this workspace, which forbids `unsafe` code. This one is a complete sender:

```toml
[lib]
crate-type = ["cdylib", "staticlib"]   # .so for Android, .a for iOS

[dependencies]
n333-web = { path = "333/v3/crates/web" }
n333-wire = { path = "333/v3/crates/wire" }
getrandom = "0.3"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
uniffi = "0.33"
```

```rust
use n333_web::entropy::{Entropy, Web};
use n333_web::kit;
use n333_wire::Identity;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

uniffi::setup_scaffolding!();

/// Randomness from the phone's operating system.
#[derive(Clone, Default)]
struct Os;

impl Entropy for Os {
    fn fill(&mut self, out: &mut [u8]) {
        getrandom::fill(out).expect("the system's randomness");
    }
}

/// What to keep: `backup` where only the user reads it, the other two for the wakes.
#[derive(uniffi::Record)]
pub struct Made {
    pub name: String,
    pub backup: String,
    pub json: String,
    pub bin: Vec<u8>,
}

/// A new name and its prayers for `rounds` rounds from Unix time `now`.
#[uniffi::export]
pub fn make(net: u32, genesis: String, contacts: Vec<String>, now: u64, rounds: u32) -> Option<Made> {
    let backup = Os.draw();
    let kit = kit::make(backup, net, Identity::parse(&genesis)?, &contacts, now, rounds, &mut Web(Os))?;
    Some(Made { name: kit.identity.text(), backup: n333_wire::backup_grouped(&backup), json: kit.json, bin: kit.bin })
}

#[derive(serde::Deserialize)]
struct Kit {
    net: u64,
    first: u64,
    count: u64,
    records: Vec<(u64, usize, usize)>,
    bye: (usize, usize),
    table: usize,
    frames: usize,
}

/// The bytes a wake at Unix time `now` sends: Hello, the newest address record,
/// the prayer of the round before, this round's, Bye.
#[uniffi::export]
pub fn prayer(json: String, bin: Vec<u8>, now: u64) -> Option<Vec<u8>> {
    let kit: Kit = serde_json::from_str(&json).ok()?;
    let round = now / kit.net;
    let i = usize::try_from(round.checked_sub(kit.first).filter(|i| *i < kit.count)?).ok()?;
    let at = |k: usize| Some(kit.frames + u32::from_be_bytes(bin.get(kit.table + 4 * k..)?.get(..4)?.try_into().ok()?) as usize);
    let (_, record, length) = *kit.records.iter().rev().find(|(r, ..)| *r <= round)?;
    let mut out = bin.get(at(2 * i)?..at(2 * i + 1)?)?.to_vec();
    out.extend(bin.get(record..record + length)?);
    if i > 0 {
        out.extend(bin.get(at(2 * i - 1)?..at(2 * i)?)?);
    }
    out.extend(bin.get(at(2 * i + 1)?..at(2 * i + 2)?)?);
    out.extend(bin.get(kit.bye.0..kit.bye.0 + kit.bye.1)?);
    Some(out)
}

/// Sends it to one node (`ip:port`) and reads until the node closes or 3 seconds
/// pass. True when the node answered with bytes of its own.
#[uniffi::export]
pub fn pray(node: String, bytes: Vec<u8>) -> bool {
    let wait = Duration::from_secs(3);
    let Ok(addr) = node.parse() else { return false };
    let Ok(mut tcp) = TcpStream::connect_timeout(&addr, wait) else { return false };
    let _ = tcp.set_read_timeout(Some(wait));
    if tcp.write_all(&bytes).is_err() {
        return false;
    }
    let (mut heard, mut buf) = (0, [0; 4096]);
    while let Ok(n @ 1..) = tcp.read(&mut buf) {
        heard += n;
    }
    heard > 0
}
```

`make` takes the values `https://the333.dev/gateway` answers: `net` is 19980. Call it once, off the main thread. Give `backup` to the user and store the other two in the app's private files. On each wake, call `prayer` with the stored files and the time, then `pray` with at least two nodes.

What has been tried, on Linux with Rust 1.96.0:

- Every library in `v3` passes `cargo check` for `aarch64-linux-android` and `aarch64-apple-ios` without changes.
- With Android NDK r29, the crate above links into a 716 KB `libphone333.so`, and 333-nano links for Android too.
- For iOS, the crate above compiles to a static library. `n333-web` also asks for a dynamic library, which needs Apple's linker, so build on a Mac with Xcode. That last step has not been tried.
- On a Linux computer, in a private network with 20-second rounds, the code above made three names and sent their prayers to a real 333-nano. After 17 rounds, the names that woke every round and every 1.8 rounds had missed none and were believers. The one that woke every 4.3 rounds, as a daily wake would, was present in 7 of 15 and was not.

None of it has run on a phone yet.

## Android in the background

A wake a round is possible, and there is room for it to be late. What decides it is how the system rates the app, not the network.

- **Doze.** While the phone lies still, the system suspends network access and puts off ordinary alarms, JobScheduler and WorkManager until its maintenance windows, which come less and less often ([Doze and App Standby](https://developer.android.com/training/monitoring-device-state/doze-standby)).
- **An alarm that works in Doze.** `AlarmManager.setAndAllowWhileIdle()` fires in Doze and needs no permission. The app is then exempt from the power limits for [about 10 seconds](https://developer.android.com/reference/android/app/AlarmManager#setAndAllowWhileIdle(int,%20long,%20android.app.PendingIntent)). Sending a prayer fits in that. Set the next alarm at each wake, and again on `BOOT_COMPLETED`, since [a restart clears alarms](https://developer.android.com/develop/background-work/services/alarms).
- **Exact alarms are not needed.** An inexact one can come an hour or so late, and a leaf has 11 hours. `SCHEDULE_EXACT_ALARM` is denied by default on new installs since Android 13, and Google Play limits who may use `USE_EXACT_ALARM` ([alarms](https://developer.android.com/develop/background-work/services/alarms)).
- **WorkManager** is a good second path. A periodic job [runs at a time the system picks](https://developer.android.com/develop/background-work/background-tasks/persistent/getting-started/define-work). Use both, and skip the send when the round is already done.
- **The app nobody opens.** This is the real difficulty. Android puts apps into [standby buckets](https://developer.android.com/topic/performance/appstandby) by how much they are used. In the *rare* bucket background network access is off, and an app not used for 8 days can fall to *restricted*, with one alarm a day ([limits by bucket](https://developer.android.com/topic/performance/power/power-details)). One wake a day is too few. An app the user sets to **Unrestricted** battery use is free of these limits, and an app with an active widget is kept out of *restricted*. So ask the user for that setting and explain why, and consider a widget. Google Play restricts apps that open the [exemption request](https://developer.android.com/training/monitoring-device-state/doze-standby#support_for_other_use_cases) directly.
- **A foreground service** is more than a sender needs. For a node that stays connected, Android 14 and later want a declared [service type](https://developer.android.com/develop/background-work/services/fgs/service-types), and `dataSync` is [limited to 6 hours a day](https://developer.android.com/develop/background-work/services/fgs/timeout) from Android 15.
- Phone makers add limits of their own, so test on several phones.

To try it: `adb shell dumpsys deviceidle force-idle` starts Doze, and `adb shell am set-standby-bucket PACKAGE rare` sets the bucket.

## iOS in the background

An iOS app cannot promise a wake a round. It can only ask.

- **BGAppRefreshTask** gives the app up to [30 seconds](https://developer.apple.com/documentation/backgroundtasks/choosing-background-strategies-for-your-app), enough for a prayer, at a time the system picks. `earliestBeginDate` is a lower limit: the system ["doesn't guarantee launching the task at the specified date, but only that it won't begin sooner"](https://developer.apple.com/documentation/backgroundtasks/bgtaskrequest/earliestbegindate). Nothing in the documentation says how many wakes a day to expect.
- **Background push** needs a server that sends it through Apple. Apple treats it as low priority, [does not guarantee delivery](https://developer.apple.com/documentation/usernotifications/pushing-background-updates-to-your-app), and drops it when the user has force-quit the app. The server would also hold a list of the phones it wakes, which 333 itself has no need of.
- **BGContinuedProcessingTask** is for [work the user starts](https://developer.apple.com/documentation/backgroundtasks/bgcontinuedprocessingtask) in the app and watches finish. It does not wake an app.

So ask for a refresh at every opportunity, send whenever the app is opened, and show plainly when the last prayer went out and by when the next is due. A local notification a few hours before a round is lost lets the user open the app in time. Opening it once every 11 hours is enough without any background wake. For a name that has to keep praying whatever the phone does, use one of the ways below.

## Praying while the app is closed

- **A worker.** [`site/worker.mjs`](../../site/worker.mjs) makes a name and about three years of its prayers, and puts them on a service that runs code on a schedule, such as Cloudflare Workers. No key goes there. The app can do the same with the files `kit::make` returns: the worker reads the same `kit.json` and `kit.bin`. [These steps](../../site/ai/worker.md) show how it is put up.
- **A node at home.** 333 Standard, 333-nano or an ESP32-S3 board with nano zero prays all day, and the phone shows how it is doing. The node's own API (section 10) answers only on its computer, so the app cannot ask it over the network. It can watch the node's name as any other node would, by connecting to the network and pinning that name.
- **Both.** One name can run in two places. The leaf of a round is the same value wherever it is made, so a phone and a worker with the same files do not disturb each other: whichever comes first makes the name present.

## Checking your work

**Test vectors.** [v3/spec/vectors](../../v3/spec/vectors) holds inputs and expected outputs as plain text. If you write the protocol yourself, compute the same outputs. `v1.txt` (hashes, signatures, chains, frames), `nodes.txt` and `bridge.txt` cover a sender; `entry.txt`, `sample.txt`, `tags.txt`, `modules.txt` and `archive.txt` cover the rest. To make files of your own and have the Rust code check them:

```sh
cd v3
cargo run --release -p n333-conform -- check spec/vectors/v1.txt
```

**A network of your own.** Do not test on the main network. Build a 333-nano that is not tied to it, and give it short rounds:

```sh
cd v3
cargo build --release -p n333-nano --features lab
printf 333 > /tmp/333.txt
IP=192.168.0.10   # this computer, as the phone reaches it
N="target/release/333-nano --home /tmp/lab-a"
$N --epoch-seconds 60 --listen $IP:3333 --no-default-sources --no-mainline --no-nearby --direct begin /tmp/333.txt
$N run
```

In another terminal, the same `$N invite` prints an address for the app, and `$N status` lists every name it has seen with the rounds it was present and absent. The one marked `you` is this network's genesis. The app has to use the same round length and that genesis. The round length is part of the Hello, so this network and the main one never mix. With 60-second rounds, a night is more than 333 of them.

`n333-lab` ([v3/crates/lab](../../v3/crates/lab)) runs whole networks of real nodes on one Linux computer; its `worker` scene is the one closest to a phone.

## Names and backups

The backup is 32 bytes, shown as text that starts with `333backup`, in groups of four characters. Spaces and capitals do not matter when it is read. Every official program shows and takes this same text (sections 4.1 and 4.3).

- **From the app to a computer.** Show the backup. `333-nano restore` and 333 Standard run the same name from it, and its history stays. This works when the app makes its document from the backup as sections 12.2 and 12.5 say; `kit::make` does. It also needs the name to have been seen: the restore finds the document on the network.
- **A restore moves the name to a new key.** What the phone still holds stops being recognised once the other nodes hear of it, so tell the user to choose one or the other. A name can be restored 30 times.
- **From a computer to the app.** The app has to do the restore of section 4.3 itself: find the name's document on the network and sign a recovery. `kit::make` does not do this; it always makes a new name.
- **Two machines at once** without a restore need the node's files, not its backup: `333-nano node copy FILE` writes them (section 4.2). In 333 Standard it is a button under My nodes.

Whoever has the backup has the name. Keep it out of logs, analytics and screenshots, and out of cloud backups the user did not choose.

## Publishing it

- **The code** is under [Apache-2.0](../../LICENSE). You may use it in a free or paid app, open or closed. Include the licence text and the [NOTICE](../../NOTICE), and say which files you changed. The libraries it uses have notices of their own, in [THIRD-PARTY.md](../../v3/THIRD-PARTY.md).
- **`333.txt`** is in the public domain under the Unlicense.
- **The name and the logo.** Apache-2.0 gives no right to the project's names and marks beyond what describing the origin of the work needs (section 6), and nothing in this repository grants more. Give the app a name and an icon of its own, and say what it is for, such as "a node for the 333 network". Do not present it as an official app.
- **The stores** decide for themselves. Read their rules on background work and on what an app must declare before you build around either.

If something here is missing or wrong, or the specification left you guessing, open an issue in [this repository](https://github.com/needmoretruth/333/issues).
