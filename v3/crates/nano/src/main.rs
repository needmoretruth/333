//! `333-nano`: begin a network or join one, run a node, look at it.

#![forbid(unsafe_code)]

mod catalog;
mod collide;
mod direct;
mod keep;
mod kill;
mod life;
mod manage;
mod name;
mod nodes;
mod recover;
mod rename;
mod reset;
mod restore;
mod service;
mod status;
mod tag;
mod uninstall;
mod vpn;

use catalog::say;
use keep::Keeper;
use n333_crypto::Backup;
use n333_engine::{Journal, Local, Platform};
use n333_modkit::kept::Place;
use n333_rules::epoch_at;
use n333_run_std::node::PINNED_GENESIS;
use n333_run_std::{Encrypt, Home, OsPlatform, Settings, open, run, unix_now};
use n333_wire::{Identity, NameFault, PIN_LEN, typed_pin};
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

/// The command line after the options.
#[derive(Default)]
struct Args {
    home: Option<Home>,
    listen: Option<String>,
    net: Option<u32>,
    /// Settings a new identity's home starts with (`--genesis`, `--seed`, ...).
    choices: Choices,
    /// Modules to add as a new identity is made, before its first address record (`--with tor`).
    with: Vec<String>,
    /// Whether connections are sealed (`--encrypt on|off|only`); saved in the settings.
    encrypt: Option<Encrypt>,
    /// The file `333-nano node copy` wrote on another computer (`--node FILE`):
    /// `join` and `enter` then make a node of that identity, not a new one.
    node: Option<PathBuf>,
    /// How many threes the new name is to start with (`--threes N`): more
    /// than three takes a search on every thread (spec/stable.md 4.4).
    threes: Option<u8>,
    /// How this computer connects, said as a name is made or brought here
    /// (`--vpn NAME`, `--direct`; Tor is `--with arti`).
    vpn: Option<String>,
    direct: bool,
    /// Where the backup of a name made or restored here is kept
    /// (`--backup computer|folder|none`).
    backup: Option<Place>,
    /// The new home is one kept without a network (spec/offline.md).
    offline: bool,
    /// `restore`: the documents of the name, from a file instead of the network.
    from: Option<PathBuf>,
    command: Vec<String>,
}

/// The entry sources and neighbour count the user chose on the command line.
#[derive(Default)]
struct Choices {
    genesis: Option<String>,
    neighbours: Option<usize>,
    /// Windows of what the node saw it keeps past its count (`--history N`).
    history: Option<u32>,
    no_nearby: bool,
    seeds: Vec<String>,
    meets: Vec<String>,
    mainline: Vec<String>,
    contacts: Option<String>,
    no_default_sources: bool,
    no_mainline: bool,
}

impl Args {
    fn home(&self) -> Home {
        self.home.clone().unwrap_or_else(|| Home::new(n333_modkit::os::user_home().map(|h| h.join(".333-nano")).unwrap_or_else(|| PathBuf::from(".333-nano"))))
    }
}

fn parse() -> Result<Args, String> {
    let mut it = std::env::args().skip(1);
    let mut a = Args::default();
    let usage = || say("usage", &[]);
    while let Some(w) = it.next() {
        let c = &mut a.choices;
        match w.as_str() {
            // Made whole: modules start in their own folders, where a home
            // named from here would point at nothing.
            "--home" => a.home = Some(Home::new(it.next().map(|h| std::path::absolute(&h).unwrap_or_else(|_| PathBuf::from(h))).ok_or_else(usage)?)),
            "--listen" => a.listen = Some(it.next().ok_or_else(usage)?),
            "--epoch-seconds" => a.net = Some(it.next().and_then(|n| n.parse().ok()).ok_or_else(usage)?),
            "--genesis" => c.genesis = Some(Identity::typed(&it.next().ok_or_else(usage)?).map_err(name_fault)?.text()),
            "--neighbours" => c.neighbours = Some(it.next().and_then(|n| n.parse().ok()).ok_or_else(usage)?),
            "--history" => c.history = Some(it.next().and_then(|n| n.parse().ok()).ok_or_else(usage)?),
            "--no-nearby" => c.no_nearby = true,
            "--seed" => c.seeds.push(it.next().ok_or_else(usage)?),
            "--meet" => c.meets.push(it.next().ok_or_else(usage)?),
            "--mainline" => c.mainline.push(it.next().ok_or_else(usage)?),
            "--contacts" => c.contacts = Some(it.next().ok_or_else(usage)?),
            "--no-default-sources" => c.no_default_sources = true,
            "--no-mainline" => c.no_mainline = true,
            "--with" => a.with.push(it.next().ok_or_else(usage)?),
            "--encrypt" => a.encrypt = Some(it.next().as_deref().and_then(Encrypt::parse).ok_or_else(usage)?),
            "--node" => a.node = Some(it.next().map(PathBuf::from).ok_or_else(usage)?),
            "--threes" => a.threes = Some(it.next().as_deref().and_then(name::parse).ok_or_else(|| say("name.bad_threes", &[]))?),
            "--vpn" => a.vpn = Some(it.next().ok_or_else(usage)?),
            "--direct" => a.direct = true,
            "--offline" => a.offline = true,
            "--from" => a.from = Some(it.next().map(PathBuf::from).ok_or_else(usage)?),
            "--backup" => a.backup = Some(it.next().as_deref().and_then(Place::parse).ok_or_else(|| say("backup.places", &[]))?),
            _ => a.command.push(w),
        }
    }
    if a.direct && (a.vpn.is_some() || a.with.iter().any(|m| transport_of(m).is_some())) {
        return Err(say("direct.one_way", &[]));
    }
    // Only a new name takes them: elsewhere they would be read and do nothing.
    if (a.direct || a.vpn.is_some() || a.backup.is_some() || a.offline || a.from.is_some())
        && !matches!(a.command.first().map(String::as_str), Some("begin" | "join" | "enter" | "restore"))
    {
        return Err(usage());
    }
    Ok(a)
}

/// The Tor module a `--with` word names: by its name or by its program's file.
fn transport_of(word: &str) -> Option<&'static str> {
    let file = std::path::Path::new(word).file_name()?.to_str()?;
    let name = file.strip_prefix(n333_modkit::PROGRAM_PREFIX).and_then(|n| n.split('-').next()).unwrap_or(file);
    n333_modkit::TRANSPORTS.into_iter().find(|t| *t == name)
}

pub(crate) fn io_error(what: &std::path::Path, e: &std::io::Error) -> String {
    say("error", &[&what.display().to_string(), &e.to_string()])
}

/// Saves the settings a home that has no identity yet starts with (the
/// command line's entry choices; `join` the invitation to join by), adds the
/// `--with` modules and takes the way the command line names; returns what
/// adding them said. Refused when the home already has an identity, and for a
/// name `used` before when nothing says how this computer connects.
fn prepare(args: &Args, join: Option<String>, used: bool) -> Result<String, String> {
    let home = &args.home();
    if let Some((_, inc)) = home.identities().map_err(|e| io_error(&home.dir, &e))?.first() {
        return Err(say("begin.exists", &[&inc.identity().text()]));
    }
    let mut s = home.settings().map_err(|e| io_error(&home.dir, &e))?;
    let c = &args.choices;
    s = Settings { net: args.net.unwrap_or(s.net), listen: args.listen.clone().or(s.listen), join, genesis: c.genesis.clone().or(s.genesis), ..s };
    s.neighbours = c.neighbours.unwrap_or(s.neighbours);
    s.history = c.history.unwrap_or(s.history);
    s.nearby = s.nearby && !c.no_nearby;
    s.seeds.extend(c.seeds.iter().cloned());
    s.meets.extend(c.meets.iter().cloned());
    s.mainline.extend(c.mainline.iter().cloned());
    s.contacts = c.contacts.clone().or(s.contacts);
    s.default_sources = s.default_sources && !c.no_default_sources;
    s.mainline_dht = s.mainline_dht && !c.no_mainline;
    s.encrypt = args.encrypt.unwrap_or(s.encrypt);
    home.save_settings(&s).map_err(|e| io_error(&home.dir, &e))?;
    let _ = n333_modkit::os::make_private_dir(&home.dir);
    if args.offline {
        // Before anything else is made: no node of it ever starts.
        home.set_offline(true).map_err(|e| io_error(&home.dir, &e))?;
    }
    if home.offline() {
        return with_modules(args);
    }
    if args.direct {
        direct::choose(home)?;
    }
    if let Some(name) = &args.vpn {
        vpn::choose(home, name, false)?;
    }
    let added = with_modules(args)?;
    if used {
        direct::chosen_for_a_used_name(home)?;
    }
    Ok(added)
}

/// Makes a new identity from a new backup in the home and stores its presence
/// chain; returns its text, followed by what adding the `--with` modules said
/// and the backup, with where it is kept (`crate::keep`). `file` is `333.txt` for a new network, none when
/// joining one. With `--node FILE` it makes a node of the identity in FILE
/// instead (`crate::nodes`): no new identity, no backup.
fn new_identity(args: &Args, join: Option<String>, file: Option<&[u8]>) -> Result<(String, String), String> {
    let added = prepare(args, join, args.node.is_some())?;
    let home = &args.home();
    let s = home.settings().map_err(|e| io_error(&home.dir, &e))?;
    if let Some(file) = &args.node {
        let from = nodes::read(file)?;
        let node = nodes::make(home, &from, args.threes)?;
        return Ok((from.inception.identity().text(), added + "\n\n" + &say("node.made", &[&node]) + &direct::first_way(home)?));
    }
    let backup = Backup::from_bytes(OsPlatform::default().random());
    let epoch = epoch_at(unix_now(), s.net);
    let suite = n333_engine::Switch::suite_at(n333_run_std::node::switch_of(home, &s), epoch);
    let unnamed = Local::unnamed_from(&backup, epoch, s.height, suite);
    let (nonce, found) = name::find(&home.dir, &unnamed, epoch, args.threes.unwrap_or(0))?;
    let (local, upper) = unnamed.named(nonce).ok_or_else(|| say("no_identity", &[]))?;
    // Its way before its name: a name in a home that says no way is one brought there.
    let said = if home.offline() { String::new() } else { direct::first_way(home)? };
    // Before the name is: a name whose backup went nowhere could not be shown it again.
    let kept = Keeper::of(home).settle(&backup, &local.id.text(), args.backup);
    home.save_identity(local.seed(), &local.inception, local.roots()).map_err(|e| io_error(&home.dir, &e))?;
    let text = local.id.text();
    // A network begun here is the one this home runs, not the one the program was
    // built to enter: without this line `begin` was refused by every release.
    if file.is_some() {
        let s = Settings { genesis: s.genesis.clone().or_else(|| Some(text.clone())), ..s };
        home.save_settings(&s).map_err(|e| io_error(&home.dir, &e))?;
    }
    let mut engine = open(home).map_err(|e| io_error(&home.dir, &e))?;
    engine.journal_mut().put(&Local::chain_key(&local.id, 0), &upper);
    if let Some(f) = file
        && !engine.make_genesis(f)
    {
        return Err(say("begin.bad_file", &[]));
    }
    Ok((text, found + &added + "\n\n" + &say("backup.show", &[&recover::shown(&backup)]) + "\n" + &kept + &said))
}

/// Starts a new network; `file` is the path of `333.txt`, which the program does
/// not carry (it checks the file against the hash it holds).
fn begin(args: &Args, file: &str) -> Result<String, String> {
    let bytes = fs::read(file).map_err(|_| say("begin.no_file", &[file]))?;
    if !n333_msg::is_the_file(&bytes) {
        return Err(say("begin.bad_file", &[]));
    }
    new_identity(args, None, Some(&bytes)).map(|(id, added)| say("begin.done", &[&id]) + &added)
}

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread().enable_io().enable_time().build().map_err(|e| e.to_string())
}

/// An invitation as it is saved: `PIN@ADDRESS`, whatever spaces and capitals it
/// was typed with.
fn invitation(typed: &str) -> Result<String, String> {
    let invite: String = typed.split_whitespace().collect();
    let (pin, addr) = invite.split_once('@').filter(|(_, a)| dialable(a)).ok_or_else(|| say("join.bad_invite", &[]))?;
    let pin = typed_pin(pin).map_err(|e| match e {
        NameFault::Length(n) => say("join.bad_pin", &[&n.to_string(), &PIN_LEN.to_string()]),
        e => name_fault(e),
    })?;
    Ok(format!("{pin}@{addr}"))
}

/// What is wrong with a name the user typed.
pub(crate) fn name_fault(e: NameFault) -> String {
    match e {
        NameFault::Start => say("name.bad_start", &[]),
        NameFault::Letter(c) => say("name.bad_letter", &[&c.to_string()]),
        NameFault::Length(n) => say("name.bad_length", &[&n.to_string()]),
    }
}

/// Makes a new identity that enters the network of a known genesis without an
/// invitation, through the entry sources the user chose.
fn enter(args: &Args) -> Result<String, String> {
    check_entry(args)?;
    let earlier = earlier(args);
    let done = if args.offline || args.home().offline() { "enter.offline" } else { "enter.done" };
    new_identity(args, None, None).map(|(id, added)| say(done, &[&id]) + &added + &earlier)
}

/// The names whose backup this computer already had when a new one was asked
/// for, and the command that runs one of them instead, connected the same way:
/// whoever deleted the node's folder may have meant to go on with theirs.
/// Nothing for a further node of a name.
fn earlier(args: &Args) -> String {
    let home = args.home();
    let names: Vec<String> = Keeper::of(&home).names().into_iter().map(|(n, ..)| n).collect();
    if names.is_empty() || args.node.is_some() {
        return String::new();
    }
    let quoted = |w: &str| if w.contains(' ') { format!("\"{w}\"") } else { w.to_string() };
    let mut run = vec!["333-nano".to_string()];
    if args.home.is_some() {
        run.extend(["--home".into(), quoted(&home.dir.display().to_string())]);
    }
    run.extend(args.with.iter().flat_map(|m| ["--with".into(), quoted(m)]));
    match &args.vpn {
        Some(name) => run.extend(["--vpn".into(), quoted(name)]),
        None if args.with.iter().all(|m| transport_of(m).is_none()) => run.push("--direct".into()),
        None => {}
    }
    run.push("restore".into());
    format!("\n\n{}", say("enter.earlier", &[&names.join("\n  "), &home.dir.display().to_string(), &run.join(" ")]))
}

/// Refuses to enter without a genesis or without any way to find the network.
fn check_entry(args: &Args) -> Result<(), String> {
    let c = &args.choices;
    if c.genesis.as_deref().and_then(Identity::parse).or(PINNED_GENESIS).is_none() {
        return Err(say("enter.no_genesis", &[]));
    }
    let mainline = !c.no_mainline && (!c.no_default_sources || !c.mainline.is_empty());
    let any = !c.no_nearby || !c.no_default_sources || mainline || !c.seeds.is_empty() || !c.meets.is_empty() || c.contacts.is_some();
    if !any {
        return Err(say("enter.no_source", &[]));
    }
    Ok(())
}

/// Adds the modules of `--with` before a new identity is made, so a Tor module is
/// in place before the identity's first address record, which then names only
/// the onion address. Each result goes on its own line. A module that cannot be
/// added stops the command before any identity exists (one added on an earlier
/// try is kept and not added again).
fn with_modules(args: &Args) -> Result<String, String> {
    let home = args.home();
    let have: Vec<String> = n333_modkit::Registry::of_home(&home.dir).modules().map(|m| m.into_iter().map(|m| m.name).collect()).unwrap_or_default();
    let mut out = String::new();
    // One this home already has, switched off, is switched on: asked for here, it is to run.
    for t in args.with.iter().filter_map(|m| transport_of(m)) {
        n333_modkit::Registry::of_home(&home.dir).set_off(t, false).map_err(|e| io_error(&home.dir, &e))?;
    }
    for name in args.with.iter().filter(|n| !have.contains(n)) {
        out.push('\n');
        out.push_str(&manage::command(&home, &["add", name]).map_err(|e| say("with.failed", &[name, &e]))?);
    }
    Ok(out)
}

/// Whether `addr` is something to dial: `IP:PORT`, or an onion service's
/// `<name>.onion:PORT` (reached through a Tor module).
fn dialable(addr: &str) -> bool {
    addr.parse::<std::net::SocketAddr>().is_ok() || addr.rsplit_once(':').is_some_and(|(h, p)| h.ends_with(".onion") && p.parse::<u16>().is_ok())
}

/// Saves `--encrypt` given to `run` or `start` in the settings of an existing
/// home, so it holds from this start on.
fn save_encrypt(args: &Args) -> Result<(), String> {
    let (home, Some(mode)) = (args.home(), args.encrypt) else {
        return Ok(());
    };
    let mut s = home.settings().map_err(|e| io_error(&home.dir, &e))?;
    s.encrypt = mode;
    home.save_settings(&s).map_err(|e| io_error(&home.dir, &e))
}

/// Runs a module's own command (`333-nano esp32 flash` runs `333-mod-esp32
/// --home HOME flash`), the module added to the home or the one installed beside
/// this program; `None` if there is no module of that name. Its output goes
/// straight to the terminal: flashing a board prints as it goes.
fn module_command(home: &Home, name: &str, rest: &[&str]) -> Option<Result<String, String>> {
    if !n333_modkit::valid_name(name) {
        return None;
    }
    let added = n333_modkit::Registry::of_home(&home.dir).program(name);
    let nano = std::env::current_exe().ok()?;
    let beside = nano.with_file_name(n333_modkit::os::program_name(&format!("{}{name}", n333_modkit::PROGRAM_PREFIX)));
    let program = [added, beside].into_iter().find(|p| p.is_file())?;
    let status = std::process::Command::new(&program)
        .env(n333_modkit::NANO, &nano)
        .env(n333_modkit::NANO_VERSION, env!("CARGO_PKG_VERSION"))
        .arg("--home")
        .arg(&home.dir)
        .args(rest)
        .status();
    Some(match status {
        Ok(s) if s.success() => Ok(String::new()),
        Ok(_) => Err(String::new()),
        Err(e) => Err(io_error(&program, &e)),
    })
}

/// `restore [INVITE]`: the home's settings as `enter` (or `join INVITE`)
/// saves them, then the identity of the backup the user types.
fn restoring(args: &Args, rest: &[&str]) -> Result<String, String> {
    let join = match rest {
        // The settings a home kept (or a release carries) lead to its network:
        // a restore keeps the invitation or genesis they name.
        [] => {
            let saved = args.home().settings().ok();
            let join = saved.as_ref().and_then(|s| s.join.clone());
            if join.is_none() && saved.and_then(|s| s.genesis).is_none() {
                check_entry(args)?;
            }
            join
        }
        [invite] => Some(invitation(invite)?),
        _ => return Err(say("usage", &[])),
    };
    let added = prepare(args, join, true)?;
    match &args.from {
        Some(file) => restore::from_file(&args.home(), file, args.backup),
        None if args.home().offline() => Err(say("start.offline", &[])),
        None => restore::restore(&args.home(), added, args.backup),
    }
}

/// The node `restore` starts to look with: no identity, and an end of its own
/// (Unix time `until`), so it stops even when `restore` was cut short.
fn seek(args: &Args, until: &str) -> Result<String, String> {
    let until = until.parse().map_err(|_| say("usage", &[]))?;
    runtime()?.block_on(n333_run_std::run_until(args.home(), Some(until))).map_err(|e| io_error(&args.home().dir, &e))?;
    Ok(String::new())
}

/// Why no node answers, with what holds it back or keeps it from starting.
fn not_running(home: &Home) -> String {
    if home.offline() {
        return say("start.offline", &[]);
    }
    let broken = home.settings().err().map(|e| format!("\n{}", io_error(&home.dir.join("settings"), &e))).unwrap_or_default();
    say("not_running", &[]) + &broken + &direct::held_line(home)
}

fn command(args: &Args) -> Result<String, String> {
    let words: Vec<&str> = args.command.iter().map(String::as_str).collect();
    // A home that was being emptied as the computer went off is no home to run.
    reset::go_on(&args.home())?;
    if matches!(words.as_slice(), ["run" | "start"]) {
        save_encrypt(args)?;
    }
    match words.as_slice() {
        ["enter"] => enter(args),
        ["meet", ..] => Err(say("meet.moved", &[])),
        ["begin"] => begin(args, "333.txt"),
        ["begin", file] => begin(args, file),
        ["join", invite] => {
            let invite = invitation(invite)?;
            let earlier = earlier(args);
            new_identity(args, Some(invite), None).map(|(id, added)| say("join.done", &[&id]) + &added + &earlier)
        }
        ["module", rest @ ..] => manage::command(&args.home(), rest),
        ["affiliation", rest @ ..] => tag::command(&args.home(), tag::Which::Affiliation, rest),
        ["message", rest @ ..] => tag::command(&args.home(), tag::Which::Message, rest),
        ["node", rest @ ..] => nodes::command(&args.home(), rest, args.threes),
        ["vpn", rest @ ..] => vpn::command(&args.home(), rest),
        ["kill-switch", rest @ ..] => kill::command(&args.home(), rest),
        ["direct", rest @ ..] => direct::command(&args.home(), rest),
        ["restore", rest @ ..] => restoring(args, rest),
        ["backup", rest @ ..] => Keeper::of(&args.home()).command(rest),
        ["seek", until] => seek(args, until),
        ["collision", a, b] => collide::command(&args.home(), a, b),
        ["canary", m, s] => collide::canary(&args.home(), m, s),
        ["move"] => rename::command(&args.home(), args.threes),
        ["rotate"] => recover::turn(&args.home(), false),
        ["retire"] => recover::turn(&args.home(), true),
        ["update"] => life::update(&args.home(), false),
        ["update", "rollback"] => life::update(&args.home(), true),
        ["run"] => run_here(&args.home()),
        ["start"] => life::start(&args.home()),
        ["stop"] => life::stop(&args.home()),
        ["stop", "all"] => life::stop_all(&args.home()),
        ["reset", rest @ ..] => reset::command(&args.home(), rest),
        ["uninstall", rest @ ..] => uninstall::command(&args.home(), rest),
        ["status"] => life::ask(&args.home(), "status").ok_or_else(|| not_running(&args.home())).map(|lines| status::show(&lines)),
        ["invite"] => life::ask(&args.home(), "invite").ok_or_else(|| say("not_running", &[])).map(|l| match l.trim().strip_prefix("invite ") {
            Some(i) if i != "-" => i.to_string(),
            _ => say("invite.none", &[]),
        }),
        [] | ["help" | "--help" | "-h", ..] => Ok(say("usage", &[])),
        ["version" | "--version" | "-V"] => Ok(format!("333-nano {}", env!("CARGO_PKG_VERSION"))),
        [name, rest @ ..] => module_command(&args.home(), name, rest).unwrap_or_else(|| Err(say("unknown", &[name]))),
    }
}

/// `run`: the node of `home`, until it is stopped.
fn run_here(home: &Home) -> Result<String, String> {
    let error = |e: std::io::Error| io_error(&home.dir, &e);
    if home.identities().map_err(error)?.is_empty() {
        return Err(say("no_identity", &[]));
    }
    life::freshen(home);
    life::watch_program(home);
    runtime()?.block_on(run(home.clone())).map_err(error)?;
    Ok(say("stop.done", &[]))
}

fn main() -> ExitCode {
    // The isolated lab breaks SHA-2 on purpose, in the node and in this
    // command alike, to show the switch a collision starts (n333-lab
    // collide). A release has no such switch.
    #[cfg(feature = "lab")]
    if std::env::var("N333_LAB_BROKEN").is_ok_and(|f| f == "sha2") {
        n333_crypto::broken::break_family(n333_crypto::Family::Sha2);
    }
    match parse().and_then(|a| command(&a)) {
        Ok(text) if text.is_empty() => ExitCode::SUCCESS,
        Ok(text) => {
            n333_modkit::outln!("{text}");
            ExitCode::SUCCESS
        }
        Err(text) => {
            if !text.is_empty() {
                n333_modkit::errln!("{text}");
            }
            ExitCode::FAILURE
        }
    }
}
