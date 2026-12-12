//! `333-nano collision FILE FILE` (spec/stable.md 12.4): gives the node proof
//! that a hash family fell, two different files with one digest in it. The
//! node checks it and passes it on, and the network moves to the next suite
//! by itself, with no release.

use crate::catalog::say;
use crate::life;
use n333_crypto::Family;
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
    let answer = life::ask(home, &ask).ok_or_else(|| say("not_running", &[]))?;
    match answer.split_whitespace().collect::<Vec<_>>().as_slice() {
        ["collision", "held", epoch, _] => Ok(say("collision.raised", &[name, epoch])),
        ["collision", "held"] => Ok(say("collision.kept", &[name])),
        _ => Err(say("collision.none", &[])),
    }
}
