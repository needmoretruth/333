//! The operating system's password store, where `333-nano` keeps an identity's
//! backup unless its owner says otherwise (spec/stable.md 4.1): the Secret
//! Service on Linux (GNOME Keyring, KWallet, KeePassXC), Keychain on macOS,
//! Credential Manager on Windows.
//!
//! It opens with the user's login, not with a file of the node's folder, so a
//! copy of that folder does not carry what is kept here.
//!
//! Every item is one text under an account name, all under [`SERVICE`].

#![forbid(unsafe_code)]

use std::fmt;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(any(target_os = "macos", windows))]
mod native;

/// What the items are filed under in the store, as its own window lists them.
pub const SERVICE: &str = "333 backup";

/// Why the store did not do what was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// This computer has no password store, or none runs in this session.
    Missing,
    /// It is locked: the user closed its password window, or nobody answered.
    Locked,
    /// Anything else, in the store's own words.
    Other(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => f.write_str("there is none in this session"),
            Self::Locked => f.write_str("it is locked"),
            Self::Other(e) => f.write_str(e),
        }
    }
}

/// A password store.
pub trait Keyring {
    /// The text under `account`; `None` when it holds none. With `ask`, a
    /// locked store asks the user for its password in a window of its own.
    ///
    /// # Errors
    /// When the store is missing, stays locked or fails.
    fn get(&self, account: &str, ask: bool) -> Result<Option<String>, Error>;

    /// Puts `text` under `account`, over what was there. `label` is the item's
    /// title in the store's own window, where it shows titles.
    ///
    /// # Errors
    /// When the store is missing, stays locked or fails.
    fn put(&self, account: &str, label: &str, text: &str) -> Result<(), Error>;

    /// Takes away what is under `account`, if anything.
    ///
    /// # Errors
    /// When the store is missing, stays locked or fails.
    fn remove(&self, account: &str) -> Result<(), Error>;
}

/// The store of this computer.
#[derive(Clone, Copy, Debug, Default)]
pub struct System;

#[cfg(target_os = "linux")]
use linux as system;
#[cfg(any(target_os = "macos", windows))]
use native as system;

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
impl Keyring for System {
    fn get(&self, account: &str, ask: bool) -> Result<Option<String>, Error> {
        system::get(account, ask)
    }

    fn put(&self, account: &str, label: &str, text: &str) -> Result<(), Error> {
        system::put(account, label, text)
    }

    fn remove(&self, account: &str) -> Result<(), Error> {
        system::remove(account)
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
impl Keyring for System {
    fn get(&self, _: &str, _: bool) -> Result<Option<String>, Error> {
        Err(Error::Missing)
    }

    fn put(&self, _: &str, _: &str, _: &str) -> Result<(), Error> {
        Err(Error::Missing)
    }

    fn remove(&self, _: &str) -> Result<(), Error> {
        Err(Error::Missing)
    }
}

/// No store at all, as on most servers.
#[derive(Clone, Copy, Debug, Default)]
pub struct Absent;

impl Keyring for Absent {
    fn get(&self, _: &str, _: bool) -> Result<Option<String>, Error> {
        Err(Error::Missing)
    }

    fn put(&self, _: &str, _: &str, _: &str) -> Result<(), Error> {
        Err(Error::Missing)
    }

    fn remove(&self, _: &str) -> Result<(), Error> {
        Err(Error::Missing)
    }
}
