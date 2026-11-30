//! What the engine asks of the machine it runs on.

use n333_engine::Platform;
use std::path::{Path, PathBuf};

/// Randomness from the operating system; the real signature scheme; the
/// snapshot an archive beside the node published, read from its directory.
#[derive(Debug, Default)]
pub struct OsPlatform {
    snapshot: Option<PathBuf>,
}

impl OsPlatform {
    /// The platform of the node whose home is `home`: it serves the snapshot an
    /// archive beside it published there (`serving::snapshot_dir`).
    #[must_use]
    pub fn beside(home: &Path) -> Self {
        Self { snapshot: Some(crate::serving::snapshot_dir(home)) }
    }
}

impl Platform for OsPlatform {
    fn random(&mut self) -> [u8; 32] {
        let mut b = [0u8; 32];
        // The operating system's generator does not fail on the systems the nano
        // edition runs on; if it ever did, signing with these bytes would still be
        // safe (SLH-DSA's randomizer is optional), and the peer picks merely repeat.
        let _ = getrandom::fill(&mut b);
        b
    }

    fn snapshot_part(&mut self, name: &str, offset: u64, most: usize) -> Option<(u64, Vec<u8>)> {
        crate::serving::part(self.snapshot.as_deref()?, name, offset, most)
    }
}
