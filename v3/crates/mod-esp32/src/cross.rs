//! The crossings this computer makes for a board it set up (spec/stable.md
//! 12.4): a board cannot make its own, so when the node here names a switch
//! the computer makes each step ahead (the move of a document of version 1,
//! then the crossing at the switch) and puts them in with the new names'
//! chains and address records; the board goes on under each new name when its
//! epoch comes ([`n333_zero::crossing`]).
//!
//! The seed file of each new name keeps the first seed and document with the
//! documents walked since, so `records` and a later switch open it again.

use crate::cable::Cable;
use crate::setup::{self, other};
use n333_engine::{Local, Switch};
use n333_rules::BASE_RULE;
use n333_wire::Identity;
use n333_zero::board::AHEAD;
use n333_zero::crossing::{CROSSING, Kit, steps};
use n333_zero::settings::Network;
use std::io;
use std::path::Path;

/// Address records a new name gets after the switch: as `setup` puts in.
const AFTER: u64 = 20;

/// The switch the node at `home` goes by: its setting's or its release's, or
/// the one the collision proofs it kept name, whichever is earlier.
#[must_use]
pub(crate) fn named(home: &Path) -> Option<Switch> {
    let home = n333_run_std::Home::new(home.to_path_buf());
    home.settings().ok().and_then(|s| n333_run_std::node::switch_of(&home, &s)).or(n333_run_std::node::RELEASED_SWITCH)
}

/// The nonce of a board's new name that keeps its mark (spec/stable.md 4.4):
/// searched on every thread of this computer, which says first how long that
/// takes on average.
fn keep_mark(unnamed: &n333_engine::Unnamed, created: u64, want: u8) -> Option<u64> {
    use n333_run_std::naming;
    let rate = naming::rate(naming::threads());
    let secs = naming::expected_seconds(want, rate);
    n333_modkit::outln!("Looking for the board's new name with {want} threes, as its name has: about {secs:.0} seconds on average.");
    let stop = std::sync::atomic::AtomicBool::new(false);
    naming::search(unnamed, created, want, None, naming::How::all(), &stop, &mut |_| {}).map(|n| n.nonce)
}

/// Makes and puts in the crossings of board identity `id` to `switch`;
/// returns the name it goes on as, or `None` when it needs none.
///
/// # Errors
/// When its seed is not here, signing fails or the board refuses a part.
pub(crate) fn cross(cable: &mut Cable, dir: &Path, id: &Identity, network: &Network, switch: Switch) -> io::Result<Option<Identity>> {
    let local = setup::kept_identity(dir, id)?;
    let genesis = Identity(network.genesis);
    let now = n333_rules::epoch_at(setup::unix_now(), network.net);
    let made = steps(&local, switch, &genesis, now, BASE_RULE, &mut n333_engine::deterministic, &mut keep_mark)
        .ok_or_else(|| other("the board's name holds no bridges to cross with".into()))?;
    let Some(last) = made.last().map(|(_, l, _)| l.id) else {
        return Ok(None);
    };
    let mut kit = Kit { switch: switch.epoch, suite: switch.suite.number(), steps: Vec::new() };
    let mut from = *id;
    for (step, next, marks) in made {
        n333_modkit::outln!("Made the crossing to {} from round {}.", next.id.text(), step.epoch);
        setup::keep_crossed(dir, &from, &next)?;
        from = next.id;
        setup::say(cable.put(&Local::chain_key(&next.id, 0), &marks)?);
        // Its address records run until the next step, or a year past the switch.
        let from = step.epoch.max(now);
        let until = if next.suite() == switch.suite { from + AFTER * AHEAD } else { switch.epoch };
        setup::put_records(cable, &next, &genesis, from, until.saturating_sub(from).div_ceil(AHEAD).max(1))?;
        kit.steps.push(step);
    }
    setup::say(cable.put(CROSSING, &postcard::to_allocvec(&kit).map_err(|e| other(e.to_string()))?)?);
    Ok(Some(last))
}

/// Puts in the crossings of the board on `cable` when the node at `home`
/// names a switch and the board has not got them: what the module does each
/// time it finds a board. Says what it did, if anything: `Ok` when they went
/// in (the board is to start again under the switch).
#[must_use]
pub(crate) fn when_named(cable: &mut Cable, home: &Path, id: &str) -> Option<Result<String, String>> {
    let switch = named(home)?;
    let id = Identity::parse(id)?;
    let dir = crate::keep(home);
    if setup::crossed(&dir, &id) {
        return None;
    }
    let network = setup::network_of(home, 0, n333_zero::settings::Via::Cable).ok()?;
    match cross(cable, &dir, &id, &network, switch) {
        Ok(Some(to)) => Some(Ok(format!("the board crosses to {} from round {}", to.text(), switch.epoch))),
        Ok(None) => None,
        Err(e) => Some(Err(format!("the board's crossing was not put in: {e}"))),
    }
}
