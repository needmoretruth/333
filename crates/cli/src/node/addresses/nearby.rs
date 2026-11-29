//! Which addresses only mean something near where they were said, and when this node
//! is near enough to knock at one.

use std::collections::BTreeSet;

/// How far from where it was said an address means anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Scope {
    /// Inside one machine: loopback.
    Machine,
    /// Inside one network: private, link-local, shared by a provider.
    Network,
    /// Anywhere: a public address, a name, an onion. Also one this build cannot read,
    /// which is left to fail where it is dialled and say why.
    Anywhere,
}

impl Scope {
    /// The scope of `address`.
    pub(super) fn of(address: &str) -> Self {
        let Ok(known) = address.parse::<n333_net::PeerAddress>() else {
            return Self::Anywhere;
        };
        let loopback = known
            .host()
            .trim_matches(['[', ']'])
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback());
        if loopback {
            Self::Machine
        } else if known.worth_telling_a_stranger() {
            Self::Anywhere
        } else {
            Self::Network
        }
    }
}

/// Which signed addresses that only mean something nearby this node will knock at.
///
/// WHY A SIGNATURE IS NOT ENOUGH FOR THESE. An address inside one machine or one
/// network names a place to reach that node only for a node in the same place. Taken
/// from anybody's word, it sends this node knocking on its own machine or its own
/// network: on 0.10.1 the founder node dialled `127.0.0.1` ports every epoch because a
/// stray test node once said them. So such an address is knocked at only where this
/// node found it itself (typed by hand, or heard on this network), or where this node's
/// own address is in the same kind of place, as two nodes in one house or on one
/// machine are. The statement is still kept and passed on as it was signed.
pub(super) struct Neighbourhood {
    /// Addresses this node found itself.
    pub(super) found: BTreeSet<String>,
    /// The scope of the address this node gives out, if it gives one.
    pub(super) mine: Option<Scope>,
}

impl Neighbourhood {
    /// Whether this node will knock at `address`, which another node signed.
    pub(super) fn takes(&self, address: &str) -> bool {
        let scope = Scope::of(address);
        scope == Scope::Anywhere || self.mine == Some(scope) || self.found.contains(address)
    }
}
