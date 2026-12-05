//! The node's state as the `status` answer of its local API tells it
//! (spec/stable.md, section 10). The window shows only what is read here, so
//! what it says is what the node says.

/// How the node is in touch with the network.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    /// A node this one dialled (or its inviter) answered this many seconds ago.
    Dialled(u64),
    /// A node of the network dialled this one this many seconds ago.
    Reached(u64),
    /// It was in touch, longer than two epochs ago (seconds since).
    Lost(u64),
    /// It never was in touch since it started.
    Alone,
}

/// One module as the node reports it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModuleState {
    /// Its name (`archive` for `333-mod-archive`).
    pub name: String,
    /// The installed version.
    pub version: String,
    /// `off`, `waiting`, `starting` or `running`.
    pub state: String,
    /// Whether it said it is ready.
    pub ready: bool,
    /// How many times the node started it again.
    pub restarts: u32,
    /// What it reports as wrong.
    pub problems: Vec<String>,
    /// What it says of its progress (Tor's "stuck at 0%: offline").
    pub notices: Vec<String>,
    /// Its other values (the ESP32 module's `board`), key and value.
    pub values: Vec<(String, String)>,
}

impl ModuleState {
    /// The value it reports under `key`.
    #[must_use]
    pub fn value(&self, key: &str) -> Option<&str> {
        self.values.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

/// What one `status` answer says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// The node's clock (unix seconds).
    pub now: u64,
    /// The current epoch.
    pub epoch: u64,
    /// The epoch length in seconds.
    pub net: u64,
    /// Watched identities present last epoch.
    pub active: u64,
    /// The official believer count (spec section 8) by this node's sample, when
    /// the node reports it (`counts` 1); older nodes do not.
    pub believers: Option<u64>,
    /// The nodes whose leaf of the current epoch came: the believers praying now.
    pub praying: Option<u64>,
    /// Identities watched.
    pub watched: u64,
    /// How many it may watch (K).
    pub limit: u64,
    /// Present last epoch in the whole network, by this node's sample.
    pub estimate: u64,
    /// Whether the node watches everyone it heard of, so `estimate` is a count.
    pub exact: bool,
    /// Neighbours chosen this epoch.
    pub neighbours: u64,
    /// Seconds since a dialled node answered.
    pub contact_age: Option<u64>,
    /// Seconds since a node dialled this one.
    pub reached_age: Option<u64>,
    /// The address its record states.
    pub address: Option<String>,
    /// `on`, `only` or `off`.
    pub encrypt: String,
    /// Connections sealed since it started (taken and opened).
    pub sealed: u64,
    /// Connections in plain since it started.
    pub plain: u64,
    /// Whether it still uses an invitation.
    pub joining: bool,
    /// Bytes served this epoch.
    pub served: u64,
    /// The modules, in name order.
    pub modules: Vec<ModuleState>,
}

/// The value of `key=` among the words of a line.
fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split(' ').find_map(|w| w.strip_prefix(key).and_then(|r| r.strip_prefix('=')))
}

impl Status {
    /// Reads an answer (without its `api 1` line). Unknown lines are skipped, so a
    /// newer node still shows what this window knows.
    #[must_use]
    #[allow(clippy::too_many_lines, reason = "one match arm per status key; splitting it would only scatter the keys")]
    pub fn parse(text: &str) -> Self {
        let mut s = Self { net: 19_980, ..Self::default() };
        let mut sealed_plain = [0u64; 4];
        for line in text.lines() {
            let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
            let number = || rest.trim().parse::<u64>().ok();
            match key {
                "now" => s.now = number().unwrap_or(0),
                "epoch" => s.epoch = number().unwrap_or(0),
                "net" => s.net = number().unwrap_or(19_980).max(1),
                "active" => s.active = number().unwrap_or(0),
                "believers" => s.believers = number(),
                "praying" => s.praying = number(),
                "watched" => s.watched = number().unwrap_or(0),
                "limit" => s.limit = number().unwrap_or(0),
                "estimate" => s.estimate = number().unwrap_or(0),
                "exact" => s.exact = rest.trim() == "1",
                "neighbours" => s.neighbours = number().unwrap_or(0),
                "contact-age" => s.contact_age = number(),
                "reached-age" => s.reached_age = number(),
                "address" => s.address = Some(rest.trim().to_string()).filter(|a| a != "-"),
                "encrypt" => s.encrypt = rest.trim().to_string(),
                "sealed-in" | "sealed-out" | "plain-in" | "plain-out" => {
                    let at = ["sealed-in", "sealed-out", "plain-in", "plain-out"].iter().position(|k| *k == key).unwrap_or(0);
                    if let Some(slot) = sealed_plain.get_mut(at) {
                        *slot = number().unwrap_or(0);
                    }
                }
                "joining" => s.joining = rest.trim() == "1",
                "served" => s.served = field(rest, "bytes").and_then(|b| b.parse().ok()).unwrap_or(0),
                "module" => s.modules.push(module(rest)),
                "module-problem" | "module-notice" => {
                    if let Some((name, what)) = rest.split_once(' ')
                        && let Some(m) = s.modules.iter_mut().find(|m| m.name == name)
                    {
                        let list = if key == "module-problem" { &mut m.problems } else { &mut m.notices };
                        list.push(what.to_string());
                    }
                }
                "module-value" => {
                    let mut parts = rest.splitn(3, ' ');
                    if let (Some(name), Some(k), Some(v)) = (parts.next(), parts.next(), parts.next())
                        && let Some(m) = s.modules.iter_mut().find(|m| m.name == name)
                    {
                        m.values.push((k.to_string(), v.to_string()));
                    }
                }
                _ => {}
            }
        }
        let [si, so, pi, po] = sealed_plain;
        (s.sealed, s.plain) = (si + so, pi + po);
        s
    }

    /// How the node is in touch, by the rule `333-nano status` uses: in touch while
    /// a node answered or dialled within two epochs.
    #[must_use]
    pub fn touch(&self) -> Touch {
        let fresh = |age: Option<u64>| age.filter(|a| *a < 2 * self.net);
        match (fresh(self.contact_age), fresh(self.reached_age)) {
            (Some(a), _) => Touch::Dialled(a),
            (_, Some(r)) => Touch::Reached(r),
            _ => match self.contact_age.into_iter().chain(self.reached_age).min() {
                Some(since) => Touch::Lost(since),
                None => Touch::Alone,
            },
        }
    }

    /// How far the current epoch has run, 0 to 1, when epochs follow the clock.
    #[must_use]
    pub fn epoch_progress(&self) -> Option<f32> {
        let start = self.epoch.checked_mul(self.net)?;
        let into = self.now.checked_sub(start).filter(|i| *i < self.net)?;
        #[allow(clippy::cast_precision_loss, reason = "a fraction for a bar")]
        Some(into as f32 / self.net as f32)
    }

    /// The state of module `name`, if the node runs it.
    #[must_use]
    pub fn module(&self, name: &str) -> Option<&ModuleState> {
        self.modules.iter().find(|m| m.name == name)
    }
}

fn module(rest: &str) -> ModuleState {
    ModuleState {
        name: rest.split(' ').next().unwrap_or_default().to_string(),
        version: field(rest, "version").unwrap_or_default().to_string(),
        state: field(rest, "state").unwrap_or_default().to_string(),
        ready: field(rest, "ready") == Some("1"),
        restarts: field(rest, "restarts").and_then(|r| r.parse().ok()).unwrap_or(0),
        problems: Vec::new(),
        notices: Vec::new(),
        values: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANSWER: &str = "now 1000\nepoch 50\nnet 20\nactive 3\nwatched 4\nlimit 3000\nestimate 3\nexact 1\nneighbours 2\n\
        contact-age 4\nreached-age -\naddress 10.33.0.10:3333\nencrypt on\nsealed-in 2\nsealed-out 3\nplain-in 0\nplain-out 1\n\
        module archive version=0.1.0 state=off ready=0 restarts=0\nmodule meet version=0.1.0 state=running ready=1 restarts=2\n\
        module-problem meet cannot listen\nmodule-notice meet listening\nmodule-value meet listening 10.0.0.1:3330\nsomething-new 1\n";

    #[test]
    fn an_answer_reads_into_its_parts() {
        let s = Status::parse(ANSWER);
        assert_eq!((s.epoch, s.net, s.active, s.limit, s.neighbours), (50, 20, 3, 3000, 2));
        assert_eq!((s.sealed, s.plain), (5, 1));
        assert_eq!(s.address.as_deref(), Some("10.33.0.10:3333"));
        assert_eq!(s.touch(), Touch::Dialled(4));
        assert_eq!(s.epoch_progress(), Some(0.0));
        let meet = s.module("meet").map(|m| (m.state.as_str(), m.ready, m.restarts, m.problems.len(), m.notices.len()));
        assert_eq!(meet, Some(("running", true, 2, 1, 1)));
        assert_eq!(s.module("meet").and_then(|m| m.value("listening")), Some("10.0.0.1:3330"));
        assert_eq!(s.module("archive").map(|m| m.state.as_str()), Some("off"));
    }

    #[test]
    fn touch_follows_the_two_epoch_rule() {
        let at = |c: Option<u64>, r: Option<u64>| Status { net: 20, contact_age: c, reached_age: r, ..Status::default() }.touch();
        assert_eq!(at(None, Some(10)), Touch::Reached(10));
        assert_eq!(at(Some(41), Some(50)), Touch::Lost(41));
        assert_eq!(at(None, None), Touch::Alone);
        assert_eq!(at(Some(39), None), Touch::Dialled(39));
    }
}
