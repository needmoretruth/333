//! macOS Keychain and Windows Credential Manager, through the keyring
//! project's stores. Both open with the user's login; macOS asks in a window
//! of its own when a program other than the one that wrote an item reads it.

use crate::{Error, SERVICE};
#[cfg(target_os = "macos")]
use apple_native_keyring_store::keychain::Store;
use keyring_core::Entry;
use keyring_core::api::CredentialStoreApi;
#[cfg(windows)]
use windows_native_keyring_store::Store;

fn failed(e: &keyring_core::Error) -> Error {
    match e {
        keyring_core::Error::NoStorageAccess(_) => Error::Locked,
        e => Error::Other(e.to_string()),
    }
}

fn entry(account: &str) -> Result<Entry, Error> {
    let store = Store::new().map_err(|e| failed(&e))?;
    // An item of this computer: without this, Windows copies it to the other
    // computers of a company account.
    #[cfg(windows)]
    let with = Some(std::collections::HashMap::from([("persistence", "Local")]));
    #[cfg(not(windows))]
    let with = None;
    store.build(SERVICE, account, with.as_ref()).map_err(|e| failed(&e))
}

pub(crate) fn get(account: &str, _ask: bool) -> Result<Option<String>, Error> {
    match entry(account)?.get_password() {
        Ok(text) => Ok(Some(text)),
        Err(keyring_core::Error::NoEntry) => Ok(None),
        Err(e) => Err(failed(&e)),
    }
}

pub(crate) fn put(account: &str, _label: &str, text: &str) -> Result<(), Error> {
    entry(account)?.set_password(text).map_err(|e| failed(&e))
}

pub(crate) fn remove(account: &str) -> Result<(), Error> {
    match entry(account)?.delete_credential() {
        Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
        Err(e) => Err(failed(&e)),
    }
}
