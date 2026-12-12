//! Vectors of the transport handshake (spec/stable.md 5.1): the four messages, the
//! handshake hash and the first sealed chunk each way, from fixed keys; then the
//! resumption with the ticket it left (section 5.2), the same way.

use crate::compute::{Out, b32, block, bytes, pair};
use crate::text::{Block, hex};
use n333_seal::StaticKey;
use n333_seal::vector::{Inputs, run};

/// One handshake with every key fixed. The answering side's encapsulation
/// randomness is the bytes 00 01 .. 1f; the chunks seal the plaintext `333`.
pub(crate) fn seal(b: &Block) -> Out {
    let kem_seed: [u8; 64] = bytes(b, "kem_seed")?.try_into().map_err(|_| "kem_seed is not 64 bytes")?;
    let i = Inputs {
        responder_static: b32(b, "responder_static")?,
        dialler_ephemeral: b32(b, "dialler_ephemeral")?,
        responder_ephemeral: b32(b, "responder_ephemeral")?,
        kem_seed,
        resume_dialler_ephemeral: b32(b, "resume_dialler_ephemeral")?,
        resume_responder_ephemeral: b32(b, "resume_responder_ephemeral")?,
    };
    let t = run(&i).map_err(|e| e.to_string())?;
    let mut out = vec![pair("responder_public", hex(&StaticKey::from_secret(i.responder_static).public()))];
    for (n, m) in t.messages.iter().enumerate() {
        out.push(pair(&format!("message_{}", n + 1), hex(m)));
    }
    out.push(pair("hash", hex(&t.hash)));
    let [dialler, responder] = &t.chunks;
    out.push(pair("chunk_dialler", hex(dialler)));
    out.push(pair("chunk_responder", hex(responder)));
    out.push(pair("ticket", hex(&t.ticket)));
    let [m1, m2] = &t.resume;
    out.push(pair("resume_1", hex(m1)));
    out.push(pair("resume_2", hex(m2)));
    out.push(pair("resume_hash", hex(&t.resume_hash)));
    let [dialler, responder] = &t.resume_chunks;
    out.push(pair("resume_chunk_dialler", hex(dialler)));
    out.push(pair("resume_chunk_responder", hex(responder)));
    out.push(pair("next_ticket", hex(&t.next_ticket)));
    Ok(out)
}

/// The inputs of the handshake reference vectors.
pub(crate) fn samples() -> Vec<Block> {
    let one = |r: u8, d: u8, e: u8, k: u8| {
        block(
            "seal",
            &[
                ("responder_static", hex(&[r; 32])),
                ("dialler_ephemeral", hex(&[d; 32])),
                ("responder_ephemeral", hex(&[e; 32])),
                ("kem_seed", hex(&[k; 64])),
                ("resume_dialler_ephemeral", hex(&[d ^ 0x80; 32])),
                ("resume_responder_ephemeral", hex(&[e ^ 0x80; 32])),
            ],
        )
    };
    vec![one(0x11, 0x22, 0x33, 0x44), one(0x11, 0x23, 0x34, 0x45)]
}
