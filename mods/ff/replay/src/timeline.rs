//! The playback as numbers: which events are shown, which one is current, what comes next. No game objects.
use crate::record::{Ev, What};
use ff_base::prelude::*;
use std::cell::Cell;

/// Seconds a jump starts before its event
pub const LEAD: f32 = 2.0;
/// The switches of the filter: what each stands for (its colour), its text.
pub const CATEGORIES: [(What, &str); 7] = [
    (What::Death, "uts.replay.cat.kills"), (What::Ability, "uts.replay.cat.abilities"), (What::Vent, "uts.replay.cat.vents"), (What::Sabotage, "uts.replay.cat.sabotage"),
    (What::Look, "uts.replay.cat.looks"), (What::Task, "uts.replay.cat.tasks"), (What::Device, "uts.replay.cat.devices"),
];
fn category(k: What) -> Option<usize> {
    let k = match k { What::Meeting => return None, What::Exile => What::Death, What::Door => What::Sabotage, k => k };
    CATEGORIES.iter().position(|c| c.0 == k)
}
pub fn color(k: What) -> Color {
    match k {
        What::Meeting => Color::rgb(1.0, 0.85, 0.3),
        What::Exile => Color::rgb(1.0, 0.6, 0.2),
        What::Death => Color::rgb(1.0, 0.3, 0.3),
        What::Ability => Color::rgb(0.75, 0.5, 1.0),
        What::Vent => Color::rgb(0.4, 0.9, 0.5),
        What::Sabotage => Color::rgb(1.0, 0.45, 0.1),
        What::Look => Color::rgb(0.4, 0.85, 1.0),
        What::Task => Color::rgb(0.55, 0.6, 0.7),
        What::Device => Color::rgb(0.85, 0.95, 0.35),
        What::Door => Color::rgb(0.7, 0.7, 0.7),
    }
}

/// With a player chosen, `mode` 0 shows all events, 1 his own, 2 also what he saw.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Filter { pub on: [bool; 7], pub mode: u8, /** His id and his bit in `Ev::seen` */ pub of: Option<(u8, u64)> }
impl Filter {
    pub fn passes(&self, e: &Ev) -> bool {
        let Some(c) = category(e.kind) else { return true };
        if !self.on[c] { return false; }
        let Some((id, bit)) = self.of else { return true };
        self.mode == 0 || e.actor == id || e.target == id || (self.mode == 2 && e.seen.is_some_and(|s| s & bit != 0))
    }
}

/// Where the playback stands. `aim`: the event of a jump, until the playback has reached it.
pub struct Play { pub t: Cell<f32>, pub on: Cell<bool>, pub aim: Cell<Option<usize>> }
#[derive(Debug, PartialEq)]
pub enum Stop { Meeting(usize), Kill }
impl Play {
    pub const fn new() -> Play { Play { t: Cell::new(0.0), on: Cell::new(false), aim: Cell::new(None) } }
    pub fn jump(&self, all: &[Ev], e: usize) { self.t.set((all[e].t - LEAD).max(0.0)); self.aim.set(Some(e)); self.on.set(true); }
    /// The event that the list marks, as a place in `shown`: the aim, else the newest one that has happened.
    pub fn current(&self, all: &[Ev], shown: &[usize]) -> Option<usize> {
        let t = self.t.get() + 0.01;
        if let Some(a) = self.aim.get() {
            if let Some(i) = shown.iter().position(|s| *s == a).filter(|_| t <= all[a].t + 0.02) { return Some(i); }
            self.aim.set(None);
        }
        shown.partition_point(|s| all[*s].t <= t).checked_sub(1)
    }
    /// The event before or after the current one. Well past an event, "back" plays that one again first.
    pub fn neighbour(&self, all: &[Ev], shown: &[usize], back: bool) -> Option<usize> {
        let i = self.current(all, shown);
        let to = match i {
            _ if !back => i.map_or(0, |i| i + 1),
            Some(i) if self.aim.get().is_none() && self.t.get() - all[shown[i]].t > LEAD + 1.0 => i,
            _ => i?.checked_sub(1)?,
        };
        shown.get(to).copied()
    }
    /// The first event since `before` that stops the playback: a meeting whose vote is known, or a kill. Goes back to it.
    pub fn stop(&self, all: &[Ev], shown: &[usize], before: f32, at_kills: bool) -> Option<Stop> {
        let e = *shown.iter().filter(|e| all[**e].t > before).take_while(|e| all[**e].t <= self.t.get()).find(|e| (all[**e].kind == What::Meeting && !all[**e].result.is_empty()) || (at_kills && all[**e].kind == What::Death))?;
        self.t.set(all[e].t);
        if all[e].kind == What::Meeting { return Some(Stop::Meeting(e)); }
        self.on.set(false);
        Some(Stop::Kill)
    }
}
/// The first row of a list of `rows` that follows `current`.
pub fn follow(top: usize, rows: usize, all: usize, current: Option<usize>) -> usize {
    match current { Some(c) if c < top || c + 2 >= top + rows => c.saturating_sub(3).min(all.saturating_sub(rows)), _ => top }
}
pub fn clock(s: f32) -> String { let t = s.round_ties_even().max(0.0) as i32; format!("{}:{:02}", t / 60, t % 60) }

#[cfg(test)]
mod tests {
    use super::*;
    fn ev(t: f32, kind: What, actor: u8, target: u8, seen: Option<u64>) -> Ev { Ev { t, kind, actor, target, seen, ..Default::default() } }
    fn round() -> Vec<Ev> {
        let mut l = vec![ev(1.0, What::Vent, 3, 255, Some(0b10)), ev(5.0, What::Death, 3, 4, Some(0b100)), ev(9.0, What::Meeting, 1, 255, None), ev(9.0, What::Exile, 255, 3, None), ev(20.0, What::Door, 255, 255, None), ev(21.0, What::Task, 2, 255, Some(0))];
        l[2].result = "vote".into();
        l
    }
    fn at(t: f32) -> Play { let p = Play::new(); p.t.set(t); p.on.set(true); p }
    const DEFAULT: Filter = Filter { on: [true, true, true, true, true, false, false], mode: 1, of: None };

    #[test]
    fn who_sees_what() {
        let l = round();
        let shown = |f: Filter| l.iter().map(|e| f.passes(e) as u8).collect::<Vec<_>>();
        assert_eq!(shown(DEFAULT), [1, 1, 1, 1, 1, 0]);
        assert_eq!(shown(Filter { of: Some((3, 0b1000)), ..DEFAULT }), [1, 1, 1, 1, 0, 0]);
        // player 2 has bit 1: he saw the vent, not the kill; a meeting concerns everybody
        assert_eq!(shown(Filter { of: Some((2, 0b10)), ..DEFAULT }), [0, 0, 1, 0, 0, 0]);
        assert_eq!(shown(Filter { of: Some((2, 0b10)), mode: 2, on: [true; 7] }), [1, 0, 1, 0, 0, 1]);
        assert_eq!(shown(Filter { of: Some((2, 0b10)), mode: 0, on: [true; 7] }), [1; 6]);
        assert_eq!(shown(Filter { on: [false; 7], mode: 0, of: None }), [0, 0, 1, 0, 0, 0]);
    }
    #[test]
    fn walking_through_the_events() {
        let (l, all) = (round(), [0, 1, 2, 3, 4]);
        assert_eq!([0.0, 1.0, 8.0, 9.0, 30.0].map(|t| at(t).current(&l, &all)), [None, Some(0), Some(1), Some(3), Some(4)]);
        let p = at(0.0);
        assert_eq!((p.neighbour(&l, &all, true), p.neighbour(&l, &all, false)), (None, Some(0)));
        p.jump(&l, 1);
        assert_eq!((p.t.get(), p.current(&l, &all)), (3.0, Some(1)));
        // while a jump is on its way, "back" goes to the event before its aim
        assert_eq!((p.neighbour(&l, &all, true), p.neighbour(&l, &all, false)), (Some(0), Some(2)));
        p.t.set(8.5);
        assert_eq!((p.neighbour(&l, &all, true), p.aim.get()), (Some(1), None));
        assert_eq!((at(7.0).neighbour(&l, &all, true), at(30.0).neighbour(&l, &all, false), at(3.0).neighbour(&l, &[], false)), (Some(0), None, None));
        // an aim that the filter hides is dropped
        p.jump(&l, 1);
        assert_eq!((p.current(&l, &[0, 2]), p.aim.get()), (Some(0), None));
    }
    #[test]
    fn stops() {
        let (l, all) = (round(), [0, 1, 2, 3, 4]);
        let p = at(9.4);
        assert_eq!((p.stop(&l, &all, 8.9, false), p.t.get(), p.on.get()), (Some(Stop::Meeting(2)), 9.0, true));
        assert_eq!((at(9.4).stop(&l, &all, 9.0, false), at(5.5).stop(&l, &all, 4.9, false)), (None, None));
        let p = at(9.4);
        assert_eq!((p.stop(&l, &all, 4.9, true), p.t.get(), p.on.get()), (Some(Stop::Kill), 5.0, false));
    }
    #[test]
    fn list_and_clock() {
        assert_eq!([follow(0, 23, 100, Some(5)), follow(0, 23, 100, Some(21)), follow(40, 23, 100, Some(10)), follow(0, 23, 100, Some(99)), follow(0, 23, 5, Some(4)), follow(7, 23, 90, None)], [0, 18, 7, 77, 0, 7]);
        assert_eq!((clock(0.4), clock(59.6), clock(754.0), clock(-3.0)), ("0:00".into(), "1:00".into(), "12:34".into(), "0:00".into()));
    }
}
