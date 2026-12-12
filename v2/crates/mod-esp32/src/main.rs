//! `333-mod-esp32`: a 333 node on an ESP32-S3 board, set up from this computer
//! over the board's USB cable (`333-nano esp32 ...`).
//!
//! The board runs `n333-zero`, the same engine as this computer's node built for
//! the chip. Everything costly is done here instead: the identity is made here
//! and its address records signed here ahead of time, and the firmware written
//! from here. Commands:
//!
//! - `flash [IMAGE]`: writes the whole firmware (bootloader, partitions, app);
//! - `update [IMAGE]`: writes a new app, keeping the board's identity and journal;
//! - `setup`: puts in the network of this computer's node and a new identity;
//! - `records ID [COUNT]`: signs and puts in more address records;
//! - `cross ID`: puts in the crossings to the switch this computer's node
//!   names (the module does it by itself each time it finds the board);
//! - `wifi`: puts in the Wi-Fi (from a file, or `N333_WIFI_SSID` and
//!   `N333_WIFI_PASSWORD`) and its time servers; the board then runs on its own;
//! - `bridge`: carries the board's connections through this computer;
//! - `log`: shows what the board prints, sending it nothing;
//! - `status`: what the board says of itself;
//! - `add screen|ko`, `remove screen|ko`: the board's modules ([`parts`]).
//!
//! Started by the node with no command, it runs as a module: it looks for a
//! board and carries its connections while it is switched on ([`watch`]).

#![forbid(unsafe_code)]

mod bridge;
mod cable;
mod cross;
mod parts;
mod rom;
mod setup;
mod watch;

use cable::Cable;
use n333_wire::Identity;
use n333_zero::settings::Via;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

/// Where the app starts in the board's flash (the factory partition).
const APP: u32 = 0x1_0000;
/// Address records put in by `setup`: 90 epochs apart, 20 cover a year of
/// day-long epochs.
const RECORDS: u64 = 20;
/// The commands that talk to a board over its port.
const USES_BOARD: [&str; 13] = ["flash", "update", "add", "remove", "setup", "records", "cross", "wifi", "leave-wifi", "bridge", "log", "status", "bench"];

const USAGE: &str = "usage: 333-mod-esp32 [--home DIR] [--port PATH] COMMAND
  (the port defaults to the Espressif board in /dev/serial/by-id, or
  /dev/cu.usbmodem... on macOS; on Windows name it: --port COM5)
  (with no command and started by 333-nano: look for the board and carry its
  connections while the module is on)
  flash [IMAGE]        write the whole firmware (zero-full.bin, zero-screen-full.bin with the screen)
  update [IMAGE]       write a new app, keeping identity and journal (zero-app.bin)
  add screen|ko        add the screen (OLED and BOOT button), or a language for it
  remove screen|ko     take one out again
  setup [--watch K] [--via cable|wifi]
                       put in this computer's network and a new identity
  records ID [COUNT]   sign and put in more address records
  cross ID             put in the crossings to the switch the node names
  wifi [--from FILE] [--time HOST:PORT]...
                       put in the Wi-Fi (FILE: its name on line 1, its password on
                       line 2; else N333_WIFI_SSID and N333_WIFI_PASSWORD) and where
                       the board takes the time from (pool.ntp.org:123 when not named)
  leave-wifi           the board leaves its Wi-Fi for a minute, then joins again
  bridge [--every S]   carry the board's connections through this computer
  log                  show what the board prints, sending it nothing
  status               what the board says of itself
  bench                the board's timings (a firmware built with bench)";

/// The options every command takes, and the rest.
struct Args {
    home: PathBuf,
    /// The board's port, or why there is none.
    port: Result<PathBuf, String>,
    rest: Vec<String>,
}

fn args() -> Args {
    let mut it = std::env::args().skip(1);
    let mut a = Args { home: default_home(), port: board_port(), rest: Vec::new() };
    while let Some(x) = it.next() {
        match x.as_str() {
            "--home" => a.home = it.next().map_or(a.home, PathBuf::from),
            "--port" => a.port = it.next().map(PathBuf::from).ok_or_else(|| String::from("--port needs a path")),
            _ => a.rest.push(x),
        }
    }
    a
}

/// The board's serial port when none is named: the board that is plugged in
/// ([`found_port`]).
fn board_port() -> Result<PathBuf, String> {
    found_port().ok_or_else(|| {
        String::from("No board is attached: no Espressif USB device is plugged in. Plug the board into this computer with its USB port (not UART), or name the port with --port.")
    })
}

/// The port of a board that is plugged in. On Linux its name by USB identity,
/// which stays the same when the board comes back from a restart as another
/// `ttyACM` number; on macOS the chip's own USB port, `cu.usbmodem...`.
/// Windows gives its ports COM numbers that say nothing of the device: there
/// the port is named (`--port COM5`).
pub(crate) fn found_port() -> Option<PathBuf> {
    let first = |dir: &str, has: &str| std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| p.to_string_lossy().contains(has));
    first("/dev/serial/by-id", "Espressif").or_else(|| first("/dev", "cu.usbmodem"))
}

impl Args {
    /// The board's port, checked to be there. A Windows port (`COM5`) is no
    /// file, so only a `/dev` path is checked.
    fn port(&self) -> Result<&Path, String> {
        let p = self.port.as_deref().map_err(Clone::clone)?;
        if p.starts_with("/dev") && !p.exists() { Err(format!("No board is attached at {}.", p.display())) } else { Ok(p) }
    }
}

/// The nano's home when none is named, as `333-nano`'s.
fn default_home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from(".333-nano"), |h| PathBuf::from(h).join(".333-nano"))
}

/// Every value after `--name` in `rest`.
fn all(rest: &[String], name: &str) -> Vec<String> {
    rest.windows(2).filter(|w| w.first().is_some_and(|x| x == name)).filter_map(|w| w.get(1).cloned()).collect()
}

/// The value after `--name` in `rest`.
fn opt<'a>(rest: &'a [String], name: &str) -> Option<&'a str> {
    rest.iter().position(|x| x == name).and_then(|i| rest.get(i + 1)).map(String::as_str)
}

/// The image to write: the one named, else `default` beside this program, else
/// in the folder of the module setting `images` (an app that carries the images
/// sets it: `333-nano module set esp32 images DIR`).
fn image(home: &Path, named: Option<&String>, default: &str) -> PathBuf {
    if let Some(n) = named {
        return PathBuf::from(n);
    }
    let beside = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join(default))).filter(|p| p.is_file());
    let settings = n333_run_std::Home::new(home.to_path_buf()).settings().unwrap_or_default();
    let set = settings.modules.iter().find(|(k, _)| k == "mod.esp32.images").map(|(_, dir)| Path::new(dir).join(default));
    beside.or(set).unwrap_or_else(|| PathBuf::from(default))
}

/// Writes `image` at `offset` and waits for the new firmware's Hello.
fn write(port: &Path, file: &Path, offset: u32) -> Result<String, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    println!("Writing {} ({} KB) at {offset:#x}...", file.display(), bytes.len() / 1024);
    let rom = rom::Rom::enter(port).map_err(|e| e.to_string())?;
    let start = std::time::Instant::now();
    let mut shown = 0;
    rom.write(offset, &bytes, |n| {
        let tenth = n * 10 / bytes.len().max(1);
        if tenth > shown {
            shown = tenth;
            println!("  {}%", tenth * 10);
        }
    })
    .map_err(|e| e.to_string())?;
    println!("Written and checked in {} s. Restarting the board...", start.elapsed().as_secs());
    std::thread::sleep(Duration::from_secs(2));
    let (build, id) = Cable::open(port).and_then(|mut c| c.hello()).map_err(|e| e.to_string())?;
    Ok(format!("The board runs build {build}, identity {}.", id.as_deref().unwrap_or("none yet (run setup)")))
}

fn run(a: &Args) -> Result<String, String> {
    let e = |e: std::io::Error| e.to_string();
    let rest = &a.rest;
    if !rest.first().is_some_and(|c| USES_BOARD.contains(&c.as_str())) {
        return Err(USAGE.into());
    }
    let port = a.port()?;
    match rest.first().map(String::as_str) {
        Some("flash") => write(port, &image(&a.home, rest.get(1), parts::images(&keep(&a.home)).0), 0),
        Some("update") => write(port, &image(&a.home, rest.get(1), parts::images(&keep(&a.home)).1), APP),
        Some(verb @ ("add" | "remove")) => module(a, verb == "add", rest.get(1).map_or("", String::as_str)),
        Some("setup") => set_up(a),
        Some("records") => {
            let id = rest.get(1).and_then(|i| Identity::parse(i)).ok_or("records needs the board's identity")?;
            let count = rest.get(2).and_then(|c| c.parse().ok()).unwrap_or(RECORDS);
            let network = setup::network_of(&a.home, 0, Via::Cable).map_err(e)?;
            let local = setup::kept_identity(&keep(&a.home), &id).map_err(e)?;
            let from = n333_rules::epoch_at(setup::unix_now(), network.net);
            setup::put_records(&mut Cable::open(port).map_err(e)?, &local, &Identity(network.genesis), from, count).map_err(e)?;
            Ok(format!("Put in {count} address records."))
        }
        Some("cross") => cross_board(a, port),
        Some("wifi") => {
            let wifi = setup::wifi_given(opt(rest, "--from").map(Path::new), &all(rest, "--time"))?;
            let mut cable = Cable::open(port).map_err(e)?;
            setup::wifi(&mut cable, &wifi).map_err(e)?;
            cable.send(&n333_zero::cable::Line::Do("restart".into())).map_err(e)?;
            Ok(format!("Put in a Wi-Fi: {wifi:?}. The board restarts and joins it."))
        }
        Some("bridge") => {
            let every = opt(rest, "--every").and_then(|s| s.parse().ok()).unwrap_or(0);
            bridge::run(Cable::open(port).map_err(e)?, Duration::from_secs(every)).map_err(e)?;
            Ok(String::new())
        }
        Some("log") => {
            let mut cable = Cable::open(port).map_err(e)?;
            loop {
                if let Some(line) = cable.line(std::time::Instant::now() + Duration::from_secs(1)).map_err(e)? {
                    println!("{line}");
                }
            }
        }
        Some(word @ ("status" | "bench" | "leave-wifi")) => {
            let mut cable = Cable::open(port).map_err(e)?;
            let lines = cable.ask(word).map_err(e)?;
            Ok(lines.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join("\n"))
        }
        _ => Err(USAGE.into()),
    }
}

/// Puts in the crossings of the board named to the switch this computer's
/// node names.
fn cross_board(a: &Args, port: &Path) -> Result<String, String> {
    let e = |e: std::io::Error| e.to_string();
    let id = a.rest.get(1).and_then(|i| Identity::parse(i)).ok_or("cross needs the board's identity")?;
    let switch = cross::named(&a.home).ok_or("the node names no switch")?;
    let network = setup::network_of(&a.home, 0, Via::Cable).map_err(e)?;
    let mut cable = Cable::open(port).map_err(e)?;
    let to = cross::cross(&mut cable, &keep(&a.home), &id, &network, switch).map_err(e)?;
    // The board starts again to run under the switch the crossing names.
    cable.send(&n333_zero::cable::Line::Do("restart".into())).map_err(e)?;
    Ok(to.map_or_else(|| "The board is on the switch's suite already.".into(), |to| format!("The board goes on as {} at epoch {}.", to.text(), switch.epoch)))
}

/// Puts this computer's network and a new identity into the board, and the
/// language back if one was added.
fn set_up(a: &Args) -> Result<String, String> {
    let (e, rest) = (|e: std::io::Error| e.to_string(), &a.rest);
    let watch = opt(rest, "--watch").and_then(|w| w.parse().ok()).unwrap_or(0);
    let via = if opt(rest, "--via") == Some("wifi") { Via::Wifi } else { Via::Cable };
    let network = setup::network_of(&a.home, watch, via).map_err(e)?;
    let mut cable = Cable::open(a.port()?).map_err(e)?;
    let switch = cross::named(&a.home);
    let id = setup::setup(&mut cable, &keep(&a.home), &network, RECORDS, switch).map_err(e)?;
    // Before the switch, the crossing the board takes at it goes in now.
    if let Some(s) = switch
        && let Some(to) = cross::cross(&mut cable, &keep(&a.home), &id, &network, s).map_err(e)?
    {
        println!("The board goes on as {} at epoch {}.", to.text(), s.epoch);
    }
    // Emptying the board kept the language pack but not the choice of it.
    if let Some(code) = parts::language(&keep(&a.home)) {
        println!("  board: {}", parts::put_language(&mut cable, Some(&code)).map_err(e)?);
    }
    cable.send(&n333_zero::cable::Line::Do("restart".into())).map_err(e)?;
    Ok(format!(
        "The board is {} on the network of {} with its first contact {}. It restarts now.",
        id.text(),
        Identity(network.genesis).text(),
        network.contacts.first().map_or("-", |c| c.addr.as_str())
    ))
}

/// Adds (`on`) or removes module `part`: the screen is a firmware written over
/// the app, a language a pack put in over the cable (see [`parts`]).
fn module(a: &Args, on: bool, part: &str) -> Result<String, String> {
    let (e, dir) = (|e: std::io::Error| e.to_string(), keep(&a.home));
    if !parts::known(part) {
        return Err(format!("no module {part:?}: there is screen, and the languages ko"));
    }
    if part == parts::SCREEN {
        parts::note(&dir, part, on).map_err(e)?;
        if !on {
            parts::note(&dir, "ko", false).map_err(e)?;
        }
        let said = write(a.port()?, &image(&a.home, None, parts::images(&dir).1), APP)?;
        return Ok(format!("{said}\nThe screen is {}.", if on { "in: it shows the node in English" } else { "out" }));
    }
    let mut cable = Cable::open(a.port()?).map_err(e)?;
    let said = parts::put_language(&mut cable, on.then_some(part)).map_err(e)?;
    parts::note(&dir, part, on).map_err(e)?;
    Ok(format!("The board says: {said}. A long press of its BOOT button turns between English and the language."))
}

/// Where this computer keeps the seeds of the boards it set up: the module's
/// folder in the node's home.
pub(crate) fn keep(home: &Path) -> PathBuf {
    n333_modkit::Registry::of_home(home).data("esp32")
}

fn main() -> ExitCode {
    let a = args();
    // Started by the node: no command, and pipes instead of a terminal.
    if a.rest.is_empty() && !std::io::IsTerminal::is_terminal(&std::io::stdin()) {
        let rt = tokio::runtime::Builder::new_current_thread().enable_time().build();
        return match rt.map(|rt| rt.block_on(watch::run())) {
            Ok(Ok(())) => ExitCode::SUCCESS,
            Ok(Err(e)) | Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    }
    match run(&a) {
        Ok(s) => {
            if !s.is_empty() {
                println!("{s}");
            }
            ExitCode::SUCCESS
        }
        Err(s) => {
            eprintln!("{s}");
            ExitCode::FAILURE
        }
    }
}
