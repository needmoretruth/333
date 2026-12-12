//! What a board keeps besides its journal, and how it is put in.
//!
//! Three parts arrive over the cable separately, so that changing one does not
//! need the others again: the network (which network, whom to reach first, how),
//! the Wi-Fi, and the identity. The computer cannot read the secret parts back:
//! the board says only whether it has them.
//!
//! The settings sit in two 4 KB slots of the board's `zero` partition, written in
//! turn with a counter and a digest, so a power cut while writing leaves the
//! other slot.

use crate::views::{Language, View};
use alloc::string::String;
use alloc::vec::Vec;
use n333_crypto::{SecretKey, Seed};
use n333_engine::Local;
use n333_wire::Inception;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

/// The default number of identities a board watches (K).
///
/// Measured on an ESP32-S3 N16R8 in the lab (60 s epochs, K = 300 full): the
/// node took 6.0 to 7.8 s of CPU and 14 to 26 KB in and 21 to 26 KB out per
/// epoch, so CPU and traffic would allow far more, all the more at the main
/// network's 19,980 s epoch; memory neither (8 MB of PSRAM, 7.9 MB still
/// free). The flash journal sets it: 172 of its 206 blocks (64 KB) at 300, about
/// 36 KB an identity, room for some 360. 300 leaves a margin.
pub const WATCH: u16 = 300;

/// Bytes of one settings slot.
pub const SLOT: usize = 4096;

const MAGIC: [u8; 4] = *b"3ZS1";
const SLOT_HEAD: usize = 4 + 4 + 4 + 8;

/// How the board reaches the network.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Via {
    /// Through the computer at the other end of the cable (the lab).
    #[default]
    Cable,
    /// Through Wi-Fi.
    Wifi,
}

/// A node to reach first: its address and identity.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contact {
    /// `ip:port`.
    pub addr: String,
    /// Its identity.
    pub id: [u8; 32],
}

/// Which network the board is on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Network {
    /// Seconds per epoch.
    pub net: u32,
    /// The network's genesis identity.
    pub genesis: [u8; 32],
    /// Nodes to reach first.
    pub contacts: Vec<Contact>,
    /// How to reach them.
    pub via: Via,
    /// How many identities to watch (K).
    pub watch: u16,
}

/// The Wi-Fi to join, and where the clock comes from on it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wifi {
    /// Its name.
    pub ssid: String,
    /// Its password (empty for an open one).
    pub password: String,
    /// SNTP servers (`host:port`), asked in turn: a board that starts on
    /// Wi-Fi alone has no computer to tell it the time, and its chip keeps no
    /// clock through a power cut. A name is looked up only by a build that may
    /// dial beyond the local network ([`crate::lab`]).
    pub time: Vec<String>,
}

/// The time servers the computer puts in when it is not told others: the NTP
/// pool, as most computers' clocks use.
pub const TIME: &str = "pool.ntp.org:123";

impl core::fmt::Debug for Wifi {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Wifi({} bytes of name, {} of password, time from {:?})", self.ssid.len(), self.password.len(), self.time)
    }
}

/// The board's identity, made on the computer: the seed, the signing key derived
/// from it (deriving takes the board minutes in software, the computer a
/// fraction of a second) and the identity document.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Secret {
    /// The seed.
    pub seed: [u8; 32],
    /// The SLH-DSA secret key of generation 0 (`n333_crypto::SecretKey::to_bytes`).
    pub key: Vec<u8>,
    /// The identity document (`n333_wire::Inception::to_bytes`).
    pub inception: Vec<u8>,
}

impl core::fmt::Debug for Secret {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("Secret(..)")
    }
}

/// Everything the board keeps outside its journal.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// The network, once set.
    pub network: Option<Network>,
    /// The Wi-Fi, once set.
    pub wifi: Option<Wifi>,
    /// The identity, once set.
    pub identity: Option<Secret>,
    /// What the OLED shows; the board's button changes it.
    pub screen: Screen,
}

/// What the OLED shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Screen {
    /// The view.
    pub view: View,
    /// The language.
    pub language: Language,
}

/// The settings as firmware before the screen kept them, so that a board
/// updated from one keeps its identity.
#[derive(Deserialize)]
struct Before {
    network: Option<Network>,
    wifi: Option<WifiBefore>,
    identity: Option<Secret>,
}

/// The settings as firmware before the Wi-Fi named its time servers.
#[derive(Deserialize)]
struct BeforeTime {
    network: Option<Network>,
    wifi: Option<WifiBefore>,
    identity: Option<Secret>,
    screen: Screen,
}

/// A Wi-Fi as those firmware kept it.
#[derive(Deserialize)]
struct WifiBefore {
    ssid: String,
    password: String,
}

impl From<WifiBefore> for Wifi {
    fn from(w: WifiBefore) -> Self {
        Self { ssid: w.ssid, password: w.password, time: alloc::vec![String::from(TIME)] }
    }
}

/// The cable names of the three parts.
pub const NETWORK: &str = "network";
/// See [`NETWORK`].
pub const WIFI: &str = "wifi";
/// See [`NETWORK`].
pub const IDENTITY: &str = "identity";

impl Settings {
    /// Takes one part the cable delivered whole; false if `name` is not a part
    /// or the bytes do not read as one.
    pub fn take(&mut self, name: &str, bytes: &[u8]) -> bool {
        match name {
            NETWORK => postcard::from_bytes(bytes).map(|n| self.network = Some(n)).is_ok(),
            WIFI => postcard::from_bytes(bytes).map(|w| self.wifi = Some(w)).is_ok(),
            IDENTITY => postcard::from_bytes(bytes).map(|i| self.identity = Some(i)).is_ok(),
            _ => false,
        }
    }

    /// The slot image: magic, counter, length, digest, the settings.
    #[must_use]
    pub fn to_slot(&self, counter: u32) -> Option<Vec<u8>> {
        let body = postcard::to_allocvec(self).ok()?;
        if body.len() > SLOT - SLOT_HEAD {
            return None;
        }
        let mut out = Vec::with_capacity(SLOT);
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&counter.to_le_bytes());
        out.extend_from_slice(&u32::try_from(body.len()).ok()?.to_le_bytes());
        out.extend_from_slice(Sha256::digest(&body).get(..8)?);
        out.extend_from_slice(&body);
        out.resize(out.len().div_ceil(4) * 4, 0xff);
        Some(out)
    }

    /// Reads a slot: its counter and settings, if it holds whole ones.
    #[must_use]
    pub fn from_slot(slot: &[u8]) -> Option<(u32, Self)> {
        if slot.get(..4)? != MAGIC {
            return None;
        }
        let word = |a: usize| slot.get(a..a + 4).and_then(|s| s.try_into().ok()).map(u32::from_le_bytes);
        let (counter, len) = (word(4)?, usize::try_from(word(8)?).ok()?);
        let body = slot.get(SLOT_HEAD..SLOT_HEAD.checked_add(len)?)?;
        if Sha256::digest(body).get(..8)? != slot.get(12..20)? {
            return None;
        }
        let timeless = || {
            postcard::from_bytes(body).map(|b: BeforeTime| Self { network: b.network, wifi: b.wifi.map(Wifi::from), identity: b.identity, screen: b.screen })
        };
        let old = || {
            postcard::from_bytes(body).map(|b: Before| Self {
                network: b.network,
                wifi: b.wifi.map(Wifi::from),
                identity: b.identity,
                screen: Screen::default(),
            })
        };
        Some((counter, postcard::from_bytes(body).or_else(|_| timeless()).or_else(|_| old()).ok()?))
    }

    /// The newer of two slots that read.
    #[must_use]
    pub fn newest(a: &[u8], b: &[u8]) -> Option<(u32, Self)> {
        match (Self::from_slot(a), Self::from_slot(b)) {
            (Some(x), Some(y)) => Some(if y.0 > x.0 { y } else { x }),
            (x, y) => x.or(y),
        }
    }
}

/// The identity the computer put in, checked; `Err` says which part does not fit.
///
/// # Errors
/// When the identity's parts do not belong together.
pub fn identity(secret: &Secret) -> Result<Local, &'static str> {
    let inception = Inception::from_bytes(&secret.inception).ok_or("identity document")?;
    let key = SecretKey::from_bytes(&secret.key).ok_or("signing key")?;
    Local::with_key(Seed::from_bytes(secret.seed), inception, key).ok_or("key of another identity")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use alloc::format;
    use alloc::vec;

    fn sample() -> Settings {
        let network =
            Network { net: 60, genesis: [1; 32], contacts: vec![Contact { addr: "10.33.0.2:3333".into(), id: [2; 32] }], via: Via::Cable, watch: WATCH };
        Settings {
            network: Some(network),
            wifi: Some(Wifi { ssid: "home".into(), password: "secret-pass".into(), time: vec![TIME.into()] }),
            identity: Some(Secret { seed: [3; 32], key: vec![4; 128], inception: vec![5; 146] }),
            screen: Screen { view: View::Detail, language: Language::Pack },
        }
    }

    #[test]
    fn a_slot_of_firmware_before_the_screen_still_reads() {
        #[derive(Serialize)]
        struct Old<'a>(&'a Option<Network>, Option<(&'a str, &'a str)>, &'a Option<Secret>);
        let s = sample();
        let w = s.wifi.as_ref().map(|w| (w.ssid.as_str(), w.password.as_str()));
        let read = Settings::from_slot(&old_slot(&Old(&s.network, w, &s.identity))).unwrap().1;
        assert_eq!(read, Settings { screen: Screen::default(), ..s });
    }

    /// A board whose Wi-Fi was put in before it named time servers asks the
    /// pool, the default the computer puts in.
    #[test]
    fn a_slot_of_firmware_before_the_time_servers_still_reads() {
        #[derive(Serialize)]
        struct Old<'a>(&'a Option<Network>, Option<(&'a str, &'a str)>, &'a Option<Secret>, Screen);
        let s = sample();
        let w = s.wifi.as_ref().map(|w| (w.ssid.as_str(), w.password.as_str()));
        let read = Settings::from_slot(&old_slot(&Old(&s.network, w, &s.identity, s.screen))).unwrap().1;
        assert_eq!(read, s);
    }

    /// A slot holding `body` as an older firmware wrote it.
    fn old_slot(body: &impl Serialize) -> Vec<u8> {
        let body = postcard::to_allocvec(body).unwrap();
        let mut slot = Vec::new();
        slot.extend_from_slice(&MAGIC);
        slot.extend_from_slice(&7u32.to_le_bytes());
        slot.extend_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes());
        slot.extend_from_slice(&Sha256::digest(&body)[..8]);
        slot.extend_from_slice(&body);
        slot
    }

    #[test]
    fn parts_arrive_one_at_a_time() {
        let s = sample();
        let mut b = Settings::default();
        assert!(b.take(WIFI, &postcard::to_allocvec(&s.wifi.clone().unwrap()).unwrap()));
        assert!(b.take(NETWORK, &postcard::to_allocvec(&s.network.clone().unwrap()).unwrap()));
        assert!(b.take(IDENTITY, &postcard::to_allocvec(&s.identity.clone().unwrap()).unwrap()));
        assert_eq!(b, Settings { screen: Screen::default(), ..s });
        assert!(!b.take("other", &[]));
        assert!(!b.take(WIFI, &[0xff; 3]));
    }

    #[test]
    fn the_newer_whole_slot_wins_and_a_torn_one_is_ignored() {
        let (old, new) = (Settings::default(), sample());
        let a = old.to_slot(4).unwrap();
        let mut b = new.to_slot(5).unwrap();
        assert_eq!(Settings::newest(&a, &b), Some((5, new.clone())));
        b[30] ^= 1;
        assert_eq!(Settings::newest(&a, &b), Some((4, old)));
        assert_eq!(Settings::newest(&[0xff; 64], &[0xff; 64]), None);
    }

    #[test]
    fn secrets_do_not_print() {
        let text = format!("{:?}", sample());
        assert!(!text.contains("secret-pass") && !text.contains("home\""), "{text}");
    }
}
