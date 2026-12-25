//! The link's side of the names put away ([`crate::away`]). The name and the way it
//! goes are changed together while the node is off. A name others saw only through Tor
//! never runs on another way: to Tor the way is changed first, away from Tor the name.

use super::{ANSWER_WITHIN, Node, Order, STOP_WITHIN, Worker, request};
use crate::away::{self, Away, Going, Names, Went};
use crate::entry::Pick;
use crate::plugins::{Doing, Name, Trouble};
use n333_modkit::{Way, os, way};
use n333_plugin::names::CONNECTION;
use n333_plugin::store::{TAG_AFFILIATION, TAG_MESSAGE};
use std::time::{Duration, Instant, SystemTime};

/// What the user asked of the names put away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Go on under the name in this folder, on the way it went.
    Take(String),
    /// Go back to the name and the way from before a plugin took the node to Tor.
    Back,
    /// Stay with those of now.
    Stay,
}

fn trouble(why: impl Into<String>) -> Trouble {
    Trouble { key: "plugins.bad.name", about: why.into() }
}

impl Worker {
    /// Reads the names again when they changed.
    pub(super) fn names(&mut self) {
        let stamp = away::stamp(&self.home.dir);
        if stamp != self.names {
            self.names = stamp;
            let names = Names::read(&self.home.dir);
            self.with(|s| s.names = names.into());
        }
        if let Some(names) = self.peek(|s| s.status.as_ref().and_then(|now| s.names.as_said(&now.names))) {
            self.with(|s| s.names = names.into());
        }
        // Gone directly since, by hand or on the way back: there is nothing to go back to.
        if self.peek(|s| s.names.back().is_some() && s.way.as_ref().is_some_and(|w| w.way == Way::Direct)) {
            away::forget_before(&self.home.dir);
        }
    }

    pub(super) fn name(&mut self, ask: &Ask) {
        self.with(|s| s.plugins.trouble = None);
        match ask {
            Ask::Stay => away::forget_before(&self.home.dir),
            Ask::Take(dir) => {
                if let Some(a) = self.peek(|s| s.names.away.iter().find(|a| a.dir == *dir).cloned()) {
                    self.take(&a);
                }
            }
            Ask::Back => {
                let names = self.peek(|s| s.names.clone());
                match names.back() {
                    Some(away::Back::To(a)) => self.take(a),
                    // The name others saw with this address already.
                    Some(away::Back::Same) => drop(self.orders.send(Order::Way(Pick::Direct))),
                    None => {}
                }
            }
        }
    }

    /// Goes on under the name `a`, on the way it went.
    fn take(&mut self, a: &Away) {
        self.with(|s| s.plugins.doing = Some(Doing::Name));
        let from = away::place(&self.home.dir, &a.dir);
        let (going, now) = (Going::of(&self.home.dir), self.peek(|s| s.way.clone()));
        let on_tor = matches!(now.as_ref().map(|w| &w.way), Some(Way::Tor(_) | Way::Held(_)));
        let (last, theirs) = (way::vpn_of(&from), Going::of(&from));
        let done = self.halted(|w| {
            let moves = match a.went {
                Went::Tor => !on_tor,
                _ => true,
            };
            if a.went == Went::Tor && moves {
                w.went_to(&Pick::Tor(Vec::new()))?;
                // Tor itself went through a VPN then.
                if let Some(vpn) = &last {
                    w.did(&["vpn", vpn, "yes"])?;
                }
            }
            let put = w.swap(&Name::Kept(a.dir.clone()), &going);
            match (put, a.went) {
                // The name that did not leave goes the way it went.
                (Err(e), Went::Tor) if moves && !away::is_open(&w.home.dir) => {
                    w.go(&now.as_ref().map_or(Pick::Direct, |s| s.vpn.clone().filter(|_| s.way == Way::Vpn).map_or(Pick::Direct, Pick::Vpn)));
                    Err(e)
                }
                (Err(e), _) => Err(e),
                (Ok(_), Went::Tor) => Ok(()),
                (Ok(put), went) => {
                    let pick = last.clone().filter(|_| went == Went::Vpn).map_or(Pick::Direct, Pick::Vpn);
                    w.went_to(&pick).inspect_err(|_| drop(w.swap(&Name::Kept(put), &theirs)))
                }
            }
        });
        self.refresh();
        self.names();
        self.with(|s| {
            s.plugins.doing = None;
            s.plugins.trouble = done.err().map(trouble);
        });
    }

    /// Gives a plugin that may take the node to Tor its values, and with them the name
    /// its user chose to go on under there.
    pub(super) fn settle_as(&mut self, name: &Name, going: &Going) {
        let direct = self.peek(|s| s.way.as_ref().is_some_and(|w| w.way == Way::Direct));
        let to_tor = self.plugged.wants(CONNECTION).as_deref() == Some("tor") && !self.plugged.by_hand(CONNECTION);
        if !self.peek(|s| s.has_identity) || self.home.settings().is_err() {
            return;
        }
        if !direct || !to_tor {
            return self.settle();
        }
        let id = self.peek(|s| s.names.own.first().cloned());
        let gone = |w: &Self| w.peek(|s| s.way.as_ref().is_some_and(|w| matches!(w.way, Way::Tor(_))));
        let done = if *name == Name::Keep {
            self.settle();
            Ok(())
        } else {
            self.with(|s| s.plugins.doing = Some(Doing::Put));
            self.halted(|w| {
                w.settle();
                if gone(w) { w.swap(name, going).map(drop) } else { Ok(()) }
            })
        };
        self.refresh();
        if let Some(id) = id.filter(|_| gone(self)) {
            away::note_before(&self.home.dir, &id);
        }
        self.names();
        self.with(|s| {
            s.plugins.doing = None;
            if let Err(why) = done {
                s.plugins.trouble = Some(trouble(why));
            }
        });
    }

    /// Does `f` with the node off, and starts it again when it ran. Nothing is done
    /// when the node does not stop.
    fn halted(&mut self, f: impl FnOnce(&mut Self) -> Result<(), String>) -> Result<(), String> {
        let control = self.home.control();
        let answers = || request(&control, "status").is_some();
        let coming = self.peek(|s| matches!(s.node, Node::Starting | Node::Restarting));
        let ran = coming || answers();
        self.with(|s| s.node = if ran { Node::Restarting } else { s.node.clone() });
        // One on its way up would open its files under what is moved.
        let until = Instant::now() + ANSWER_WITHIN;
        while coming && !answers() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = request(&control, "stop");
        if !os::gone(&control, STOP_WITHIN) {
            return Err("333-nano: still running".into());
        }
        self.started = None;
        self.refresh();
        let done = f(self);
        if away::is_open(&self.home.dir) {
            self.with(|s| s.node = Node::Stopped);
        } else if ran {
            self.start();
        }
        done
    }

    /// `333-nano <words>`, or why it did not do it.
    fn did(&mut self, words: &[&str]) -> Result<(), String> {
        self.ordered(words);
        self.refresh();
        self.with(|s| s.problem.take()).map_or(Ok(()), Err)
    }

    /// Connects this way from now on, or says why not.
    fn went_to(&mut self, pick: &Pick) -> Result<(), String> {
        self.with(|s| s.problem = None);
        self.go(pick);
        self.refresh();
        self.with(|s| s.problem.take()).map_or(Ok(()), Err)
    }

    /// Puts the name of the home away, as it went before anything was changed
    /// (`going`), and goes on under `to`; where the old one is. All of it is taken back
    /// when any of it does not work.
    fn swap(&mut self, to: &Name, going: &Going) -> Result<String, String> {
        let home = self.home.dir.clone();
        let mut s = self.home.settings().map_err(|e| e.to_string())?;
        // A tag a plugin gave is the plugin's: the name keeps what it said itself.
        for (tag, own) in [(TAG_AFFILIATION, &mut s.affiliation), (TAG_MESSAGE, &mut s.message)] {
            if let Some(before) = self.plugged.let_go(tag) {
                *own = before;
            }
        }
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let done = away::put_away(&home, &s, going, now).map_err(|e| e.to_string()).and_then(|dir| {
            match to {
                Name::Kept(from) => away::bring(&home, &dir, from).map(|()| None).map_err(|e| e.to_string()),
                Name::New | Name::Keep => self.made().map(Some),
            }
            .and_then(|said| away::done(&home, if let Name::Kept(f) = to { Some(f) } else { None }).map(|()| (dir, said)).map_err(|e| e.to_string()))
        });
        if done.is_err() {
            let _ = away::undo(&home);
        } else {
            // What was shown of the other name, its backup before anything.
            self.with(|s| s.jobs.retain(|j| !crate::entry::OF_THE_NAME.contains(&j.kind.as_str())));
        }
        self.refresh();
        self.names();
        done.map(|(dir, said)| {
            if let Some(said) = said {
                // As the first run leaves it: the window shows the backup until it is read.
                self.with(|s| s.jobs.push(crate::jobs::Done { kind: crate::entry::KIND.into(), running: false, ok: true, said, run: 1 }));
            }
            dir
        })
    }

    /// Makes a name in the home, which has none now; what the nano said of it.
    fn made(&self) -> Result<String, String> {
        let o = crate::jobs::nano(&self.nano, &self.home.dir, &["enter"], &[], None, false, "standard-job-enter").map_err(|e| e.to_string())?;
        let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
        if o.status.success() { Ok(text(&o.stdout)) } else { Err(text(&o.stderr)) }
    }
}
