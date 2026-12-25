//! What each registration would write and run. Nothing is registered on the
//! machine running the tests: a real unit would start a node outside the test bed.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::*;

fn job(name: &str) -> Job {
    Job {
        name: name.into(),
        exe: PathBuf::from("/home/u/.local/bin/333-nano"),
        home: PathBuf::from("/home/u/my 333%"),
        path: "/home/u/.local/bin:/usr/bin".into(),
        user_home: PathBuf::from("/home/u"),
    }
}

#[test]
fn each_home_has_its_own_name() {
    assert_eq!(name(Path::new("/home/u/.333-nano"), true), "333-nano");
    let other = name(Path::new("/home/u/b"), false);
    assert!(other.starts_with("333-nano-") && other.len() == 17, "{other}");
    assert_ne!(other, name(Path::new("/home/u/c"), false));
}

// A systemd unit exists on Linux only, and its paths are joined with `/` there.
#[cfg(unix)]
#[test]
fn the_systemd_unit_runs_the_home_with_the_users_path_and_lingers() {
    let j = job("333-nano-1a2b3c4d");
    let p = linux::register(&j, false);
    let (path, text) = (&p.files[0].0, String::from_utf8(p.files[0].1.clone()).unwrap());
    assert_eq!(path, &PathBuf::from("/home/u/.config/systemd/user/333-nano-1a2b3c4d.service"));
    assert!(text.contains("ExecStart=\"/home/u/.local/bin/333-nano\" --home \"/home/u/my 333%%\" run"), "{text}");
    assert!(text.contains("Environment=\"PATH=/home/u/.local/bin:/usr/bin\""));
    assert!(text.contains("Restart=on-failure") && text.contains("WantedBy=default.target"));
    assert!(text.contains("StandardOutput=append:/home/u/my 333%%/log"), "{text}");
    assert_eq!(p.steps[1], run(&["systemctl", "--user", "enable", "333-nano-1a2b3c4d.service"]));
    assert_eq!(p.steps[2], run(&["systemctl", "--user", "restart", "333-nano-1a2b3c4d.service"]), "also when the node before it is still ending");
    assert_eq!(p.steps[3], run(&["loginctl", "enable-linger"]));
    assert_eq!(p.optional, vec![3], "linger may need polkit; the unit still runs from login");
    let root = linux::register(&j, true);
    assert_eq!(root.files[0].0, PathBuf::from("/etc/systemd/system/333-nano-1a2b3c4d.service"));
    assert!(String::from_utf8(root.files[0].1.clone()).unwrap().contains("WantedBy=multi-user.target"));
    assert_eq!(root.steps[2], run(&["systemctl", "restart", "333-nano-1a2b3c4d.service"]));
    assert_eq!(root.steps.len(), 3, "no linger for a system unit");
}

/// A unit whose program is gone is not tried again every ten seconds.
#[cfg(unix)]
#[test]
fn a_unit_runs_only_while_its_program_is_there() {
    let text = linux::unit(&Job { exe: "/opt/a 5%/333-nano".into(), ..job("333-nano") }, false);
    assert!(text.split("[Service]").next().unwrap().contains("\nConditionPathExists=/opt/a 5%%/333-nano\n"), "{text}");
}

#[cfg(unix)]
#[test]
fn the_homes_a_program_runs_are_read_from_its_units_and_agents() {
    let user = std::env::temp_dir().join(format!("n333-run-by-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let at = |name: &str, home: &str| Job { home: home.into(), user_home: user.clone(), ..job(name) };
    let (a, b) = (at("333-nano", "/home/u/.333-nano"), at("333-nano-1a2b3c4d", "/home/u/my \"333\" 5%\\x & <y>"));
    let other = Job { exe: "/usr/bin/333-nano".into(), ..at("333-nano-ffffffff", "/home/u/o") };
    for j in [&a, &b, &other] {
        for (path, bytes) in [(linux::unit_path(j, false), linux::unit(j, false)), (macos::plist_path(j), macos::plist(j))] {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }
    }
    let homes: Vec<PathBuf> = linux::run_by(&user, &a.exe, false).into_iter().map(|(_, h)| h).collect();
    assert_eq!(homes, [a.home.clone(), b.home.clone()]);
    assert_eq!(macos::run_by(&user, &a.exe), [a.home.clone(), b.home]);
    // One of an earlier release is written anew; one that is as it should be, or somebody's own, is not.
    assert_eq!(linux::freshen(&a, false), None);
    let path = linux::unit_path(&a, false);
    let old = linux::unit(&a, false).replace("ConditionPathExists", "# ConditionPathExists");
    std::fs::write(&path, &old).unwrap();
    assert_eq!(linux::freshen(&a, false).unwrap().files, [(path.clone(), linux::unit(&a, false).into_bytes())]);
    std::fs::write(&path, old.replace("# Written", "# Changed")).unwrap();
    assert_eq!(linux::freshen(&a, false), None);
    let _ = std::fs::remove_dir_all(&user);
}

#[test]
fn the_test_bed_never_registers_a_service() {
    // Under `unshare -r` (the lab) the user ids are mapped, so a service would run
    // outside the namespaces; kind() then says there is no service manager.
    let mapped = std::fs::read_to_string("/proc/self/uid_map").is_ok_and(|m| m.split_whitespace().collect::<Vec<_>>() != ["0", "0", "4294967295"]);
    if mapped {
        assert_eq!(kind(), Kind::None);
    }
}

/// systemd's own checker reads the unit (where systemd is installed).
#[test]
fn systemd_accepts_the_unit() {
    if !on_path("systemd-analyze") {
        return;
    }
    let dir = std::env::temp_dir().join(format!("n333-unit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let exe = std::env::current_exe().unwrap();
    let j = Job { exe, home: dir.clone(), ..job("333-nano-test") };
    let unit = dir.join("333-nano-test.service");
    std::fs::write(&unit, linux::unit(&j, false)).unwrap();
    let out = Command::new("systemd-analyze").args(["--user", "verify"]).arg(&unit).output().unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(out.status.success(), "{err}");
}

#[test]
fn the_launchd_agent_keeps_the_node_alive_from_login() {
    let j = job("333-nano");
    let text = macos::plist(&j);
    assert_eq!(macos::plist_path(&j), PathBuf::from("/home/u/Library/LaunchAgents/dev.the333.nano.plist"));
    assert!(text.contains("<key>Label</key><string>dev.the333.nano</string>"));
    assert!(text.contains("<string>/home/u/.local/bin/333-nano</string><string>--home</string><string>/home/u/my 333%</string><string>run</string>"));
    assert!(text.contains("<key>RunAtLoad</key><true/>") && text.contains("<key>SuccessfulExit</key><false/>"));
    assert!(text.contains("<key>PATH</key><string>/home/u/.local/bin:/usr/bin</string>"));
    assert!(macos::plist(&job("333-nano-00ff00ff")).contains("dev.the333.nano.00ff00ff"));
}

#[test]
fn the_windows_task_starts_wsl_at_logon_without_a_window_or_time_limit() {
    let text = wsl::task(&job("333-nano"), "Ubuntu-24.04");
    assert!(text.contains("<LogonTrigger><Enabled>true</Enabled></LogonTrigger>"));
    assert!(text.contains("<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>"));
    let want = r#"<Arguments>--headless wsl.exe -d Ubuntu-24.04 --exec /bin/sh -c &quot;exec \&quot;$0\&quot; --home \&quot;$1\&quot; run &gt;&gt;\&quot;$1/log\&quot; 2&gt;&amp;1&quot; /home/u/.local/bin/333-nano &quot;/home/u/my 333%&quot;</Arguments>"#;
    assert!(text.contains(want), "{text}");
    let bytes = wsl::utf16(&text);
    assert_eq!(&bytes[..4], &[0xFF, 0xFE, b'<', 0]);
}

#[test]
fn the_windows_startup_entry_runs_the_node_without_a_window_into_its_log() {
    let j = Job { exe: PathBuf::from(r"C:\Users\u\AppData\Local\Programs\333\333-nano.exe"), home: PathBuf::from(r"C:\Users\u\.333-nano"), ..job("333-nano") };
    let want = r#"conhost.exe --headless cmd.exe /d /s /c ""C:\Users\u\AppData\Local\Programs\333\333-nano.exe" --home "C:\Users\u\.333-nano" run >>""#;
    assert!(windows::line(&j).starts_with(want), "{}", windows::line(&j));
    assert!(windows::line(&j).ends_with(r#"log" 2>&1""#));
    let p = windows::register(&j);
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    assert_eq!(p.steps, vec![run(&["reg.exe", "add", key, "/v", "333-nano", "/t", "REG_SZ", "/d", &windows::line(&j), "/f"])]);
}

// A systemd unit exists on Linux only.
#[cfg(unix)]
#[test]
fn a_unit_goes_even_where_the_users_systemd_cannot_be_reached() {
    let dir = std::env::temp_dir().join(format!("n333-unregister-{}", std::process::id()));
    let j = Job { user_home: dir.clone(), ..job("333-nano-1a2b3c4d") };
    assert_eq!(linux::unregister(&j, false), None, "nothing registered");
    let unit = linux::unit_path(&j, false);
    let wanted = unit.with_file_name("default.target.wants").join("333-nano-1a2b3c4d.service");
    std::fs::create_dir_all(wanted.parent().unwrap()).unwrap();
    std::fs::write(&unit, "unit").unwrap();
    std::fs::write(&wanted, "link").unwrap();
    let mut p = linux::unregister(&j, false).unwrap();
    assert_eq!(p.steps[0], run(&["systemctl", "--user", "disable", "--now", "333-nano-1a2b3c4d.service"]));
    // As where it cannot be reached; no test talks to the systemd of this machine.
    p.steps[0] = run(&["n333-no-such-program"]);
    p.steps[3] = run(&["n333-no-such-program"]);
    assert_eq!(execute(&p).unwrap().len(), 2, "said, and gone on past");
    assert!(!unit.exists() && !wanted.exists());
    std::fs::remove_dir_all(&dir).unwrap();
}
