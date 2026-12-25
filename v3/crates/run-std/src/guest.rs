//! What the local API is asked about names whose keys are on a computer without a
//! network (spec/offline.md): prayers of a kit, records the backup signed there,
//! and what this node knows of a name's life so far.

use crate::Node;
use n333_engine::Prayer;
use n333_presence::Value;
use n333_wire::{Identity, hex};

/// The answer to `what` when it is one of these requests.
pub(crate) fn answer(engine: &mut Node, what: &str) -> Option<String> {
    let (word, rest) = what.split_once(' ')?;
    let mut w = rest.split(' ');
    match word {
        // `pray IDENTITY EPOCH VALUE NEXT ADDRESS [fresh]`: one epoch's prayer.
        "pray" => {
            let value = |t: &str| hex::decode(t).and_then(|b| Value::try_from(b).ok());
            let (id, epoch) = (Identity::parse(w.next()?)?, w.next()?.parse().ok()?);
            let (now, next, address) = (value(w.next()?)?, value(w.next()?), hex::decode(w.next()?)?);
            let p = Prayer { id, epoch, value: now, next, address: &address, fresh: w.next() == Some("fresh") };
            Some(engine.pray(&p).map_or_else(|why| format!("refused {}\n", why.word()), |()| "prayed\n".into()))
        }
        // `leave IDENTITY`: no more of its prayers.
        "leave" => {
            engine.let_go(&Identity::parse(rest)?);
            Some("left\n".into())
        }
        // `take KIND RECORD`: a record the backup signed on the other computer.
        "take" => {
            let (kind, bytes) = (w.next()?.parse().ok()?, hex::decode(w.next()?)?);
            Some(if engine.take_carried(kind, bytes) { "taken\n" } else { "refused\n" }.into())
        }
        // `life IDENTITY`: the documents of the name and of its owner's other nodes,
        // each with its key generation, and the records that led there.
        "life" => {
            let id = Identity::parse(rest)?;
            let inc = engine.document(&id)?;
            let mut docs = vec![inc];
            if engine.is_local(&id) {
                docs.extend(engine.identity_nodes().into_iter().filter(|d| *d != inc));
            }
            let mut out: String = docs.iter().map(|d| format!("document {} {}\n", hex::encode(&d.to_bytes()), engine.generation(&d.identity()))).collect();
            for item in docs.iter().flat_map(|d| engine.life(&d.identity())) {
                out.push_str(&format!("record {} {}\n", item.kind, hex::encode(&item.bytes)));
            }
            Some(out)
        }
        _ => None,
    }
}
