//! `333-nano affiliation` and `333-nano message`: what this node's identities
//! say besides their presence (spec/stable.md 11). Saved in the settings and
//! given to the running node at once; other nodes show it within two epochs.

use crate::catalog::say;
use crate::io_error;
use crate::life::ask;
use n333_run_std::Home;
use n333_tags::{Bad, Lang, List, affiliation_code, affiliation_name, parse_affiliation, parse_word, places, word_code, word_name, words};

/// Which of the two a command sets.
#[derive(Clone, Copy)]
pub(crate) enum Which {
    /// `affiliation`: a place, a number, or both.
    Affiliation,
    /// `message`: a word.
    Message,
}

/// Every entry of a list, one a line: code, English and Korean name.
fn list(l: &List) -> String {
    let width = l.entries.iter().map(|e| e.code.len()).max().unwrap_or(4);
    l.entries.iter().map(|e| format!("{:<width$}  {}  {}", e.code, e.en, e.ko)).collect::<Vec<_>>().join("\n")
}

/// The affiliation or message the settings hold, as a person reads it.
fn shown(which: Which, code: &str) -> String {
    let name = match which {
        Which::Affiliation => parse_affiliation(code, &places()).map(|(p, n)| affiliation_name(p, n, &places(), Lang::En)),
        Which::Message => parse_word(code, &words()).map(|w| word_name(w, &words(), Lang::En)),
    };
    match name {
        Ok(n) if !n.is_empty() => n,
        _ => say("tag.none", &[]),
    }
}

/// Runs `333-nano affiliation ...` or `333-nano message ...`.
pub(crate) fn command(home: &Home, which: Which, rest: &[&str]) -> Result<String, String> {
    let (key, all) = match which {
        Which::Affiliation => ("tag.affiliation", places()),
        Which::Message => ("tag.message", words()),
    };
    let mut s = home.settings().map_err(|e| io_error(&home.dir, &e))?;
    let text = rest.join(" ");
    match rest {
        [] => {
            let now = if matches!(which, Which::Affiliation) { &s.affiliation } else { &s.message };
            return Ok(say(key, &[&shown(which, now)]));
        }
        ["list"] => return Ok(list(&all)),
        _ => {}
    }
    // Kept by code, so the settings read the same in any language.
    let code = match which {
        Which::Affiliation => parse_affiliation(&text, &all).map(|(p, n)| affiliation_code(p, n, &all)),
        Which::Message => parse_word(&text, &all).map(|w| word_code(w, &all)),
    };
    let code = code.map_err(|b| match b {
        Bad::Place => say("tag.bad_place", &[&text]),
        Bad::Word => say("tag.bad_word", &[&text]),
        Bad::Number => say("tag.bad_number", &[]),
    })?;
    match which {
        Which::Affiliation => s.affiliation.clone_from(&code),
        Which::Message => s.message.clone_from(&code),
    }
    home.save_settings(&s).map_err(|e| io_error(&home.dir, &e))?;
    let node = if ask(home, "reload").is_some() { say("tag.node_told", &[]) } else { say("tag.not_running", &[]) };
    Ok(say(key, &[&shown(which, &code)]) + "\n" + &node)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_is_kept_by_code_and_shown_by_name() {
        let dir = std::env::temp_dir().join(format!("n333-nano-tag-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home = Home::new(dir.clone());
        let set = command(&home, Which::Affiliation, &["중국3"]).unwrap();
        assert!(set.starts_with("Affiliation: China 3.\nThe node is not running"), "{set}");
        assert_eq!(home.settings().unwrap().affiliation, "CN-3");
        assert_eq!(command(&home, Which::Message, &["Struggle"]).unwrap().lines().next(), Some("Message: Struggle."));
        assert_eq!(home.settings().unwrap().message, "STRUGGLE");
        assert_eq!(home.settings().unwrap().tag().word, words().find("STRUGGLE").unwrap().id);
        assert_eq!(command(&home, Which::Message, &[]).unwrap(), "Message: Struggle.");
        assert!(command(&home, Which::Affiliation, &["Atlantis"]).unwrap_err().contains("No place is called Atlantis"));
        assert!(command(&home, Which::Affiliation, &["7000000000"]).unwrap_err().contains("1,000,000,000"));
        command(&home, Which::Affiliation, &["none"]).unwrap();
        assert_eq!(command(&home, Which::Affiliation, &[]).unwrap(), "Affiliation: none.");
        assert!(command(&home, Which::Message, &["list"]).unwrap().contains("TRUTH"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
