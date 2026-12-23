//! The archiving node, through its local API: its clock and counts, the nodes
//! that serve, how to dial out, and the identity the archive signs as.

use crate::snapshot::Keys;
use n333_crypto::{PUBLIC_KEY_LEN, PublicKey, Suite};
use n333_engine::Local;
use n333_modkit::way::{self, Out};
use n333_run_std::Home;
use n333_run_std::control::request;
use n333_run_std::socks::Via;
use n333_wire::Identity;
use std::path::Path;

/// What the node's `status` says that the archive uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Status {
    pub epoch: u64,
    pub net: u32,
    pub genesis: Option<Identity>,
    pub estimate: u64,
    pub active: u64,
    pub via: Via,
}

/// One node that offers serving.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Server {
    pub id: Identity,
    pub addr: String,
    pub epochs: u32,
}

fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(' '))
}

/// How the archive dials: as every program beside the node of `home` does
/// (`n333_modkit::way::out`), and not at all while the node still runs another way
/// than its user chose.
fn via(home: &Path, status: &str) -> Via {
    let direct = !status.lines().any(|l| ["transport ", "vpn ", "way-held "].iter().any(|w| l.starts_with(w)));
    match way::out(home, || status.to_string()) {
        Ok(Out::Proxy(p)) => Via::Socks(p),
        Ok(Out::Direct) if direct => Via::Direct,
        _ => Via::Down,
    }
}

/// Reads the `status` answer of the node of `home`.
pub(crate) fn parse_status(home: &Path, text: &str) -> Option<Status> {
    let num = |k| value(text, k).and_then(|v| v.parse().ok());
    Some(Status {
        epoch: num("epoch")?,
        net: u32::try_from(num("net")?).ok()?,
        genesis: value(text, "genesis").and_then(Identity::parse),
        estimate: num("estimate").unwrap_or(0),
        active: num("active").unwrap_or(0),
        via: via(home, text),
    })
}

/// Reads a `servers` answer: the lines that start with `word` (`server` for
/// nodes that serve recent records, `snapshot` for those with a snapshot).
pub(crate) fn parse_servers(text: &str, word: &str) -> Vec<Server> {
    text.lines()
        .filter_map(|l| {
            let mut w = l.strip_prefix(word)?.strip_prefix(' ')?.split(' ');
            Some(Server { id: Identity::parse(w.next()?)?, addr: w.next()?.to_string(), epochs: w.next()?.parse().ok()? })
        })
        .collect()
}

/// The node's status, `None` while it does not run.
pub(crate) async fn status(node: &Path) -> Option<Status> {
    let s = parse_status(node, &request(&Home::new(node.to_path_buf()).control(), "status").await?)?;
    crate::s3::set_route(s.via);
    Some(s)
}

/// The nodes that serve (`word` as in [`parse_servers`]), one per address (one
/// node may run many identities).
pub(crate) async fn servers(node: &Path, word: &str) -> Vec<Server> {
    let mut out: Vec<Server> = Vec::new();
    for s in parse_servers(&request(&Home::new(node.to_path_buf()).control(), "servers").await.unwrap_or_default(), word) {
        if !out.iter().any(|o| o.addr == s.addr) {
            out.push(s);
        }
    }
    out
}

/// The scheme and key identity `id` signs with now, as the node has followed
/// it (its recoveries and crossings, each proven by all its bridges); `None`
/// when the node does not know it or it was retired.
pub(crate) async fn key(node: &Path, id: &Identity) -> Option<(u8, PublicKey)> {
    let answer = request(&Home::new(node.to_path_buf()).control(), &format!("key {}", id.text())).await?;
    let (scheme, hex) = answer.lines().find_map(|l| l.strip_prefix("key "))?.split_once(' ')?;
    let bytes: [u8; PUBLIC_KEY_LEN] = n333_wire::hex::decode(hex)?.try_into().ok()?;
    Some((scheme.parse().ok()?, PublicKey(bytes)))
}

/// The keys the node knows for `ids`.
pub(crate) async fn keys(node: &Path, ids: impl IntoIterator<Item = Identity>) -> Keys {
    let mut out = Keys::new();
    for id in ids {
        if let Some(k) = key(node, &id).await {
            out.insert(id, k);
        }
    }
    out
}

/// The node's first identity: the archive asks and signs as it, under the
/// name and with the key the node runs it on now (after a recovery, the key
/// it moved to; after a crossing, the new name the crossing made).
pub(crate) async fn identity(node: &Path) -> Option<Local> {
    let first = Home::new(node.to_path_buf()).stored().ok()?.into_iter().next()?;
    let id = first.inception.identity();
    let now = key(node, &id).await;
    let opened = Local::open(first.seed.clone(), first.inception).map(|l| match first.roots.clone() {
        Some(r) => l.with_roots(r),
        None => l,
    });
    let mut local = match opened.filter(|o| now.is_none_or(|(_, k)| k == *o.public())) {
        Some(l) => l,
        None => [Suite::One, Suite::Two]
            .into_iter()
            .map(|s| Local::open_in(first.seed.clone(), first.inception, s, first.roots.clone()))
            .find(|l| now == Some((l.key().scheme().number(), *l.public())))?,
    };
    for doc in crossed(node, &id).await {
        local = local.reopen(doc)?;
    }
    Some(local)
}

/// The documents the crossings of local identity `id` made, oldest first.
async fn crossed(node: &Path, id: &Identity) -> Vec<n333_wire::Inception> {
    let answer = request(&Home::new(node.to_path_buf()).control(), &format!("crossed {}", id.text())).await.unwrap_or_default();
    answer.lines().filter_map(|l| n333_wire::Inception::from_bytes(&n333_wire::hex::decode(l.strip_prefix("document ")?)?)).collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn status_and_servers_read() {
        let home = std::env::temp_dir().join(format!("n333-archive-node-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("settings"), "net 20\n").unwrap();
        let s = parse_status(&home, "now 5\nepoch 12\nnet 20\ngenesis -\nactive 7\nestimate 9\nheld 9\nexact 1\n").unwrap();
        assert_eq!((s.epoch, s.net, s.genesis, s.estimate, s.active, s.via), (12, 20, None, 9, 7, Via::Direct));
        // A home that chose the VPN; then the kill switch, off and on again.
        way::choose_vpn(&home, "wg0").unwrap();
        assert_eq!(parse_status(&home, "epoch 1\nnet 20\n").unwrap().via, Via::Down, "a node of before the choice");
        let gone = "epoch 1\nnet 20\nvpn wg0 up=0 socks=127.0.0.1:9151\nkill-switch off\nway-now direct socks=127.0.0.1:9152\n";
        way::set_kill_switch(&home, false).unwrap();
        assert_eq!(parse_status(&home, gone).unwrap().via, Via::Socks("127.0.0.1:9152".parse().unwrap()), "through the node");
        way::set_kill_switch(&home, true).unwrap();
        assert_eq!(parse_status(&home, gone).unwrap().via, Via::Down);
        let vpn = parse_status(&home, "epoch 1\nnet 20\nvpn wg0 up=1 socks=127.0.0.1:9151\n").unwrap();
        assert_eq!(vpn.via, Via::Socks("127.0.0.1:9151".parse().unwrap()), "under the VPN lock through its proxy");
        assert_eq!(parse_status(&home, "epoch 1\nnet 20\nvpn wg0 up=0 socks=127.0.0.1:9151\n").unwrap().via, Via::Down, "nothing while the VPN is off");
        way::keep_to_tor(&home).unwrap();
        assert_eq!(parse_status(&home, "epoch 1\nnet 20\nway-held arti\n").unwrap().via, Via::Down);
        std::fs::remove_dir_all(&home).unwrap();
        // A home that never said a way, whose node goes through Tor.
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("settings"), "net 20\n").unwrap();
        assert_eq!(parse_status(&home, "epoch 1\nnet 20\ntransport arti ready=1 socks=127.0.0.1:9150\n").unwrap().via, Via::Down);
        let _ = std::fs::remove_dir_all(&home);
        let id = Identity([3; 32]);
        let text = format!("net 20\nserver {} 10.0.0.1:3333 40\nserver bad\nsnapshot {} 10.0.0.2:3333 900\n", id.text(), id.text());
        assert_eq!(parse_servers(&text, "server"), vec![Server { id, addr: "10.0.0.1:3333".into(), epochs: 40 }]);
        assert_eq!(parse_servers(&text, "snapshot"), vec![Server { id, addr: "10.0.0.2:3333".into(), epochs: 900 }]);
    }
}
