//! Work kept off the node's loop, and how long the loop is held.
//!
//! The loop answers every connection, the local API and the modules one
//! input at a time, so whatever it computes, nobody hears from the node
//! meanwhile. A crossing (spec/stable.md 12.4) is seconds of chain building
//! and signing, a signature of suite 2 five seconds on a loaded machine, a
//! batch's chain a second: each job the engine hands out (`Engine::next_job`)
//! is done on a thread of its own, the crossing as soon as the release names
//! the switch (the loop only sends it when its epoch comes), and comes back
//! as an input. The longest time the loop was held in each epoch goes to the
//! log, so a stop shows up where it happens.

use crate::node::{Input, Node};
use crate::platform::OsPlatform;
use n333_engine::{Done, Platform};
use std::time::Duration;
use tokio::sync::mpsc::UnboundedSender;

/// Whether a job is out, and the loop's longest hold this epoch.
#[derive(Default)]
pub(crate) struct OffLoop {
    /// A job is being done on its thread.
    busy: bool,
    /// The longest the loop was held since the last epoch began.
    longest: Duration,
    /// The epoch that began last, once one has.
    epoch: Option<u64>,
}

impl OffLoop {
    /// Starts the next job the engine hands out on a thread of its own,
    /// unless one is out: one at a time, so the node takes one core at most
    /// beside its loop. The thread runs at the operating system's usual
    /// share: the loop waits on its sockets most of the time, so it gets the
    /// processor back as soon as it has work. Signatures are hedged with the
    /// system's randomness, as in the loop.
    pub(crate) fn start(&mut self, engine: &mut Node, tx: &UnboundedSender<Input>) {
        if self.busy {
            return;
        }
        let Some(job) = engine.next_job() else {
            return;
        };
        let tx = tx.clone();
        let out = std::thread::Builder::new().name("333-apart".into()).spawn(move || {
            let mut platform = OsPlatform::default();
            let done = job.run(&mut |k, d, b| Some(platform.sign(k, d, b)));
            let _ = tx.send(Input::Done(Box::new(done)));
        });
        self.busy = out.is_ok();
    }

    /// A job came back: the engine takes it, and the next one starts.
    pub(crate) fn done(&mut self, engine: &mut Node, done: Done, tx: &UnboundedSender<Input>) {
        self.busy = false;
        engine.job_done(done);
        self.start(engine, tx);
    }

    /// The loop was held `took` for one input.
    pub(crate) fn held(&mut self, took: Duration) {
        self.longest = self.longest.max(took);
    }

    /// Epoch `epoch` began: the line that says how long the loop was held at
    /// most in the one before, if this run saw it begin.
    pub(crate) fn began(&mut self, epoch: u64) -> Option<String> {
        let ended = self.epoch.replace(epoch)?;
        let longest = std::mem::take(&mut self.longest);
        Some(format!("loop held at most {} ms in epoch {ended}", longest.as_millis()))
    }
}
