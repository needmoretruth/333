//! `333-mod-update`: the heavy updater, as a module of `333-nano`.
//!
//! It looks for new versions now and then (from each trusted source and from
//! mirrors the user lists), brings newer files into `modules/staged/` with
//! downloads that resume, checks them against their source's signed manifest,
//! and tells the node, which shows it in `333-nano status`. It never installs
//! anything: the user does, with `333-nano update` or `333-nano module update
//! NAME`, which check the staged file again before using it; and
//! `333-nano module rollback NAME` or `333-nano update rollback` puts the
//! previous version back.
//!
//! In Tor mode it reaches the sources only through the Tor module's SOCKS port,
//! and waits while Tor is not ready, or off in a home that ran through it.
//!
//! Beside a node that is part of 333 Standard it looks for a newer 333 Standard
//! as a whole instead (`app.rs`) and for newer plugins (`plugins.rs`) with the same
//! question, and starts the app to tell the user of both at once, or to install a
//! version when they chose that. The window asks it for the same things with
//! `333-nano update --lines look` and `get`, and a person with the commands of
//! [`USAGE`]: what was found lies in files both read
//! (`n333_modkit::update::State`, `n333_plugin::updates::Looked`).
//!
//! Settings: `mirror URL` (any number), `minutes N` from one look to the next
//! (default 333; a home may still say `every HOURS`), `first SECONDS` (the first
//! look after start, default 120), `app no` and `plugins no` (nothing is asked by
//! itself), `auto yes` and `plugins-auto yes` (a newer version is installed by
//! itself while the window is closed).

#![forbid(unsafe_code)]

mod app;
mod check;
mod plugins;
#[cfg(test)]
mod tests;

use app::{AppUpdate, Then, Trouble};
use n333_fetch::{Held, Via};
use n333_modkit::app::App;
use n333_modkit::keyset::{KeySet, OFFICIAL_KEYS};
use n333_modkit::link::Order;
use n333_modkit::update::{Here, State};
use n333_modkit::{Link, Message, Registry};
use n333_plugin::updates::{Looked, Rule, Untold, news};
use plugins::Plugins;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, UNIX_EPOCH};

const USAGE: &str = "usage: 333-nano update look [app|plugins]   ask now whether newer versions are out
       333-nano update status               what the last look found, and what is looked for by itself
       333-nano update get                  download a newer 333 Standard and check it; 333 Standard installs it
       333-nano update plugin ID [yes]      install the newest version of a plugin; yes: also when it does something new
       333-nano update back ID              go back to the version of a plugin before its last update
       333-nano module set update app|plugins no|yes         look for them by itself, or not
       333-nano module set update minutes N                  minutes from one look to the next (333)
       333-nano module set update auto|plugins-auto yes|no   install them by itself while no window is open";

/// How soon after a look that got no answer the next one is, at first: twice as long
/// each time, up to the usual time.
const AGAIN: Duration = Duration::from_secs(600);
/// A look this recent (half the usual time at the most), by a window that opened, is not
/// made again by itself.
const RECENT: u64 = 180;

/// What the module needs from its Setup.
struct Config {
    node_home: PathBuf,
    node_version: String,
    mirrors: Vec<String>,
    rule: Rule,
    first: Duration,
    /// The node's VPN proxy under the VPN lock.
    vpn: Option<std::net::SocketAddr>,
}

/// The 333 Standard this node is part of: its window's program and its nano, and the
/// update of it for `home`. The node that started this says which program it is.
fn standard(home: &Path, lines: bool) -> Option<(PathBuf, PathBuf, AppUpdate)> {
    let nano = std::env::var_os(n333_modkit::NANO).map(PathBuf::from)?;
    let version = std::env::var(n333_modkit::NANO_VERSION).ok()?;
    App::of(&nano)?;
    let here = Here::of(&nano)?;
    let keys = OFFICIAL_KEYS.and_then(KeySet::parse)?;
    let program = nano.with_file_name(n333_modkit::os::program_name("333-standard"));
    let bases = app::bases(home);
    Some((program, nano, AppUpdate { home: home.to_path_buf(), keys, version, here, target: n333_modkit::target_here(), bases, lines }))
}

fn config(setup: &Message) -> Config {
    let first = setup.get("first").and_then(|s| s.parse::<u64>().ok()).unwrap_or(120);
    Config {
        node_home: setup.get("node-home").map_or_else(|| PathBuf::from("."), PathBuf::from),
        node_version: setup.get("node-version").unwrap_or("0").to_string(),
        mirrors: setup.all("mirror").filter(|m| m.starts_with("https://") || m.starts_with("http://")).map(str::to_string).collect(),
        rule: Rule::of(|k| setup.get(k).map(str::to_string)),
        first: Duration::from_secs(first),
        vpn: setup.get(n333_modkit::VPN_PROXY).and_then(|p| p.parse().ok()),
    }
}

fn now() -> u64 {
    UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs())
}

/// What a look came to for the app and for the plugins; `None` for one not asked for.
type Said = (Option<Result<State, Trouble>>, Option<Result<Looked, Trouble>>);

/// One look for the app and for the plugins, as far as each is asked for: the release's
/// list is asked for once.
fn ask(app: &AppUpdate, plugins: &Plugins<'_>, via: &Result<Via, Held>, of_app: bool, of_plugins: bool) -> Said {
    let asked = (of_app || (of_plugins && plugins.need_release())).then(|| app.ask(via));
    let state = asked.as_ref().filter(|_| of_app).map(|a| app.note(a, via.clone()));
    (state, of_plugins.then(|| plugins.look(via, asked.as_ref())))
}

/// The look by itself beside a running node: tells the user once of what is out, in one
/// notice, or has it installed when they chose that and no window is open. The lines
/// for the node, and whether everybody who was asked answered.
fn by_itself(program: &Path, nano: &Path, app: &AppUpdate, via: &Result<Via, Held>, rule: Rule) -> (Vec<String>, bool) {
    let plugins = Plugins::of(app, nano);
    let recent = |t: u64| now().saturating_sub(t) < RECENT.min(rule.minutes * 30);
    // A window that opened with the node has just asked, and tells of it itself.
    let of_app = rule.app && !recent(State::load(&app.home).checked);
    let of_plugins = rule.plugins && !recent(Looked::load(&plugins.store).tried);
    let (state, looked) = ask(app, &plugins, via, of_app, of_plugins);
    let mut lines = Vec::new();
    let mut said = |what: &str, e: &Trouble| lines.push(format!("the last look for newer {what} failed: {e}"));
    if let Some(Err(e)) = &state {
        said("versions of 333 Standard", e);
    }
    if let Some(Err(e)) = &looked {
        said("plugins", e);
    }
    let answered = !matches!(state, Some(Err(_))) && !matches!(looked, Some(Err(_)));
    let mut tell = false;
    let state = if rule.app { Some(State::load(&app.home)) } else { None };
    if rule.plugins && rule.plugins_auto && !n333_modkit::update::window_open(&app.home) {
        plugins.by_itself(via);
    }
    if let Some((then, line)) = state.and_then(|s| app.after(&s, via.clone(), rule.app_auto)) {
        lines.push(line);
        match then {
            // The version that comes in tells of itself, and of the plugins at its next look.
            Then::Install => {
                n333_modkit::os::outlive(program, &app.home, "--update-now");
                return (lines, answered);
            }
            Then::Tell => tell = true,
            Then::Nothing => {}
        }
    }
    if rule.plugins {
        let store = &plugins.store;
        tell |= !Untold::of(store).is_empty();
        lines.extend(
            news(store, &Looked::load(store))
                .into_iter()
                .map(|n| format!("the plugin {} {} is out: 333-nano update plugin {}", n.name.get("en"), n.version, n.id)),
        );
    }
    if tell {
        n333_modkit::os::outlive(program, &app.home, "--tell");
    }
    (lines, answered)
}

/// One look, off the async thread; the lines for the node, and whether it got answers.
async fn look(c: &Config) -> (Vec<(String, String)>, bool) {
    let mut lines = vec![("ready".to_string(), "1".to_string())];
    let mut notice = |text: String| lines.push(("notice".into(), text));
    let app = standard(&c.node_home, false);
    // The sources of others are asked with the app's own: off, nothing is asked at all.
    if !c.rule.app && (app.is_none() || !c.rule.plugins) {
        return (lines, true);
    }
    let route = n333_fetch::route(&c.node_home, c.vpn);
    let of_app = app.is_some();
    let mut answered = true;
    if let Some((program, nano, update)) = app {
        let (via, rule) = (route.clone(), c.rule);
        match tokio::task::spawn_blocking(move || by_itself(&program, &nano, &update, &via, rule)).await {
            Ok((said, all)) => {
                answered = all;
                said.into_iter().for_each(&mut notice);
            }
            Err(e) => notice(e.to_string()),
        }
    }
    if !c.rule.app {
        return (lines, answered);
    }
    let via = match route {
        Ok(v) => v,
        // The app said so above.
        Err(_) if of_app => return (lines, false),
        Err(e) => {
            notice(if matches!(e, Held::Tor(_)) { "waiting for Tor before looking for new versions".into() } else { e.to_string() });
            return (lines, false);
        }
    };
    let (home, mirrors, version) = (c.node_home.clone(), c.mirrors.clone(), c.node_version.clone());
    let (found, errors) = tokio::task::spawn_blocking(move || check::run(&Registry::of_home(&home), &mirrors, via, &version, of_app))
        .await
        .unwrap_or_else(|e| (Vec::new(), vec![e.to_string()]));
    for e in &errors {
        n333_modkit::errln!("{e}");
    }
    for f in &found {
        notice(f.notice());
    }
    if found.is_empty() && !errors.is_empty() {
        notice(format!("the last look for new versions failed: {}", errors.last().map_or("", String::as_str)));
        answered = false;
    }
    (lines, answered)
}

async fn send(link: &mut Link, lines: &[(String, String)]) -> io::Result<()> {
    let pairs: Vec<(&str, &str)> = lines.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    link.state(&pairs).await
}

async fn as_module() -> io::Result<()> {
    let mut link = Link::from_stdio()?;
    let setup = link.hello("update", env!("CARGO_PKG_VERSION"), &["update"]).await?;
    let c = config(&setup);
    let mut lines = vec![("ready".to_string(), "1".to_string())];
    send(&mut link, &lines).await?;
    let mut next = tokio::time::Instant::now() + c.first;
    let every = Duration::from_secs(c.rule.minutes * 60);
    let mut again = AGAIN;
    loop {
        tokio::select! {
            () = tokio::time::sleep_until(next) => {
                let answered;
                (lines, answered) = look(&c).await;
                send(&mut link, &lines).await?;
                // The internet, or Tor, may only be on its way.
                let wait = if answered { every } else { again.min(every) };
                again = if answered { AGAIN } else { again.saturating_mul(2) };
                next = tokio::time::Instant::now() + wait;
            }
            order = link.order() => match order {
                Order::Ask => send(&mut link, &lines).await?,
                Order::Stop => return Ok(()),
            },
        }
    }
}

/// How long ago `t` was, for a person.
fn ago(t: u64) -> String {
    match now().saturating_sub(t) / 60 {
        _ if t == 0 => "never".into(),
        0 => "just now".into(),
        m if m < 120 => format!("{m} minutes ago"),
        m => format!("{} hours ago", m / 60),
    }
}

/// `update status`.
fn status(app: &AppUpdate, plugins: &Plugins<'_>) -> String {
    let (state, looked, rule) = (State::load(&app.home), Looked::load(&plugins.store), Rule::load(&app.home));
    let off = Registry::of_home(&app.home).off().is_ok_and(|o| o.iter().any(|n| n == "update"));
    let failed = |t: Option<(&str, &str)>| t.map(|(code, about)| format!("; it failed: {}", Trouble::line_of(code, about))).unwrap_or_default();
    let which = match (rule.app && !off, rule.plugins && !off) {
        (true, true) => format!("333 Standard and its plugins, every {} minutes", rule.minutes),
        (true, false) => format!("333 Standard, every {} minutes", rule.minutes),
        (false, true) => format!("the plugins, every {} minutes", rule.minutes),
        (false, false) => "nothing".into(),
    };
    let new = state.newer_than(&app.version).map_or_else(String::new, |f| format!("; {} is out", f.version));
    let mut out = vec![
        format!("Looked for by itself: {which}"),
        format!("333 Standard {}{new}", app.version),
        format!("  last look: {}{}", ago(state.checked), failed(state.trouble.as_ref().map(|(c, a)| (c.as_str(), a.as_str())))),
        "Plugins".into(),
        format!("  last look: {}{}", ago(looked.checked), failed(looked.trouble.as_ref().map(|t| (t.code.as_str(), t.about.as_str())))),
    ];
    out.extend(plugins.lines());
    out.join("\n")
}

/// What a look says to the one who asked for it: `lines` for the window.
fn told(app: &AppUpdate, plugins: &Plugins<'_>, state: Option<&State>, looked: Option<&Looked>, lines: bool) -> String {
    let mut out = Vec::new();
    if let Some(s) = state {
        out.push(match (s.newer_than(&app.version).map(|f| &f.version), lines) {
            (Some(v), true) => format!("found {v}"),
            (Some(v), false) => format!("333 Standard {v} is out. Open 333 Standard to install it."),
            (None, true) => "newest".into(),
            (None, false) => format!("333 Standard {} is the newest.", app.version),
        });
    }
    if let Some(l) = looked {
        let all = news(&plugins.store, l);
        out.extend(all.iter().map(|n| {
            if lines {
                format!("plugin {} {}", n.id, n.version)
            } else {
                format!("The plugin {} {} is out: 333-nano update plugin {}", n.name.get("en"), n.version, n.id)
            }
        }));
        let failed = l.plugins.iter().filter_map(|(id, o)| Some((id, o.trouble.as_ref()?)));
        let before = out.len();
        out.extend(failed.filter(|_| !lines).map(|(id, t)| format!("The plugin {id} could not be looked for. {}", Trouble::line_of(&t.code, &t.about))));
        if all.is_empty() && !lines && out.len() == before {
            out.push("There is no newer version of a plugin that is on.".into());
        }
    }
    out.join("\n")
}

/// `333-nano update WORDS`, for the window (`lines`) or a person.
fn command(home: &Path, lines: bool, words: &[&str]) -> Result<String, Trouble> {
    let (_, nano, app) = standard(home, lines).ok_or(Trouble("no-app", String::new()))?;
    let plugins = Plugins::of(&app, &nano);
    // Beside a node its Setup says where its VPN is; here the running node does. Only
    // what asks somebody reads it.
    let via = || n333_fetch::route(home, None);
    match words {
        ["look", rest @ ..] if matches!(rest, [] | ["app" | "plugins"]) => {
            let (of_app, of_plugins) = (rest != ["plugins"], rest != ["app"]);
            let (state, looked) = ask(&app, &plugins, &via(), of_app, of_plugins);
            // What one of them found is said though the other failed.
            let said = told(&app, &plugins, state.as_ref().and_then(|s| s.as_ref().ok()), looked.as_ref().and_then(|l| l.as_ref().ok()), lines);
            match state.and_then(Result::err).or(looked.and_then(Result::err)) {
                Some(e) => {
                    if !said.is_empty() {
                        n333_modkit::outln!("{said}");
                    }
                    Err(e)
                }
                None => Ok(said),
            }
        }
        ["status"] => Ok(status(&app, &plugins)),
        ["get"] => {
            let (new, old) = app.get(via())?;
            let old = old.as_deref().unwrap_or("none");
            Ok(if lines { format!("got {new}\nold {old}") } else { format!("333 Standard {new} is downloaded and checked. Open 333 Standard to install it.") })
        }
        // The window opens it, asks what is new in it and puts it in.
        ["get", id] => plugins.get(id, &via()).map(|(file, _)| format!("got {}", file.display())),
        ["plugin", id] => plugins.put(id, false, &via()),
        ["plugin", id, "yes"] => plugins.put(id, true, &via()),
        ["back", id] => plugins.back(id),
        _ => Err(Trouble("usage", USAGE.into())),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    if let ["--home", home, rest @ ..] = words.as_slice() {
        let lines = rest.first() == Some(&"--lines");
        return match command(Path::new(home), lines, rest.get(usize::from(lines)..).unwrap_or_default()) {
            Ok(said) => {
                n333_modkit::outln!("{said}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                n333_modkit::errln!("{}", if lines { e.line() } else { e.to_string() });
                ExitCode::FAILURE
            }
        };
    }
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_io().enable_time().build() else {
        return ExitCode::FAILURE;
    };
    match rt.block_on(as_module()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            n333_modkit::errln!("{e} (333-mod-update is started by 333-nano: 333-nano module add update)\n{USAGE}");
            ExitCode::FAILURE
        }
    }
}
