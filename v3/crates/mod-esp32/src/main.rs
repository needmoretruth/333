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
//!   `N333_WIFI_PASSWORD`) and its time servers; the board keeps its name and
//!   runs on its own;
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
mod claim;
mod cross;
mod parts;
mod rom;
mod setup;
mod watch;

use cable::{Cable, Trouble};
use claim::Claim;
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
  (the port defaults to the board that is plugged in)
  (with no command and started by 333-nano: look for the board and carry its
  connections while the module is on)
  flash [IMAGE]        write the whole firmware (zero-full.bin, zero-screen-full.bin with the screen)
  update [IMAGE]       write a new app, keeping its name and journal (zero-app.bin)
  add screen|ko        add the screen (OLED and BOOT button), or a language for it
  remove screen|ko     take one out again
  setup [--watch K] [--via cable|wifi] [--from FILE]
                       put in this computer's network and a new name, with
                       --via wifi also the Wi-Fi, given as for wifi below
  records ID [COUNT]   sign and put in more address records
  cross ID             put in the crossings to the switch the node names
  wifi [--from FILE] [--time HOST:PORT]...
                       put in the Wi-Fi (FILE: its name on line 1, its password on
                       line 2; else N333_WIFI_SSID and N333_WIFI_PASSWORD) and where
                       the board takes the time from (pool.ntp.org:123 when not named)
  leave-wifi           the board leaves its Wi-Fi for a minute, then joins again
  bridge [--every S]   carry the board's connections through this computer
  log [--for S]        show what the board prints, sending it nothing (for S
                       seconds; until it is stopped when not said)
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
/// ([`n333_modkit::ports::found`]).
fn board_port() -> Result<PathBuf, String> {
    n333_modkit::ports::found().ok_or_else(|| String::from("No board is plugged in. Plug it into this computer by its USB port, not the one marked UART."))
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

/// How often a write is tried: the chip's USB can leave the bus as it restarts
/// into its loader, and a part written stays written ([`rom::Rom::write`]).
const TRIES: u32 = 3;

/// Asks the board, while its firmware still runs, what it is before that is
/// written over: what it has beside the node is noted, so that what is written
/// has it too, and its screen says that it is being written. A firmware newer
/// than the one carried here stays (`flash`, or an image named, writes an older
/// one on purpose).
fn before(home: &Path, port: &Path, on_purpose: bool) -> Result<(), String> {
    let Some((mut cable, build)) = Cable::quick(port) else { return Ok(()) };
    if !on_purpose {
        keeps_newer(&build)?;
    }
    if let Some(Err(e)) = cable.ask("status").ok().map(|s| parts::Parts::said(&s).keep(&keep(home))) {
        n333_modkit::errln!("{e}");
    }
    // The panel keeps its last picture while the chip is in its loader.
    let _ = cable.send(&n333_zero::cable::Line::Do("writing".into()));
    std::thread::sleep(Duration::from_millis(500));
    Ok(())
}

/// Says no when the board's `build` is newer than the firmware of this version.
fn keeps_newer(build: &str) -> Result<(), String> {
    let own = env!("CARGO_PKG_VERSION");
    if n333_modkit::manifest::newer(build, own) {
        return Err(format!("The board has a newer firmware, {build}. This is version {own}: update it first."));
    }
    Ok(())
}

/// Writes `image` at `offset` and waits for the new firmware's Hello.
fn write(claim: &Claim, port: &Path, file: &Path, offset: u32) -> Result<(String, Option<String>), String> {
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    n333_modkit::outln!("Writing {} ({} KB) at {offset:#x}...", file.display(), bytes.len() / 1024);
    let start = std::time::Instant::now();
    let mut shown = 0;
    let mut told = |n: usize| {
        // The last of the hundred is the new firmware's start.
        let done = n * 99 / bytes.len().max(1);
        claim.percent(done);
        if done / 10 > shown {
            shown = done / 10;
            n333_modkit::outln!("  {}%", shown * 10);
        }
    };
    claim.percent(0);
    let mut tried = 1;
    while let Err(e) = rom::Rom::enter(port).and_then(|rom| rom.write(offset, &bytes, &mut told)) {
        if tried == TRIES {
            return Err(match e.kind() {
                std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ResourceBusy => Trouble::of(&e).say(port),
                _ if n333_modkit::ports::found().is_none() => "The board was unplugged before its firmware was whole. Plug it in and write it again.".into(),
                _ => format!("The firmware was not written whole: {}. Keep the board plugged in and write it again.", e.to_string().trim_end_matches('.')),
            });
        }
        n333_modkit::outln!("  {e}: trying again");
        tried += 1;
        std::thread::sleep(Duration::from_secs(1));
    }
    n333_modkit::outln!("Written and checked in {} s. Restarting the board...", start.elapsed().as_secs());
    let (_, build, id) = reach(port)?;
    claim.percent(100);
    n333_modkit::outln!("The board runs build {build}, name {}.", id.as_deref().unwrap_or("none yet (run setup)"));
    Ok((build, id))
}

/// The board at `port`, answering: its cable, build and name.
fn reach(port: &Path) -> Result<(Cable, String, Option<String>), String> {
    Cable::find(port, cable::PATIENT, true, &|| Box::new(|| false)).map_err(|t| t.say(port))
}

/// The cable to the board at `port`, once it answered.
fn cable(port: &Path) -> Result<Cable, String> {
    reach(port).map(|(c, ..)| c)
}

/// The claim's word for the command `rest` ([`claim`]): what the window says.
fn work(rest: &[String]) -> &'static str {
    match (rest.first().map_or("", String::as_str), rest.get(1).map_or("", String::as_str)) {
        ("flash", _) => "flash",
        ("update", _) => "update",
        ("add", parts::SCREEN) => "screen",
        ("remove", parts::SCREEN) => "screen-off",
        ("add" | "remove", _) => "language",
        ("setup", _) => "setup",
        ("wifi" | "leave-wifi", _) => "wifi",
        _ => "work",
    }
}

fn run(a: &Args) -> Result<String, String> {
    let e = |e: std::io::Error| e.to_string();
    let rest = &a.rest;
    if !rest.first().is_some_and(|c| USES_BOARD.contains(&c.as_str())) {
        return Err(USAGE.into());
    }
    let port = a.port()?;
    let claim = Claim::take(&keep(&a.home), work(rest))?;
    match rest.first().map(String::as_str) {
        Some("flash") => {
            before(&a.home, port, true)?;
            let (build, id) = write(&claim, port, &image(&a.home, rest.get(1), parts::images(&keep(&a.home)).0), 0)?;
            Ok(format!("The firmware is in, version {build}.{}", if id.is_none() { " Set the board up next." } else { "" }))
        }
        Some("update") => {
            before(&a.home, port, rest.get(1).is_some())?;
            let (build, _) = write(&claim, port, &image(&a.home, rest.get(1), parts::images(&keep(&a.home)).1), APP)?;
            Ok(format!("The board runs version {build}."))
        }
        Some(verb @ ("add" | "remove")) => module(a, &claim, verb == "add", rest.get(1).map_or("", String::as_str)),
        Some("setup") => set_up(a),
        Some("records") => more_records(a, port),
        Some("cross") => cross_board(a, port),
        Some("wifi") => move_to_wifi(a, port),
        Some("bridge") => {
            let every = opt(rest, "--every").and_then(|s| s.parse().ok()).unwrap_or(0);
            bridge::run(cable(port)?, Duration::from_secs(every), &|_| ()).map_err(e)?;
            Ok(String::new())
        }
        Some("log") => log(port, rest),
        Some(word @ ("status" | "bench" | "leave-wifi")) => {
            let mut cable = cable(port)?;
            let lines = cable.ask(word).map_err(e)?;
            Ok(lines.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join("\n"))
        }
        _ => Err(USAGE.into()),
    }
}

/// Shows what the board on `port` prints, for as long as the words say (`log --for
/// S`), or until this program is stopped.
fn log(port: &Path, words: &[String]) -> Result<String, String> {
    let e = |e: std::io::Error| e.to_string();
    let long = match (words.get(1).map(String::as_str), words.get(2).map(|n| n.parse::<u64>())) {
        (None, _) => None,
        (Some("--for"), Some(Ok(s))) => Some(Duration::from_secs(s)),
        _ => return Err(USAGE.into()),
    };
    let mut cable = Cable::open(port).map_err(e)?;
    let start = std::time::Instant::now();
    while long.is_none_or(|l| start.elapsed() < l) {
        if let Some(line) = cable.line(std::time::Instant::now() + Duration::from_secs(1)).map_err(e)? {
            n333_modkit::outln!("{line}");
        }
    }
    Ok(String::new())
}

/// Signs and puts in more address records for the board named.
fn more_records(a: &Args, port: &Path) -> Result<String, String> {
    let (e, rest) = (|e: std::io::Error| e.to_string(), &a.rest);
    let id = rest.get(1).and_then(|i| Identity::typed(i).ok()).ok_or("records needs the board's name")?;
    let count = rest.get(2).and_then(|c| c.parse().ok()).unwrap_or(RECORDS);
    let network = setup::network_of(&a.home, 0, Via::Cable).map_err(e)?;
    let local = setup::kept_identity(&keep(&a.home), &id).map_err(e)?;
    let from = n333_rules::epoch_at(setup::unix_now(), network.net);
    setup::put_records(&mut cable(port)?, &local, &Identity(network.genesis), from, count).map_err(e)?;
    Ok(format!("Put in {count} address records."))
}

/// Puts a Wi-Fi into a board that has its name, which it keeps, and waits
/// until the board is on it.
fn move_to_wifi(a: &Args, port: &Path) -> Result<String, String> {
    let e = |e: std::io::Error| e.to_string();
    let wifi = wifi_of(&a.rest)?;
    let mut cable = cable(port)?;
    let said = cable.ask("status").map_err(e)?;
    // A board that went through this computer is on its node's network:
    // it keeps its name and goes its own way from now on. One on a Wi-Fi
    // already keeps its network, which need not be this node's.
    if value(&said, "settings").contains("via=cable") {
        let watch = value(&said, "watched").rsplit(' ').next().and_then(|k| k.parse().ok()).unwrap_or(0);
        let network = setup::network_of(&a.home, watch, Via::Wifi).map_err(e)?;
        setup::network(&mut cable, &network).map_err(e)?;
    }
    setup::wifi(&mut cable, &wifi).map_err(e)?;
    restart(cable, port, true)?;
    Ok("The board is on the Wi-Fi.".into())
}

/// Puts in the crossings of the board named to the switch this computer's
/// node names.
fn cross_board(a: &Args, port: &Path) -> Result<String, String> {
    let e = |e: std::io::Error| e.to_string();
    let id = a.rest.get(1).and_then(|i| Identity::typed(i).ok()).ok_or("cross needs the board's name")?;
    let switch = cross::named(&a.home).ok_or("the node names no switch")?;
    let network = setup::network_of(&a.home, 0, Via::Cable).map_err(e)?;
    let mut cable = cable(port)?;
    let to = cross::cross(&mut cable, &keep(&a.home), &id, &network, switch).map_err(e)?;
    // The board starts again to run under the switch the crossing names.
    cable.send(&n333_zero::cable::Line::Do("restart".into())).map_err(e)?;
    Ok(to.map_or_else(|| "The board is on the switch's suite already.".into(), |to| format!("The board goes on as {} from round {}.", to.text(), switch.epoch)))
}

/// The Wi-Fi the options name.
fn wifi_of(rest: &[String]) -> Result<n333_zero::settings::Wifi, String> {
    setup::wifi_given(opt(rest, "--from").map(Path::new), &all(rest, "--time"))
}

/// What a `status` answer says of `key`, or nothing.
fn value<'a>(said: &'a [(String, String)], key: &str) -> &'a str {
    said.iter().find(|(k, _)| k == key).map_or("", |(_, v)| v)
}

/// How long the board has to join its Wi-Fi after it starts again: some ten
/// seconds when the password is right, and it tries again when it is not.
const JOIN: Duration = Duration::from_secs(45);

/// Starts the board again to run by its new settings; `by_wifi`, waits until it
/// is on its Wi-Fi. A wrong password shows only there: the board takes any.
fn restart(cable: Cable, port: &Path, by_wifi: bool) -> Result<(), String> {
    let e = |e: std::io::Error| e.to_string();
    cable.send(&n333_zero::cable::Line::Do("restart".into())).map_err(e)?;
    if !by_wifi {
        return Ok(());
    }
    drop(cable);
    std::thread::sleep(Duration::from_secs(2));
    let (mut cable, ..) = reach(port)?;
    let until = std::time::Instant::now() + JOIN;
    while std::time::Instant::now() < until {
        if value(&cable.ask("status").map_err(e)?, "wifi").starts_with("joined=1") {
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    Err("The board could not join the Wi-Fi. Check its name and password. The board uses 2.4 GHz.".into())
}

/// Puts this computer's network and a new identity into the board, and the
/// language back if one was added.
fn set_up(a: &Args) -> Result<String, String> {
    let (e, rest) = (|e: std::io::Error| e.to_string(), &a.rest);
    let watch = opt(rest, "--watch").and_then(|w| w.parse().ok()).unwrap_or(0);
    let via = if opt(rest, "--via") == Some("wifi") { Via::Wifi } else { Via::Cable };
    let wifi = (via == Via::Wifi).then(|| wifi_of(rest)).transpose()?;
    let network = setup::network_of(&a.home, watch, via).map_err(e)?;
    let port = a.port()?;
    let mut cable = cable(port)?;
    let switch = cross::named(&a.home);
    let id = setup::setup(&mut cable, &keep(&a.home), &network, wifi.as_ref(), RECORDS, switch).map_err(e)?;
    // Before the switch, the crossing the board takes at it goes in now.
    if let Some(s) = switch
        && let Some(to) = cross::cross(&mut cable, &keep(&a.home), &id, &network, s).map_err(e)?
    {
        n333_modkit::outln!("The board goes on as {} from round {}.", to.text(), s.epoch);
    }
    // Emptying the board kept the language pack but not the choice of it.
    if let Some(code) = parts::language(&keep(&a.home)) {
        n333_modkit::outln!("  board: {}", parts::put_language(&mut cable, Some(&code)).map_err(e)?);
    }
    restart(cable, port, via == Via::Wifi)?;
    n333_modkit::outln!(
        "It joins the network of {} and reaches first: {}.",
        Identity(network.genesis).text(),
        network.contacts.iter().map(|c| c.addr.as_str()).collect::<Vec<_>>().join(", ")
    );
    Ok(format!("The board is set up. Its name is {}.", id.text()))
}

/// Adds (`on`) or removes module `part`: the screen is a firmware written over
/// the app, a language a pack put in over the cable (see [`parts`]). The list is
/// kept only after the board has it.
fn module(a: &Args, claim: &Claim, on: bool, part: &str) -> Result<String, String> {
    let (e, dir) = (|e: std::io::Error| e.to_string(), keep(&a.home));
    if !parts::known(part) {
        return Err(format!("no module {part:?}: there is screen, and the languages ko"));
    }
    let port = a.port()?;
    if part == parts::SCREEN {
        before(&a.home, port, false)?;
        write(claim, port, &image(&a.home, None, parts::images_with(on).1), APP)?;
        parts::note(&dir, part, on).map_err(e)?;
        if !on {
            parts::note(&dir, "ko", false).map_err(e)?;
            return Ok("The screen is out of the board's firmware.".into());
        }
        return Ok(if screen_answers(port)? {
            "The screen is on."
        } else {
            "The firmware for the screen is in, but no screen answers. Wire an SH1106 OLED to GPIO8 (SDA) and GPIO9 (SCL): it turns on by itself."
        }
        .into());
    }
    let mut cable = cable(port)?;
    // A firmware without the screen takes no language.
    if !parts::Parts::said(&cable.ask("status").map_err(e)?).screen {
        return Err("The board has no screen yet. Add the screen first.".into());
    }
    let said = parts::put_language(&mut cable, on.then_some(part)).map_err(e)?;
    n333_modkit::outln!("  board: {said}");
    parts::note(&dir, part, on).map_err(e)?;
    Ok(if on { "The screen is in Korean." } else { "The screen is in English." }.into())
}

/// Whether a panel answered the board. It looks for one every two seconds.
fn screen_answers(port: &Path) -> Result<bool, String> {
    let mut cable = cable(port)?;
    for _ in 0..4 {
        let said = cable.ask("status").map_err(|e| e.to_string())?;
        if said.iter().any(|(k, v)| k == "screen" && v.starts_with("panel=1")) {
            return Ok(true);
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    Ok(false)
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
                n333_modkit::errln!("{e}");
                ExitCode::FAILURE
            }
        };
    }
    match run(&a) {
        Ok(s) => {
            if !s.is_empty() {
                n333_modkit::outln!("{s}");
            }
            ExitCode::SUCCESS
        }
        Err(s) => {
            n333_modkit::errln!("{s}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newer_firmware_is_not_written_over_with_an_older_one() {
        let own = env!("CARGO_PKG_VERSION");
        assert!(keeps_newer(own).is_ok());
        assert!(keeps_newer("0.0.1").is_ok());
        assert_eq!(keeps_newer("999.0.0"), Err(format!("The board has a newer firmware, 999.0.0. This is version {own}: update it first.")));
    }
}
