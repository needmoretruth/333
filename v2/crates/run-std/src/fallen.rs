//! The local API's requests that raise a proof of a fallen family
//! (spec/stable.md 12.4): what `333-nano collision` and `333-nano canary`
//! send to the running node.

use crate::node::Node;

/// Whether `what` is a request this module answers.
pub(crate) fn asks(what: &str) -> bool {
    what.starts_with("collision ") || what.starts_with("forgery ")
}

/// Answers `collision FAMILY HEX HEX [EPOCH]` (two inputs the family gives
/// one digest) or `forgery SCHEME HEX HEX [EPOCH]` (a message and its
/// signature under the scheme's canary key), raised as a proof named in
/// EPOCH (default: this one; a lab names an old one to show it does not
/// count from there). Answers `WHAT none`, `WHAT held` or `WHAT held EPOCH
/// SUITE` with the switch the node goes by after it.
pub(crate) fn raise(engine: &mut Node, what: &str) -> String {
    let mut w = what.split_whitespace();
    let (Some(ask), Some(n), Some(x), Some(y)) = (w.next(), w.next().and_then(|n| n.parse::<u8>().ok()), w.next(), w.next()) else {
        return "error bad request\n".into();
    };
    let (Some(x), Some(y)) = (n333_wire::hex::decode(x), n333_wire::hex::decode(y)) else {
        return "error bad request\n".into();
    };
    let epoch = match w.next().map(str::parse::<u64>) {
        None => None,
        Some(Ok(e)) => Some(e),
        Some(Err(_)) => return "error bad request\n".into(),
    };
    let held = match ask {
        "collision" => n333_crypto::Family::from_number(n).is_some_and(|f| engine.raise_collision(f, &x, &y, epoch)),
        _ => engine.raise_forgery(n, &x, &y, epoch),
    };
    match (held, engine.switch()) {
        (false, _) => format!("{ask} none\n"),
        (true, None) => format!("{ask} held\n"),
        (true, Some(s)) => format!("{ask} held {} {}\n", s.epoch, s.suite.number()),
    }
}
