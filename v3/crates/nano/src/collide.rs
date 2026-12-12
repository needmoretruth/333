//! `333-nano collision FILE FILE` and `333-nano canary FILE FILE`
//! (spec/stable.md 12.4): give the node proof that a hash family fell, two
//! different files with one digest in it, or a message and a signature of it
//! under a scheme's canary key, which nobody holds. The node checks it and
//! passes it on, and the network moves to the next suite by itself, with no
//! release.

use crate::catalog::say;
use crate::life;
use n333_crypto::canary::{CANARY_MESSAGE, SCHEMES, forged};
use n333_crypto::{Family, Scheme};
use n333_msg::COLLISION_SIDE;
use n333_run_std::Home;
use n333_wire::hex;

/// The families a proof is looked for in, with the names their tools print.
const FAMILIES: [(Family, &str); 3] = [(Family::Sha2, "SHA-256"), (Family::Sha3, "SHA3-256"), (Family::Blake2s, "BLAKE2s-256")];

/// Raises the proof that files `a` and `b` collide.
///
/// # Errors
/// When a file cannot be read, is too long, the two do not collide, or the
/// node is not running.
pub(crate) fn command(home: &Home, a: &str, b: &str) -> Result<String, String> {
    let read = |p: &str| std::fs::read(p).map_err(|_| say("collision.no_file", &[p]));
    let (x, y) = (read(a)?, read(b)?);
    if x.len().max(y.len()) > COLLISION_SIDE {
        return Err(say("collision.too_long", &[&COLLISION_SIDE.to_string()]));
    }
    let Some((family, name)) = FAMILIES.into_iter().find(|(f, _)| x != y && f.digest(&x) == f.digest(&y)) else {
        return Err(say("collision.none", &[]));
    };
    let ask = format!("collision {} {} {}", family.number(), hex::encode(&x), hex::encode(&y));
    answered(home, &ask, "collision", name)
}

/// The name of a scheme with a canary key, as FIPS 205 gives it.
const fn scheme_name(scheme: Scheme) -> &'static str {
    match scheme {
        Scheme::SlhDsaSha2_256s => "SLH-DSA-SHA2-256s",
        Scheme::SlhDsaShake256s => "SLH-DSA-SHAKE-256s",
    }
}

/// Raises the proof that file `signature` signs file `message` under a
/// canary key.
///
/// # Errors
/// When a file cannot be read, the message is too long, the signature
/// verifies under no canary key, or the node is not running.
pub(crate) fn canary(home: &Home, message: &str, signature: &str) -> Result<String, String> {
    let read = |p: &str| std::fs::read(p).map_err(|_| say("collision.no_file", &[p]));
    let (m, s) = (read(message)?, read(signature)?);
    if m.len() > CANARY_MESSAGE {
        return Err(say("collision.too_long", &[&CANARY_MESSAGE.to_string()]));
    }
    let Some(scheme) = SCHEMES.into_iter().find(|k| forged(k.number(), &m, &s).is_some()) else {
        return Err(say("canary.none", &[]));
    };
    let ask = format!("forgery {} {} {}", scheme.number(), hex::encode(&m), hex::encode(&s));
    answered(home, &ask, "canary", scheme_name(scheme))
}

/// Asks the node `ask` and says what it answered, with the catalog's lines
/// under `lines` and `name` for what fell.
fn answered(home: &Home, ask: &str, lines: &str, name: &str) -> Result<String, String> {
    let answer = life::ask(home, ask).ok_or_else(|| say("not_running", &[]))?;
    match answer.split_whitespace().collect::<Vec<_>>().as_slice() {
        [_, "held", epoch, _] => Ok(say(&format!("{lines}.raised"), &[name, epoch])),
        [_, "held"] => Ok(say(&format!("{lines}.kept"), &[name])),
        _ => Err(say(&format!("{lines}.none"), &[])),
    }
}
