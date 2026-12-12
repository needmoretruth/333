// Fork note (n333): upstream picks among CPU backends here, several of them
// unsafe. This fork keeps only the portable compact backend and asks the hook
// first (hook.rs), so a chip's SHA accelerator serves every SHA-256 user (our
// hashes and slh-dsa alike) without a change in those crates.
mod soft;

fn compress(state: &mut [u32; 8], blocks: &[[u8; 64]]) {
    if !crate::hook::get().is_some_and(|h| (h.compress256)(state, blocks)) {
        soft::compress(state, blocks);
    }
}

/// Raw SHA-256 compression function.
///
/// This is a low-level "hazmat" API which provides direct access to the core
/// functionality of SHA-256.
pub fn compress256(state: &mut [u32; 8], blocks: &[[u8; 64]]) {
    compress(state, blocks)
}
