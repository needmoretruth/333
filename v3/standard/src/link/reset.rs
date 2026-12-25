//! The link's part in setting back and taking away ([`crate::reset`]): it lets go of
//! the home, so nothing here writes into one that is being emptied, has the nano do
//! it, and says how the window goes on.

use super::{Worker, plugged};
use crate::reset::{Ask, Facts, Over, Which, nano, trouble};
use n333_modkit::os;
use std::process::Command;
use std::sync::Arc;

impl Worker {
    /// Carries out `ask`; whether the link is done with its home for good.
    pub(super) fn reset(&mut self, ask: Ask) -> bool {
        match ask {
            Ask::Look => self.facts(),
            Ask::Settings => self.settings_back(),
            Ask::All { .. } | Ask::App { .. } => return self.take_away(ask),
        }
        false
    }

    /// What each would take and leave now.
    fn facts(&mut self) {
        self.with(|s| s.reset.facts = None);
        let ask = |words: &[&str]| nano(&self.nano, &self.home.dir, words).map(|t| Facts::read(&t));
        let done = ask(&Ask::Look.words()).map(|f| {
            // A home without settings has none to set back.
            let changes = ask(&["reset", "settings"]).unwrap_or_default().changes;
            Facts { changes, ..f }
        });
        let facts = done.unwrap_or_else(|why| Facts { stuck: Some(trouble(&why).1), ..Facts::default() });
        self.with(|s| s.reset.facts = Some(Arc::new(facts)));
    }

    fn settings_back(&mut self) {
        self.with(|s| (s.reset.doing, s.reset.failed) = (Some(Which::Settings), None));
        self.moving();
        // Through the files of the home: a node this starts again may hold a pipe open.
        let mut words = Ask::Settings.words();
        words.push("--lines");
        let problem = self.problem(self.nano(&words)).map(|why| trouble(&why));
        self.with(|s| {
            s.reset.doing = None;
            match problem {
                None => s.reset.settled += 1,
                Some((code, about)) => s.reset.failed = Some((Which::Settings, code, about)),
            }
        });
        self.facts();
    }

    fn take_away(&mut self, ask: Ask) -> bool {
        let Some(which) = ask.which() else { return false };
        let windows = self.with(|s| {
            (s.reset.doing, s.reset.failed) = (Some(which), None);
            s.reset.facts.as_ref().and_then(|f| f.app.as_ref()).is_some_and(|a| a.0 == "windows")
        });
        self.plugged.end();
        self.window = None;
        let over = match nano(&self.nano, &self.home.dir, &ask.words()) {
            Ok(_) if which == Which::All => {
                self.open_again();
                Over::Leave
            }
            // Its uninstaller waits for this window to end.
            Ok(_) if windows => Over::Leave,
            Ok(said) => Over::Gone(Arc::new(Facts::read(&said))),
            Err(why) => {
                let (code, about) = trouble(&why);
                self.with(|s| (s.reset.doing, s.reset.failed) = (None, Some((which, code, about))));
                // Half emptied, it is no home to go on with: only to go on emptying.
                self.held = n333_run_std::clear::pending(&self.home.dir);
                if !self.held {
                    self.plugged = plugged::Plugged::new(&self.home.dir, self.plugged.end());
                }
                return false;
            }
        };
        self.with(|s| (s.reset.doing, s.reset.over) = (None, Some(over)));
        true
    }

    /// Opens a window on the empty home: its first screen.
    fn open_again(&self) {
        if let Some(me) = os::this_program() {
            let _ = os::apart(crate::second::next(Command::new(me).arg("--home").arg(&self.home.dir).arg("--nano").arg(&self.nano))).spawn();
        }
    }
}
