//! The lights of the picture: one for each believer the node knows of, this node
//! in the middle. A light whose prayer of the round came stands in its place of
//! the figure 333; the others wait around it, dark. A place is a spring, so a
//! light that is pulled swings back and its neighbours give way. Nothing here is
//! made up: a light is there only while the node names its believer.
//!
//! Lengths are in heights of the figure, from its middle.

use super::seats::Seats;
use crate::status::Name;
use crate::ui::look::Motion;
use egui::{Vec2, vec2};
use std::collections::HashMap;
use std::sync::Arc;

/// Up to this many others have their words beside them.
pub(super) const WORDED: usize = 8;
/// Seconds until a light that was let go or called holds to its place in full.
const GRIP: f32 = 1.25;
/// How far a light that is pulled takes its neighbours along.
const TUG: f32 = 0.2;
/// Seconds the lights that wait wander on after the last thing that happened.
const WANDER: f32 = 45.0;

/// The light of one believer.
#[derive(Clone, Debug, Default)]
pub(super) struct Light {
    /// Its name.
    pub(super) id: String,
    /// What it is called beside it, while the lights are few.
    pub(super) word: String,
    /// Its place in [`Graph::order`].
    slot: usize,
    /// Where it waits around the figure: from the lower left (0) over the top to the lower right (1).
    part: f32,
    pub(super) at: Vec2,
    pub(super) speed: Vec2,
    /// Whether its prayer of this round came.
    pub(super) prayed: bool,
    /// Whether it took this node's prayer of this round.
    pub(super) took: bool,
    /// Seconds until what the node said of it shows, so that many do not move as one.
    wait: f32,
    /// Whether it is on the way to its place in the figure, or away from it.
    seated: bool,
    grip: f32,
    /// How far it has come on.
    pub(super) light: f32,
    /// How hot it still is from lighting up.
    pub(super) flash: f32,
    /// Seconds since this node's prayer set out to it (less than 0: not yet); none when it took none.
    sent: Option<f32>,
    /// Whether the node names it no more: it goes out where it is.
    gone: bool,
    /// How many of the last 333 rounds it prayed in.
    present: u64,
    /// How high its pillar stands, for the highest there is, and how fast it rises.
    pub(super) high: f32,
    rise: f32,
    /// How far the way of this node's prayer to it shows.
    pub(super) trail: f32,
}

/// How high the pillar of one that prayed in `present` of the last 333 rounds
/// stands, for the highest there is; the first one is seen already.
pub(in crate::screen) fn height(present: u64) -> f32 {
    0.16 + 0.84 * f32::from(u16::try_from(present.min(333)).unwrap_or(333)) / 333.0
}

impl Light {
    /// What the node said of it takes effect, and it comes on or goes out, `dt`
    /// seconds further; whether that goes on.
    fn turns(&mut self, dt: f32, m: &Motion) -> bool {
        let mut flies = false;
        self.wait -= dt;
        if self.wait <= 0.0 && self.seated != self.prayed {
            (self.seated, self.grip) = (self.prayed, 0.0);
            if self.prayed {
                self.flash = 1.0;
            } else if !m.stands {
                // Let go: it drifts out from the middle before it finds its way.
                self.speed += self.at.normalized() * 0.25 + vec2(chance(self.slot, 21) - 0.5, chance(self.slot, 22) - 0.7) * 0.7;
            }
        }
        if let Some(s) = &mut self.sent {
            *s += dt;
            flies = *s < m.flight + m.arrival;
        }
        self.grip = (self.grip + dt / GRIP).min(1.0);
        self.flash = (self.flash - dt / 1.9).max(0.0);
        let on = f32::from(u8::from(self.seated));
        self.light += (on - self.light) * (dt * if self.seated { 7.0 } else { 3.2 }).min(1.0);
        flies || self.wait > 0.0 || self.flash > 0.0 || (on - self.light).abs() > 0.01
    }

    /// How far this node's prayer is on its way to it, once it set out.
    pub(super) fn flown(&self, m: &Motion) -> Option<f32> {
        self.sent.filter(|s| *s > 0.0).map(|s| (s / m.flight).min(1.0))
    }

    /// How far the glow of the arrival is, while there is one.
    pub(super) fn arrival(&self, m: &Motion) -> Option<f32> {
        self.sent.map(|s| (s - m.flight) / m.arrival).filter(|a| (0.0..1.0).contains(a))
    }

    /// Where its pillar ends up now.
    fn goal(&self) -> f32 {
        if self.seated && !self.gone { height(self.present) } else { 0.0 }
    }

    /// Its pillar rises, a little over its height and back, or sinks into the
    /// ground, `dt` seconds further; whether that goes on.
    fn lifts(&mut self, dt: f32, m: &Motion) -> bool {
        let far = self.goal() - self.high;
        let (pull, still) = if far > 0.0 { (m.spring, m.still) } else { (15.0, 7.6) };
        self.rise += (far * pull - self.rise * still) * dt;
        self.high = (self.high + self.rise * dt).max(0.0);
        let shows = f32::from(u8::from(self.sent.is_some_and(|s| s > 0.0)));
        self.trail += (shows - self.trail) * (dt * 5.0).min(1.0);
        far.abs() > 0.002 || self.rise.abs() > 0.01 || (shows - self.trail).abs() > 0.01
    }

    /// Whether the node names it no more.
    pub(super) const fn is_gone(&self) -> bool {
        self.gone
    }

    /// A number of its own that stays the same.
    pub(super) const fn turn(&self) -> usize {
        self.slot
    }

    /// The seat of `own` nearest along the strokes to its own seat in the figure of `graph`.
    pub(super) fn seat_in(&self, own: &Seats, graph: &Graph) -> usize {
        let seat = graph.order.get(self.slot).copied().unwrap_or(0);
        (seat * own.at.len() / graph.seats.at.len().max(1)).min(own.at.len().saturating_sub(1))
    }

    /// Whether the prayer reached it.
    #[cfg(test)]
    fn reached(&self, m: &Motion) -> bool {
        self.sent.is_some_and(|s| s >= m.flight)
    }
}

/// What the picture shows of the node.
pub(super) struct Shown<'a> {
    pub(super) names: &'a Arc<Vec<Name>>,
    /// The round.
    pub(super) epoch: u64,
    /// Whether the node is among the others: only then are lights on.
    pub(super) connected: bool,
    /// Whether this node runs and may send.
    pub(super) on: bool,
    /// Whether everything is where it ends up at once.
    pub(super) still: bool,
}

/// The lights and how they move.
#[derive(Default)]
pub(super) struct Graph {
    /// This node.
    pub(super) me: Light,
    pub(super) others: Vec<Light>,
    /// How they move, as the look says.
    pub(super) motion: Motion,
    /// The figure they stand in.
    pub(super) seats: Arc<Seats>,
    /// The seats in the order they are given out: the first ones far from each other.
    order: Vec<usize>,
    /// What was taken in last.
    names: Option<(Arc<Vec<Name>>, u64, bool)>,
    /// The light held by the pointer (none: this node's), where, and where its place is.
    held: Option<(Option<String>, Vec2)>,
    /// How far the wandering has gone, and how long it still goes on.
    wandered: f32,
    wander: f32,
    /// Half the picture, in heights of the figure.
    room: Vec2,
    /// Whether there are so few others that each has its words.
    few: bool,
    /// Time not yet stepped.
    left: f32,
    /// Whether anything was taken in yet.
    begun: bool,
}

/// A number from 0 to 1 that is always the same for `n`.
pub(super) fn chance(n: usize, of: u32) -> f32 {
    let mut x = u32::try_from(n % 0xffff_ffff).unwrap_or(0).wrapping_mul(0x9e37_79b9) ^ of.wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 15)).wrapping_mul(0x2c1b_3c6d);
    x = (x ^ (x >> 12)).wrapping_mul(0x297a_2d39);
    x ^= x >> 15;
    f32::from(u16::try_from(x >> 16).unwrap_or(0)) / 65_535.0
}

/// The order seats are given out in: this node's first, then for a few dozen each
/// as far as it can be from the ones before, then the rest as they fall.
fn order_of(seats: &Seats) -> Vec<usize> {
    let mut out = vec![seats.mine];
    let mut free: Vec<usize> = (0..seats.at.len()).filter(|i| *i != seats.mine).collect();
    let place = |i: usize| seats.at.get(i).copied().unwrap_or_default();
    let mut far: Vec<f32> = free.iter().map(|i| (place(*i) - place(seats.mine)).length_sq()).collect();
    while out.len() < 40 {
        let Some((k, _)) = far.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)) else { break };
        let i = free.remove(k);
        far.remove(k);
        out.push(i);
        for (f, j) in far.iter_mut().zip(&free) {
            *f = f.min((place(*j) - place(i)).length_sq());
        }
    }
    free.sort_by(|a, b| chance(*a, 7).total_cmp(&chance(*b, 7)));
    out.extend(free);
    out
}

impl Graph {
    /// Puts the lights into another figure; each keeps its turn.
    pub(super) fn sit(&mut self, seats: Arc<Seats>) {
        self.order = order_of(&seats);
        self.seats = seats;
        if !self.begun {
            self.me.at = self.seat(0);
        }
        self.names = None;
    }

    fn seat(&self, slot: usize) -> Vec2 {
        self.order.get(slot).and_then(|i| self.seats.at.get(*i)).copied().unwrap_or_default()
    }

    /// The place among those who have not prayed yet: around the figure, never
    /// under it, where the words are.
    fn around(&self, c: &Light) -> Vec2 {
        let slot = c.slot;
        if self.motion.stands {
            return self.seat(slot);
        }
        let few = self.few;
        let sway = (self.wandered * (0.16 + 0.12 * chance(slot, 3)) + 6.3 * chance(slot, 4)).sin();
        // From the lower left over the top to the lower right.
        let turn = (152.0 + 236.0 * c.part).to_radians() + sway * if few { 0.05 } else { 0.16 };
        let least = vec2(self.seats.ratio / 2.0 + 0.13, 0.64);
        let most = (self.room - vec2(0.05, 0.05)).max(least);
        let out = if few { 0.35 } else { chance(slot, 5) };
        let reach = least + (most - least) * out;
        if self.room.x < least.x + 0.3 {
            // No room beside the figure: all wait over it.
            let high = if few { f32::from(u8::from(slot.is_multiple_of(2))) * 0.6 } else { out };
            return vec2((c.part * 2.0 - 1.0) * self.seats.ratio * 0.46 + sway * 0.04, -(least.y + (most.y - least.y) * high));
        }
        // Beside the figure as well as over it: a circle squared a little.
        let (s, c) = turn.sin_cos();
        let round = |v: f32| v.signum() * v.abs().powf(0.72);
        vec2(round(c) * reach.x, round(s) * reach.y) + vec2(0.0, 0.03 * (self.wandered * 0.3 + 6.3 * chance(slot, 6)).sin())
    }

    /// Gives each light its part of the way around the figure, in the order their
    /// places in it lie, so that on the way out and back none crosses the others.
    fn spread(&mut self) {
        let turn = |c: &Light| {
            let at = self.seat(c.slot);
            at.x.atan2(-at.y)
        };
        let mut order: Vec<(f32, usize)> = self.others.iter().map(turn).zip(0..).collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        #[allow(clippy::cast_precision_loss, reason = "a rank among the lights")]
        for (rank, (_, i)) in order.iter().enumerate() {
            if let Some(c) = self.others.get_mut(*i) {
                c.part = (rank as f32 + 0.5) / order.len() as f32;
            }
        }
        let new: Vec<Option<Vec2>> = self.others.iter().map(|c| (!c.at.x.is_finite()).then(|| self.around(c))).collect();
        for (c, at) in self.others.iter_mut().zip(new) {
            c.at = at.unwrap_or(c.at);
        }
    }

    /// A light for each believer named, in the place it had or a free one; who is
    /// named no more goes out where it stands.
    fn place(&mut self, shown: &Shown<'_>) {
        let mut old: HashMap<String, Light> = self.others.drain(..).map(|c| (c.id.clone(), c)).collect();
        let mut taken = vec![false; self.order.len().max(1)];
        let mut take = |slot: usize| taken.get_mut(slot).is_some_and(|t| !std::mem::replace(t, true));
        take(0);
        // Out of touch it knows of nobody's prayer, so nobody is drawn.
        // This node is the first of its own names; its other nodes are believers as any are.
        let me = shown.names.iter().position(|n| n.own);
        let believers =
            shown.names.iter().enumerate().filter(|(i, n)| shown.connected && Some(*i) != me && (n.own || n.believer || n.praying || n.took)).map(|(_, n)| n);
        self.few = believers.clone().count() <= WORDED;
        let mut new = Vec::new();
        for n in believers {
            // One that moved to a new name is the light it was.
            match old.remove(&n.id).or_else(|| n.was.iter().find_map(|w| old.remove(w))) {
                Some(mut c) if take(c.slot) => {
                    (c.gone, c.id) = (false, n.id.clone());
                    self.others.push(c);
                }
                // A figure with fewer seats has no such turn any more.
                Some(c) => new.push(Light { id: n.id.clone(), ..c }),
                None => new.push(Light { id: n.id.clone(), slot: usize::MAX, ..Light::default() }),
            }
        }
        new.sort_by(|a, b| a.id.cmp(&b.id));
        let mut next = 1;
        for mut c in new {
            while next < self.order.len() && !take(next) {
                next += 1;
            }
            let fresh = c.slot == usize::MAX;
            c.slot = next;
            if fresh {
                c.at = Vec2::INFINITY;
                c.grip = 1.0;
            }
            self.others.push(c);
        }
        // Who is named no more goes out where it stands.
        self.others.extend(old.into_values().filter(|c| c.light > 0.02 || !c.gone).map(|c| Light { gone: true, prayed: false, wait: 0.0, sent: None, ..c }));
    }

    /// Whose prayer came and who took this node's, as the node says.
    fn tell(&mut self, shown: &Shown<'_>) {
        let told: HashMap<&str, &Name> = shown.names.iter().map(|n| (n.id.as_str(), n)).collect();
        let mut leaves = 0.12;
        let m = self.motion;
        let middle = self.seat(0);
        let count = self.others.iter().filter(|c| !c.gone).count();
        for (i, c) in self.others.iter_mut().enumerate() {
            let Some(n) = told.get(c.id.as_str()) else { continue };
            let prayed = shown.connected && n.praying;
            if prayed != c.prayed {
                c.prayed = prayed;
                // A few come one after another, a crowd in a wave.
                let spread = if count <= WORDED { 0.5 } else { 1.0 };
                let wait = match (m.stands, prayed) {
                    (false, _) => chance(i, 11) * spread,
                    (true, true) => chance(i, 11) * spread * 1.6,
                    // The round ends from this node outward.
                    (true, false) => (c.at - middle).length() * 0.55,
                };
                c.wait = if self.begun && !shown.still { wait } else { 0.0 };
            }
            c.present = n.present;
            let took = shown.connected && n.took;
            if took && !c.took {
                c.sent = Some(if self.begun && !shown.still { -leaves } else { m.flight + m.arrival });
                leaves = (leaves + m.after).min(2.5);
            } else if !took {
                c.sent = None;
            }
            c.took = took;
        }
    }

    /// Takes in what the node says now.
    pub(super) fn take(&mut self, shown: &Shown<'_>) {
        self.me.light = if shown.still { f32::from(u8::from(shown.on)) } else { self.me.light };
        self.me.prayed = shown.on;
        let same = self.names.as_ref().is_some_and(|(n, e, c)| Arc::ptr_eq(n, shown.names) && (*e, *c) == (shown.epoch, shown.connected));
        if same {
            return;
        }
        let new_round = self.names.as_ref().is_some_and(|(_, e, _)| *e != shown.epoch);
        self.names = Some((shown.names.clone(), shown.epoch, shown.connected));
        self.me.id = shown.names.iter().find(|n| n.own).map(|n| n.id.clone()).unwrap_or_default();
        // Its own pillar stands once its prayer went out.
        let prays = shown.connected && shown.names.iter().any(|n| n.took || n.own && n.praying);
        self.me.present = shown.names.iter().find(|n| n.own).map_or(0, |n| n.present);
        if prays && !self.me.seated {
            self.me.flash = 1.0;
        }
        self.me.seated = prays;
        self.place(shown);
        self.spread();
        self.tell(shown);
        if new_round || !self.begun || self.others.iter().any(|c| c.wait > 0.0) {
            self.wander = WANDER;
        }
        if !self.begun || shown.still {
            self.settle();
        }
        self.begun = true;
    }

    /// The node does not answer: this node's light goes on or out, the others go out.
    pub(super) fn quiet(&mut self, names: &Arc<Vec<Name>>, on: bool, still: bool) {
        (self.me.prayed, self.me.seated) = (on, false);
        if still {
            self.me.light = f32::from(u8::from(on));
            self.me.high = 0.0;
            self.others.clear();
        }
        if self.me.id.is_empty() {
            self.me.id = names.iter().find(|n| n.own).map(|n| n.id.clone()).unwrap_or_default();
        }
        for c in &mut self.others {
            (c.gone, c.prayed, c.wait, c.sent) = (true, false, 0.0, None);
        }
        self.names = None;
    }

    /// The picture is this large: who waits around the figure has this room.
    pub(super) fn fit(&mut self, room: Vec2) {
        if (room - self.room).length() < 1e-3 {
            return;
        }
        self.room = room;
        let places: Vec<Vec2> = self.others.iter().map(|c| self.around(c)).collect();
        for (c, place) in self.others.iter_mut().zip(places).filter(|(c, _)| !c.seated && !c.gone) {
            (c.at, c.speed) = (place, Vec2::ZERO);
        }
    }

    /// Puts every light where it ends up.
    fn settle(&mut self) {
        let held = self.held.is_some();
        self.others.retain(|c| !c.gone);
        let places: Vec<Vec2> = self.others.iter().map(|c| if c.prayed { self.seat(c.slot) } else { self.around(c) }).collect();
        for (c, place) in self.others.iter_mut().zip(places) {
            (c.seated, c.wait, c.light, c.flash, c.grip) = (c.prayed, 0.0, f32::from(u8::from(c.prayed)), 0.0, 1.0);
            (c.high, c.rise, c.trail) = (c.goal(), 0.0, f32::from(u8::from(c.sent.is_some())));
            if !held {
                (c.at, c.speed) = (place, Vec2::ZERO);
            }
        }
        (self.me.high, self.me.rise, self.me.flash) = (self.me.goal(), 0.0, 0.0);
        if !held {
            (self.me.at, self.me.speed) = (self.seat(0), Vec2::ZERO);
        }
    }

    /// Sends this node's prayer again: the same ones, shown once more.
    pub(super) fn again(&mut self) {
        let (m, mut leaves) = (self.motion, 0.05);
        for c in self.others.iter_mut().filter(|c| c.took) {
            c.sent = Some(-leaves);
            leaves = (leaves + m.after).min(2.5);
        }
    }

    /// The light at `at`, `slack` around its middle: `Some(None)` for this node's.
    pub(super) fn hit(&self, at: Vec2, slack: f32) -> Option<Option<String>> {
        let near = |c: &Light, more: f32| (c.at - at).length() / more;
        let mine = near(&self.me, 1.5);
        let other = self.others.iter().filter(|c| !c.gone).map(|c| (near(c, 1.0), c)).min_by(|a, b| a.0.total_cmp(&b.0));
        match other {
            Some((d, c)) if d < mine && d <= slack => Some(Some(c.id.clone())),
            _ if mine <= slack => Some(None),
            _ => None,
        }
    }

    /// The light of `id` (none: this node's).
    pub(super) fn light(&self, id: Option<&str>) -> Option<&Light> {
        id.map_or(Some(&self.me), |id| self.others.iter().find(|c| c.id == id))
    }

    /// Holds a light to a place, or lets go of the one held.
    pub(super) fn hold(&mut self, held: Option<(Option<String>, Vec2)>) {
        self.held = held;
    }

    /// Whether a light is held.
    pub(super) const fn held(&self) -> bool {
        self.held.is_some()
    }

    /// Moves everything on by `gone` seconds; whether anything still moves.
    pub(super) fn step(&mut self, gone: f32, still: bool) -> bool {
        const STEP: f32 = 1.0 / 120.0;
        if still && self.held.is_none() {
            return false;
        }
        self.left += gone.clamp(0.0, 0.06);
        // A frame shorter than a step cannot tell yet: the next one is drawn to
        // see, or a quick screen would stop the movement halfway.
        let mut moving = self.left < STEP;
        while self.left >= STEP {
            self.left -= STEP;
            moving = self.pull(STEP);
        }
        self.others.retain(|c| !c.gone || c.light > 0.02 || c.high > 0.01);
        moving || self.held.is_some()
    }

    /// Whether some still wander around the figure.
    pub(super) fn wanders(&self) -> bool {
        !self.motion.stands && self.wander > 0.0 && self.others.iter().any(|c| !c.seated)
    }

    /// How far the held light is from its place, and where that is.
    fn pulled(&self) -> (Vec2, Vec2) {
        match &self.held {
            Some((None, to)) => (*to - self.seat(0), self.seat(0)),
            Some((Some(id), to)) => self.light(Some(id)).map_or_else(Default::default, |c| {
                let home = if c.seated { self.seat(c.slot) } else { self.around(c) };
                (*to - home, home)
            }),
            None => Default::default(),
        }
    }

    /// One step of `dt` seconds; whether anything moves but what wanders.
    fn pull(&mut self, dt: f32) -> bool {
        // The wandering slows down before it ends.
        self.wander = (self.wander - dt).max(0.0);
        self.wandered += dt * (self.wander / 6.0).min(1.0);
        let on = f32::from(u8::from(self.me.prayed));
        self.me.light += (on - self.me.light) * (dt * 5.0).min(1.0);
        let mut moving = (on - self.me.light).abs() > 0.01;
        let m = self.motion;
        if m.stands {
            self.me.flash = (self.me.flash - dt / 1.9).max(0.0);
            moving |= self.me.lifts(dt, &m) || self.me.flash > 0.0;
            for c in &mut self.others {
                moving |= c.turns(dt, &m) | c.lifts(dt, &m);
            }
            return moving;
        }
        let seat = self.seat(0);
        let (pulled, from) = self.pulled();
        // A long pull takes along no more than a short one.
        let pulled = pulled * (0.55 / (1.0 + pulled.length() * 1.6));
        let feels = |home: Vec2| pulled * (-(home - from).length_sq() / (2.0 * TUG * TUG)).exp();
        let mut others = std::mem::take(&mut self.others);
        for c in &mut others {
            moving |= c.turns(dt, &m);
            let home = if c.gone {
                c.at
            } else if c.seated {
                self.seat(c.slot)
            } else {
                self.around(c)
            };
            let held = matches!(&self.held, Some((Some(id), _)) if *id == c.id);
            if held {
                if let Some((_, to)) = &self.held {
                    (c.at, c.speed) = (*to, Vec2::ZERO);
                }
                continue;
            }
            let pull = m.spring * c.grip * c.grip * if c.seated { 1.0 } else { 0.3 };
            let still = m.still * (0.35 + 0.65 * c.grip);
            c.speed += ((home + feels(home) - c.at) * pull - c.speed * still) * dt;
            c.at += c.speed * dt;
            moving |= c.seated && (c.speed.length_sq() > 2e-6 || (home - c.at).length_sq() > 2e-6);
        }
        self.others = others;
        if let Some((None, to)) = &self.held {
            (self.me.at, self.me.speed) = (*to, Vec2::ZERO);
            return true;
        }
        self.me.speed += ((seat + feels(seat) - self.me.at) * m.spring - self.me.speed * m.still) * dt;
        self.me.at += self.me.speed * dt;
        moving | (self.me.speed.length_sq() > 2e-6 || (seat - self.me.at).length_sq() > 2e-6)
    }

    /// How many pillars are still to be seen: whoever is named no more sinks first.
    pub(super) fn standing(&self) -> usize {
        self.others.iter().filter(|c| !c.gone || c.high > 0.02).count()
    }

    /// How many others the node knows, and how many of them have prayed.
    pub(super) fn counts(&self) -> (usize, usize) {
        let there = self.others.iter().filter(|c| !c.gone);
        (there.clone().count(), there.filter(|c| c.prayed).count())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::look::{Look, file, standard};

    fn names(n: usize, praying: usize) -> Arc<Vec<Name>> {
        Arc::new(
            (0..n)
                .map(|i| Name { id: format!("333{i:05}"), own: i == 0, believer: true, praying: i <= praying, took: i == 1 && praying > 0, ..Name::default() })
                .collect(),
        )
    }

    fn graph() -> Graph {
        graph_of(standard())
    }

    fn graph_of(look: &Look) -> Graph {
        let mut g = Graph { room: vec2(1.9, 0.9), motion: look.motion(), ..Graph::default() };
        g.sit(Arc::new(Seats::new(&look.three, 333)));
        g
    }

    fn run(g: &mut Graph, seconds: f32) -> bool {
        let mut moving = true;
        for _ in 0..(seconds * 60.0) as usize {
            moving = g.step(1.0 / 60.0, false);
        }
        moving
    }

    fn shown(names: &Arc<Vec<Name>>, epoch: u64) -> Shown<'_> {
        Shown { names, epoch, connected: true, on: true, still: false }
    }

    #[test]
    fn a_round_lets_the_lights_go_and_each_prayer_brings_one_back() {
        let mut g = graph();
        g.take(&shown(&names(4, 3), 7));
        assert!(g.others.iter().all(|c| c.light > 0.99), "a window that opens later shows what is");
        let sat: Vec<Vec2> = g.others.iter().map(|c| c.at).collect();
        g.take(&shown(&names(4, 0), 8));
        run(&mut g, 6.0);
        assert!(g.others.iter().all(|c| c.light < 0.01 && (c.at.x.abs() > g.seats.ratio / 2.0 || c.at.y < -0.5)), "all wait around the figure");
        g.take(&shown(&names(4, 1), 8));
        run(&mut g, 7.0);
        assert_eq!(g.counts(), (3, 1));
        assert!(
            g.others.first().is_some_and(|c| c.reached(&g.motion) && c.light > 0.95 && sat.first().is_some_and(|s| (c.at - *s).length() < 0.01)),
            "in the place it had"
        );
        g.take(&shown(&names(4, 3), 8));
        assert!(!run(&mut g, 12.0), "at rest once all prayed");
    }

    #[test]
    fn a_light_that_is_pulled_takes_others_along_and_returns() {
        let mut g = graph();
        g.take(&shown(&names(300, 299), 7));
        let (id, home) = g.others.first().map(|c| (c.id.clone(), c.at)).unwrap_or_default();
        let next = g
            .others
            .iter()
            .skip(1)
            .min_by(|a, b| (a.at - home).length_sq().total_cmp(&(b.at - home).length_sq()))
            .map(|c| (c.id.clone(), c.at))
            .unwrap_or_default();
        g.hold(Some((Some(id), home + vec2(0.3, 0.2))));
        assert!(run(&mut g, 1.0));
        assert!(g.light(Some(&next.0)).is_some_and(|c| (c.at - next.1).length() > 0.02), "its neighbour feels it");
        g.hold(None);
        assert!(!run(&mut g, 6.0), "nothing moves for ever");
        assert!(g.others.first().is_some_and(|c| (c.at - home).length() < 0.005));
    }

    #[test]
    fn a_quick_screen_sees_a_movement_to_its_end() {
        for look in [standard(), &file::of_text("format = 1\n[picture]\nkind = \"pillars\"\n")] {
            let mut g = graph_of(look);
            g.take(&shown(&names(4, 3), 7));
            g.take(&shown(&names(4, 0), 8));
            assert!((0..240).all(|_| g.step(1.0 / 240.0, false)), "asks for the next frame all the while");
            assert!(!run(&mut g, 40.0), "and rests after it");
            assert!(!g.step(0.05, false));
        }
    }

    #[test]
    fn a_crowd_has_a_seat_each_and_keeps_it() {
        let mut g = graph();
        g.take(&shown(&names(300, 299), 7));
        let before: HashMap<String, usize> = g.others.iter().map(|c| (c.id.clone(), c.slot)).collect();
        let mut slots: Vec<usize> = before.values().copied().collect();
        slots.sort_unstable();
        slots.dedup();
        assert_eq!((slots.len(), slots.first()), (299, Some(&1)));
        g.take(&shown(&names(310, 299), 7));
        assert!(g.others.iter().all(|c| before.get(&c.id).is_none_or(|s| *s == c.slot)));
    }

    #[test]
    fn a_pillar_stays_where_it_stands_and_rises_as_high_as_it_prayed() {
        let mut g = graph_of(&file::of_text("format = 1\n[picture]\nkind = \"pillars\"\n"));
        let names = |praying: usize| {
            let mut n = (*names(4, praying)).clone();
            for (n, present) in n.iter_mut().zip([333, 0, 111, 222]) {
                (n.present, n.took, n.praying) = (present, praying > 0 && !n.own, n.praying && praying > 0);
            }
            Arc::new(n)
        };
        g.take(&shown(&names(3), 7));
        let sat: Vec<Vec2> = g.others.iter().map(|c| c.at).collect();
        let highs: Vec<f32> = g.others.iter().map(|c| c.high).collect();
        assert_eq!((g.me.high, highs.clone()), (1.0, vec![height(0), height(111), height(222)]), "a window that opens later shows what is");
        g.take(&shown(&names(0), 8));
        assert!(!run(&mut g, 6.0), "at rest in the ground");
        let left: Vec<f32> = g.others.iter().chain([&g.me]).map(|c| c.high).collect();
        assert!(left.iter().all(|high| *high < 0.01), "{left:?}");
        g.take(&shown(&names(3), 8));
        assert!(!run(&mut g, 9.0), "at rest once all prayed");
        assert!(g.others.iter().zip(sat).zip(highs).all(|((c, at), high)| c.at == at && (c.high - high).abs() < 0.01 && c.trail > 0.98));
    }
}
