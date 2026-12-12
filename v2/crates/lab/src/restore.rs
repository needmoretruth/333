//! Running an identity again from its backup alone after its node folder is
//! lost (`n333-lab restore OLD NEW DIR`, spec/stable.md 4.3).
//!
//! `a` begins on the release before bridges (`OLD`), `b`, `c` and `v` join
//! (`v`'s document is of version 1); all then run `NEW`, and `o` joins on it
//! (version 2) and adds a second node in its process. Each owner's folder is
//! then copied to a thief's host (`x` for `v`, `y` for `o`) and deleted whole;
//! `333-nano restore` with nothing but the backup runs the same names again on
//! a new folder, and `a`, `b`, `c` count them again. The thief's copy runs
//! beside it: the run shows whether the others still count the copy alone.
//! Then a release names a switch, every identity crosses to new names in suite
//! 2, and both owners lose their folders and restore again.

use crate::netns::{LAN, open_host};
use crate::run::{Run, pause};
use crate::scene::NO_DEFAULTS;
use std::io;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Epoch length of the lab network, in seconds.
const EPOCH: u64 = 20;
/// The scene's chain height (a node's default is 20).
const HEIGHT: u8 = 12;

/// The longest a step waits, in seconds.
const LIMIT: u64 = 300;

/// The hosts: name and last address byte.
const HOSTS: [(&str, u8); 7] = [("a", 11), ("b", 12), ("c", 13), ("v", 14), ("o", 15), ("x", 16), ("y", 17)];

/// The run; `Err` only for a broken lab or a step that never happened.
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn restore_run(old: &str, new: &str, dir: &Path) -> io::Result<()> {
    let mut run = Run::new(old, dir)?;
    let result = scene(&mut run, new);
    run.stop();
    result
}

/// One owner of the scene: its node, the thief's host, the names it runs on
/// now and its listening address.
struct Owner {
    node: usize,
    thief: &'static str,
    names: Vec<String>,
    last: u8,
}

fn epoch_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) / EPOCH
}

fn shown(t: Option<f64>) -> String {
    t.map_or_else(|| format!("not within {LIMIT} s"), |s| format!("{s:.1} s"))
}

fn short(id: &str) -> &str {
    id.get(..12).unwrap_or(id)
}

/// Seconds until `check` holds, if within [`LIMIT`].
fn until(check: impl Fn() -> bool) -> Option<f64> {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(LIMIT) {
        if check() {
            return Some(t.elapsed().as_secs_f64());
        }
        pause(1);
    }
    None
}

/// The PRESENT count of each of `names` at each of `watchers`: `[at][of]`.
fn presents(run: &Run, watchers: &[usize], names: &[String]) -> Vec<Vec<u32>> {
    watchers.iter().map(|&w| names.iter().map(|id| run.present(w, id).unwrap_or(0)).collect()).collect()
}

/// How much the counts of `names` at `watchers` grew over `epochs` epochs.
fn grown(run: &Run, watchers: &[usize], names: &[String], epochs: u64, what: &str) -> bool {
    let before = presents(run, watchers, names);
    pause(EPOCH * epochs);
    let after = presents(run, watchers, names);
    let grew: Vec<Vec<u32>> = after.iter().zip(&before).map(|(a, b)| a.iter().zip(b).map(|(x, y)| x.saturating_sub(*y)).collect()).collect();
    println!("RESTORE {what}: PRESENT of {:?} at a, b, c grew by {grew:?} over {epochs} epochs", names.iter().map(|n| short(n)).collect::<Vec<_>>());
    grew.iter().flatten().all(|g| *g > 0)
}

/// Whether every one of `watchers` counts every one of `names` present.
fn counted(run: &Run, watchers: &[usize], names: &[String]) -> bool {
    watchers.iter().all(|&w| names.iter().all(|id| run.present(w, id).is_some_and(|p| p >= 1)))
}

/// The names node `i` runs itself, from its local API.
fn own_names(run: &Run, i: usize) -> Vec<String> {
    crate::nodes::rows_local(run, i)
}

/// The process running the node in `home` (after a command that started it
/// again under a new number).
fn repid(run: &mut Run, i: usize) {
    let home = run.home(i);
    if let Some(n) = run.nodes.get_mut(i) {
        n.pid = crate::nodes::running(&home);
    }
}

/// The owner's computer loses its folder: a thief has copied it first (its
/// host's own address in the copy's settings); the owner's node stops and its
/// folder is deleted whole. Returns the thief's node, started.
fn lose(run: &mut Run, owner: &Owner) -> io::Result<usize> {
    run.halt(owner.node)?;
    let (from, to) = (run.home(owner.node), run.dir.join(owner.thief));
    let _ = std::fs::remove_dir_all(&to);
    crate::rotate::copy_home(&from, &to)?;
    let last = HOSTS.iter().find(|h| h.0 == owner.thief).map_or(0, |h| h.1);
    let settings = std::fs::read_to_string(to.join("settings"))?;
    std::fs::write(to.join("settings"), settings.replace(&format!("{LAN}.{}:", owner.last), &format!("{LAN}.{last}:")))?;
    std::fs::remove_dir_all(&from)?;
    println!("RESTORE {}'s folder deleted whole; a copy of it on {}", run.name(owner.node), owner.thief);
    let id = owner.names.first().cloned().unwrap_or_default();
    match run.nodes.iter().position(|n| n.name == owner.thief) {
        Some(t) => {
            run.resume(t, &[])?;
            Ok(t)
        }
        None => run.adopt(owner.thief, &id),
    }
}

/// The owner types the backup into `333-nano restore` on an empty folder
/// (holding only the release's settings line `extra`) and starts the node.
fn restore(run: &mut Run, owner: &Owner, invite: &str, extra: &str) -> io::Result<f64> {
    let home = run.home(owner.node);
    std::fs::create_dir_all(&home)?;
    if !extra.is_empty() {
        std::fs::write(home.join("settings"), extra)?;
    }
    let backup = run.nodes.get(owner.node).map(|n| n.backup.clone()).unwrap_or_default();
    let (epoch, listen) = (EPOCH.to_string(), format!("{LAN}.{}:3333", owner.last));
    let name = run.name(owner.node).to_string();
    let t = Instant::now();
    let args = ["--epoch-seconds", &epoch, NO_DEFAULTS, "--no-nearby", "--listen", &listen, "restore", invite];
    run.nano_input(&name, &home, &args, &format!("{backup}\n"))?;
    let took = t.elapsed().as_secs_f64();
    run.resume(owner.node, &[])?;
    let names = own_names(run, owner.node);
    println!(
        "RESTORE {name} restored in {took:.0} s and runs {:?} (before: {:?})",
        names.iter().map(|n| short(n)).collect::<Vec<_>>(),
        owner.names.iter().map(|n| short(n)).collect::<Vec<_>>()
    );
    Ok(took)
}

/// One lost folder, restored; then the copy alone. `moved` says whether the
/// restore moves the identity to a new key (all but a version 1 document).
fn case(run: &mut Run, w: &[usize], owner: &Owner, invite: &str, extra: &str, moved: bool) -> io::Result<()> {
    let label = run.name(owner.node).to_string();
    let thief = lose(run, owner)?;
    run.halt(thief)?;
    restore(run, owner, invite, extra)?;
    let same = own_names(run, owner.node);
    println!(
        "RESTORE {label} runs the same names again: {}",
        if same.iter().all(|n| owner.names.contains(n)) && same.len() == owner.names.len() { "yes" } else { "NO" }
    );
    if moved {
        let new_key = |i: usize| owner.names.iter().all(|id| run.row(i, id).is_some_and(|r| r.contains("new key since epoch")));
        println!("RESTORE a, b, c hold the move to a new key {}", shown(until(|| w.iter().all(|&i| new_key(i)))));
    }
    let again = grown(run, w, &owner.names, 2, &format!("{label} restored"));
    println!("RESTORE {label} counted again by a, b, c after the restore: {}", if again { "yes" } else { "NO" });
    // The copy of the lost folder, alone.
    run.resume(thief, &[])?;
    pause(EPOCH);
    run.halt(owner.node)?;
    let copy = grown(run, w, &owner.names, 3, &format!("copy of {label}'s lost folder alone"));
    println!("RESTORE the copy of {label}'s lost folder is counted: {}", if copy { "yes, it runs the same key" } else { "no, it fell quiet" });
    run.halt(thief)?;
    run.resume(owner.node, &[])?;
    Ok(())
}

/// `a` begins and `b`, `c`, `v` join on `OLD`; every node then runs `NEW`,
/// and `o` joins on it with two nodes.
fn network(run: &mut Run, new: &str) -> io::Result<(Vec<usize>, Owner, Owner, String)> {
    crate::netns::router(&run.dir)?;
    crate::netns::names(&run.dir, &[])?;
    for (name, last) in HOSTS {
        open_host(name, last)?;
    }
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let epoch = EPOCH.to_string();
    let base = ["--epoch-seconds", epoch.as_str(), NO_DEFAULTS, "--no-nearby"];
    // Short chains: a crossing costs about 15 s of one core at height 20 and
    // 2 s at 12 (then mostly its bridge signatures), the node stalls
    // meanwhile, and its crossings must reach the others by the epoch after
    // the switch: 40 s at 20 s epochs.
    for name in ["a", "b", "c", "v", "o"] {
        std::fs::create_dir_all(run.dir.join(name))?;
        std::fs::write(run.dir.join(name).join("settings"), format!("height {HEIGHT}\n"))?;
    }
    let a = run.node("a", &[&base[..], &["--listen", &format!("{LAN}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    let invite = crate::invite::invitation(run, a, false)?;
    let b = run.node("b", &[&base[..], &["--listen", &format!("{LAN}.12:3333"), "join", &invite]].concat())?;
    let c = run.node("c", &[&base[..], &["--listen", &format!("{LAN}.13:3333"), "join", &invite]].concat())?;
    let w = vec![a, b, c];
    let v = run.node("v", &[&base[..], &["--listen", &format!("{LAN}.14:3333"), "join", &invite]].concat())?;
    println!("RESTORE v (version 1, made by OLD) counted by a, b, c {}", shown(run.seen_by_all(&w, &run.id(v), LIMIT)));
    for i in [a, b, c, v] {
        run.halt(i)?;
    }
    run.bin = new.to_string();
    for i in [a, b, c, v] {
        run.resume(i, &[])?;
    }
    let o = run.node("o", &[&base[..], &["--listen", &format!("{LAN}.15:3333"), "join", &invite]].concat())?;
    run.nano(Some("o"), &run.home(o), &["node", "add"])?;
    repid(run, o);
    // The process started again with both nodes: wait until it answers so.
    let _ = until(|| own_names(run, o).len() == 2);
    let v = Owner { node: v, thief: "x", names: vec![run.id(v)], last: 14 };
    let o = Owner { names: own_names(run, o), node: o, thief: "y", last: 15 };
    println!("RESTORE o (version 2, made by NEW) runs {} nodes; a, b, c count them {}", o.names.len(), shown(until(|| counted(run, &w, &o.names))));
    Ok((w, v, o, invite))
}

/// A release names a switch; every node runs with it until all crossed.
/// Returns the settings line.
fn switch(run: &mut Run, w: &[usize], owners: &mut [&mut Owner]) -> io::Result<String> {
    let at = epoch_now() + 8;
    let line = format!("switch {at} 2\n");
    let all: Vec<usize> = w.iter().copied().chain(owners.iter().map(|o| o.node)).collect();
    for &i in &all {
        run.halt(i)?;
        let settings = run.home(i).join("settings");
        std::fs::write(&settings, format!("{}{line}", std::fs::read_to_string(&settings)?))?;
        run.resume(i, &[])?;
    }
    println!("RESTORE a release names the switch at epoch {at} (now {}); waiting for it", epoch_now());
    pause((at + 1).saturating_sub(epoch_now()) * EPOCH);
    let follow = |run: &Run, o: &Owner| -> Vec<String> { o.names.iter().map(|n| crate::switch::followed(run, o.node, n)).collect() };
    let crossed = |run: &Run| owners.iter().all(|o| follow(run, o).iter().zip(&o.names).all(|(now, was)| now != was));
    println!("RESTORE every owner crossed to new names {}", shown(until(|| crossed(run))));
    for o in owners.iter_mut() {
        let now = follow(run, o);
        println!(
            "RESTORE {} now runs {:?}, crossed from {:?}",
            run.name(o.node),
            now.iter().map(|n| short(n)).collect::<Vec<_>>(),
            o.names.iter().map(|n| short(n)).collect::<Vec<_>>()
        );
        o.names = now;
    }
    let names: Vec<String> = owners.iter().flat_map(|o| o.names.clone()).collect();
    println!("RESTORE a, b, c count the new names {}", shown(until(|| counted(run, w, &names))));
    Ok(line)
}

fn scene(run: &mut Run, new: &str) -> io::Result<()> {
    let (w, mut v, mut o, invite) = network(run, new)?;
    println!("RESTORE -- version 1 identity v, its folder lost");
    case(run, &w, &v, &invite, "", false)?;
    println!("RESTORE -- version 2 identity o with two nodes, its folder lost");
    case(run, &w, &o, &invite, "", true)?;
    let line = switch(run, &w, &mut [&mut v, &mut o])?;
    // `a` crossed too: an invitation names the node by its name, so the one
    // from before the switch leads nowhere now.
    let invite = crate::invite::invitation(run, w.first().copied().unwrap_or(0), false)?;
    println!("RESTORE -- after the crossing: v (born version 1), its folder lost");
    case(run, &w, &v, &invite, &line, true)?;
    println!("RESTORE -- after the crossing: o, its folder lost");
    case(run, &w, &o, &invite, &line, true)?;
    for i in [w.first().copied().unwrap_or(0), v.node, o.node] {
        run.nano(None, &run.home(i), &["status"])?;
    }
    Ok(())
}
