//! Restoring by hand in 333 Standard (`n333-lab restore-window BIN DIR
//! SCRIPT`): `a` begins and `b` joins, `o` joins and is counted; then `o`'s
//! folder is deleted whole and `SCRIPT LANG HOME BIN BACKUP-FILE DIR` runs in
//! `o`'s namespace, once in Korean and once in English: it opens the window on
//! the empty home, types the backup and takes the pictures. After each, the run
//! prints whether `a` and `b` count `o` again.
//!
//! The backup file is the lab identity's, readable by its owner only, and
//! deleted at the end; nothing prints it.

use crate::netns::{self, LAN, open_host};
use crate::run::{Run, pause};
use crate::scene::NO_DEFAULTS;
use std::io;
use std::path::Path;

/// Epoch length of the lab network, in seconds.
const EPOCH: u64 = 20;

/// The run; `Err` only for a broken lab or a step that never happened.
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn restore_window_run(bin: &str, dir: &Path, script: &str) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let result = scene(&mut run, script);
    let _ = std::fs::remove_file(dir.join("backup"));
    run.stop();
    result
}

fn scene(run: &mut Run, script: &str) -> io::Result<()> {
    netns::router(&run.dir)?;
    netns::names(&run.dir, &[])?;
    for (name, last) in [("a", 11), ("b", 12), ("o", 15)] {
        open_host(name, last)?;
    }
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let epoch = EPOCH.to_string();
    let base = ["--epoch-seconds", epoch.as_str(), NO_DEFAULTS, "--no-nearby"];
    let a = run.node("a", &[&base[..], &["--listen", &format!("{LAN}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    let invite = crate::invite::invitation(run, a, false)?;
    let b = run.node("b", &[&base[..], &["--listen", &format!("{LAN}.12:3333"), "join", &invite]].concat())?;
    let o = run.node("o", &[&base[..], &["--listen", &format!("{LAN}.15:3333"), "join", &invite]].concat())?;
    let id = run.id(o);
    let w = [a, b];
    let seen = run.seen_by_all(&w, &id, 300);
    println!("WINDOW o counted by a and b after {}", seen.map_or_else(|| "more than 300 s".to_string(), |s| format!("{s:.0} s")));
    let secret = run.dir.join("backup");
    let backup = run.nodes.get(o).map(|n| n.backup.clone()).unwrap_or_default();
    std::fs::write(&secret, format!("{backup}\n"))?;
    std::fs::set_permissions(&secret, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    for lang in ["ko", "en"] {
        run.halt(o)?;
        let home = run.home(o);
        // The settings a release carries: a lab network on 20-second epochs
        // that the invitation leads to (the window gives the nano no options).
        std::fs::remove_dir_all(&home)?;
        std::fs::create_dir_all(&home)?;
        let settings = format!("net {EPOCH}\nlisten {LAN}.15:3333\njoin {invite}\ndefault-sources 0\nnearby 0\nmainline-dht 0\n");
        std::fs::write(home.join("settings"), settings)?;
        println!("WINDOW {lang}: o's folder deleted whole; the window opens on an empty home");
        let shown = netns::ns("o", &[script, lang, &home.to_string_lossy(), &run.bin, &secret.to_string_lossy(), &run.dir.to_string_lossy()]);
        println!("WINDOW {lang}: the script said {}", shown.map_or_else(|e| format!("(failed: {e})"), |s| s.trim().to_string()));
        if let Some(n) = run.nodes.get_mut(o) {
            n.pid = crate::nodes::running(&home);
        }
        let before: Vec<u32> = w.iter().map(|&i| run.present(i, &id).unwrap_or(0)).collect();
        pause(EPOCH * 2);
        let after: Vec<u32> = w.iter().map(|&i| run.present(i, &id).unwrap_or(0)).collect();
        println!("WINDOW {lang}: PRESENT of o at a and b went from {before:?} to {after:?} over 2 epochs after the restore");
    }
    Ok(())
}
