//! This computer's own password store, written, read and cleared.
//!
//! It runs only where `N333_KEYRING_TEST` is set (CI, a throwaway session): on
//! a person's computer it would write into the store they use.

#![allow(clippy::unwrap_used)]

use n333_keyring::{Keyring, System};

#[test]
fn an_item_is_written_replaced_read_and_removed() {
    if std::env::var_os("N333_KEYRING_TEST").is_none() {
        return;
    }
    let account = format!("test {}", std::process::id());
    assert_eq!(System.get(&account, true).unwrap(), None);
    System.put(&account, "333 test", "one").unwrap();
    System.put(&account, "333 test", "two \u{d55c}").unwrap();
    assert_eq!(System.get(&account, false).unwrap().as_deref(), Some("two \u{d55c}"));
    System.remove(&account).unwrap();
    assert_eq!(System.get(&account, true).unwrap(), None);
    System.remove(&account).unwrap();
}
