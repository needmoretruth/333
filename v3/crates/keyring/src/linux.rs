//! The Secret Service (specifications.freedesktop.org/secret-service): the
//! D-Bus interface GNOME Keyring, KWallet and KeePassXC answer.
//!
//! The session is opened with the specification's `plain` algorithm: the text
//! crosses the user's own session bus, a socket only that user can open, and
//! any program that could listen there could ask the store itself.

use crate::{Error, SERVICE};
use rustbus::connection::Timeout;
use rustbus::connection::ll_conn::force_finish_on_error;
use rustbus::message_builder::{MarshalledMessage, MessageBuilder};
use rustbus::{MessageType, RpcConn, dbus_variant_sig, standard_messages};
use std::collections::HashMap;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const NAME: &str = "org.freedesktop.secrets";
const ROOT: &str = "/org/freedesktop/secrets";
/// "No object", in the specification's answers.
const NONE: &str = "/";
/// How long an answer may take, a password window aside.
const ANSWER: Duration = Duration::from_secs(10);
/// How long the user has at the store's password window.
const WINDOW: Duration = Duration::from_secs(120);

type Path = rustbus::wire::ObjectPath<String>;
type Text = String;
type Texts = HashMap<String, String>;
/// A secret on the bus: its session, the algorithm's parameters, the bytes and
/// their type.
type Secret = (Path, Vec<u8>, Vec<u8>, String);

dbus_variant_sig!(Property, Word => Text; Words => Texts);

fn path(p: &str) -> Result<Path, Error> {
    Path::new(p.to_string()).map_err(other)
}

fn other(e: impl std::fmt::Debug) -> Error {
    Error::Other(format!("{e:?}"))
}

/// Runs `work` on the store with a limit over all of it: a bus that takes the
/// connection and says nothing must not hold the command.
fn with<T: Send + 'static>(work: impl FnOnce(&mut Store) -> Result<T, Error> + Send + 'static) -> Result<T, Error> {
    let (done, wait) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(Store::open().and_then(|mut s| work(&mut s)));
    });
    wait.recv_timeout(WINDOW + 3 * ANSWER).unwrap_or(Err(Error::Locked))
}

pub(crate) fn get(account: &str, ask: bool) -> Result<Option<String>, Error> {
    let account = account.to_string();
    with(move |s| {
        let Some(item) = s.find(&account)? else { return Ok(None) };
        s.unlock(&item, ask)?;
        let session = s.session.clone();
        let answer = s.call(item.as_ref(), "org.freedesktop.Secret.Item", "GetSecret", |m| m.body.push_param(&session))?;
        let (_, _, text, _): Secret = answer.body.parser().get().map_err(other)?;
        String::from_utf8(text).map(Some).map_err(|_| Error::Other("the item is not text".into()))
    })
}

pub(crate) fn put(account: &str, label: &str, text: &str) -> Result<(), Error> {
    let (account, label, text) = (account.to_string(), label.to_string(), text.to_string());
    with(move |s| {
        let answer = s.service("ReadAlias", |m| m.body.push_param("default"))?;
        let shelf: Path = answer.body.parser().get().map_err(other)?;
        // A session that never made one: making it would ask for a new
        // password in the middle of making a name.
        if shelf.as_ref() == NONE {
            return Err(Error::Missing);
        }
        s.unlock(&shelf, true)?;
        let words = |k: &str| format!("org.freedesktop.Secret.Item.{k}");
        let properties = HashMap::from([(words("Label"), Property::Word(label)), (words("Attributes"), Property::Words(attributes(&account)))]);
        let secret: Secret = (s.session.clone(), Vec::new(), text.into_bytes(), "text/plain".into());
        let answer = s.call(shelf.as_ref(), "org.freedesktop.Secret.Collection", "CreateItem", |m| m.body.push_param3(&properties, &secret, true))?;
        let (_, window): (Path, Path) = answer.body.parser().get2().map_err(other)?;
        s.window(&window, true)
    })
}

pub(crate) fn remove(account: &str) -> Result<(), Error> {
    let account = account.to_string();
    with(move |s| {
        while let Some(item) = s.find(&account)? {
            s.unlock(&item, true)?;
            let answer = s.call(item.as_ref(), "org.freedesktop.Secret.Item", "Delete", |_| Ok::<(), Error>(()))?;
            let window: Path = answer.body.parser().get().map_err(other)?;
            s.window(&window, true)?;
        }
        Ok(())
    })
}

/// Whether this session has a screen for the store's window.
fn screen() -> bool {
    ["WAYLAND_DISPLAY", "DISPLAY"].iter().any(|k| std::env::var_os(k).is_some_and(|v| !v.is_empty()))
}

/// How an item is found again.
fn attributes(account: &str) -> Texts {
    HashMap::from([("service".to_string(), SERVICE.to_string()), ("account".to_string(), account.to_string())])
}

struct Store {
    bus: RpcConn,
    session: Path,
}

impl Store {
    fn open() -> Result<Self, Error> {
        let bus = RpcConn::session_conn(Timeout::Duration(ANSWER)).map_err(|_| Error::Missing)?;
        let mut store = Self { bus, session: path(NONE)? };
        // No such service on this bus: no store.
        let answer = store.service("OpenSession", |m| m.body.push_param2("plain", Property::Word(String::new()))).map_err(|_| Error::Missing)?;
        let (_, session): (Property, Path) = answer.body.parser().get2().map_err(other)?;
        store.session = session;
        Ok(store)
    }

    fn service<E: std::fmt::Debug>(&mut self, member: &str, fill: impl FnOnce(&mut MarshalledMessage) -> Result<(), E>) -> Result<MarshalledMessage, Error> {
        self.call(ROOT, "org.freedesktop.Secret.Service", member, fill)
    }

    fn call<E: std::fmt::Debug>(
        &mut self,
        on: &str,
        interface: &str,
        member: &str,
        fill: impl FnOnce(&mut MarshalledMessage) -> Result<(), E>,
    ) -> Result<MarshalledMessage, Error> {
        let mut m = MessageBuilder::new().call(member).with_interface(interface).on(on).at(NAME).build();
        fill(&mut m).map_err(other)?;
        self.send(&mut m)
    }

    fn send(&mut self, m: &mut MarshalledMessage) -> Result<MarshalledMessage, Error> {
        let id = self.bus.send_message(m).map_err(other)?.write_all().map_err(force_finish_on_error).map_err(other)?;
        let answer = self.bus.wait_response(id, Timeout::Duration(ANSWER)).map_err(other)?;
        match answer.typ {
            MessageType::Error => {
                let name = answer.dynheader.error_name.clone().unwrap_or_default();
                Err(if name.ends_with(".IsLocked") { Error::Locked } else { Error::Other(name) })
            }
            _ => Ok(answer),
        }
    }

    /// The item under `account`, locked or not.
    fn find(&mut self, account: &str) -> Result<Option<Path>, Error> {
        let answer = self.service("SearchItems", |m| m.body.push_param(attributes(account)))?;
        let (open, locked): (Vec<Path>, Vec<Path>) = answer.body.parser().get2().map_err(other)?;
        Ok(open.into_iter().chain(locked).next())
    }

    /// Unlocks an item or a collection, which does nothing to an open one.
    fn unlock(&mut self, what: &Path, ask: bool) -> Result<(), Error> {
        let answer = self.service("Unlock", |m| m.body.push_param(vec![what.clone()]))?;
        let (_, window): (Vec<Path>, Path) = answer.body.parser().get2().map_err(other)?;
        self.window(&window, ask)
    }

    /// Shows the store's own window when it needs one, and waits for the user
    /// to be done with it.
    fn window(&mut self, window: &Path, ask: bool) -> Result<(), Error> {
        if window.as_ref() == NONE {
            return Ok(());
        }
        // Over ssh nobody sees the window.
        if !ask || !screen() {
            return Err(Error::Locked);
        }
        self.send(&mut standard_messages::add_match("type='signal',interface='org.freedesktop.Secret.Prompt',member='Completed'"))?;
        self.call(window.as_ref(), "org.freedesktop.Secret.Prompt", "Prompt", |m| m.body.push_param(""))?;
        let started = Instant::now();
        while let Some(left) = WINDOW.checked_sub(started.elapsed()) {
            let signal = self.bus.wait_signal(Timeout::Duration(left)).map_err(|_| Error::Locked)?;
            if signal.dynheader.member.as_deref() == Some("Completed") && signal.dynheader.object.as_deref() == Some(window.as_ref()) {
                let dismissed: bool = signal.body.parser().get().map_err(other)?;
                return if dismissed { Err(Error::Locked) } else { Ok(()) };
            }
        }
        Err(Error::Locked)
    }
}
