//! Who dies much earlier than the others is protected until the first meeting. The host compares the survived share of the
//! last rounds (death_time_history.rs) with the average of the lobby, or decides in the panel. Module 239.
use crate::death_time_history::{self as history, AUTO, OFF, ON as FORCED};
use crate::shield::{Ids, Shield, Start, DURING_MEETING};
use crate::shield_notice::{self, Kind as Notice};
use crate::{chase_mode, living, round, tick_now};
use ff_base::prelude::*;
use payload::Payload;
use std::collections::BTreeMap;

const MODULE: u8 = 239;
pub const COLOR: Color = Color::rgb(1.0, 90.0 / 255.0, 205.0 / 255.0);
pub static LIST: Shield = Shield::new(MODULE, 1);
pub static START: Start = Start::new();
static ON: Opt = Opt::new();
static MEETING: Opt = Opt::new();
static BELOW: Opt = Opt::new();
static ROUNDS: Opt = Opt::new();
static MOST: Opt = Opt::new();
pub fn create_options() {
    ON.on_off(1383, Kind::General, "Protect Players Who Often Die Early", false, With::HEADER);
    let under = With { parent: Some(ON.opt()), ..With::NONE };
    MEETING.choice(1385, Kind::General, "Shield During The First Meeting", &DURING_MEETING, under);
    BELOW.choice_from(1386, Kind::General, "Shield Below % Of The Lobby Average", &["40%", "50%", "60%", "70%", "80%"], 2, under);
    ROUNDS.number(1387, Kind::General, "Minimum Recorded Rounds", 5.0, 3.0, 20.0, 1.0, under);
    MOST.number(1388, Kind::General, "Maximum Shielded Players", 1.0, 1.0, 3.0, 1.0, under);
    ON.title("uts.earlydeath.option_name");
    MEETING.title("uts.earlydeath.option_meeting");
    MEETING.values(&["uts.earlydeath.option_meeting_values"]);
    BELOW.title("uts.earlydeath.option_threshold");
    ROUNDS.title("uts.earlydeath.option_minrounds");
    MOST.title("uts.earlydeath.option_max");
}
pub fn enabled() -> bool { ON.bool() }
pub fn survives_meeting() -> bool { MEETING.sel() > 0 }
pub fn state() -> ports::ShieldState { crate::shield::state(&LIST, &MEETING) }

// ---------------------------------------------------------------------------------------------- who dies early

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: u8, pub rounds: i32,
    /// Survived share of the rounds, 0 to 1
    pub mean: f32,
    /// What the host has set: AUTO, ON or OFF
    pub choice: i32,
    /// Up to which meeting the shield lasts (more than 1 only when the host forces it)
    pub meetings: u8,
    pub qualified: bool, pub shield: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Stats { pub rows: Vec<Row>, /** of the qualified players, None with too few of them */ pub average: Option<f32>, pub threshold: i32, pub min_rounds: i32 }
impl Stats {
    /// Marks who is qualified and who gets a shield: the forced ones, and the `most` who survive the shortest, if they are
    /// below the limit.
    fn judge(mut rows: Vec<Row>, threshold: i32, min_rounds: i32, most: usize) -> Stats {
        for r in &mut rows { r.qualified = r.rounds >= min_rounds; r.shield = r.choice == FORCED; }
        let known: Vec<f64> = rows.iter().filter(|r| r.qualified).map(|r| r.mean as f64).collect();
        let average = (known.len() >= 3).then(|| (known.iter().sum::<f64>() / known.len() as f64) as f32);
        if let Some(a) = average {
            let limit = a * threshold as f32 / 100.0;
            let mut low: Vec<&mut Row> = rows.iter_mut().filter(|r| r.qualified && r.choice == AUTO && r.mean < limit).collect();
            low.sort_by(|a, b| a.mean.total_cmp(&b.mean));
            for r in low.into_iter().take(most) { r.shield = true; }
        }
        Stats { rows, average, threshold, min_rounds }
    }
    /// As it travels: shares in thousandths, flags 1 qualified, 2 shield, 4 forced, 8 excluded, 16 and 32 the meetings - 1.
    fn encode(&self) -> Vec<u8> {
        let share = |x: f32| (round(x * 1000.0).clamp(0, 1000) as u16).to_le_bytes();
        let mut v = vec![self.rows.len().min(255) as u8];
        for r in self.rows.iter().take(255) {
            v.extend([r.id, r.rounds.min(255) as u8]);
            v.extend(share(r.mean));
            v.push(r.qualified as u8 | (r.shield as u8) << 1 | ((r.choice == FORCED) as u8) << 2 | ((r.choice == OFF) as u8) << 3 | (r.meetings.clamp(1, 3) - 1) << 4);
        }
        v.push(self.average.is_some() as u8);
        v.extend(share(self.average.unwrap_or(0.0)));
        v.extend([self.threshold as u8, self.min_rounds.min(255) as u8]);
        v
    }
    fn decode(p: &mut Payload) -> payload::Res<Stats> {
        fn share(p: &mut Payload) -> payload::Res<f32> { Ok(u16::from_le_bytes([p.byte()?, p.byte()?]) as f32 / 1000.0) }
        let mut rows = Vec::new();
        for _ in 0..p.byte()? {
            let (id, rounds, mean, f) = (p.byte()?, p.byte()? as i32, share(p)?, p.byte()?);
            rows.push(Row { id, rounds, mean, choice: if f & 4 != 0 { FORCED } else if f & 8 != 0 { OFF } else { AUTO }, meetings: (f >> 4 & 3) + 1, qualified: f & 1 != 0, shield: f & 2 != 0 });
        }
        let (any, average) = (p.byte()? != 0, share(p)?);
        Ok(Stats { rows, average: any.then_some(average), threshold: p.byte()? as i32, min_rounds: p.byte()? as i32 })
    }
}
/// The host's view of the lobby right now.
pub fn evaluate() -> Stats {
    let rows = now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected())).filter_map(|p| {
        let key = people::key(p);
        if key.is_empty() { return None; }
        let (rounds, mean, choice, meetings) = history::of(&key);
        Some(Row { id: p.PlayerId(), rounds, mean, choice, meetings: if choice == FORCED { meetings } else { 1 }, qualified: false, shield: false })
    }).collect();
    Stats::judge(rows, 40 + 10 * BELOW.sel().clamp(0, 4), round(ROUNDS.num()), round(MOST.num()).max(0) as usize)
}

// ---------------------------------------------------------------------------------------------- messages

/// Up to which meeting a shield lasts, 1 when not named.
static UNTIL: MainCell<RefCell<BTreeMap<u8, u8>>> = MainCell::new(RefCell::new(BTreeMap::new()));
pub fn meetings_for(id: u8) -> u8 { UNTIL.borrow().get(&id).copied().unwrap_or(1) }
/// The numbers of the lobby, for the panel of the guests, and how often they have arrived.
static STATS: MainCell<RefCell<Option<Stats>>> = MainCell::new(RefCell::new(None));
static ARRIVED: MainCell<Cell<u32>> = MainCell::new(Cell::new(0));
pub fn stats() -> (Option<Stats>, u32) { (STATS.borrow().clone(), ARRIVED.get()) }
fn keep(s: Stats) { *STATS.borrow_mut() = Some(s); ARRIVED.set(ARRIVED.get() + 1); }

on_load! { rpc::register(MODULE, receive); }
fn receive(r: MessageReader, sender: PlayerControl) {
    let host = |what| net::require_host(sender, what);
    match r.ReadByte() {
        0 => { let ids = Ids::read(r); if host("EarlyDeathShield.SetShields") { apply(ids); } }
        1 => if host("EarlyDeathShield.Clear") { apply_clear(); },
        2 => match Payload::peek(r).and_then(|mut p| Stats::decode(&mut p)) {
            Ok(s) => if host("EarlyDeathShield.Stats") { keep(s); },
            Err(e) => error!("[EarlyDeathShield] stats: {e}"),
        },
        3 => if now::am_host() { WANTED.set(true); },
        4 => { let list: Vec<_> = (0..r.ReadByte()).map(|_| (r.ReadByte(), r.ReadByte())).collect(); if host("EarlyDeathShield.Meetings") { apply_meetings(&list); } }
        // the decision of the round is made: whoever becomes host does not make it again
        5 => if host("EarlyDeathShield.RoundAssigned") { START.set_done(true); },
        _ => {}
    }
}
/// `list`: the players and up to which meeting. Older versions read only the first message.
fn send(list: &[(u8, u8)]) {
    let ids: Ids = list.iter().map(|x| x.0).collect();
    LIST.send(ids);
    apply(ids);
    rpc::send(MODULE, |w| { w.Write_Byte(4); w.Write_Byte(list.len() as u8); for (id, m) in list { w.Write_Byte(*id); w.Write_Byte(*m); } });
    apply_meetings(list);
}
fn send_clear() { LIST.send_clear(); apply_clear(); }
fn apply(ids: Ids) {
    LIST.set(ids);
    UNTIL.borrow_mut().clear();
    for id in ids.iter() { ports::count_shield(id); }
    shield_notice::arrived(Notice::EarlyDeath, ids);
    if !ids.is_empty() { info!("[EarlyDeathShield] {} player(s) shielded.", ids.len()); }
}
fn apply_meetings(list: &[(u8, u8)]) {
    UNTIL.borrow_mut().extend(list.iter().map(|(id, m)| (*id, (*m).clamp(1, history::MAX_MEETINGS))));
    let longer: Vec<_> = list.iter().filter(|x| x.1 > 1).map(|(id, m)| format!("{id} until meeting {m}")).collect();
    if !longer.is_empty() { rlog!("[EarlyDeathShield] longer shields: {}.", longer.join(", ")); }
}
fn apply_clear() {
    UNTIL.borrow_mut().clear();
    if LIST.active() { LIST.set(Ids::NONE); info!("[EarlyDeathShield] shield list cleared by the host."); }
}
/// A guest opens the panel: the host sends the numbers, at most every two seconds.
pub fn request_stats() { if now::am_host() { WANTED.set(true); tick_now(); } else { rpc::send(MODULE, |w| w.Write_Byte(3)); } }

// ---------------------------------------------------------------------------------------------- the round

/// Meetings opened in this round.
static MEETINGS: MainCell<Cell<u8>> = MainCell::new(Cell::new(0));
pub fn tick() {
    if !now::in_round() {
        START.reset();
        if now::am_host() && now::lobby_screen().is_some() && rpc::can_send() { preview(); }
        return;
    }
    drop_expired(now::meeting_or_exile());
    if START.due(enabled) { assign(); }
}
pub fn meeting_starts() { MEETINGS.set(MEETINGS.get().saturating_add(1)); START.set_done(true); drop_expired(true); }
pub fn reset() {
    LIST.set(Ids::NONE);
    UNTIL.borrow_mut().clear();
    MEETINGS.set(0);
    START.set_done(false);
    *SHOWN.borrow_mut() = None;
}
pub fn new_lobby() { *STATS.borrow_mut() = None; SENT.borrow_mut().clear(); }

/// A shield ends with its meeting: when that opens, or after it when the shield covers the meeting too.
fn drop_expired(meeting: bool) {
    if !LIST.active() || meeting && survives_meeting() { return; }
    let gone: Ids = LIST.ids().iter().filter(|id| MEETINGS.get() >= meetings_for(*id)).collect();
    if gone.is_empty() { return; }
    let left: Ids = LIST.ids().iter().filter(|id| !gone.has(*id)).collect();
    LIST.set(left);
    UNTIL.borrow_mut().retain(|id, _| !gone.has(*id));
    info!("[EarlyDeathShield] shield ended for {} player(s) after meeting {}, {} left.", gone.len(), MEETINGS.get(), left.len());
    if left.is_empty() && now::am_host() { send_clear(); }
}

fn assign() {
    if chase_mode() { return; }
    let s = evaluate();
    let chosen: Vec<(&Row, PlayerControl)> = s.rows.iter().filter(|r| r.shield).filter_map(|r| Some((r, now::player(r.id).filter(|p| living(*p))?))).collect();
    let names: Vec<_> = chosen.iter().map(|(r, p)| {
        let forced = if r.choice == FORCED { format!(", forced until meeting {}", r.meetings) } else { String::new() };
        format!("{} ({}%, {} rounds{forced})", people::name(*p), round(r.mean * 100.0), r.rounds)
    }).collect();
    rlog!("[EarlyDeathShield] round start: {} qualified player(s), {}, {} to shield{}{}.", s.rows.iter().filter(|r| r.qualified).count(),
        s.average.map_or("no average yet".into(), |a| format!("lobby average {}% survived, limit {}%", round(a * 100.0), s.threshold)),
        names.len(), if names.is_empty() { "" } else { ": " }, names.join(", "));
    send(&chosen.iter().map(|(r, _)| (r.id, r.meetings)).collect::<Vec<_>>());
    rpc::send(MODULE, |w| w.Write_Byte(5));
}

// ---------------------------------------------------------------------------------------------- the lobby

/// What the lobby was told last: the number of players (somebody new knows nothing yet) and the shields.
static SHOWN: MainCell<RefCell<Option<(usize, Vec<(u8, u8)>)>>> = MainCell::new(RefCell::new(None));
static SENT: MainCell<RefCell<Vec<u8>>> = MainCell::new(RefCell::new(Vec::new()));
static SENT_AT: MainCell<Cell<f32>> = MainCell::new(Cell::new(-100.0));
static WANTED: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
static COUNT: MainCell<Cell<i32>> = MainCell::new(Cell::new(0));
/// Host: how many would be shielded now (at most half a second old).
pub fn count() -> i32 { COUNT.get() }
/// The host has changed something: tell everybody at once.
pub fn refresh() { *SHOWN.borrow_mut() = None; SENT.borrow_mut().clear(); tick_now(); }
fn preview() {
    let mut list = Vec::new();
    if enabled() {
        let s = evaluate();
        list.extend(s.rows.iter().filter(|r| r.shield).map(|r| (r.id, r.meetings)));
        let (bytes, t) = (s.encode(), engine::real_time());
        if *SENT.borrow() != bytes || (WANTED.get() && t - SENT_AT.get() >= 2.0) {
            WANTED.set(false);
            SENT_AT.set(t);
            rpc::send(MODULE, |w| { w.Write_Byte(2); for b in &bytes { w.Write_Byte(*b); } });
            *SENT.borrow_mut() = bytes;
            keep(s);
        }
    }
    COUNT.set(list.len() as i32);
    list.sort();
    let shown = Some((PlayerControl::AllPlayerControls().len(), list.clone()));
    if SHOWN.replace(shown.clone()) == shown { return; }
    if list.is_empty() { send_clear(); } else { send(&list); }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(id: u8, rounds: i32, mean: f32, choice: i32) -> Row { Row { id, rounds, mean, choice, meetings: 1, qualified: false, shield: false } }
    fn shields(s: &Stats) -> Vec<u8> { s.rows.iter().filter(|r| r.shield).map(|r| r.id).collect() }
    #[test]
    fn judging() {
        let rows = vec![row(1, 9, 0.9, AUTO), row(2, 9, 0.2, AUTO), row(3, 9, 0.1, AUTO), row(4, 2, 0.0, AUTO), row(5, 9, 0.0, OFF), row(6, 0, 0.0, FORCED), row(7, 9, 1.0, AUTO)];
        let s = Stats::judge(rows.clone(), 60, 5, 1);
        // average of 1, 2, 3, 5 and 7: 0.44, limit 0.264
        assert_eq!((round(s.average.unwrap() * 1000.0), shields(&s)), (440, vec![3, 6]));
        assert_eq!(shields(&Stats::judge(rows.clone(), 60, 5, 3)), vec![2, 3, 6]);
        assert_eq!(shields(&Stats::judge(rows.clone(), 40, 5, 3)), vec![3, 6]);
        // two known players are no average
        let s = Stats::judge(rows[..2].to_vec(), 60, 5, 3);
        assert_eq!((s.average, shields(&s)), (None, vec![]));
    }
    #[test]
    fn wire() {
        let mut s = Stats::judge(vec![row(1, 300, 0.9, AUTO), row(2, 9, 0.1234, OFF), row(3, 9, 0.5, FORCED)], 60, 5, 1);
        s.rows[2].meetings = 3;
        let b = s.encode();
        assert_eq!(b, [3, 1, 255, 132, 3, 1, 2, 9, 123, 0, 9, 3, 9, 244, 1, 39, 1, 252, 1, 60, 5]);
        let back = Stats::decode(&mut Payload::new(&b)).unwrap();
        assert_eq!(back.encode(), b);
        assert_eq!((back.rows[2].meetings, back.rows[1].choice, back.average), (3, OFF, Some(0.508)));
        assert!(Stats::decode(&mut Payload::new(&b[..9])).is_err());
    }
}
