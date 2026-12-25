//! `333-mod-offline`: names whose keys stay on a computer without the internet
//! (spec/offline.md). There it signs files, makes the prayers a year ahead and
//! signs what the other computer asks for; beside a node it brings those prayers,
//! one a round. What goes between the two are files somebody carries.
//!
//! Started by its node it is a module; run as `333-nano offline ...` it is a
//! command. Anybody's signature is checked by it anywhere, with no name at all.

#![forbid(unsafe_code)]

mod answer;
mod beside;
mod cmd;
mod files;
mod own;
mod pack;
mod say;
mod sign;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests;

use n333_modkit::Link;
use std::path::PathBuf;
use std::process::ExitCode;

/// This module's name.
const MODULE: &str = "offline";

/// Started by a node: what it needs comes in the Setup, and a Stop ends it.
async fn as_module() -> Result<(), String> {
    let mut link = Link::from_stdio().map_err(|e| e.to_string())?;
    let setup = link.hello(MODULE, env!("CARGO_PKG_VERSION"), &[MODULE]).await.map_err(|e| e.to_string())?;
    let node = setup.get("node-home").map(PathBuf::from).ok_or("the node gave no node-home")?;
    beside::tend(&mut link, &node).await;
    Ok(())
}

fn main() -> ExitCode {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_io().enable_time().build() else {
        return ExitCode::FAILURE;
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        [] => match rt.block_on(as_module()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                n333_modkit::errln!("{e}");
                ExitCode::FAILURE
            }
        },
        ["--home", home, rest @ ..] => rt.block_on(cmd::run(&PathBuf::from(home), rest)),
        _ => {
            n333_modkit::errln!("333-nano offline runs this");
            ExitCode::FAILURE
        }
    }
}
