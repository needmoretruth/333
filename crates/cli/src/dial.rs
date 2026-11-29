//! Reaching another node, whichever way its address says to.
//!
//! THE ADDRESS DECIDES, not a setting: a plain host opens a socket, a `.onion`
//! address goes through Tor. The one exception is a node that hides, which takes every
//! road through Tor. Whether to dial at all, in the hours, is [`road`]'s to say; what
//! lives here is the one Tor client a process is allowed to have.
//!
//! WHY ONE CLIENT. Arti holds directory state and a pool of circuits, and starting a
//! second one in the same process pays the whole bootstrap again and fights over the
//! same state directory. So it is started at most once, on the first road through Tor
//! anybody takes or hosts, and never at all by a node that does neither. That is what
//! makes Tor a thing this client carries rather than a thing it costs.

mod road;

use futures::{AsyncRead, AsyncWrite};
use n333_net::{PeerAddress, direct};

use crate::commands::Common;

pub(crate) use road::{Kind, Roads, Standing};

/// Anything a node can be spoken to over.
///
/// The two transports have nothing in common but this, and the code above them is
/// written once because of it.
pub(crate) trait Wire: AsyncRead + AsyncWrite + Unpin + Send {}

impl<T: AsyncRead + AsyncWrite + Unpin + Send> Wire for T {}

/// An open connection to a peer, however it was reached.
pub(crate) type Stream = Box<dyn Wire>;

/// The one thing in a process that knows how to reach a peer.
#[derive(Clone)]
pub(crate) struct Dialer {
    /// Where this node's files are and how long it is willing to wait.
    common: Common,
    /// Which roads this node will travel.
    roads: Roads,
    /// The Tor client, started at most once and only if something needs it.
    #[cfg(feature = "tor")]
    tor: std::sync::Arc<tokio::sync::OnceCell<n333_net::tor::Client>>,
    /// Whether this node has found out that strangers cannot open a connection to it.
    ///
    /// Kept here, not on the node, because whatever chooses a road holds the dialler
    /// and the part that finds out (the knock on its own door) holds a clone of it.
    shut: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

/// Every ask for Tor and every dial in this test process, with the home of the node
/// that made it: a test of a whole vigil cannot reach the vigil's own dialler.
#[cfg(test)]
static SEEN: std::sync::Mutex<Vec<(std::path::PathBuf, String)>> =
    std::sync::Mutex::new(Vec::new());

/// What the node at `home` asked for: `tor`, or an address it dialled.
#[cfg(test)]
pub(crate) fn seen_from(home: &std::path::Path) -> Vec<String> {
    SEEN.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .filter(|(from, _)| from == home)
        .map(|(_, what)| what.clone())
        .collect()
}

impl Dialer {
    /// A dialler that has not started anything yet, and may never need to.
    pub(crate) fn new(common: Common) -> Self {
        Self::travelling(common, Roads::Whichever)
    }

    /// A dialler restricted to the roads a node is willing to be seen on.
    pub(crate) fn travelling(common: Common, roads: Roads) -> Self {
        Self {
            common,
            roads,
            #[cfg(feature = "tor")]
            tor: std::sync::Arc::default(),
            shut: std::sync::Arc::default(),
        }
    }

    /// Note that strangers cannot open a connection to this node, as its knock on its
    /// own outside address found. From then on it may start Tor for a peer that only
    /// Tor reaches, since that peer cannot come here.
    pub(crate) fn found_shut(&self) {
        self.shut.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    /// Where this node stands for choosing roads, given the address it gives out.
    ///
    /// Read at the start of a round rather than kept: Tor can come up in the middle of
    /// a vigil (`tor on` from the screen), and the address can arrive late.
    pub(crate) fn standing(&self, published: Option<&PeerAddress>) -> Standing {
        Standing {
            roads: self.roads,
            tor_up: self.tor_is_up(),
            published: published
                .filter(|address| address.worth_telling_a_stranger())
                .map(Kind::of),
            shut: self.shut.load(std::sync::atomic::Ordering::SeqCst),
        }
    }

    /// How many times anything asked for Tor on behalf of this dialler's node.
    #[cfg(test)]
    pub(crate) fn times_asked_for_tor(&self) -> usize {
        seen_from(self.common.paths.root())
            .iter()
            .filter(|what| *what == "tor")
            .count()
    }

    /// Note one ask for Tor, or one dial. Nothing at all outside tests.
    #[cfg_attr(not(test), allow(clippy::unused_self, reason = "notes only in tests"))]
    fn noting(&self, what: impl FnOnce() -> String) {
        #[cfg(test)]
        SEEN.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push((self.common.paths.root().to_path_buf(), what()));
        #[cfg(not(test))]
        let _ = what;
    }

    /// Note one ask for Tor.
    fn asking_for_tor(&self) {
        self.noting(|| "tor".to_owned());
    }

    /// Open a connection to `address`, giving up after the shared timeout.
    ///
    /// # Errors
    /// Fails if the address cannot be reached in time, or if it needs Tor and this
    /// build has none.
    pub(crate) async fn dial(&self, address: &PeerAddress) -> anyhow::Result<Stream> {
        self.noting(|| address.to_string());
        if address.needs_tor() || self.roads == Roads::OnlyUnseen {
            return self.through_tor(address).await;
        }
        // Neither of these names the address. Every caller that prints one of these
        // has already said which peer it was reaching, and a line that says the
        // address three times is a line nobody reads to the end.
        let stream = tokio::time::timeout(self.common.timeout, direct::connect(address))
            .await
            .map_err(|_| anyhow::Error::msg(self.gave_up_on()))??;
        Ok(Box::new(stream))
    }

    /// The sentence both transports use when the peer never answers.
    fn gave_up_on(&self) -> String {
        words!("dial-no-answer", seconds = self.common.timeout.as_secs())
    }
}

/// What a build with arti in it can do.
#[cfg(feature = "tor")]
use anyhow::Context as _;

/// What a build with arti in it can do.
#[cfg(feature = "tor")]
impl Dialer {
    /// How long this node is willing to wait on any one step that talks to Tor.
    ///
    /// Shared so that hosting an onion address gives up on the same schedule as
    /// dialling one. Two different deadlines for the same Tor client would mean a node
    /// that has given up on being reachable while still waiting to reach others.
    pub(crate) const fn timeout(&self) -> std::time::Duration {
        self.common.timeout
    }

    /// Start Tor now, if any of these addresses will need it and it is not up yet.
    ///
    /// WHY THIS EXISTS. A round with one peer is bounded by the response window,
    /// because an answer that arrives later would not count anyway. A Tor bootstrap
    /// takes seconds to minutes and is allowed longer than that on purpose. Put the
    /// first onion dial inside a round and the bootstrap is cut off by the shorter of
    /// the two deadlines, and what this node then says is that the peer did not
    /// answer — which is a sentence about somebody else's node describing a state of
    /// this one. Waking here, before any round starts, spends the time where it is
    /// actually being spent and lets a failure to wake say so.
    ///
    /// Only for the roads `standing` takes: a node that does not dial onion addresses
    /// has no reason to start Tor because some are in its directory.
    pub(crate) async fn wake_for(&self, standing: Standing, addresses: &[String]) {
        if self.tor.get().is_some() {
            return;
        }
        let any_through_tor = addresses
            .iter()
            .filter_map(|address| address.parse::<PeerAddress>().ok())
            .any(|address| standing.road_to(Kind::of(&address)) == Some(road::Road::ThroughTor));
        if !any_through_tor {
            return;
        }
        aloud_in!("dial-waking");
        if let Err(e) = self.tor().await {
            aloud_in!("dial-unwoken", why = format!("{e:#}"));
        }
    }

    /// Whether Tor has already been started.
    ///
    /// Asked before offering to change something that only the start reads, so that a
    /// person is told their bridge will do nothing rather than left believing it will.
    pub(crate) fn tor_is_up(&self) -> bool {
        self.tor.get().is_some()
    }

    /// The Tor client, started on the first call and shared from then on.
    ///
    /// # Errors
    /// Fails if arti cannot start, or does not bootstrap inside the timeout.
    pub(crate) async fn tor(&self) -> anyhow::Result<n333_net::tor::Client> {
        self.asking_for_tor();
        self.tor
            .get_or_try_init(|| crate::commands::bootstrap(&self.common))
            .await
            .cloned()
    }

    /// Reach an address through Tor, starting it if this is the first road there.
    ///
    /// An onion address by rendezvous, a plain one by an exit relay, which is the only
    /// way a hiding node reaches a socket without being seen at the far end.
    async fn through_tor(&self, address: &PeerAddress) -> anyhow::Result<Stream> {
        let client = self.tor().await?;
        let (host, port) = (address.host(), address.port());
        let connecting = async {
            if address.needs_tor() {
                n333_net::tor::connect(&client, host, port).await
            } else {
                n333_net::tor::connect_through_exit(&client, host, port).await
            }
        };
        let stream = tokio::time::timeout(self.common.timeout, connecting)
            .await
            .map_err(|_| anyhow::Error::msg(self.gave_up_on()))?
            .with_context(|| words!("dial-connecting", address = address.to_string()))?;
        Ok(Box::new(stream))
    }
}

/// What a build without arti can do, which is say so.
#[cfg(not(feature = "tor"))]
impl Dialer {
    /// Nothing to wake. An onion address is refused by name when it is dialled.
    pub(crate) async fn wake_for(&self, _standing: Standing, _addresses: &[String]) {}

    /// Never, in a build with no Tor in it to be up.
    pub(crate) const fn tor_is_up(&self) -> bool {
        false
    }

    /// Refuse a road through Tor by name, rather than fail further down with a
    /// name-resolution error that reads like a broken network.
    async fn through_tor(&self, address: &PeerAddress) -> anyhow::Result<Stream> {
        self.asking_for_tor();
        anyhow::bail!(words!("dial-without-tor", address = address.to_string()))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn in_english_every_moved_line_says_exactly_what_it_said_before() {
        let pairs = crate::words::speaking("en", crate::words::count::Base::Ten, || {
            [
                (
                    words!("dial-no-answer", seconds = 300_u64),
                    "no answer after 300 s",
                ),
                (
                    words!("dial-waking"),
                    "waking   somebody worth reaching is reached through Tor, and Tor is not up.\n\
                     \x20        The first bootstrap takes seconds to minutes, and nothing is\n\
                     \x20        asked of anybody until it is over.",
                ),
                (
                    words!("dial-unwoken", why = "no network"),
                    "unwoken  Tor did not start: no network\n\
                     \x20        Unseen addresses are skipped this epoch. The nodes behind them\n\
                     \x20        have not failed to answer — nothing reached them to ask.",
                ),
                (
                    words!("dial-connecting", address = "abc.onion:3333"),
                    "connecting to abc.onion:3333",
                ),
                (
                    words!("dial-without-tor", address = "abc.onion:3333"),
                    "this client was built without Tor, so it cannot reach abc.onion:3333",
                ),
            ]
        });
        for (now, before) in pairs {
            assert_eq!(now, before);
        }
    }
}
