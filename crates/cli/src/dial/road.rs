//! Who dials whom, and how: the whole decision, with no I/O in it.
//!
//! Every epoch each drawn pair needs one connection, opened by either side. The
//! verifier dials the prover when it can; the prover goes to the verifier when the
//! verifier cannot be counted on to come. Which of those is possible depends on three
//! things only — whether a node hides, whether it already carries Tor, and what kind of
//! address each side gives strangers — so it is decided here, once, where every pairing
//! of kinds of node can be checked in a table.
//!
//! WHY A NODE THAT DOES NOT HIDE KEEPS TOR OFF. Tor is an add-on (owner, 2026-09-04),
//! and an arti client is most of the memory a node uses. So a node with an address
//! strangers can dial never starts Tor to reach a peer: a peer that hides reaches it,
//! through Tor, on its own side. The one exception is a node that has found out that
//! strangers cannot open a connection to it, talking to a peer known only by an onion
//! address, because then no other road exists.
//!
//! NOT KNOWING YET IS NOT THE EXCEPTION. A node starting up does not know its own
//! address until the knock on its outside door comes back, and the first round runs
//! before that. 0.10.1 took "no address yet" for "no address", and the founder node,
//! reachable all along, started Tor in its first minute and kept it (48 MB).

use n333_net::PeerAddress;

/// Which roads a node is willing to travel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Roads {
    /// Whatever the address says, starting Tor the first time an address needs it.
    ///
    /// For the commands a person types (`ping`, `join`), and for a vigil with `--tor`
    /// that also answers on a socket: either has asked for Tor already.
    Whichever,
    /// Sockets, and Tor only where nothing else reaches the peer.
    ///
    /// For a vigil without `--tor`. What a person types into it is still carried out
    /// whichever way the address says; only the hours hold back.
    Plain,
    /// Only through Tor: onion addresses by rendezvous, plain ones by an exit relay.
    ///
    /// For a node that is hiding. It is not enough to refuse to *answer* on a socket:
    /// a node that keeps its address off the wire and then opened a clearnet connection
    /// to every peer it knows, once an epoch, would have put its address on the wire
    /// itself, at the far end, where it can be written down. Through an exit relay the
    /// far end sees the relay. So a hiding node reaches every peer, and never from its
    /// own machine.
    OnlyUnseen,
}

/// The kind of address a peer is known by, which is all a road depends on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A host and port anybody can open a socket to.
    Plain,
    /// An onion address, which only Tor reaches.
    Unseen,
}

impl Kind {
    /// Which kind `address` is.
    pub(crate) const fn of(address: &PeerAddress) -> Self {
        if address.needs_tor() {
            Self::Unseen
        } else {
            Self::Plain
        }
    }
}

/// How one connection is opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Road {
    /// A socket from this machine.
    Direct,
    /// Through Tor: a rendezvous for an onion address, an exit relay for a plain one.
    ThroughTor,
}

/// What this node is, as far as roads go, at the moment it chooses one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Standing {
    /// Which roads it is willing to travel.
    pub(crate) roads: Roads,
    /// Whether Tor is already running in this process, for whatever reason. Reaching
    /// an onion address then costs a circuit, not a client.
    pub(crate) tor_up: bool,
    /// The kind of address it gives strangers, if it has one they can dial.
    pub(crate) published: Option<Kind>,
    /// Whether it has found out that strangers cannot open a connection to it: its
    /// knock on its own outside address did not come back to it. False while that is
    /// still unknown, and for good on a node that has no way to find out.
    pub(crate) shut: bool,
}

impl Standing {
    /// Whether this node runs Tor anyway, so that one more onion costs nothing.
    const fn carries_tor(self) -> bool {
        !matches!(self.roads, Roads::Plain) || self.tor_up
    }

    /// Whether this node is known to have no address a stranger can dial.
    pub(crate) const fn nobody_can_come(self) -> bool {
        self.published.is_none() && self.shut
    }

    /// The road to a peer known by `to`, or `None` where the peer comes here instead.
    pub(crate) const fn road_to(self, to: Kind) -> Option<Road> {
        match to {
            Kind::Plain if matches!(self.roads, Roads::OnlyUnseen) => Some(Road::ThroughTor),
            Kind::Plain => Some(Road::Direct),
            // Nobody can come to a node strangers cannot dial, so it goes, Tor or not.
            Kind::Unseen if self.carries_tor() || self.nobody_can_come() => Some(Road::ThroughTor),
            Kind::Unseen => None,
        }
    }

    /// Whether a verifier known by `verifier` can be counted on to come and ask.
    ///
    /// Every node can reach a plain address. Only a node that runs Tor reaches an onion
    /// one, and the only verifiers known to run Tor are those known by an onion address.
    pub(crate) const fn will_be_asked_by(self, verifier: Kind) -> bool {
        match self.published {
            None => false,
            Some(Kind::Plain) => true,
            Some(Kind::Unseen) => matches!(verifier, Kind::Unseen),
        }
    }

    /// The road to a drawn verifier known by `verifier`, if this node has to go to it.
    pub(crate) const fn presenting_to(self, verifier: Kind) -> Option<Road> {
        if self.will_be_asked_by(verifier) {
            None
        } else {
            self.road_to(verifier)
        }
    }
}

#[cfg(test)]
mod tests;
