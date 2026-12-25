//! Beside a node: the kits it was brought, one prayer of each a round, and the
//! requests it makes of the other computer (spec/offline.md 5 to 7).

use crate::own::{Own, ask, network};
use crate::pack::{Pack, word};
use crate::say::{Said, Trouble};
use crate::{answer, files};
use n333_modkit::link::Order;
use n333_modkit::{Link, Registry};
use n333_offline::ask::{Ask, Wish};
use n333_offline::kit;
use n333_rules::epoch_at;
use n333_run_std::{Home, unix_now};
use n333_wire::{Identity, hex};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

/// What a request's file ends in.
const END: &str = "333ask";
/// The key of a kit in this module's state.
const KIT: &str = "kit";
/// How often the module looks whether a round began or a file came.
const LOOK: Duration = Duration::from_secs(2);
/// How often it looks whether prayers end soon.
const REMIND: Duration = Duration::from_mins(10);

/// A kit in use.
struct Held {
    read: kit::Read,
    /// When its file came here: another one replaces it.
    came: SystemTime,
    /// The round its prayer went out in.
    prayed: Option<u64>,
    /// What it stands at, in a word.
    now: &'static str,
}

/// The kits in use, and what the backup signed that came with them.
#[derive(Default)]
struct Kits {
    held: BTreeMap<Identity, Held>,
    /// The round the records went to the node in: they go again each round until it
    /// has them all, as it may not know the name yet.
    handed: Option<u64>,
    settled: bool,
}

impl Kits {
    /// Reads the kits that came since and lets go of those that went.
    fn follow(&mut self, home: &Path) {
        let there = files::kits(home);
        self.held.retain(|id, _| there.iter().any(|(t, _)| t == id));
        for (id, came) in there {
            if self.held.get(&id).is_none_or(|h| h.came != came)
                && let Some(read) = files::kit(home, &id)
            {
                self.held.insert(id, Held { read, came, prayed: None, now: "waiting" });
                (self.handed, self.settled) = (None, false);
            }
        }
    }
}

/// The local API's request for the prayer of `epoch`.
fn pray(k: &kit::Read, epoch: u64, fresh: bool) -> Option<String> {
    let p = k.prayer(epoch)?;
    let next = p.next.map_or_else(|| "-".into(), |v| hex::encode(&v));
    Some(format!("pray {} {epoch} {} {next} {}{}", k.identity.text(), hex::encode(&p.value), hex::encode(&p.address), if fresh { " fresh" } else { "" }))
}

/// The word for what a node answered to a prayer.
fn answered(said: Option<&str>) -> &'static str {
    match said.map(str::trim) {
        Some("prayed") => "praying",
        Some("refused retired") => "ended",
        Some("refused moved") => "moved",
        Some("refused key") => "key",
        Some("refused bad") => "bad",
        _ => "waiting",
    }
}

/// What a kit is by the clock alone, when it holds no prayer of `epoch`.
fn by_clock(k: &kit::Read, epoch: u64) -> Option<&'static str> {
    if epoch >= k.end() {
        Some("over")
    } else if epoch < k.first {
        Some("ahead")
    } else {
        None
    }
}

/// Hands the node every record the backup signed that came here, until it has all.
async fn hand(home: &Path) -> bool {
    let mut all = true;
    for r in files::records(home) {
        all &= ask(home, &format!("take {} {}", r.kind, hex::encode(&r.bytes))).await.is_some_and(|a| a.trim() == "taken");
    }
    all
}

/// The days before a kit ends that its user hears of it, each once.
const EARLY: [u64; 3] = [30, 7, 0];

/// How many of [`EARLY`] have come for what ends at `until`.
fn near(until: u64, now: u64) -> usize {
    EARLY.iter().filter(|days| until <= now + *days * 86_400).count()
}

/// Has 333 Standard show a notice of the system when prayers here end soon: `prayers`
/// are the names and when theirs end. A plain nano says it in its status.
fn remind(home: &Path, prayers: &[(String, u64)]) {
    let (path, now) = (files::data(home).join("told"), unix_now());
    let told = std::fs::read_to_string(&path).unwrap_or_default();
    // What was told of a kit is not of the one that came in its place.
    let due: Vec<String> = prayers.iter().filter(|(_, until)| near(*until, now) > 0).map(|(n, until)| format!("{n} {until} {}\n", near(*until, now))).collect();
    let new = due.iter().any(|line| !told.contains(line.as_str()));
    let due = due.concat();
    if due == told || files::folder(&files::data(home)).is_err() || files::put(&path, due.as_bytes()).is_err() || !new {
        return;
    }
    let beside = |nano: std::ffi::OsString| Path::new(&nano).with_file_name(n333_modkit::os::program_name("333-standard"));
    if let Some(standard) = std::env::var_os(n333_modkit::NANO).map(beside).filter(|p| p.is_file()) {
        n333_modkit::os::outlive(&standard, home, "--prayers");
    }
}

/// Beside the node until it says stop.
pub(crate) async fn tend(link: &mut Link, home: &Path) {
    let mut kits = Kits::default();
    let mut told: Option<Vec<(&str, String)>> = None;
    let mut reminded: Option<Instant> = None;
    loop {
        let net = network(home).map_or(0, |(net, _)| net);
        let epoch = if net == 0 { 0 } else { epoch_at(unix_now(), net) };
        kits.follow(home);
        if !kits.settled && kits.handed != Some(epoch) {
            kits.settled = hand(home).await;
            kits.handed = Some(epoch);
        }
        for h in kits.held.values_mut().filter(|h| h.prayed != Some(epoch)) {
            if let Some(word) = by_clock(&h.read, epoch) {
                h.now = word;
                continue;
            }
            let fresh = h.came.elapsed().map_or(true, |e| e.as_secs() < 2 * u64::from(net));
            let Some(line) = pray(&h.read, epoch, fresh) else { continue };
            h.now = answered(ask(home, &line).await.as_deref());
            // A node that does not know yet is asked again; a kit no node takes, once a round.
            h.prayed = (h.now != "waiting").then_some(epoch);
        }
        let mut state = vec![("ready", "1".to_string())];
        // The name is in the value: a key of a frame has room for 32 characters.
        state.extend(kits.held.iter().map(|(id, h)| (KIT, format!("{} {} {} {}", id.text(), h.now, h.read.end().saturating_mul(u64::from(net)), h.read.made))));
        if told.as_ref() != Some(&state) {
            let lines: Vec<(&str, &str)> = state.iter().map(|(k, v)| (*k, v.as_str())).collect();
            if link.state(&lines).await.is_err() {
                return;
            }
            told = Some(state);
        }
        if reminded.is_none_or(|at| at.elapsed() >= REMIND) {
            reminded = Some(Instant::now());
            let ends: Vec<_> = kits.held.iter().map(|(id, h)| (id.text(), h.read.end().saturating_mul(u64::from(net)))).collect();
            let home = home.to_path_buf();
            let _ = tokio::task::spawn_blocking(move || remind(&home, &ends)).await;
        }
        tokio::select! {
            o = link.order() => match o {
                Order::Stop => return,
                Order::Ask => told = None,
            },
            () = tokio::time::sleep(LOOK) => {}
        }
    }
}

/// `list`: the names prayed for here from a file, and until when.
pub(crate) async fn list(home: &Path) -> Result<Said, Trouble> {
    let (net, _) = network(home)?;
    let status = ask(home, "status").await;
    let mut said = Said::default();
    for (id, _) in files::kits(home) {
        let Some(k) = files::kit(home, &id) else { continue };
        let line = status
            .as_deref()
            .and_then(|s| s.lines().find_map(|l| l.strip_prefix(&format!("module-value {} {KIT} {} ", crate::MODULE, id.text()))?.split(' ').next()));
        let now = line.or(by_clock(&k, epoch_at(unix_now(), net))).unwrap_or("off");
        said.push("prayers", format!("{} {now} {}", id.text(), k.end().saturating_mul(u64::from(net))));
    }
    if let Some(own) = Own::of(home).await.ok().filter(Own::ended) {
        said.push("ended", own.name().text());
    } else if Home::new(home.to_path_buf()).offline() {
        said.push("offline", answer::until(home).map_or_else(String::new, |(until, of_now)| format!("{until}{}", if of_now { "" } else { " old" })));
    }
    Ok(said)
}

/// Whether the prayers and answers of `p` can be taken in here, and if not why.
fn judge(home: &Path, p: &Pack) -> Result<(), Trouble> {
    let (net, genesis) = network(home)?;
    if Home::new(home.to_path_buf()).offline() {
        return Err(Trouble::new("for-the-other", ""));
    }
    let now = epoch_at(unix_now(), net);
    for k in p.reads() {
        if k.net != net || genesis.is_some_and(|g| g != k.genesis) {
            return Err(Trouble::new("other-network", ""));
        }
        if k.first > now + 1 {
            return Err(Trouble::new("clock", k.made));
        }
        if k.end() <= now {
            return Err(Trouble::new("over", k.end().saturating_mul(u64::from(net))));
        }
        if let Some(had) = files::kit(home, &k.identity) {
            if had.made == k.made {
                return Err(Trouble::new("again", k.identity.text()));
            }
            if had.made > k.made {
                return Err(Trouble::new("older", k.identity.text()));
            }
        }
    }
    let known = files::records(home);
    if p.kits.is_empty() && p.records.iter().all(|r| known.contains(r)) {
        return Err(Trouble::new("again", ""));
    }
    Ok(())
}

/// What a file of prayers or an answer says.
pub(crate) fn look(home: &Path, p: &Pack) -> Said {
    let mut said = Said::one("kind", if p.answer.is_some() { "answer" } else { "prayers" });
    if let Some(a) = &p.answer {
        said.push("wish", word(a.wish));
        a.was.iter().for_each(|w| said.push("was", w.text()));
    }
    for k in p.reads() {
        said.push("prayers", format!("{} {} {}", k.identity.text(), k.made, k.end().saturating_mul(u64::from(k.net))));
    }
    match judge(home, p) {
        Ok(()) => said.push("act", "take"),
        Err(t) => said.trouble(t),
    }
    said
}

/// Takes a file of prayers or an answer in: the node gets what the backup signed, and
/// prays from now on.
pub(crate) async fn take(home: &Path, p: &Pack) -> Result<Said, Trouble> {
    judge(home, p)?;
    let (net, _) = network(home)?;
    files::folder(&files::data(home))?;
    // First of all in the files: a node that is off, or goes off now, has it later.
    files::keep_records(home, &p.records)?;
    let runs = ask(home, "status").await.is_some();
    if runs {
        for r in &p.records {
            if ask(home, &format!("take {} {}", r.kind, hex::encode(&r.bytes))).await.as_deref().map(str::trim) == Some("refused") {
                return Err(Trouble::new("refused", ""));
            }
        }
    }
    let mut said = p.answer.as_ref().map_or_else(Said::default, |a| Said::one("answered", word(a.wish)));
    let epoch = epoch_at(unix_now(), net);
    for k in p.reads() {
        let line = pray(&k, epoch, true).filter(|_| runs);
        let now = match &line {
            Some(l) => answered(ask(home, l).await.as_deref()),
            None => "waiting",
        };
        if matches!(now, "ended" | "moved" | "key" | "bad") {
            return Err(Trouble::new(if now == "key" { "old-key" } else { now }, k.identity.text()));
        }
        said.push("prayers", format!("{} {now} {}", k.identity.text(), k.end().saturating_mul(u64::from(net))));
    }
    for k in &p.kits {
        files::keep_kit(home, k)?;
    }
    for old in p.answer.iter().flat_map(|a| &a.was).filter(|w| p.kits.iter().all(|k| k.identity != **w)) {
        if files::drop_kit(home, old) {
            let _ = ask(home, &format!("leave {}", old.text())).await;
        }
        said.push("left", old.text());
    }
    let reg = Registry::of_home(home);
    let here = reg.modules().is_ok_and(|m| m.iter().any(|m| m.name == crate::MODULE));
    if here && reg.set_off(crate::MODULE, false).unwrap_or(false) {
        let _ = ask(home, "reload").await;
    }
    said.push("node", if runs { "on" } else { "off" });
    said.push("module", if here { "on" } else { "missing" });
    // This computer's own name, whose keys are of no use here from now on.
    if own_name_went(home, p).await {
        said.push("own", "went");
    }
    Ok(said)
}

/// Whether `p` answers a wish to sign for this home's own name on the other computer.
async fn own_name_went(home: &Path, p: &Pack) -> bool {
    match Own::of(home).await {
        Ok(own) => p.answer.is_some() && !own.ended() && own.local().is_none() && p.kits.iter().any(|k| k.identity == own.name()),
        Err(_) => false,
    }
}

/// `drop`: prays for `id` here no longer.
pub(crate) async fn leave(home: &Path, id: &Identity) -> Result<Said, Trouble> {
    if !files::drop_kit(home, id) {
        return Err(Trouble::new("not-here", id.text()));
    }
    let _ = ask(home, &format!("leave {}", id.text())).await;
    Ok(Said::one("left", id.text()))
}

/// `ask`: a request to the computer that has the backup, about `of`, a name prayed for
/// here, or this home's own.
pub(crate) async fn request(home: &Path, wish: Wish, of: Option<Identity>, out: Option<&Path>) -> Result<Said, Trouble> {
    if Home::new(home.to_path_buf()).offline() {
        return Err(Trouble::new("ask-there", ""));
    }
    let (net, genesis, documents, records) = match of {
        None => {
            let own = Own::of(home).await?;
            if own.ended() {
                return Err(Trouble::new("ended", own.name().text()));
            }
            (own.net, own.genesis, own.documents, own.records)
        }
        Some(id) => {
            let own = Own::guest(home, &id).await?;
            (own.net, own.genesis, own.documents, own.records)
        }
    };
    let name = documents.first().map(|(d, _)| d.identity()).unwrap_or(Identity([0; 32]));
    let ask = Ask::new(answer::number(), wish, unix_now(), (net, genesis), &documents, records);
    let short: String = name.text().trim_start_matches('3').chars().take(6).collect();
    let out = files::place(out, &format!("request-{short}-{}.{END}", crate::say::day(unix_now())));
    files::put(&out, &ask.to_bytes())?;
    Ok(Said::one("request", out.display()).with("wish", word(wish)).with("name", name.text()))
}
