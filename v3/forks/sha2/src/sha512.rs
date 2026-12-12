// Fork note (n333): see sha256.rs. SLH-DSA-SHA2-256s uses SHA-512 for H_msg,
// PRF_msg, H and T, so this is where most of the signing time goes on a chip
// without a fast software SHA-512.
mod soft;

fn compress(state: &mut [u64; 8], blocks: &[[u8; 128]]) {
    if !crate::hook::get().is_some_and(|h| (h.compress512)(state, blocks)) {
        soft::compress(state, blocks);
    }
}

/// Raw SHA-512 compression function.
///
/// This is a low-level "hazmat" API which provides direct access to the core
/// functionality of SHA-512.
pub fn compress512(state: &mut [u64; 8], blocks: &[[u8; 128]]) {
    compress(state, blocks)
}
