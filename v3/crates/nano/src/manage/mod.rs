//! The light module manager built into `333-nano`: add, remove, reinstall, update
//! and list modules, and replace `333-nano` itself.
//!
//! Nothing here runs by itself. Every change is a command the user typed (design
//! 10.5: what code a node runs is its user's decision), and a node never updates
//! a module or itself on its own. A heavier updater (several mirrors, resuming,
//! telling the user a new version is out) is the module `update`; what it brings
//! waits in `modules/staged/` until the user installs it here. Each update keeps
//! the version it replaced, and `rollback` puts it back.

mod fetch;
mod source;

use crate::catalog::say;
use crate::life::ask;
use fetch::Route;
use n333_modkit::manifest::{Entry, newer, sha256};
use n333_modkit::{Installed, Registry, SourceKey, TRANSPORTS, Way, target_here, valid_name, way};
use n333_run_std::Home;
use source::Source;
use std::path::{Path, PathBuf};

/// Tells a running node the modules or their settings changed; it restarts when
/// a transport came or went. The line for the user, if a node runs.
pub(crate) fn tell(home: &Home) -> Option<String> {
    let answer = ask(home, "reload")?;
    if answer.trim() != "restart" {
        return Some(say("module.node_told", &[]));
    }
    Some(match crate::life::restart(home) {
        Ok(()) => say("module.node_restarted", &[]),
        Err(e) => say("module.restart_failed", &[&e]),
    })
}

/// How downloads leave: through Tor once a transport is on (and only then),
/// else under the VPN lock through the node's VPN proxy (only while the node runs
/// and the VPN is on), directly in a home that connects so, and not at all while
/// the home is held back (`n333_modkit::way`).
fn route(home: &Home) -> Result<Route, String> {
    let state = n333_modkit::way::state(&home.dir).map_err(|e| e.to_string())?;
    let t = match state.way {
        Way::Tor(t) => t,
        Way::Direct => return Ok(Route::Direct),
        Way::Held(_) => return Err(say("module.held", &[])),
        Way::Vpn => return through_vpn(home, state.vpn.as_deref().unwrap_or_default()),
    };
    let status = ask(home, "status").unwrap_or_default();
    let line = status.lines().find_map(|l| l.strip_prefix(&format!("transport {t} "))).unwrap_or_default();
    let socks = line.split(' ').find_map(|w| w.strip_prefix("socks=")).and_then(|s| s.parse().ok());
    match socks {
        Some(p) if line.contains("ready=1") => Ok(Route::Socks(p)),
        _ => Err(say("module.tor_wait", &[&t])),
    }
}

/// The node's VPN proxy, while the VPN is on.
fn through_vpn(home: &Home, vpn: &str) -> Result<Route, String> {
    let status = ask(home, "status").unwrap_or_default();
    let line = status.lines().find(|l| l.starts_with("vpn ")).unwrap_or_default();
    let socks = line.split(' ').find_map(|w| w.strip_prefix("socks=")).and_then(|s| s.parse().ok());
    match socks {
        Some(p) if line.contains(" up=1") => Ok(Route::Socks(p)),
        _ => Err(say("module.vpn_wait", &[vpn])),
    }
}

/// Writes a checked program into place: a new file, then a rename, so a crash
/// leaves the old program or the new one, never half of one.
fn put(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("new");
    std::fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
    n333_modkit::os::make_executable(&tmp).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Keeps the installed version of `name` in `modules/previous/` before an update
/// replaces it (only an intact program: one that still has its recorded hash).
fn keep_previous(reg: &Registry, name: &str, version: &str) -> Result<(), String> {
    let Some(old) = reg.modules().map_err(|e| e.to_string())?.into_iter().find(|m| m.name == name && m.version != version) else {
        return Ok(());
    };
    let Ok(bytes) = std::fs::read(reg.program(name)) else { return Ok(()) };
    if sha256(&bytes) != old.sha256 {
        return Ok(());
    }
    let prev = reg.previous();
    std::fs::create_dir_all(&prev.dir).map_err(|e| e.to_string())?;
    put(&prev.program(name), &bytes)?;
    prev.record(old).map_err(|e| e.to_string())
}

/// The version of `name` kept in `modules/previous/`, if one is.
fn kept(reg: &Registry, name: &str) -> Result<Option<Installed>, String> {
    Ok(reg.previous().modules().map_err(|e| e.to_string())?.into_iter().find(|m| m.name == name))
}

/// `module rollback NAME`: the version the last update replaced comes back, and
/// the replaced one is kept in turn (a second rollback goes forward again).
fn rollback(home: &Home, name: &str) -> Result<String, String> {
    let reg = Registry::of_home(&home.dir);
    let prev = reg.previous();
    let old = kept(&reg, name)?.ok_or_else(|| say("module.no_previous", &[name]))?;
    let bytes = std::fs::read(prev.program(name)).map_err(|e| e.to_string())?;
    if sha256(&bytes) != old.sha256 {
        return Err(say("module.file_changed", &[&prev.program(name).display().to_string()]));
    }
    keep_previous(&reg, name, &old.version)?;
    put(&reg.program(name), &bytes)?;
    reg.record(old.clone()).map_err(|e| e.to_string())?;
    let told = tell(home).map(|t| format!("\n{t}")).unwrap_or_default();
    Ok(format!("{}{told}", say("module.rolled_back", &[name, &old.version])))
}

/// Installs a checked module program and tells a running node.
fn install(home: &Home, reg: &Registry, entry: &Entry, key: SourceKey, bytes: &[u8]) -> Result<String, String> {
    let name = entry.name.strip_prefix(n333_modkit::PROGRAM_PREFIX).filter(|n| valid_name(n)).ok_or_else(|| say("module.not_module", &[&entry.name]))?;
    let before = reg.transport().map_err(|e| e.to_string())?;
    if let Some(t) = before.as_ref().filter(|t| *t != name && TRANSPORTS.contains(&name)) {
        return Err(say("module.one_transport", &[t]));
    }
    std::fs::create_dir_all(&reg.dir).map_err(|e| e.to_string())?;
    keep_previous(reg, name, &entry.version)?;
    put(&reg.program(name), bytes)?;
    reg.record(Installed { name: name.into(), version: entry.version.clone(), sha256: entry.sha256, key }).map_err(|e| e.to_string())?;
    let mut out = say("module.installed", &[name, &entry.version, &key.short()]);
    if TRANSPORTS.contains(&name) && before.is_none() && !home.identities().unwrap_or_default().is_empty() {
        out.push('\n');
        out.push_str(&say("module.tor_old_identity", &[]));
    }
    if let Some(t) = tell(home) {
        out.push('\n');
        out.push_str(&t);
    }
    Ok(out)
}

/// The newest file of `program` for this machine from the first source that has
/// it (only sources signed with `key`, when given).
fn find(reg: &Registry, program: &str, key: Option<SourceKey>, route: Route) -> Result<(Source, Entry), String> {
    let sources: Vec<Source> = source::all(reg).into_iter().filter(|s| key.is_none_or(|k| s.key == k)).collect();
    if sources.is_empty() {
        return Err(say("module.no_source", &[]));
    }
    let mut why = Vec::new();
    for s in sources {
        match source::manifest(reg, &s, route) {
            Ok(m) => match m.find(program, &target_here()) {
                Some(e) => return Ok((s, e.clone())),
                None => why.push(say("module.no_build", &[&s.url, program, &target_here()])),
            },
            Err(e) => why.push(e),
        }
    }
    Err(why.join("\n"))
}

/// `module add NAME`, `module reinstall NAME` and `module update [NAME]`.
fn fetch_module(home: &Home, name: &str, how: How) -> Result<String, String> {
    let reg = Registry::of_home(&home.dir);
    let have = reg.modules().map_err(|e| e.to_string())?.into_iter().find(|m| m.name == name);
    let key = match (&have, how) {
        (None, How::Add) => None,
        (None, _) => return Err(say("module.not_installed", &[name])),
        (Some(m), How::Add) => return Err(say("module.already", &[name, &m.version])),
        // A module updates only from the key it was installed with.
        (Some(m), _) => Some(m.key),
    };
    if have.is_none() && TRANSPORTS.contains(&name) && matches!(way(&home.dir), Ok(Way::Held(_))) {
        // Tor's own program cannot come through Tor: the copy kept when it was
        // removed comes back without a download.
        return if kept(&reg, name)?.is_some() { rollback(home, name) } else { Err(say("module.held_tor", &[])) };
    }
    let route = route(home)?;
    let (src, entry) = find(&reg, &format!("{}{name}", n333_modkit::PROGRAM_PREFIX), key, route)?;
    if let (Some(m), How::Update) = (&have, how)
        && !newer(&entry.version, &m.version)
    {
        return Ok(say("module.current", &[name, &m.version]));
    }
    if let (Some(m), How::Reinstall) = (&have, how)
        && entry.version != m.version
    {
        return Err(say("module.reinstall_gone", &[name, &m.version, &entry.version]));
    }
    let bytes = source::file(&reg, &src, &entry, route)?;
    install(home, &reg, &entry, src.key, &bytes)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    Add,
    Reinstall,
    Update,
}

/// `module add ./FILE`: a program on this disk, with the signed manifest of its
/// source beside it.
fn add_file(home: &Home, path: &Path) -> Result<String, String> {
    let reg = Registry::of_home(&home.dir);
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let folder = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let (m, key) = source::local(&reg, folder)?;
    let file = path.file_name().and_then(|f| f.to_str()).unwrap_or_default();
    let entry = m.by_file_name(file).ok_or_else(|| say("module.file_unlisted", &[file]))?;
    if entry.target != target_here() {
        return Err(say("module.wrong_target", &[file, &target_here()]));
    }
    if !entry.matches(&bytes) {
        return Err(say("module.file_changed", &[file]));
    }
    install(home, &reg, entry, key, &bytes)
}

fn remove(home: &Home, name: &str) -> Result<String, String> {
    let reg = Registry::of_home(&home.dir);
    if TRANSPORTS.contains(&name) {
        crate::direct::leaving(home, &reg)?;
        // Kept as an update keeps the version it replaces: a home that keeps to
        // Tor can bring it back without a download, which would show its address.
        keep_previous(&reg, name, "")?;
    }
    if !reg.forget(name).map_err(|e| e.to_string())? {
        return Err(say("module.not_installed", &[name]));
    }
    // The switch goes with the module: added again, it is on.
    let _ = reg.set_off(name, false);
    let _ = std::fs::remove_file(reg.program(name));
    let told = tell(home).map(|t| format!("\n{t}")).unwrap_or_default();
    let held = crate::direct::held_line(home);
    Ok(format!("{}{told}{held}", say("module.removed", &[name, &reg.data(name).display().to_string()])))
}

fn list(home: &Home) -> Result<String, String> {
    let reg = Registry::of_home(&home.dir);
    let all = reg.modules().map_err(|e| e.to_string())?;
    if all.is_empty() {
        return Ok(say("module.none", &[]));
    }
    let running = ask(home, "status").unwrap_or_default();
    let lines: Vec<String> = all
        .iter()
        .map(|m| {
            let state = running.lines().find_map(|l| l.strip_prefix(&format!("module {} ", m.name))).unwrap_or("-");
            format!("{:<8} {:<9} source {}  {state}", m.name, m.version, m.key.short())
        })
        .collect();
    Ok(lines.join("\n"))
}

/// `module set NAME KEY [VALUE...]`: each VALUE becomes one `mod.NAME.KEY` line
/// (a Tor bridge line is one quoted VALUE); no VALUE clears the key.
fn set(home: &Home, name: &str, key: &str, values: &[&str]) -> Result<String, String> {
    if !valid_name(name) || !n333_modkit::frame::valid_key(key) {
        return Err(say("module.bad_setting", &[]));
    }
    let mut s = home.settings().map_err(|e| e.to_string())?;
    let full = format!("mod.{name}.{key}");
    s.modules.retain(|(k, _)| *k != full);
    s.modules.extend(values.iter().map(|v| (full.clone(), (*v).to_string())));
    home.save_settings(&s).map_err(|e| e.to_string())?;
    let told = tell(home).map(|t| format!("\n{t}")).unwrap_or_default();
    Ok(format!("{}{told}", say("module.set", &[name, key, &values.len().to_string()])))
}

/// `module on|off NAME`: the module stays installed with its data and settings;
/// the node starts it or stops it (an app's switch for each module it carries).
fn switch(home: &Home, name: &str, on: bool) -> Result<String, String> {
    let reg = Registry::of_home(&home.dir);
    if !reg.modules().map_err(|e| e.to_string())?.iter().any(|m| m.name == name) {
        return Err(say("module.not_installed", &[name]));
    }
    if !on && TRANSPORTS.contains(&name) {
        crate::direct::leaving(home, &reg)?;
    }
    reg.set_off(name, !on).map_err(|e| e.to_string())?;
    let told = tell(home).map(|t| format!("\n{t}")).unwrap_or_default();
    let held = if TRANSPORTS.contains(&name) { crate::direct::held_line(home) } else { String::new() };
    Ok(format!("{}{told}{held}", say(if on { "module.on" } else { "module.off" }, &[name])))
}

fn add_source(home: &Home, url: &str, key: &str) -> Result<String, String> {
    let key = SourceKey::parse(key).ok_or_else(|| say("module.bad_key", &[]))?;
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(say("module.bad_url", &[]));
    }
    Registry::of_home(&home.dir).add_source(url, key).map_err(|e| e.to_string())?;
    Ok(say("module.source_added", &[url, &key.short()]))
}

/// `333-nano module ...`.
pub(crate) fn command(home: &Home, words: &[&str]) -> Result<String, String> {
    match words {
        // A path names a file (Windows writes them with `\`); a bare word names a module.
        ["add", p] if p.contains(['/', std::path::MAIN_SEPARATOR]) => add_file(home, Path::new(p)),
        ["add", n] => fetch_module(home, n, How::Add),
        ["reinstall", n] => fetch_module(home, n, How::Reinstall),
        ["update", n] => fetch_module(home, n, How::Update),
        ["update"] => {
            let names: Vec<String> = Registry::of_home(&home.dir).modules().map_err(|e| e.to_string())?.into_iter().map(|m| m.name).collect();
            let done: Vec<String> = names.iter().map(|n| fetch_module(home, n, How::Update).unwrap_or_else(|e| e)).collect();
            Ok(if done.is_empty() { say("module.none", &[]) } else { done.join("\n") })
        }
        ["remove", n] => remove(home, n),
        ["rollback", n] => rollback(home, n),
        ["list"] | [] => list(home),
        ["set", n, k, values @ ..] => set(home, n, k, values),
        ["on", n] => switch(home, n, true),
        ["off", n] => switch(home, n, false),
        ["source", "add", url, key] => add_source(home, url, key),
        ["source", "official", on @ ("on" | "off")] => {
            Registry::of_home(&home.dir).set_official(*on == "on").map_err(|e| e.to_string())?;
            Ok(say(if *on == "on" { "module.official_on" } else { "module.official_off" }, &[]))
        }
        ["source", "list"] | ["source"] => {
            let all = source::all(&Registry::of_home(&home.dir));
            Ok(if all.is_empty() {
                say("module.no_source", &[])
            } else {
                all.iter().map(|s| format!("{}  {}", s.url, s.key.text())).collect::<Vec<_>>().join("\n")
            })
        }
        _ => Err(say("module.usage", &[])),
    }
}

/// `333-nano update`: replaces this program with a newer signed release, from
/// the first source that has one. Returns the message and whether it changed.
pub(crate) fn update_self(home: &Home) -> Result<(String, bool), String> {
    let reg = Registry::of_home(&home.dir);
    let route = route(home)?;
    let (src, entry) = find(&reg, "333-nano", None, route)?;
    let here = env!("CARGO_PKG_VERSION");
    if !newer(&entry.version, here) {
        return Ok((say("update.current", &[here]), false));
    }
    let bytes = source::file(&reg, &src, &entry, route)?;
    let exe: PathBuf = std::env::current_exe().map_err(|e| e.to_string())?;
    keep_self(&reg, &exe, here)?;
    put(&exe, &bytes)?;
    if sha256(&std::fs::read(&exe).map_err(|e| e.to_string())?) != entry.sha256 {
        return Err(say("module.file_changed", &[&exe.display().to_string()]));
    }
    Ok((say("update.done", &[here, &entry.version, &src.key.short()]), true))
}

/// Where the `333-nano` an update replaced is kept, and its version.
fn previous_self(reg: &Registry) -> (PathBuf, PathBuf) {
    let dir = reg.previous().dir;
    (dir.join("333-nano"), dir.join("333-nano.version"))
}

/// Keeps the running program before an update replaces it.
fn keep_self(reg: &Registry, exe: &Path, version: &str) -> Result<(), String> {
    let (program, version_file) = previous_self(reg);
    let bytes = std::fs::read(exe).map_err(|e| format!("{}: {e}", exe.display()))?;
    std::fs::create_dir_all(&reg.previous().dir).map_err(|e| e.to_string())?;
    put(&program, &bytes)?;
    std::fs::write(&version_file, version).map_err(|e| e.to_string())
}

/// `333-nano update rollback`: the `333-nano` the last update replaced comes back
/// (and this one is kept in turn). Returns the message and whether it changed.
pub(crate) fn rollback_self(home: &Home) -> Result<(String, bool), String> {
    let reg = Registry::of_home(&home.dir);
    let (program, version_file) = previous_self(&reg);
    let (Ok(bytes), Ok(version)) = (std::fs::read(&program), std::fs::read_to_string(&version_file)) else {
        return Err(say("update.no_previous", &[]));
    };
    crate::direct::rolls_back_to(home, version.trim())?;
    let exe: PathBuf = std::env::current_exe().map_err(|e| e.to_string())?;
    let here = env!("CARGO_PKG_VERSION");
    keep_self(&reg, &exe, here)?;
    put(&exe, &bytes)?;
    Ok((say("update.rolled_back", &[here, version.trim()]) + &crate::direct::rolled_back_to(home, version.trim()), true))
}

#[cfg(test)]
mod tests;
