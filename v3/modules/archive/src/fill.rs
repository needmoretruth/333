//! Filling the epochs older than the attendance window (spec/archive.md, "Keeping
//! past windows"): an archive that started late, or was off for longer than a
//! window, asks the nodes that keep their past windows, one window at a time,
//! until three of them answered for it, as for the window itself.

use crate::fetch::{Failure, Me, fetch};
use crate::node::{self, Server, Status};
use crate::run::{Runner, SOURCES, refusal, short, shuffle};
use crate::store::{WINDOW, window_of};
use n333_msg::{REFUSED_NO_WINDOW, window_end};

/// The oldest epoch a Recent answer covers at epoch `epoch`.
pub(crate) const fn recent_from(epoch: u64) -> u64 {
    epoch.saturating_sub(2 + WINDOW - 1)
}

/// The first epoch each server keeps, by what it offers.
fn reach(s: &Server, epoch: u64) -> u64 {
    epoch.saturating_sub(u64::from(s.epochs))
}

/// Where a new archive starts: as far back as [`SOURCES`] of the servers keep
/// (all of them when fewer do), so no epoch rests on one node's word alone
/// when more could speak to it.
fn deepest(servers: &[Server], epoch: u64) -> Option<u64> {
    let mut reaches: Vec<u64> = servers.iter().map(|s| reach(s, epoch)).collect();
    reaches.sort_unstable();
    reaches.get(SOURCES.min(reaches.len()).checked_sub(1)?).copied()
}

impl Runner {
    /// Fills the windows before the attendance window that the archive still
    /// lacks. Returns the last epoch the round may seal: the epoch before the
    /// first window some node keeps but none gave this round (its share was
    /// used, or it did not answer), so that window is asked again next round
    /// rather than sealed empty. A window nobody keeps is sealed as it is.
    pub(crate) async fn fill_history(&mut self, st: &Status, me: Me) -> u64 {
        let until = recent_from(st.epoch);
        let mut servers: Vec<Server> = node::servers(&self.opts.node, "history").await;
        servers.retain(|s| self.left_out.get(&s.addr).is_none_or(|u| st.epoch >= *u));
        let from = match self.archive.sealed() {
            Some(s) => s + 1,
            None => match deepest(&servers, st.epoch) {
                Some(d) => d,
                None => return u64::MAX,
            },
        };
        if from >= until {
            return u64::MAX;
        }
        for w in window_of(from)..=window_of(until - 1) {
            let mut keep: Vec<&Server> = servers.iter().filter(|s| reach(s, st.epoch) <= window_end(w)).collect();
            if keep.is_empty() {
                continue;
            }
            shuffle(&mut keep);
            let mut answered = 0;
            for s in keep {
                if answered >= SOURCES {
                    break;
                }
                let archive = &self.archive;
                let known = |id: &n333_wire::Identity| archive.has_document(id);
                match fetch(&s.addr, st.via, me, &self.signer, &known, Some(w)).await {
                    Ok((id, f)) => {
                        answered += 1;
                        self.archive.merge(&id, &f);
                    }
                    Err(Failure::Refused(REFUSED_NO_WINDOW)) => {}
                    Err(Failure::Refused(code)) => n333_modkit::errln!("history {} refused window {w} ({})", short(&s.id), refusal(code)),
                    Err(_) => {
                        n333_modkit::errln!("history {} did not answer for window {w}; asking others", short(&s.id));
                        self.left_out.insert(s.addr.clone(), st.epoch + 3 * self.opts.every.max(1));
                    }
                }
            }
            if answered == 0 {
                n333_modkit::errln!("could not fill epochs {} to {} yet; asking again next round", (w * WINDOW).max(from), until - 1);
                return (w * WINDOW).saturating_sub(1);
            }
            n333_modkit::errln!("history: window {w} from {answered} nodes");
        }
        u64::MAX
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use n333_wire::Identity;

    #[test]
    fn a_new_archive_reaches_as_far_back_as_three_nodes_keep() {
        let s = |epochs| Server { id: Identity([0; 32]), addr: String::new(), epochs };
        assert_eq!(deepest(&[s(5000), s(900), s(700), s(4000)], 10_000), Some(9100));
        assert_eq!(deepest(&[s(5000)], 10_000), Some(5000), "one node alone: as far as it keeps");
        assert_eq!(deepest(&[], 10_000), None);
        assert_eq!(recent_from(1000), 1000 - 334);
    }
}
