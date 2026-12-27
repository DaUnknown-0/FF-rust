//! What the three shields share: the list of protected players and the moment of a round at which it is made.
use ff_base::prelude::*;

/// A set of player ids.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ids([u32; 8]);
impl Ids {
    pub const NONE: Ids = Ids([0; 8]);
    pub fn has(self, id: u8) -> bool { self.0[id as usize / 32] >> (id % 32) & 1 != 0 }
    pub fn add(&mut self, id: u8) { self.0[id as usize / 32] |= 1 << (id % 32) }
    pub fn remove(&mut self, id: u8) { self.0[id as usize / 32] &= !(1 << (id % 32)) }
    pub fn or(self, o: Ids) -> Ids { Ids(std::array::from_fn(|i| self.0[i] | o.0[i])) }
    pub fn is_empty(self) -> bool { self == Ids::NONE }
    pub fn len(self) -> usize { self.0.iter().map(|w| w.count_ones() as usize).sum() }
    pub fn iter(self) -> impl Iterator<Item = u8> { (0..=255).filter(move |&i| self.has(i)) }
    /// As it travels: the number, then the ids.
    pub fn read(r: MessageReader) -> Ids { let n = r.ReadByte(); (0..n).map(|_| r.ReadByte()).collect() }
}
impl FromIterator<u8> for Ids { fn from_iter<T: IntoIterator<Item = u8>>(ids: T) -> Ids { let mut l = Ids::NONE; for i in ids { l.add(i); } l } }

/// A list of protected players. The host fills it and sends it, everybody with the mod keeps a copy.
pub struct Shield { module: u8, clear: u8, ids: MainCell<Cell<Ids>> }
impl Shield {
    /// `clear` is the number of the message that empties the list; 0 is the one that fills it.
    pub const fn new(module: u8, clear: u8) -> Shield { Shield { module, clear, ids: MainCell::new(Cell::new(Ids::NONE)) } }
    pub fn ids(&self) -> Ids { self.ids.get() }
    pub fn set(&self, ids: Ids) { self.ids.set(ids) }
    pub fn has(&self, id: u8) -> bool { self.ids.get().has(id) }
    pub fn active(&self) -> bool { !self.ids.get().is_empty() }
    pub fn send(&self, ids: Ids) { rpc::send(self.module, |w| { w.Write_Byte(0); w.Write_Byte(ids.len() as u8); for id in ids.iter() { w.Write_Byte(id); } }) }
    pub fn send_clear(&self) { rpc::send(self.module, |w| w.Write_Byte(self.clear)) }
}

/// The one moment of a round at which the host decides: when the intro is over, so that TOR has reset everything before and
/// the players stand on the map. Ten seconds after the start of the round should the end of the intro be missed.
pub struct Start(MainCell<StartState>);
struct StartState { seen: Cell<f32>, intro_over: Cell<bool>, done: Cell<bool> }
impl Start {
    pub const fn new() -> Start { Start(MainCell::new(StartState { seen: Cell::new(0.0), intro_over: Cell::new(false), done: Cell::new(false) })) }
    pub fn reset(&self) { self.0.seen.set(0.0); self.0.intro_over.set(false); self.0.done.set(false); }
    pub fn intro_is_over(&self) { self.0.intro_over.set(true) }
    pub fn is_intro_over(&self) -> bool { self.0.intro_over.get() }
    pub fn done(&self) -> bool { self.0.done.get() }
    pub fn set_done(&self, on: bool) { self.0.done.set(on) }
    /// Seconds since the round was first seen; call it on every tick of a round.
    pub fn age(&self) -> f32 { let t = engine::real_time(); if self.0.seen.get() == 0.0 { self.0.seen.set(t); } t - self.0.seen.get() }
    /// True once in a round for the host, never when `wanted` says no.
    pub fn due(&self, wanted: impl FnOnce() -> bool) -> bool {
        let age = self.age();
        if self.done() || !now::am_host() { return false; }
        if !wanted() { self.set_done(true); return false; }
        if !self.is_intro_over() && age < 10.0 { return false; }
        self.set_done(true);
        true
    }
}

/// "Shield During The First Meeting": ends before the meeting, blocks votes, blocks guesses, blocks both.
pub fn state(list: &Shield, during_meeting: &Opt) -> ports::ShieldState { let m = during_meeting.sel(); ports::ShieldState { active: list.active(), blocks_votes: m == 1 || m == 3, blocks_guesses: m == 2 || m == 3 } }
pub const DURING_MEETING: [&str; 4] = ["Ends Before The Meeting", "Blocks Votes", "Blocks Guesses", "Blocks Both"];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ids() {
        let mut a: Ids = [0, 31, 32, 255, 31].into_iter().collect();
        assert_eq!((a.len(), a.iter().collect::<Vec<_>>()), (4, vec![0, 31, 32, 255]));
        a.remove(31);
        assert!(a.has(255) && !a.has(31) && !a.is_empty() && a.or([31].into_iter().collect()).has(31));
        for i in [0, 32, 255] { a.remove(i); }
        assert!(a.is_empty());
    }
}
