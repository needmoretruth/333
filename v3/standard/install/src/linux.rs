//! Linux: the package goes to the system's own package manager, so the system
//! knows what is installed and who installed it. No repository is asked and
//! nothing is downloaded: the package is here, and a node that reaches the network
//! only through Tor or a VPN must not have its computer ask for 333 any other way.

use crate::store::{Hands, Machine, write};
use crate::{Trouble, VERSION, at, keys, says};
use n333_modkit::update::{Kind, LINUX_DIR, LINUX_STORE, PACKAGE, Refused};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Where polkit reads rules an administrator made.
const RULES: &str = "/etc/polkit-1/rules.d";
/// The same before polkit 0.106 (Ubuntu 22.04).
const OLD_RULES: &str = "/etc/polkit-1/localauthority/50-local.d";
/// What `put` is to polkit (`packaging/dev.the333.standard.policy`).
const ACTION: &str = "dev.the333.standard.update";

/// Runs the command `args`; `None` when it is none.
pub(crate) fn run(args: &[&str]) -> Option<Result<String, Trouble>> {
    let done = match args {
        ["put", new] => put(Path::new(new), None),
        ["put", new, old] => put(Path::new(new), Some(Path::new(old))),
        ["back"] => with_machine(|m, h| m.back(h)),
        ["auto", on @ ("on" | "off")] => auto(*on == "on"),
        _ => return None,
    };
    Some(done)
}

fn put(new: &Path, old: Option<&Path>) -> Result<String, Trouble> {
    with_machine(|m, h| m.put(new, old, h))
}

/// Whether this process is root: the owner of `/proc/self` is its user.
fn root() -> bool {
    std::fs::metadata("/proc/self").is_ok_and(|m| std::os::unix::fs::MetadataExt::uid(&m) == 0)
}

fn with_machine(f: impl FnOnce(&Machine<'_>, &mut Hands<'_>) -> Result<String, Trouble>) -> Result<String, Trouble> {
    if !root() {
        return Err(Trouble::NotRoot);
    }
    // Which package this is comes from the package, not from who runs this.
    let said = std::fs::read_to_string(Path::new(LINUX_DIR).join(PACKAGE)).unwrap_or_default();
    let kind = Kind::of_package(&said).ok_or(Trouble::Refused(Refused::NoInstaller))?;
    let (keys, target) = (keys()?, n333_modkit::target_here());
    let machine = Machine { store: Path::new(LINUX_STORE), version: VERSION, kind, target: &target, keys: &keys };
    f(&machine, &mut Hands { install: &mut |file| install(kind, file), works: &mut works, whole: &mut |v| whole(kind, v) })
}

/// Whether the programs installed are `version` and run.
fn works(version: &str) -> bool {
    says(Path::new("/usr/bin/333-nano"), "version", version) && says(Path::new("/usr/bin/333-standard"), "--version", version)
}

/// Whether the system's list of packages has 333 Standard at `version`, set up,
/// and at no other: rpm lists two after a computer that went off in between.
fn whole(kind: Kind, version: &str) -> bool {
    if kind == Kind::Arch && listed_by_pacman().iter().any(|(_, whole)| !whole) {
        return false;
    }
    let mut c = match kind {
        Kind::Rpm => system("/usr/bin/rpm"),
        Kind::Deb => system("/usr/bin/dpkg-query"),
        _ => system("/usr/bin/pacman"),
    };
    c.args(match kind {
        Kind::Rpm => &["-q", "--qf", "%{VERSION} installed\n", "333-standard"][..],
        Kind::Deb => &["-W", "-f", "${Version} ${db:Status-Status}\n", "333-standard"],
        _ => &["-Q", "333-standard"],
    });
    let said = c.output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    // Arch's packages have a number of their own after the version.
    said == format!("{version} installed") || said.strip_prefix("333-standard ").and_then(|v| v.rsplit_once('-')).is_some_and(|(v, _)| v == version)
}

/// Takes away the half-written files of an rpm that was cut short: it writes each
/// beside its place under a name of its own (`333-nano;6b2c1159`), and never comes
/// back for them.
fn sweep_rpm() {
    let half = |name: &str| name.rsplit_once(';').is_some_and(|(_, id)| id.len() == 8 && id.bytes().all(|b| b.is_ascii_hexdigit()));
    for (dir, ours) in [("/usr/bin", "333-"), (LINUX_DIR, ""), ("/usr/lib/333/modules", "")] {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with(ours) && half(&name) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// pacman's own list of what is installed: a folder for each package.
const PACMAN: &str = "/var/lib/pacman/local";

/// This package's folders in pacman's list, each with whether it is whole.
fn listed_by_pacman() -> Vec<(PathBuf, bool)> {
    let ours = |p: &Path| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("333-standard-"));
    let all = std::fs::read_dir(PACMAN).into_iter().flatten().flatten().map(|e| e.path());
    all.filter(|p| ours(p)).map(|p| (p.clone(), ["desc", "files"].iter().all(|f| p.join(f).is_file()))).collect()
}

/// Puts right what a computer that went off in the middle left pacman with, which
/// it leaves to its user: the lock of the one that ran then, for nothing can still
/// be at work, and a half-written entry for this package, which stops it.
fn mend_pacman() {
    let lock = Path::new("/var/lib/pacman/db.lck");
    let stat = std::fs::read_to_string("/proc/stat").unwrap_or_default();
    let on_since = stat.lines().find_map(|l| l.strip_prefix("btime ")).and_then(|t| t.parse::<u64>().ok());
    let made = std::fs::metadata(lock).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    if let (Some(on), Some(made)) = (on_since, made)
        && made.as_secs() < on
    {
        let _ = std::fs::remove_file(lock);
    }
    if !lock.exists() {
        for (half, _) in listed_by_pacman().into_iter().filter(|(_, whole)| !whole) {
            let _ = std::fs::remove_dir_all(half);
        }
    }
}

/// A program of the system with a clean environment: nothing of who asked for this
/// steers what root runs.
fn system(program: &str) -> Command {
    let mut c = Command::new(program);
    c.env_clear()
        .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
        .env("HOME", "/root")
        .env("LC_ALL", "C.UTF-8")
        .env("DEBIAN_FRONTEND", "noninteractive")
        .current_dir("/")
        .stdin(Stdio::null());
    c
}

/// Runs `cmd`; on failure its last words.
fn done(cmd: &mut Command) -> Result<(), Trouble> {
    let out = cmd.output().map_err(|e| Trouble::Manager(format!("{}: {e}", cmd.get_program().to_string_lossy())))?;
    if out.status.success() {
        return Ok(());
    }
    let said = [out.stdout, out.stderr].map(|b| String::from_utf8_lossy(&b).into_owned()).join("\n");
    let lines: Vec<&str> = said.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    // The managers' own words for what is wrong, else the end of what they said.
    let why: Vec<&str> = lines.iter().copied().filter(|l| ["E:", "error:", "Error:"].iter().any(|p| l.starts_with(p))).collect();
    let why = if why.is_empty() { lines.iter().rev().take(2).rev().copied().collect() } else { why };
    Err(Trouble::Manager(why.join(" ").chars().take(400).collect()))
}

/// Hands the package `file` to the package manager: an update or the version
/// before, or the same again where it is half in, with no repository asked.
fn install(kind: Kind, file: &Path) -> Result<(), Trouble> {
    match kind {
        // rpm itself: it refuses what a package lacks, as dnf does, and takes away
        // every other version, which dnf leaves after a change cut short.
        Kind::Rpm => {
            sweep_rpm();
            done(system("/usr/bin/rpm").args(["-U", "--oldpackage", "--replacepkgs", "--nosignature"]).arg(file))
        }
        Kind::Deb => {
            let apt = || {
                let options = [
                    "Dir::Etc::SourceList=/dev/null",
                    "Dir::Etc::SourceParts=/dev/null",
                    "APT::Sandbox::User=root",
                    "DPkg::Lock::Timeout=120",
                    "Dpkg::Options::=--force-confold",
                ];
                done(
                    system("/usr/bin/apt-get")
                        .args(options.iter().flat_map(|o| ["-o", o]))
                        .args(["-y", "-q", "--allow-downgrades", "--reinstall", "install"])
                        .arg(file),
                )
            };
            // A computer that went off with packages half set up needs that finished
            // first, whatever words apt has for it.
            apt().or_else(|_| {
                let _ = done(system("/usr/bin/dpkg").args(["--force-confold", "--configure", "-a"]));
                apt()
            })
        }
        // Its own settings name repositories; these name none.
        Kind::Arch => {
            let conf = Path::new(LINUX_STORE).join("pacman.conf");
            write(&conf, b"[options]\nArchitecture = auto\nLocalFileSigLevel = Optional\n")?;
            mend_pacman();
            // Cut short, it leaves files no package lists, which would stop it.
            let args = ["-U", "--noconfirm", "--noprogressbar", "--overwrite", "usr/*"];
            done(system("/usr/bin/pacman").arg("--config").arg(&conf).args(args).arg(file))
        }
        Kind::Mac | Kind::Windows => Err(Trouble::Refused(Refused::NoInstaller)),
    }
}

/// The user who asked, as `pkexec` or `sudo` says: their number and name.
fn asker() -> Option<(u32, String)> {
    let uid: u32 = ["PKEXEC_UID", "SUDO_UID"].iter().find_map(|k| std::env::var(k).ok())?.parse().ok().filter(|u| *u != 0)?;
    let out = system("/usr/bin/id").args(["-nu", &uid.to_string()]).output().ok()?;
    let name = String::from_utf8(out.stdout).ok()?.trim().to_string();
    let plain = !name.is_empty() && name.len() <= 64 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-@+".contains(&b));
    plain.then_some((uid, name))
}

/// The rules that let `name` have a newer 333 installed without a password, in
/// both forms polkit has had: each file and its text.
fn rules(uid: u32, name: &str) -> [(PathBuf, String); 2] {
    let file = format!("49-333-standard-{uid}");
    [
        (
            Path::new(RULES).join(format!("{file}.rules")),
            format!(
                "// 333 Standard: {name} chose to have new versions installed by themselves.\n\
                 polkit.addRule(function(action, subject) {{\n\
                 \x20   if (action.id == \"{ACTION}\" && subject.user == \"{name}\") {{\n\
                 \x20       return polkit.Result.YES;\n\
                 \x20   }}\n\
                 }});\n"
            ),
        ),
        (
            Path::new(OLD_RULES).join(format!("{file}.pkla")),
            format!("[333 Standard updates]\nIdentity=unix-user:{name}\nAction={ACTION}\nResultAny=yes\nResultInactive=yes\nResultActive=yes\n"),
        ),
    ]
}

/// Lets the user who asked have `put` run without a password from now on, or no
/// longer. All it can do for them is install a newer 333 that 333 signed.
fn auto(on: bool) -> Result<String, Trouble> {
    if !root() {
        return Err(Trouble::NotRoot);
    }
    let (uid, name) = asker().ok_or(Trouble::NotRoot)?;
    for (path, text) in rules(uid, &name) {
        if !on {
            let _ = std::fs::remove_file(&path);
        } else if path.parent().is_some_and(Path::is_dir) {
            write(&path, text.as_bytes())?;
            // Readable by polkit's own user, whatever the caller's umask.
            std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o644)).map_err(at(&path))?;
        }
    }
    Ok(if on { "on".into() } else { "off".into() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rule_lets_one_user_do_one_thing() {
        let [(path, js), (old, pkla)] = rules(1000, "sun");
        assert!(path.ends_with("49-333-standard-1000.rules") && old.ends_with("49-333-standard-1000.pkla"));
        assert!(js.contains("action.id == \"dev.the333.standard.update\" && subject.user == \"sun\""));
        assert!(pkla.contains("Identity=unix-user:sun\nAction=dev.the333.standard.update\n"));
        let policy = include_str!("../../packaging/dev.the333.standard.policy");
        assert!(policy.contains(&format!("<action id=\"{ACTION}\">")), "polkit knows the action by this name");
    }

    #[test]
    fn a_command_it_does_not_know_does_nothing() {
        for bad in [&["put"][..], &["back", "x"], &["auto"], &["auto", "maybe"], &["sh"], &[]] {
            assert!(run(bad).is_none(), "{bad:?}");
        }
        if !root() {
            assert_eq!(run(&["back"]), Some(Err(Trouble::NotRoot)));
            assert_eq!(run(&["auto", "on"]), Some(Err(Trouble::NotRoot)));
        }
    }
}
