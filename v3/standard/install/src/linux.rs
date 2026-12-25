//! Linux: the package goes to the system's own package manager, so the system
//! knows what is installed and who installed it. No repository is asked and
//! nothing is downloaded: the package is here, and a node that reaches the network
//! only through Tor or a VPN must not have its computer ask for 333 any other way.

use crate::store::{Hands, Machine, write};
use crate::{Trouble, VERSION, at, keys, says};
use n333_modkit::update::{Kind, LINUX_DIR, LINUX_STORE, PACMAN, Refused, noted_by_pacman};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Where polkit reads rules an administrator made.
const RULES: &str = "/etc/polkit-1/rules.d";
/// The same before polkit 0.106 (Ubuntu 22.04).
const OLD_RULES: &str = "/etc/polkit-1/localauthority/50-local.d";
/// How the names of those rules begin; the number of the user follows.
const RULE: &str = "49-333-standard-";
/// What `put` is to polkit (`packaging/dev.the333.standard.policy`).
const ACTION: &str = "dev.the333.standard.update";

/// Runs the command `args`; `None` when it is none.
pub(crate) fn run(args: &[&str]) -> Option<Result<String, Trouble>> {
    let done = match args {
        ["put", new] => put(Path::new(new), None),
        ["put", new, old] => put(Path::new(new), Some(Path::new(old))),
        ["back"] => with_machine(|m, h| m.back(h)),
        ["auto", on @ ("on" | "off")] => auto(*on == "on"),
        ["remove"] => remove(),
        ["leave"] => leave(),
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

/// Which package this is: it comes from the package, not from who runs this.
fn kind() -> Result<Kind, Trouble> {
    if !root() {
        return Err(Trouble::NotRoot);
    }
    Kind::installed(Path::new(LINUX_DIR), Path::new(PACMAN)).ok_or(Trouble::Refused(Refused::NoInstaller))
}

fn with_machine(f: impl FnOnce(&Machine<'_>, &mut Hands<'_>) -> Result<String, Trouble>) -> Result<String, Trouble> {
    let kind = kind()?;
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
    if kind == Kind::Arch && noted_by_pacman(Path::new(PACMAN)).iter().any(|(_, whole)| !whole) {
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
    for (dir, ours) in [("/usr/bin", "333-"), (LINUX_DIR, ""), ("/usr/lib/333/modules", ""), ("/usr/lib/333/plugins", "")] {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with(ours) && half(&name) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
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
        for (half, _) in noted_by_pacman(Path::new(PACMAN)).into_iter().filter(|(_, whole)| !whole) {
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

/// Runs apt with `words` on `what`, a package's file or name, with no repository asked.
fn apt(words: &[&str], what: &OsStr) -> Result<(), Trouble> {
    let options = [
        "Dir::Etc::SourceList=/dev/null",
        "Dir::Etc::SourceParts=/dev/null",
        "APT::Sandbox::User=root",
        "DPkg::Lock::Timeout=120",
        "Dpkg::Options::=--force-confold",
    ];
    let run = || done(system("/usr/bin/apt-get").args(options.iter().flat_map(|o| ["-o", o])).args(["-y", "-q"]).args(words).arg(what));
    // A computer that went off with packages half set up needs that finished
    // first, whatever words apt has for it.
    run().or_else(|_| {
        let _ = done(system("/usr/bin/dpkg").args(["--force-confold", "--configure", "-a"]));
        run()
    })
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
        Kind::Deb => apt(&["--allow-downgrades", "--reinstall", "install"], file.as_os_str()),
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

/// Has the package manager take 333 Standard off this computer, and takes away what
/// it leaves of the app: what [`Machine`] kept, the rules [`auto`] wrote and files of
/// a change cut short. The home of a node is its user's, and is not touched.
fn remove() -> Result<String, Trouble> {
    let kind = kind()?;
    let (keys, target) = (keys()?, n333_modkit::target_here());
    let machine = Machine { store: Path::new(LINUX_STORE), version: VERSION, kind, target: &target, keys: &keys };
    let held = machine.hold()?;
    let name = "333-standard";
    match kind {
        // Every version of it: a change cut short leaves two listed.
        Kind::Rpm => done(system("/usr/bin/rpm").args(["-e", "--allmatches", name]))?,
        // dpkg itself where apt cannot, for a trouble between other packages.
        Kind::Deb => apt(&["purge"], OsStr::new(name)).or_else(|e| done(system("/usr/bin/dpkg").args(["--purge", name])).map_err(|_| e))?,
        Kind::Arch => {
            mend_pacman();
            done(system("/usr/bin/pacman").args(["-R", "--noconfirm", "--noprogressbar", name]))?;
        }
        Kind::Mac | Kind::Windows => return Err(Trouble::Refused(Refused::NoInstaller)),
    }
    sweep_rpm();
    for (dir, end) in [(RULES, ".rules"), (OLD_RULES, ".pkla")] {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let file = e.file_name().to_string_lossy().into_owned();
            if file.strip_prefix(RULE).and_then(|n| n.strip_suffix(end)).is_some_and(|uid| uid.bytes().all(|b| b.is_ascii_digit())) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    let _ = std::fs::remove_dir_all(LINUX_STORE);
    drop(held);
    Ok("removed".into())
}

/// The nodes of `program` that run in `proc`, each by its folder there, its user's
/// number and its home.
fn nodes(proc: &Path, program: &Path) -> Vec<(PathBuf, u32, OsString)> {
    let of = |dir: PathBuf| {
        let exe = std::fs::read_link(dir.join("exe")).ok()?;
        let line = std::fs::read(dir.join("cmdline")).ok()?;
        let words: Vec<&[u8]> = line.split(|b| *b == 0).filter(|w| !w.is_empty()).collect();
        let [_, b"--home", home, .., b"run"] = words.as_slice() else { return None };
        let uid = std::fs::metadata(&dir).map(|m| std::os::unix::fs::MetadataExt::uid(&m)).ok()?;
        let home: &OsStr = std::os::unix::ffi::OsStrExt::from_bytes(home);
        // One started before the last update says its file is gone.
        let own = exe == program || exe.to_str().and_then(|e| e.strip_suffix(" (deleted)")).is_some_and(|e| Path::new(e) == program);
        own.then(|| (dir, uid, home.to_owned()))
    };
    std::fs::read_dir(proc).into_iter().flatten().flatten().filter_map(|e| of(e.path())).collect()
}

/// As the package goes, however it goes: every node of it stops, and no longer starts
/// with its user's session. Each is asked by its own program, run as its user. What
/// cannot be done here is no reason to keep the package: a node whose program is gone
/// ends by itself, and its unit does not start.
fn leave() -> Result<String, Trouble> {
    if !root() {
        return Err(Trouble::NotRoot);
    }
    let program = Path::new("/usr/bin/333-nano");
    for (proc, uid, home) in nodes(Path::new("/proc"), program) {
        let Some(name) = name_of(uid) else { continue };
        let env = std::fs::read(proc.join("environ")).unwrap_or_default();
        let own = env.split(|b| *b == 0).find_map(|e| e.strip_prefix(b"HOME=")).map(|h| -> &OsStr { std::os::unix::ffi::OsStrExt::from_bytes(h) });
        let mut c = system("/usr/bin/timeout");
        c.args(["40", "runuser", "-u", &name, "--"]).arg(program).arg("--home").arg(home).arg("stop");
        c.env("XDG_RUNTIME_DIR", format!("/run/user/{uid}")).env("HOME", own.unwrap_or(OsStr::new("/")));
        let _ = c.stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
    Ok("left".into())
}

/// The name of the user `uid`, where it is one a program can be given.
fn name_of(uid: u32) -> Option<String> {
    let out = system("/usr/bin/id").args(["-nu", &uid.to_string()]).output().ok()?;
    let name = String::from_utf8(out.stdout).ok()?.trim().to_string();
    let plain = !name.is_empty() && name.len() <= 64 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-@+".contains(&b));
    plain.then_some(name)
}

/// The user who asked, as `pkexec` or `sudo` says: their number and name.
fn asker() -> Option<(u32, String)> {
    let uid: u32 = ["PKEXEC_UID", "SUDO_UID"].iter().find_map(|k| std::env::var(k).ok())?.parse().ok().filter(|u| *u != 0)?;
    Some((uid, name_of(uid)?))
}

/// The rules that let `name` have a newer 333 installed without a password, in
/// both forms polkit has had: each file and its text.
fn rules(uid: u32, name: &str) -> [(PathBuf, String); 2] {
    let file = format!("{RULE}{uid}");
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
        assert!(policy.contains(">/usr/lib/333/remove</annotate>"));
    }

    #[test]
    fn a_node_is_known_by_its_program_and_what_it_was_told() {
        let proc = std::env::temp_dir().join(format!("333-install-proc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&proc);
        let program = Path::new("/usr/bin/333-nano");
        let nano = |n: &str, exe: &Path, line: &str| {
            let d = proc.join(n);
            std::fs::create_dir_all(&d).unwrap();
            std::os::unix::fs::symlink(exe, d.join("exe")).unwrap();
            std::fs::write(d.join("cmdline"), line).unwrap();
        };
        nano("10", program, "/usr/bin/333-nano\0--home\0/home/sun/my 333\0run\0");
        // The one that is taking the app away, a node alone, and another program.
        nano("11", program, "/usr/bin/333-nano\0--home\0/home/sun/.333-nano\0uninstall\0yes\0");
        nano("12", Path::new("/home/sun/333-nano"), "333-nano\0--home\0/home/sun/.333-nano\0run\0");
        nano("13", Path::new("/usr/bin/sh"), "sh\0--home\0/\0run\0");
        // One that still runs the version before an update.
        nano("14", Path::new("/usr/bin/333-nano (deleted)"), "/usr/bin/333-nano\0--home\0/home/sun/old\0run\0");
        let mut found: Vec<OsString> = nodes(&proc, program).into_iter().map(|(_, _, home)| home).collect();
        found.sort();
        assert_eq!(found, ["/home/sun/my 333", "/home/sun/old"]);
        std::fs::remove_dir_all(&proc).unwrap();
    }

    #[test]
    fn a_command_it_does_not_know_does_nothing() {
        for bad in [&["put"][..], &["back", "x"], &["auto"], &["auto", "maybe"], &["sh"], &[]] {
            assert!(run(bad).is_none(), "{bad:?}");
        }
        if !root() {
            assert_eq!(run(&["back"]), Some(Err(Trouble::NotRoot)));
            for only_root in [&["auto", "on"][..], &["remove"], &["leave"]] {
                assert_eq!(run(only_root), Some(Err(Trouble::NotRoot)));
            }
        }
    }
}
