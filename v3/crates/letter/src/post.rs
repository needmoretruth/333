//! An open letter to everybody (spec/messages.md 3.4).

use crate::{Card, CardSecret, DAY, ItemId, NONCE_LEN, SIGNATURE_LEN, VERSION, is_kind};
use alloc::string::String;
use alloc::vec::Vec;
use n333_crypto::domain;
use n333_wire::{Identity, decode, encode};
use serde::{Deserialize, Serialize};

/// The most text one post holds (FROZEN v1).
pub const POST_TEXT: usize = 8192;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Body {
    version: u8,
    name: Identity,
    card: ItemId,
    at: u64,
    kind: String,
    text: Vec<u8>,
}

/// A post (FROZEN v1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Post {
    body: Body,
    signature: Vec<u8>,
    nonce: [u8; NONCE_LEN],
}

impl Post {
    /// Signs a post of `name` under its card `card`.
    #[must_use]
    pub fn make(name: Identity, card: ItemId, at: u64, kind: &str, text: &[u8], secret: &CardSecret) -> Option<Self> {
        if !is_kind(kind) || text.len() > POST_TEXT {
            return None;
        }
        let body = Body { version: VERSION, name, card, at, kind: kind.into(), text: text.to_vec() };
        let signature = secret.sign(domain::MSG_POST, &encode(&body))?;
        Some(Self { body, signature, nonce: [0; NONCE_LEN] })
    }

    /// Reads a post; the signature is not checked here.
    #[must_use]
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let p: Self = decode(bytes).ok()?;
        let good = p.body.version == VERSION && is_kind(&p.body.kind) && p.body.text.len() <= POST_TEXT && p.signature.len() == SIGNATURE_LEN;
        (good && encode(&p) == bytes).then_some(p)
    }

    /// Its bytes.
    #[must_use]
    pub fn bytes(&self) -> Vec<u8> {
        encode(self)
    }

    /// Who wrote it.
    #[must_use]
    pub const fn name(&self) -> &Identity {
        &self.body.name
    }

    /// The id of the card it is under.
    #[must_use]
    pub const fn card(&self) -> &ItemId {
        &self.body.card
    }

    /// When, by its writer.
    #[must_use]
    pub const fn at(&self) -> u64 {
        self.body.at
    }

    /// The day it ages from.
    #[must_use]
    pub fn day(&self) -> u32 {
        u32::try_from(self.body.at / DAY).unwrap_or(u32::MAX)
    }

    /// What it is: `text`, or a plugin's own kind.
    #[must_use]
    pub fn kind(&self) -> &str {
        &self.body.kind
    }

    /// What it says.
    #[must_use]
    pub fn text(&self) -> &[u8] {
        &self.body.text
    }

    /// Whether `card`, which must be the card it names, signed it.
    #[must_use]
    pub fn holds(&self, card: &Card) -> bool {
        card.name() == Some(self.body.name) && card.signed(domain::MSG_POST, &encode(&self.body), &self.signature)
    }
}
