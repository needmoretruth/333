//! `333-standard`: the desktop window of a 333 node.
//!
//! It shows whether the node is in touch and how, the believers it counts, the
//! epoch and the encryption, and switches each module the node carries on and
//! off. Behind the expert switch it opens the node's settings. It drives a real
//! `333-nano` only through what the nano offers every program: its local API
//! (`<home>/control.sock`), its files, and its own commands (`333-nano start`,
//! `333-nano module on|off`); so the nano stays the same program with or without
//! a window, and a node the window starts comes back after a reboot the way
//! `333-nano start` brings it back.
//!
//! ```text
//! 333-standard [--home DIR] [--nano PATH] [--no-start] [--lang CODE]
//!              [--theme system|dark|light] [--expert on|off] [--size WxH]
//!              [--manual PAGE] [--page PAGE] [--look DIR|standard] [--wear DIR]
//!              [FILE.333plugin]
//! 333-standard --check-look DIR   (says what is wrong in a look: v3/spec/look.md)
//! 333-standard --version
//! 333-standard [--home DIR] --tell | --update-now | --settle   (no window: see
//!              n333_standard::update)
//! ```

#![forbid(unsafe_code)]
// A window, not a console program: Windows opens no console beside it.
#![cfg_attr(windows, windows_subsystem = "windows")]

use n333_standard::catalog::{Lang, say, tr};
use n333_standard::prefs::Prefs;
use n333_standard::ui::theme::Theme;
use n333_standard::wear::{self, Start};
use n333_standard::{app, link, update};
use std::path::PathBuf;
use std::process::ExitCode;

/// The window's size when it opens (less on a smaller screen), and the least it
/// can be made: the first screen in one column.
const WINDOW: [f32; 2] = [1100.0, 820.0];
const WINDOW_MIN: [f32; 2] = [410.0, 480.0];
/// The window icon: the site's favicon (three candles) at 128 pixels, raw RGBA,
/// kept as `magick packaging/icons/333-standard-128.png -depth 8 rgba:assets/icon-128.rgba`.
const ICON: &[u8] = include_bytes!("../assets/icon-128.rgba");

/// What the command line asked for.
struct Args {
    home: PathBuf,
    nano: PathBuf,
    start: bool,
    lang: Option<Lang>,
    theme: Option<Theme>,
    expert: Option<bool>,
    size: Option<[f32; 2]>,
    /// What to do instead of opening a window.
    unseen: Option<fn(&std::path::Path, &std::path::Path)>,
    manual: Option<String>,
    page: Option<String>,
    /// A plugin's file to look into.
    plugin: Option<PathBuf>,
    look: Start,
}

/// The `333-nano` beside this program, else the one on the PATH.
fn nano_beside() -> PathBuf {
    let beside = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join(n333_modkit::os::program_name("333-nano"))));
    beside.filter(|p| p.is_file()).unwrap_or_else(|| PathBuf::from("333-nano"))
}

fn size(word: &str) -> Option<[f32; 2]> {
    let (w, h) = word.split_once('x')?;
    Some([w.parse().ok()?, h.parse().ok()?])
}

fn args() -> Result<Args, String> {
    let home = n333_modkit::os::user_home().map(|h| h.join(".333-nano")).unwrap_or_else(|| PathBuf::from(".333-nano"));
    let mut a = Args {
        home,
        nano: nano_beside(),
        start: true,
        lang: None,
        theme: None,
        expert: None,
        size: None,
        unseen: None,
        manual: None,
        page: None,
        plugin: None,
        look: Start::Saved,
    };
    let mut it = std::env::args().skip(1);
    while let Some(w) = it.next() {
        let mut value = || it.next().ok_or_else(|| w.clone());
        match w.as_str() {
            "--home" => a.home = PathBuf::from(value()?),
            "--nano" => a.nano = PathBuf::from(value()?),
            "--no-start" => a.start = false,
            "--lang" => a.lang = Some(Lang::of_code(&value()?).ok_or_else(|| w.clone())?),
            "--theme" => a.theme = Some(Theme::of_word(&value()?).ok_or_else(|| w.clone())?),
            "--expert" => a.expert = Some(value()? == "on"),
            "--size" => a.size = Some(size(&value()?).ok_or_else(|| w.clone())?),
            "--look" => {
                let word = value()?;
                a.look = if word == "standard" { Start::Own } else { Start::Once(PathBuf::from(word)) };
            }
            "--wear" => a.look = Start::Try(PathBuf::from(value()?)),
            "--tell" => a.unseen = Some(update::tell),
            "--letters" => a.unseen = Some(n333_standard::letters::tell),
            "--prayers" => a.unseen = Some(n333_standard::offline::tell),
            "--update-now" => a.unseen = Some(update::unseen),
            "--settle" => a.unseen = Some(update::settle),
            "--manual" => a.manual = Some(value()?),
            "--page" => a.page = Some(value()?),
            _ if !w.starts_with('-') && w.ends_with(&format!(".{}", n333_plugin::ENDING)) => a.plugin = Some(PathBuf::from(w)),
            _ => return Err(w),
        }
    }
    Ok(a)
}

fn icon() -> egui::IconData {
    egui::IconData { rgba: ICON.to_vec(), width: 128, height: 128 }
}

/// The window as it opens.
fn viewport(title: &str, size: Option<[f32; 2]>) -> egui::ViewportBuilder {
    egui::ViewportBuilder::default()
        .with_app_id("333-standard")
        .with_title(title)
        .with_inner_size(size.unwrap_or(WINDOW))
        .with_min_inner_size(WINDOW_MIN)
        .with_icon(icon())
}

/// `--check-look DIR`: says what is wrong in a look and opens no window.
fn check_look(lang: Lang) -> Option<ExitCode> {
    let mut words = std::env::args_os().skip(1);
    if let (Some(word), Some(dir), None) = (words.next(), words.next(), words.next())
        && word == "--check-look"
    {
        let (lines, fine) = wear::checked(std::path::Path::new(&dir), lang);
        n333_modkit::outln!("{}", lines.join("\n"));
        return Some(if fine { ExitCode::SUCCESS } else { ExitCode::FAILURE });
    }
    None
}

/// The app, on the page and with the plugin it was asked to open with.
fn begin(ctx: &egui::Context, a: Args, prefs: Prefs) -> app::App {
    if let Some(page) = a.manual {
        n333_standard::screen::manual::open_at(ctx, &page);
    }
    if let Some(page) = a.page {
        n333_standard::screen::pages::open_at(ctx, &page);
    }
    let again = ctx.clone();
    let link = link::Link::start(a.home.clone(), a.nano, a.start, Box::new(move || again.request_repaint()));
    if let Some(file) = a.plugin {
        n333_standard::screen::pages::open_at(ctx, "plugins");
        link.send(link::Order::Plugin(n333_standard::plugins::Ask::Look(file)));
    }
    app::App::new(link, a.home, prefs, a.look)
}

fn main() -> ExitCode {
    // Asked by the program that installs, to see that this one runs here.
    if std::env::args().skip(1).eq(["--version"]) {
        n333_modkit::outln!("333-standard {}", update::VERSION);
        return ExitCode::SUCCESS;
    }
    let lang = Lang::of_desktop();
    if let Some(code) = check_look(lang) {
        return code;
    }
    let a = match args() {
        Ok(a) => a,
        Err(word) => {
            n333_modkit::errln!("{}", say(lang, "cli.bad", &[&word]));
            n333_modkit::errln!("{}", tr(lang, "cli.usage"));
            return ExitCode::from(2);
        }
    };
    // A home that was being emptied as the computer went off is emptied first. What
    // stands in the way the nano says again, whatever it is asked.
    if n333_run_std::clear::pending(&a.home) {
        let _ = n333_run_std::clear::resume(&a.home);
    }
    if let Some(f) = a.unseen {
        f(&a.nano, &a.home);
        return ExitCode::SUCCESS;
    }
    // Before the choices are read: one can be a language a plugin adds.
    let plan = n333_plugin::store::Plan::read(&n333_plugin::store::Store::of(&a.home));
    n333_standard::plugins::show_words(&plan);
    let mut prefs = Prefs::load(&Prefs::path(&a.home));
    prefs.lang = a.lang.unwrap_or(prefs.lang);
    prefs.theme = a.theme.unwrap_or(prefs.theme);
    prefs.expert = a.expert.unwrap_or(prefs.expert);
    let title = tr(prefs.lang, "app.title");
    let options = eframe::NativeOptions { viewport: viewport(title, a.size), ..Default::default() };
    let ran = eframe::run_native(title, options, Box::new(move |cc| Ok(Box::new(begin(&cc.egui_ctx, a, prefs)))));
    match ran {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            let text = say(lang, "error.command", &["333-standard", &e.to_string()]);
            n333_modkit::errln!("{text}");
            show_error(title, &text);
            ExitCode::FAILURE
        }
    }
}

/// On Windows the app has no console, so a window that cannot open says why in
/// a message box of the system (PowerShell, which every supported Windows has;
/// the text goes through the environment, so none of it is read as a command).
/// As OfflineCoin's app does.
fn show_error(title: &str, text: &str) {
    if cfg!(windows) {
        let script =
            "Add-Type -AssemblyName PresentationFramework; [System.Windows.MessageBox]::Show($env:N333_TEXT, $env:N333_TITLE, 'OK', 'Error') | Out-Null";
        let mut cmd = std::process::Command::new("powershell");
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", script]).env("N333_TITLE", title).env("N333_TEXT", text);
        let _ = n333_modkit::os::no_window(&mut cmd).status();
    }
}
