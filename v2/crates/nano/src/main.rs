//! `333-nano`: begin a network or join one, run a node, look at it.

#![forbid(unsafe_code)]

mod catalog;
mod status;

use catalog::say;
use n333_crypto::Seed;
use n333_engine::{Journal, Local, Platform};
use n333_rules::epoch_at;
use n333_run_std::node::PINNED_GENESIS;
use n333_run_std::{Home, OsPlatform, Settings, control, open, run, unix_now};
use n333_wire::Identity;
use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{ExitCode, Stdio};

/// The command line after the options.
#[derive(Default)]
struct Args {
    home: Option<Home>,
    listen: Option<String>,
    net: Option<u32>,
    /// Settings a new identity's home starts with (`--genesis`, `--seed`, ...).
    choices: Choices,
    command: Vec<String>,
}

/// The entry sources and neighbour count the user chose on the command line.
#[derive(Default)]
struct Choices {
    genesis: Option<String>,
    neighbours: Option<usize>,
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
        self.home
            .clone()
            .unwrap_or_else(|| Home::new(std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".333-nano")).unwrap_or_else(|| PathBuf::from(".333-nano"))))
    }
}

fn parse() -> Result<Args, String> {
    let mut it = std::env::args().skip(1);
    let mut a = Args::default();
    let usage = || say("usage", &[]);
    while let Some(w) = it.next() {
        let c = &mut a.choices;
        match w.as_str() {
            "--home" => a.home = Some(Home::new(it.next().map(PathBuf::from).ok_or_else(usage)?)),
            "--listen" => a.listen = Some(it.next().ok_or_else(usage)?),
            "--epoch-seconds" => a.net = Some(it.next().and_then(|n| n.parse().ok()).ok_or_else(usage)?),
            "--genesis" => c.genesis = Some(it.next().ok_or_else(usage)?),
            "--neighbours" => c.neighbours = Some(it.next().and_then(|n| n.parse().ok()).ok_or_else(usage)?),
            "--no-nearby" => c.no_nearby = true,
            "--seed" => c.seeds.push(it.next().ok_or_else(usage)?),
            "--meet" => c.meets.push(it.next().ok_or_else(usage)?),
            "--mainline" => c.mainline.push(it.next().ok_or_else(usage)?),
            "--contacts" => c.contacts = Some(it.next().ok_or_else(usage)?),
            "--no-default-sources" => c.no_default_sources = true,
            "--no-mainline" => c.no_mainline = true,
            _ => a.command.push(w),
        }
    }
    Ok(a)
}

fn io_error(what: &std::path::Path, e: &std::io::Error) -> String {
    say("error", &[&what.display().to_string(), &e.to_string()])
}

/// Makes a new identity in the home and stores its presence tree; returns its text.
/// `file` is `333.txt` for a new network, none when joining one.
fn new_identity(args: &Args, join: Option<String>, file: Option<&[u8]>) -> Result<String, String> {
    let home = &args.home();
    if let Some((_, inc)) = home.identities().map_err(|e| io_error(&home.dir, &e))?.first() {
        return Err(say("begin.exists", &[&inc.identity().text()]));
    }
    let mut s = home.settings().unwrap_or_default();
    let c = &args.choices;
    s = Settings { net: args.net.unwrap_or(s.net), listen: args.listen.clone().or(s.listen), join, genesis: c.genesis.clone().or(s.genesis), ..s };
    s.neighbours = c.neighbours.unwrap_or(s.neighbours);
    s.nearby = s.nearby && !c.no_nearby;
    s.seeds.extend(c.seeds.iter().cloned());
    s.meets.extend(c.meets.iter().cloned());
    s.mainline.extend(c.mainline.iter().cloned());
    s.contacts = c.contacts.clone().or(s.contacts);
    s.default_sources = s.default_sources && !c.no_default_sources;
    s.mainline_dht = s.mainline_dht && !c.no_mainline;
    home.save_settings(&s).map_err(|e| io_error(&home.dir, &e))?;
    let _ = fs::set_permissions(&home.dir, fs::Permissions::from_mode(0o700));
    let seed = Seed::from_bytes(OsPlatform.random());
    let (local, upper) = Local::create(seed, epoch_at(unix_now(), s.net), s.height).ok_or_else(|| say("no_identity", &[]))?;
    home.save_identity(local.seed(), &local.inception).map_err(|e| io_error(&home.dir, &e))?;
    let text = local.id.text();
    let mut engine = open(home).map_err(|e| io_error(&home.dir, &e))?;
    engine.journal_mut().put(&Local::upper_key(&local.id, 0), &upper);
    if let Some(f) = file
        && !engine.make_genesis(f)
    {
        return Err(say("begin.bad_file", &[]));
    }
    Ok(text)
}

/// Starts a new network; `file` is the path of `333.txt`, which the program does
/// not carry (it checks the file against the hash it holds).
fn begin(args: &Args, file: &str) -> Result<String, String> {
    let bytes = fs::read(file).map_err(|_| say("begin.no_file", &[file]))?;
    if !n333_msg::is_the_file(&bytes) {
        return Err(say("begin.bad_file", &[]));
    }
    new_identity(args, None, Some(&bytes)).map(|id| say("begin.done", &[&id]))
}

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread().enable_io().enable_time().build().map_err(|e| e.to_string())
}

fn ask(home: &Home, what: &str) -> Result<String, String> {
    runtime()?.block_on(control::request(&home.control(), what)).ok_or_else(|| say("not_running", &[]))
}

fn start(home: &Home) -> Result<String, String> {
    let log = File::create(home.log()).map_err(|e| io_error(&home.log(), &e))?;
    let err = log.try_clone().map_err(|e| io_error(&home.log(), &e))?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let child = std::process::Command::new(exe)
        .arg("--home")
        .arg(&home.dir)
        .arg("run")
        .stdin(Stdio::null())
        .stdout(log)
        .stderr(err)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(say("start.done", &[&child.id().to_string(), &home.log().display().to_string()]))
}

/// Makes a new identity that enters the network of a known genesis without an
/// invitation, through the entry sources the user chose.
fn enter(args: &Args) -> Result<String, String> {
    let c = &args.choices;
    if c.genesis.as_deref().and_then(Identity::parse).or(PINNED_GENESIS).is_none() {
        return Err(say("enter.no_genesis", &[]));
    }
    let mainline = !c.no_mainline && (!c.no_default_sources || !c.mainline.is_empty());
    let any = !c.no_nearby || !c.no_default_sources || mainline || !c.seeds.is_empty() || !c.meets.is_empty() || c.contacts.is_some();
    if !any {
        return Err(say("enter.no_source", &[]));
    }
    new_identity(args, None, None).map(|id| say("enter.done", &[&id]))
}

/// Runs a meeting point in this terminal.
fn meet(args: &Args) -> Result<String, String> {
    let listen = args.listen.as_deref().and_then(|l| l.parse().ok()).ok_or_else(|| say("meet.no_listen", &[]))?;
    runtime()?.block_on(n333_run_std::meet::serve(listen)).map_err(|e| e.to_string())?;
    Ok(String::new())
}

fn command(args: &Args) -> Result<String, String> {
    let words: Vec<&str> = args.command.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["enter"] => enter(args),
        ["meet"] => meet(args),
        ["begin"] => begin(args, "333.txt"),
        ["begin", file] => begin(args, file),
        ["join", invite] => {
            let ok = invite.split_once('@').is_some_and(|(pin, addr)| pin.starts_with("3331") && addr.parse::<std::net::SocketAddr>().is_ok());
            if !ok {
                return Err(say("join.bad_invite", &[]));
            }
            new_identity(args, Some((*invite).to_string()), None).map(|id| say("join.done", &[&id]))
        }
        ["run"] => {
            if args.home().identities().map_err(|e| io_error(&args.home().dir, &e))?.is_empty() {
                return Err(say("no_identity", &[]));
            }
            runtime()?.block_on(run(args.home())).map_err(|e| io_error(&args.home().dir, &e))?;
            Ok(say("stop.done", &[]))
        }
        ["start"] => start(&args.home()),
        ["stop"] => ask(&args.home(), "stop").map(|_| say("stop.done", &[])),
        ["status"] => ask(&args.home(), "status").map(|lines| status::show(&lines)),
        ["invite"] => ask(&args.home(), "invite").map(|l| match l.trim().strip_prefix("invite ") {
            Some(i) if i != "-" => i.to_string(),
            _ => say("invite.none", &[]),
        }),
        [] => Ok(say("usage", &[])),
        [other, ..] => Err(say("unknown", &[other])),
    }
}

fn main() -> ExitCode {
    match parse().and_then(|a| command(&a)) {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(text) => {
            eprintln!("{text}");
            ExitCode::FAILURE
        }
    }
}
