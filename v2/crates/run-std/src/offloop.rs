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
use n333_engine::{Done, Job, Platform};
use std::time::Duration;
use tokio::sync::mpsc::UnboundedSender;

/// A hold of the loop that goes to the log as it happens.
const SLOW: Duration = Duration::from_millis(100);

/// What woke the loop, said for the log: a frame with its kind number.
fn named((what, kind): (&'static str, u16)) -> String {
    if kind == 0 { what.to_string() } else { format!("{what} {kind}") }
}

/// Whether a job is out, and the loop's longest hold this epoch.
#[derive(Default)]
pub(crate) struct OffLoop {
    /// A job is being done on its thread.
    busy: bool,
    /// Where jobs go to the thread that does them, once it began.
    jobs: Option<std::sync::mpsc::Sender<Job>>,
    /// The longest the loop was held since the last epoch began, and what
    /// woke it then.
    longest: Duration,
    by: (&'static str, u16),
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
        engine.platform_mut().step("next job");
        let job = match self.jobs.as_ref() {
            Some(jobs) => match jobs.send(job) {
                Ok(()) => {
                    self.busy = true;
                    return;
                }
                Err(std::sync::mpsc::SendError(job)) => job,
            },
            None => job,
        };
        // The thread is made once (a new thread maps its stack, which waits
        // on the machine's memory), and again only if it ended.
        let (jobs, todo) = std::sync::mpsc::channel::<Job>();
        let tx = tx.clone();
        let made = std::thread::Builder::new().name("333-apart".into()).spawn(move || {
            let mut platform = OsPlatform::default();
            for job in todo {
                let done = job.run(&mut |k, d, b| Some(platform.sign(k, d, b)));
                if tx.send(Input::Done(Box::new(done))).is_err() {
                    return;
                }
            }
        });
        self.busy = made.is_ok() && jobs.send(job).is_ok();
        self.jobs = made.is_ok().then_some(jobs);
        engine.platform_mut().step("job thread");
    }

    /// A job came back: the engine takes it, and the next one starts.
    pub(crate) fn done(&mut self, engine: &mut Node, done: Done, tx: &UnboundedSender<Input>) {
        self.busy = false;
        engine.job_done(done);
        self.start(engine, tx);
    }

    /// The loop was held `took` for one input, woken by `what`: the line
    /// for the log when that is a tenth of a second or more, as nobody heard
    /// from the node meanwhile.
    pub(crate) fn held(&mut self, took: Duration, what: (&'static str, u16)) -> Option<String> {
        if took > self.longest {
            (self.longest, self.by) = (took, what);
        }
        (took >= SLOW).then(|| format!("loop held {} ms by {}", took.as_millis(), named(what)))
    }

    /// Epoch `epoch` began: the line that says how long the loop was held at
    /// most in the one before, if this run saw it begin.
    pub(crate) fn began(&mut self, epoch: u64) -> Option<String> {
        let ended = self.epoch.replace(epoch)?;
        let longest = std::mem::take(&mut self.longest);
        Some(format!("loop held at most {} ms in epoch {ended} by {}", longest.as_millis(), named(self.by)))
    }
}
