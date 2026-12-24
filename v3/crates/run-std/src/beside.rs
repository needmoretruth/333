//! What a module beside a node asks its local API about names: who the node is,
//! what an identity signs with now, and where it moved (spec/stable.md 10).

use crate::Home;
use crate::control::request;
use n333_crypto::{PUBLIC_KEY_LEN, PublicKey, Suite};
pub use n333_engine::Local;
use n333_wire::{Identity, Inception, hex};
use std::path::Path;

/// What the node knows of the key an identity signs with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Now {
    /// It signs with this key, of this scheme's number.
    Key(u8, PublicKey),
    /// Its owner ended it: nothing signed for it counts from here on.
    Retired,
    /// This node does not watch it (or does not run).
    Unknown,
}

async fn ask(node: &Path, what: &str) -> Option<String> {
    request(&Home::new(node.to_path_buf()).control(), what).await
}

/// The scheme and key identity `id` signs with now, as the node of home `node`
/// has followed it (its recoveries and crossings, each proven by all its bridges).
pub async fn key_now(node: &Path, id: &Identity) -> Now {
    let answer = ask(node, &format!("key {}", id.text())).await.unwrap_or_default();
    let key = || {
        let (scheme, key) = answer.lines().find_map(|l| l.strip_prefix("key "))?.split_once(' ')?;
        let bytes: [u8; PUBLIC_KEY_LEN] = hex::decode(key)?.try_into().ok()?;
        Some(Now::Key(scheme.parse().ok()?, PublicKey(bytes)))
    };
    key().unwrap_or(if answer.lines().any(|l| l == "retired") { Now::Retired } else { Now::Unknown })
}

/// The scheme and key `id` signs with now; `None` when the node does not know
/// it or it was retired.
pub async fn key(node: &Path, id: &Identity) -> Option<(u8, PublicKey)> {
    match key_now(node, id).await {
        Now::Key(scheme, key) => Some((scheme, key)),
        Now::Retired | Now::Unknown => None,
    }
}

/// The name `id` crossed to, if it did.
pub async fn moved(node: &Path, id: &Identity) -> Option<Identity> {
    let answer = ask(node, &format!("moved {}", id.text())).await?;
    answer.lines().find_map(|l| l.strip_prefix("moved ")).and_then(Identity::parse)
}

/// The node's first identity, under the name and with the key the node runs it on
/// now (after a recovery, the key it moved to; after a crossing, the new name the
/// crossing made): a module signs as it.
pub async fn identity(node: &Path) -> Option<Local> {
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
async fn crossed(node: &Path, id: &Identity) -> Vec<Inception> {
    let answer = ask(node, &format!("crossed {}", id.text())).await.unwrap_or_default();
    answer.lines().filter_map(|l| Inception::from_bytes(&hex::decode(l.strip_prefix("document ")?)?)).collect()
}
