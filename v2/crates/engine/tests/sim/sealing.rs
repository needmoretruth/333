//! The runtime's sealing (`n333_run_std::seal`), as the simulated network models it.

use super::Net;
use n333_engine::Seal;

impl Net {
    /// What answers machine `d`'s dial of machine `r` sealed as `seal` asks: the
    /// static key of a sealed connection, `None` for a plain one; `None` outside
    /// when nothing opens. A man on the path to `r` answers in its place.
    pub(super) fn sealed(&self, d: usize, r: usize, seal: Seal) -> Option<Option<[u8; 32]>> {
        let d = &self.machines[d].cfg;
        let (key, plain) = match self.path.get(&r) {
            Some(k) => (*k, true),
            None => (self.machines[r].cfg.key, self.machines[r].cfg.plain),
        };
        if d.key.is_none() {
            return plain.then_some(None);
        }
        match seal {
            Seal::Key(k) => (key == Some(k)).then_some(key),
            Seal::Plain => (d.plain && plain).then_some(None),
            Seal::Unknown if key.is_some() => Some(key),
            Seal::Unknown => d.plain.then_some(None),
        }
    }
}
