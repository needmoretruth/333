//! A browser tab joins the network as a node and moves to `333-nano` under the
//! same name (`n333-lab tab BIN SITE SITEDIR CHROME DIR`, spec/stable.md 13).
//!
//! `a` begins with a WebSocket gateway, `b` joins. `s` serves the site
//! (`SITE serve` on `SITEDIR`) with `/gateway` leading to `a`'s gateway, as
//! the333.dev leads to the founder node's. On `w` a headless browser (`CHROME`,
//! Chromium's headless shell) opens `/tab` and presses start: the page's node
//! reaches `a` only through the site and the gateway, and `a` and `b` count it
//! present. Pictures of the page are taken in Korean and English at a phone's
//! and two computers' widths. Then the page shows its backup, the tab is
//! closed, and `333-nano restore` on `n` runs the identity again from that
//! backup: the same name, and `a` and `b` go on counting it.
//!
//! The browser runs in its own namespace beside the lab's other hosts and is
//! driven from there (`n333-lab tab-drive`, [`drive`]); the scene speaks to it
//! through files in its folder: `ask` holds one request, `answer` its answer.

use crate::cdp::Browser;
use crate::netns::{LAN, open_host, spawn};
use crate::run::{Run, pause};
use crate::scene::NO_DEFAULTS;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Epoch length of the lab network, in seconds.
pub(crate) const EPOCH: u64 = 20;
/// How many frames, one every 0.2 s, are taken from start on (the start to
/// running motion).
const FRAMES: u32 = 60;
/// The longest a step waits, in seconds.
const LIMIT: u64 = 300;
/// The site's address in the lab.
pub(crate) const SITE: &str = "10.33.0.20:8080";

fn shown(t: Option<f64>) -> String {
    t.map_or_else(|| format!("not within {LIMIT} s"), |s| format!("{s:.1} s"))
}

/// The run; `Err` only for a broken lab or a step that never happened.
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn tab_run(bin: &str, site: &str, site_dir: &str, chrome: &str, dir: &Path) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let result = scene(&mut run, site, site_dir, chrome);
    let _ = ask(&run.dir.join("w"), "quit", 10);
    run.stop();
    result
}

/// Asks the driver in `folder` for `request` and waits for its answer.
fn ask(folder: &Path, request: &str, seconds: u64) -> io::Result<String> {
    let answer = folder.join("answer");
    let _ = std::fs::remove_file(&answer);
    std::fs::write(folder.join("ask.part"), request)?;
    std::fs::rename(folder.join("ask.part"), folder.join("ask"))?;
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(seconds) {
        if let Ok(text) = std::fs::read_to_string(&answer) {
            let _ = std::fs::remove_file(&answer);
            return Ok(text);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err(io::Error::other(format!("the browser did not answer {request}")))
}

/// What the page shows: `name state neighbours present`.
fn state(folder: &Path) -> Vec<String> {
    ask(folder, "state", 20).unwrap_or_default().split_whitespace().map(str::to_string).collect()
}

/// The lab's network as the real one stands behind the333.dev: `a` begins
/// with a WebSocket gateway, `b` joins, `s` serves the site with `/gateway`
/// leading to `a`'s, and `more` hosts are opened beside them. Returns `a` and
/// `b`, `a`'s invitation and the nodes' common arguments.
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn network(run: &mut Run, site: &str, site_dir: &str, more: &[(&str, u8)]) -> io::Result<(Vec<usize>, String, Vec<String>)> {
    crate::netns::router(&run.dir)?;
    crate::netns::names(&run.dir, &[])?;
    for &(name, last) in [("a", 11), ("b", 12), ("s", 20)].iter().chain(more) {
        open_host(name, last)?;
    }
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let base: Vec<String> = ["--epoch-seconds", &EPOCH.to_string(), NO_DEFAULTS, "--no-nearby"].map(str::to_string).to_vec();
    let base_ref: Vec<&str> = base.iter().map(String::as_str).collect();
    std::fs::create_dir_all(run.dir.join("a"))?;
    std::fs::write(run.dir.join("a").join("settings"), format!("websocket {LAN}.11:3335\n"))?;
    let a = run.node("a", &[&base_ref[..], &["--listen", &format!("{LAN}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    let invite = crate::invite::invitation(run, a, false)?;
    let b = run.node("b", &[&base_ref[..], &["--listen", &format!("{LAN}.12:3333"), "join", &invite]].concat())?;
    let state_dir = run.dir.join("site-state");
    let (s, d) = (state_dir.to_string_lossy().into_owned(), run.dir.join("network.json").to_string_lossy().into_owned());
    let gateway = format!("{LAN}.11:3335");
    let site_log = run.dir.join("site.log");
    run.helpers.push(spawn(
        "s",
        &[site, "serve", "--site", site_dir, "--state", &s, "--observation", &d, "--listen", SITE, "--version", "lab", "--gateway", &gateway],
        &site_log,
    )?);
    Ok((vec![a, b], invite, base))
}

fn scene(run: &mut Run, site: &str, site_dir: &str, chrome: &str) -> io::Result<()> {
    let (w, invite, base) = network(run, site, site_dir, &[("n", 13), ("w", 21)])?;
    let base: Vec<&str> = base.iter().map(String::as_str).collect();
    let folder = run.dir.join("w");
    std::fs::create_dir_all(&folder)?;
    let me = std::env::current_exe()?.to_string_lossy().into_owned();
    let url = format!("http://{SITE}/tab");
    run.helpers.push(spawn("w", &[&me, "tab-drive", chrome, &url, &folder.to_string_lossy()], &run.dir.join("drive.log"))?);
    ask(&folder, "ready", 60)?;
    shots(&folder, "ready")?;
    let t = Instant::now();
    let named = ask(&folder, &format!("film 1440 {FRAMES}"), 120)?;
    println!("TAB the page showed its name {named} after start; frames every 0.2 s in {}", folder.join("shots").display());
    let name = loop {
        let s = state(&folder);
        if let Some(n) = s.first().filter(|n| n.starts_with("333")) {
            break n.clone();
        }
        if t.elapsed() > Duration::from_secs(LIMIT) {
            return Err(io::Error::other("the tab made no identity"));
        }
        pause(1);
    };
    println!("TAB the page made {} in {:.1} s", short(&name), t.elapsed().as_secs_f64());
    println!("TAB a and b count it present {}", shown(run.seen_by_all(&w, &name, LIMIT)));
    let before = presents(run, &w, &name);
    pause(EPOCH * 3);
    let after = presents(run, &w, &name);
    println!("TAB PRESENT at a, b went from {before:?} to {after:?} over 3 epochs; the page shows {:?}", state(&folder));
    shots(&folder, "running")?;
    move_to_nano(run, &w, &name, &invite, &base, &folder, &before)
}

/// The person shows the backup, closes the tab and restores on `n`; `a` and
/// `b` (`w`) go on counting the name (`before`: their PRESENT before).
fn move_to_nano(run: &mut Run, w: &[usize], name: &str, invite: &str, base: &[&str], folder: &Path, before: &[u32]) -> io::Result<()> {
    let (w, name, folder) = (w.to_vec(), name.to_string(), folder.to_path_buf());
    ask(&folder, "backup", 30)?;
    let backup_file = folder.join("backup");
    let backup = std::fs::read_to_string(&backup_file)?;
    std::fs::remove_file(&backup_file)?;
    ask(&folder, "close", 30)?;
    let closed = presents(run, &w, &name);
    pause(EPOCH * 2);
    println!("TAB tab closed: PRESENT at a, b {closed:?}, then {:?} two epochs later", presents(run, &w, &name));
    let home = run.dir.join("n");
    std::fs::create_dir_all(&home)?;
    let t = Instant::now();
    let listen = format!("{LAN}.13:3333");
    let args = [base, &["--listen", &listen, "--direct", "restore", invite]].concat();
    run.nano_input("n", &home, &args, &format!("{backup}\n"))?;
    println!("TAB restored on n in {:.0} s", t.elapsed().as_secs_f64());
    let n = run.adopt("n", &name)?;
    let names = crate::nodes::rows_local(run, n);
    println!("TAB n runs {:?}: the same name {}", names.iter().map(|n| short(n)).collect::<Vec<_>>(), if names == [name.clone()] { "yes" } else { "NO" });
    let moved = presents(run, &w, &name);
    pause(EPOCH * 3);
    let later = presents(run, &w, &name);
    let grew = later.iter().zip(&moved).all(|(l, m)| l > m) && moved.iter().zip(before).all(|(m, b)| m >= b);
    println!(
        "TAB PRESENT at a, b {moved:?} at the move, {later:?} three epochs later: attendance goes on under the same name {}",
        if grew { "yes" } else { "NO" }
    );
    Ok(())
}

fn short(id: &str) -> &str {
    id.get(..12).unwrap_or(id)
}

fn presents(run: &Run, watchers: &[usize], id: &str) -> Vec<u32> {
    watchers.iter().map(|&w| run.present(w, id).unwrap_or(0)).collect()
}

/// Pictures of the page in Korean and English, at a phone's width and two
/// computers', light; and the phone's in dark.
fn shots(folder: &Path, label: &str) -> io::Result<()> {
    for (lang, path) in [("ko", "/ko/tab"), ("en", "/tab")] {
        for (width, scheme) in [(390, "light"), (1280, "light"), (1440, "light"), (390, "dark")] {
            ask(folder, &format!("shot {path} {width} {scheme} {label}-{lang}-{width}-{scheme}.png"), 60)?;
        }
    }
    ask(folder, &format!("shot /tab 1280 light {label}-back.png"), 60)?;
    println!("TAB pictures of the {label} page in {}", folder.join("shots").display());
    Ok(())
}

/// The script that reads what the page shows.
const STATE: &str = "(() => { const p = document.querySelector('[data-tab]'); const t = (n) => (p.querySelector(`[data-${n}]`) || {}).textContent || '-'; \
return [p.dataset.name || '-', p.dataset.state || '-', t('tab-neighbours'), t('tab-present')].join(' '); })()";

/// Presses the page's start.
const START: &str = "document.querySelector('[data-tab-start]').click(), 'ok'";

/// Presses start and takes a frame of the page every 0.2 s, `count` of them,
/// at `width`, light (`film-NN-MS.png`, MS from the press); answers when the
/// page first showed its name, or `never`.
fn film(b: &mut Browser, page: &str, width: u32, count: u32, folder: &Path) -> io::Result<String> {
    b.view(page, width, 900, "light")?;
    std::thread::sleep(Duration::from_millis(400));
    b.eval(page, START)?;
    let t = Instant::now();
    let mut named = None;
    for i in 0..count {
        let ms = t.elapsed().as_millis();
        b.frame(page, &folder.join("shots").join(format!("film-{i:02}-{ms:05}.png")))?;
        if named.is_none() && b.eval(page, "document.querySelector('[data-tab]').dataset.name || ''")?.as_str().is_some_and(|n| n.starts_with("333")) {
            named = Some(ms);
        }
        let next = Duration::from_millis(200 * (u64::from(i) + 1));
        std::thread::sleep(next.saturating_sub(t.elapsed()));
    }
    Ok(named.map_or_else(|| "never".into(), |ms| format!("{ms} ms")))
}

/// True once the page has loaded.
const LOADED: &str = "document.readyState === 'complete' && !!document.querySelector('[data-tab]')";

/// Shows the backup on the page and writes it to `backup` in `folder`, for
/// the scene to restore from (never into a log).
fn backup(b: &mut Browser, page: &str, folder: &Path) -> io::Result<String> {
    b.eval(page, "document.querySelector('[data-tab-backup]').click(), 'ok'")?;
    b.wait(page, "document.querySelector('[data-tab-backup-text]').textContent.startsWith('333backup')", 20);
    let text = b.eval(page, "document.querySelector('[data-tab-backup-text]').textContent")?;
    std::fs::write(folder.join("backup"), text.as_str().unwrap_or_default())?;
    Ok("ok".into())
}

/// Opens `url` in the tab itself, as a person opens the page again (a node
/// made before starts again from what the browser kept), and takes its picture.
fn shoot(b: &mut Browser, page: &str, url: &str, width: u32, scheme: &str, file: &Path) -> io::Result<()> {
    b.navigate(page, url)?;
    b.wait(page, LOADED, 30);
    b.wait(page, "!!document.querySelector('[data-tab]').dataset.state || !document.querySelector('[data-tab-ready]').hidden", 30);
    std::thread::sleep(Duration::from_millis(1500));
    b.shot(page, width, scheme, file)
}

/// `n333-lab tab-drive CHROME URL FOLDER`: the browser of [`tab_run`], run in
/// the browser's namespace. Answers each request the scene writes to `ask`.
///
/// # Errors
/// When the browser cannot start.
pub(crate) fn drive(chrome: &str, url: &str, folder: &str) -> io::Result<()> {
    let folder = PathBuf::from(folder);
    std::fs::create_dir_all(folder.join("shots"))?;
    let mut b = Browser::start(chrome, &folder.join("profile"))?;
    let (target, page) = b.open(url)?;
    let origin = url.split("/tab").next().unwrap_or(url).to_string();
    loop {
        let Ok(request) = std::fs::read_to_string(folder.join("ask")) else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        let _ = std::fs::remove_file(folder.join("ask"));
        let words: Vec<&str> = request.split_whitespace().collect();
        let answer = match words.as_slice() {
            ["ready"] => b.wait(&page, LOADED, 30).to_string(),
            ["start"] => b.eval(&page, START)?.to_string(),
            ["film", width, count] => film(&mut b, &page, width.parse().unwrap_or(1440), count.parse().unwrap_or(FRAMES), &folder)?,
            ["state"] => b.eval(&page, STATE)?.as_str().unwrap_or("-").to_string(),
            ["backup"] => backup(&mut b, &page, &folder)?,
            ["shot", path, width, scheme, file] => {
                shoot(&mut b, &page, &format!("{origin}{path}"), width.parse().unwrap_or(390), scheme, &folder.join("shots").join(file))?;
                "ok".into()
            }
            ["close"] => {
                b.close(&target)?;
                "ok".into()
            }
            ["quit"] => {
                std::fs::write(folder.join("answer"), "ok")?;
                b.stop();
                return Ok(());
            }
            _ => "unknown".into(),
        };
        std::fs::write(folder.join("answer.part"), answer)?;
        std::fs::rename(folder.join("answer.part"), folder.join("answer"))?;
    }
}
