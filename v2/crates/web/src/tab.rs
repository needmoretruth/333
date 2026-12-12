//! The node of a browser tab: n333-zero's board over a journal the page keeps
//! in its own storage between visits, reaching the network only through its
//! gateways (spec/stable.md 13).
//!
//! A gateway is a node that also takes WebSocket connections; each of them
//! carries the same bytes a TCP connection to that node would. The page knows
//! a gateway by its address (`wss://…`), which answers a plain request with the
//! node behind it, `identity@ip:port` ([`Gateway::parse`]): the tab dials that
//! node at that address and no other, and the page opens the gateway's
//! WebSocket whenever the node asks to. (Not the bridges of an identity
//! document, spec/stable.md 12, which are keys.)
//!
//! The identity is made as `333-nano` makes one, from a backup the tab keeps:
//! the page shows it when its user moves the identity to a program
//! (`333-nano restore`, spec/stable.md 4.3), which goes on under the same name
//! with the same standing while the tab falls quiet.

use crate::entropy::{Draw, Entropy, Web};
use alloc::string::String;
use alloc::vec::Vec;
use core::net::SocketAddr;
use n333_crypto::Backup;
use n333_engine::{IdentityStatus, Local, RELEASED_SWITCH, Switch};
use n333_rules::epoch_at;
use n333_wire::Identity;
use n333_zero::board::{Board, Out};
use n333_zero::flash::MemFlash;
use n333_zero::journal::FlashJournal;
use n333_zero::settings::{Contact, Network, Secret, Via};
use serde::{Deserialize, Serialize};

/// Blocks of 64 KB the tab's journal has: 4 MB, a little more than the
/// address records of [`WATCH`] identities (30 KB each) and their leaves.
pub const BLOCKS: u32 = 64;

/// How many identities a tab watches: fewer than a board's 300, since every
/// leaf it pulls crosses a gateway, and its records fill the page's storage.
pub const WATCH: u16 = 64;

/// The chain height of a tab's identity: `333-nano`'s, so it lasts as long
/// once it moves there.
pub const HEIGHT: u8 = 20;

/// The node behind a gateway.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gateway {
    /// Its address, `ip:port`.
    pub addr: String,
    /// Its identity.
    pub id: Identity,
}

impl Gateway {
    /// Reads what a gateway answers: `identity@ip:port`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (id, addr) = text.trim().split_once('@')?;
        addr.parse::<SocketAddr>().ok()?;
        Some(Self { addr: addr.into(), id: Identity::parse(id)? })
    }
}

/// What the tab keeps between visits besides its journal.
#[derive(Clone, Serialize, Deserialize)]
pub struct Kept {
    /// The backup the identity was made from, shown when it moves.
    pub backup: [u8; 32],
    /// The identity: seed, signing key, document.
    pub secret: Secret,
    /// Seconds per epoch.
    pub net: u32,
    /// The network's genesis identity.
    pub genesis: [u8; 32],
}

/// The node of a tab.
pub struct Tab<E: Entropy> {
    board: Board<MemFlash, Web<E>, Draw<E>>,
    kept: Kept,
}

impl<E: Entropy> Tab<E> {
    /// A new identity on the network of `genesis` with epochs of `net`
    /// seconds, at Unix time `now`: made from a new backup as `333-nano` makes
    /// one (its chain takes a few seconds in a page).
    pub fn create(net: u32, genesis: Identity, gateways: &[Gateway], now: u64) -> Option<Self> {
        let backup = E::default().draw();
        let epoch = epoch_at(now, net);
        let suite = Switch::suite_at(RELEASED_SWITCH, epoch);
        let (local, upper) = Local::unnamed_from(&Backup::from_bytes(backup), epoch, HEIGHT, suite).named(None)?;
        let secret = Secret { seed: *local.seed().as_bytes(), key: local.key().to_bytes().to_vec(), inception: local.inception.to_bytes().to_vec() };
        let mut journal = FlashJournal::open(MemFlash::new(BLOCKS));
        n333_engine::Journal::put(&mut journal, &Local::chain_key(&local.id, 0), &upper);
        Some(Self::start(Kept { backup, secret, net, genesis: genesis.0 }, local, journal, gateways, now))
    }

    /// The tab's node again from what it kept ([`Self::kept`], [`Self::journal`]).
    pub fn open(kept: &[u8], journal: Vec<u8>, gateways: &[Gateway], now: u64) -> Option<Self> {
        let kept: Kept = postcard::from_bytes(kept).ok()?;
        let local = n333_zero::settings::identity(&kept.secret).ok()?;
        let journal = FlashJournal::open(MemFlash::from_bytes(journal)?);
        Some(Self::start(kept, local, journal, gateways, now))
    }

    fn start(kept: Kept, local: Local, journal: FlashJournal<MemFlash>, gateways: &[Gateway], now: u64) -> Self {
        let contacts = gateways.iter().map(|b| Contact { addr: b.addr.clone(), id: b.id.0 }).collect();
        let network = Network { net: kept.net, genesis: kept.genesis, contacts, via: Via::Cable, watch: WATCH };
        let mut board = Board::new(&network, local, journal, Web::default(), now);
        board.dial_only(gateways.iter().map(|b| b.addr.clone()).collect());
        Self { board, kept }
    }

    /// What to keep besides the journal: small, and as secret as the backup.
    #[must_use]
    pub fn kept(&self) -> Vec<u8> {
        postcard::to_allocvec(&self.kept).unwrap_or_default()
    }

    /// The journal, to keep whole.
    #[must_use]
    pub fn journal(&self) -> Vec<u8> {
        self.board.engine().journal().flash().bytes().to_vec()
    }

    /// The identity's name.
    #[must_use]
    pub fn identity(&self) -> Identity {
        n333_wire::Inception::from_bytes(&self.kept.secret.inception).map_or(Identity([0; 32]), |d| d.identity())
    }

    /// The backup, grouped to write down or type into a program.
    #[must_use]
    pub fn backup(&self) -> String {
        n333_wire::backup_grouped(&self.kept.backup)
    }

    /// The node.
    pub const fn board(&self) -> &Board<MemFlash, Web<E>, Draw<E>> {
        &self.board
    }

    /// The node, to drive.
    pub const fn board_mut(&mut self) -> &mut Board<MemFlash, Web<E>, Draw<E>> {
        &mut self.board
    }

    /// What the node asks next; a crossing to a new name is kept here.
    pub fn next_out(&mut self) -> Option<Out> {
        let out = self.board.next_out()?;
        if let Out::Identity(secret) = &out {
            self.kept.secret = secret.clone();
        }
        Some(out)
    }

    /// How the network counts this identity, as this node sees it.
    #[must_use]
    pub fn mine(&self) -> Option<IdentityStatus> {
        let id = self.identity();
        self.board.engine().status().identities.into_iter().find(|m| m.id == id)
    }
}
