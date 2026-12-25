//! `333-plugin`: what 333 Standard does with a plugin's file and its programs, in
//! a process apart from the window: a file made to break its reader, or a program
//! that never ends, takes this process with it and nothing else.
//!
//! ```text
//! 333-plugin check FILE               whether FILE (or a folder) is a plugin
//! 333-plugin pack FOLDER FILE [KEY]   makes FILE of FOLDER, signed with KEY
//!                                     and, for one with `updates`, the text its address answers
//! 333-plugin key KEY                  makes a new maker's key; prints what others see of it
//! 333-plugin release KEY OUT FOLDER...  makes what a release carries of these plugins
//! 333-plugin picture FILE FOLDER      turns a picture into plain pixels in FOLDER (for the window)
//! 333-plugin open FILE FOLDER         opens and checks FILE into the new FOLDER (for the window)
//! 333-plugin run --home HOME --dir FOLDER --data FOLDER --file NAME
//!                [--memory MB] [--folder MB] [--allow WORD]...   (for the window)
//! ```

#![forbid(unsafe_code)]

mod fonts;
mod net;
mod open;
mod pack;
mod pictures;
mod run;
mod script;
mod wasm;

use std::path::Path;
use std::process::ExitCode;

const USAGE: &str =
    "usage: 333-plugin check FILE | pack FOLDER FILE [KEY] | key KEY | open FILE FOLDER | run --home HOME --dir FOLDER --data FOLDER --file NAME";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match words.as_slice() {
        ["--version"] => Ok(format!("333-plugin {}", env!("CARGO_PKG_VERSION"))),
        ["check", file] => open::check(Path::new(file)),
        ["pack", folder, file] => pack::pack(Path::new(folder), Path::new(file), None),
        ["pack", folder, file, key] => pack::pack(Path::new(folder), Path::new(file), Some(Path::new(key))),
        ["key", file] => pack::new_key(Path::new(file)),
        ["release", key, out, folders @ ..] if !folders.is_empty() => pack::release(Path::new(key), Path::new(out), folders),
        ["picture", file, folder] => pictures::one(Path::new(file), Path::new(folder)),
        ["open", file, folder] => return open::for_window(Path::new(file), Path::new(folder)),
        ["run", rest @ ..] => return run::run(rest),
        _ => Err(USAGE.to_string()),
    };
    match done {
        Ok(said) => {
            n333_modkit::outln!("{said}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            n333_modkit::errln!("{why}");
            ExitCode::FAILURE
        }
    }
}
