//! With the kill switch off (`n333_modkit::way`), how a node goes on while its Tor
//! or its VPN is gone.
//!
//! The node's own way out stays as `crate::egress` has it, through the VPN or shut:
//! no beacon, no router, no search of the BitTorrent DHT, no listener shows it
//! then either. The one thing that opens is a proxy on loopback ([`Door`]) that
//! connects straight out. The node dials others through it as it dials them
//! through Tor, and the programs beside it use it as they use Tor's
//! (`way-now` in `status`). So one place shuts all of it: [`Door::shut`] drops
//! every connection, every dial and every question for a name in it, and nothing
//! of them is sent again.

use crate::egress;
use crate::proxy::{self, Exit};
use crate::socks::Via;
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::watch;

/// How long a VPN may be gone before the node goes round it: one that changes
/// servers is back within it.
const VPN_BACK: Duration = Duration::from_secs(10);

/// The same for Tor that was ready, and for Tor that is starting: a first
/// connection through it takes a minute or two.
const TOR_BACK: Duration = Duration::from_secs(20);
const TOR_START: Duration = Duration::from_secs(180);

/// The door straight out. Each opening has its own channel: ending it ends every
/// connection that came in by it, also one accepted and not served yet.
struct Door {
    port: u16,
    open: Arc<Mutex<Option<watch::Sender<()>>>>,
}

impl Door {
    /// A door on a free loopback port, shut.
    fn new() -> io::Result<Self> {
        let (l, port) = proxy::listen()?;
        let open = Arc::new(Mutex::new(None::<watch::Sender<()>>));
        let gate = open.clone();
        tokio::spawn(async move {
            while let Ok((s, _)) = l.accept().await {
                let through = gate.lock().unwrap_or_else(PoisonError::into_inner).as_ref().map(watch::Sender::subscribe);
                // Shut: the client's connection just ends.
                let Some(mut through) = through else { continue };
                tokio::spawn(async move {
                    tokio::select! {
                        biased;
                        _ = through.changed() => {}
                        () = proxy::carry(s, Exit::Bare) => {}
                    }
                });
            }
        });
        Ok(Self { port, open })
    }

    fn open(&self) {
        *self.open.lock().unwrap_or_else(PoisonError::into_inner) = Some(watch::Sender::new(()));
        egress::open_bare(true);
    }

    /// Shuts the door; what is returned is done once nothing that came in by it is left.
    fn shut(&self) -> impl Future<Output = ()> + use<> {
        egress::open_bare(false);
        let was = self.open.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(w) = &was {
            let _ = w.send(());
        }
        async move {
            if let Some(w) = was {
                w.closed().await;
            }
        }
    }
}

/// What the node's own way is at a look.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Look {
    /// The way is there.
    pub(crate) there: bool,
    /// Whether its user turned the kill switch off for it.
    pub(crate) off: bool,
    /// The node goes through Tor and none is on: there is nothing to wait for.
    pub(crate) no_tor: bool,
    /// The proxy of the VPN lock, when the node is locked to a VPN, and whether it is up.
    pub(crate) vpn: Option<(u16, bool)>,
}

/// Where the node goes while its own way is gone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Road {
    #[default]
    None,
    /// The VPN that Tor went through, without Tor.
    Vpn(u16),
    /// Straight out.
    Direct(u16),
}

/// The fallback of a running node.
#[derive(Default)]
pub(crate) struct Fallback {
    door: Option<Door>,
    road: Road,
    /// Since when the way is gone, and whether it was there before in this run.
    gone: Option<Instant>,
    was_there: bool,
}

impl Fallback {
    /// Takes in what the way is now; true when the node goes another way than before.
    pub(crate) fn look(&mut self, l: Look) -> bool {
        let gone = if l.there { None } else { Some(self.gone.unwrap_or_else(Instant::now)) };
        (self.gone, self.was_there) = (gone, self.was_there || l.there);
        let patience = match l.vpn {
            Some((_, false)) => VPN_BACK,
            _ if l.no_tor => Duration::ZERO,
            _ if self.was_there => TOR_BACK,
            _ => TOR_START,
        };
        let road = match gone {
            Some(since) if l.off && since.elapsed() >= patience => match l.vpn {
                Some((proxy, true)) => Road::Vpn(proxy),
                _ => self.door().map_or(Road::None, Road::Direct),
            },
            _ => Road::None,
        };
        if road == self.road {
            return false;
        }
        if let Some(d) = &self.door {
            if matches!(road, Road::Direct(_)) {
                d.open();
            } else {
                drop(d.shut());
            }
        }
        self.road = road;
        let says = match road {
            Road::None if l.there => "its way is back: connections go through it alone",
            Road::None => "nothing leaves until its way is back",
            Road::Vpn(_) => "kill switch off and Tor gone: connections go through the VPN alone",
            Road::Direct(_) => "kill switch off and its way gone: this node connects directly, and others see this machine's address",
        };
        n333_modkit::outln!("{} {says}", crate::node::unix_now());
        true
    }

    /// The door's port, made on first use.
    fn door(&mut self) -> Option<u16> {
        if self.door.is_none() {
            self.door = Door::new().ok();
        }
        self.door.as_ref().map(|d| d.port)
    }

    /// Ends the fallback and returns once nothing of it is left: no connection, no
    /// dial, no question. True when there was one.
    pub(crate) async fn end(&mut self) -> bool {
        if let Some(d) = &self.door {
            d.shut().await;
        }
        std::mem::take(&mut self.road) != Road::None
    }

    /// How the node dials while its own way is gone.
    pub(crate) fn via(&self) -> Via {
        match self.road {
            Road::None => Via::Down,
            Road::Vpn(p) | Road::Direct(p) => Via::Socks(SocketAddr::from((Ipv4Addr::LOCALHOST, p))),
        }
    }

    /// The status line of the way now, `own` being the node's own way while it is there.
    pub(crate) fn line(&self, own: Option<&str>) -> String {
        match (own, self.road) {
            (Some(w), _) => format!("way-now {w}\n"),
            (None, Road::None) => "way-now none\n".into(),
            (None, Road::Vpn(p)) => format!("way-now vpn socks=127.0.0.1:{p}\n"),
            (None, Road::Direct(p)) => format!("way-now direct socks=127.0.0.1:{p}\n"),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::socks::connect;
    use tokio::io::AsyncReadExt;

    const GONE: Look = Look { there: false, off: true, no_tor: true, vpn: None };

    /// One test holds all of the door: the bare way is one for the process.
    #[tokio::test(flavor = "current_thread")]
    async fn the_door_is_open_only_while_it_should_be_and_shutting_it_ends_everything_in_it() {
        let target = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = target.local_addr().unwrap().to_string();
        let mut f = Fallback::default();
        assert!(!f.look(Look { off: false, ..GONE }) && f.via() == Via::Down, "the kill switch on");
        assert!(!f.look(Look { no_tor: false, ..GONE }) && f.via() == Via::Down, "Tor may still come");
        assert!(!f.look(Look { vpn: Some((9, false)), ..GONE }), "the VPN may still come back");
        assert!(egress::connect_bare(at.parse().unwrap()).await.is_err() && egress::resolve_bare("meet.example:1").await.is_empty());
        assert!(f.look(GONE) && !f.look(GONE));
        assert!(f.line(None).starts_with("way-now direct socks=127.0.0.1:"));
        let through = f.via();
        let mut c = connect(through, &at).await.unwrap();
        let (mut other, _) = target.accept().await.unwrap();
        assert!(connect(through, "abc.onion:3333").await.is_err());
        assert!(f.end().await && !f.end().await);
        assert!(egress::connect_bare(at.parse().unwrap()).await.is_err(), "shut");
        let mut b = [0u8; 1];
        assert!(other.read(&mut b).await.is_err(), "ended at once, not closed in order");
        assert!(matches!(c.read(&mut b).await, Ok(0) | Err(_)));
        assert!(connect(through, &at).await.is_err(), "the same port refuses");
        assert_eq!((f.via(), f.line(None).as_str(), f.line(Some("tor")).as_str()), (Via::Down, "way-now none\n", "way-now tor\n"));
        assert!(f.look(GONE), "opened again");
        assert!(connect(f.via(), &at).await.is_ok());
        assert!(f.look(Look { there: true, ..GONE }) && f.via() == Via::Down);
        assert!(connect(through, &at).await.is_err());
        assert!(f.look(Look { vpn: Some((9, true)), ..GONE }) && f.line(None) == "way-now vpn socks=127.0.0.1:9\n");
        assert!(connect(through, &at).await.is_err(), "through the VPN the door stays shut");
    }
}
