//! The runtime's sealing (`n333_run_std::seal`), as the simulated network models it.

use super::Net;
use n333_engine::{ConnId, Seal};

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

    /// Machine `i` dials `addr`.
    pub(super) fn connect(&mut self, i: usize, conn: ConnId, addr: String, seal: Seal) {
        self.machines[i].dialled.push(addr.clone());
        let target = self.machines.iter().position(|m| m.up && m.cfg.listen.as_deref() == Some(addr.as_str()));
        self.machines[i].seals.push((addr, seal));
        match target.map(|t| (t, self.sealed(i, t, seal))) {
            Some((t, Some(shown))) if self.machines[i].up && self.can_link(i, t) => {
                if shown.is_none() {
                    self.machines[i].plain += 1;
                    self.machines[t].plain += 1;
                }
                let c2 = self.node_mut(t).accept();
                self.links.insert((i, conn), (t, c2));
                self.links.insert((t, c2), (i, conn));
                self.node_mut(i).shown(conn, shown);
                self.node_mut(i).connected(conn);
            }
            _ => self.node_mut(i).closed(conn),
        }
    }
}
