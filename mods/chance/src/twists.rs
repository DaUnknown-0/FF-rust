//! ChanceTwists.cs: a twist for a meeting, rolled by the host a second after it has started.
use crate::extras::{Kept, Slot};
use crate::net::{self, EXTRA_TWIST};
use crate::options::{TWISTS, TWIST_CHANCE};
use crate::prelude::*;
use crate::random::Seeded;

pub const NAMES: [&str; 6] = ["", "Secret Ballot", "Overtime", "Lightning Round", "Musical Plates", "Mystery Plates"];
const BLURBS: [&str; 6] = ["", "all votes are anonymous", "+30 s to talk and vote", "40 % less time, hurry up", "the plates got shuffled", "no names, only colours"];
const SECRET: u8 = 1;
const OVERTIME: u8 = 2;
const LIGHTNING: u8 = 3;
const PLATES: u8 = 4;
const MYSTERY: u8 = 5;

struct State {
    current: Cell<u8>, pending: Cell<Option<(u8, i32)>>, armed: Cell<bool>, roll_at: Cell<f32>,
    /// Where the plates were before Musical Plates.
    spots: RefCell<Vec<(u8, Vector3)>>,
}
static S: MainCell<State> = MainCell::new(State { current: Cell::new(0), pending: Cell::new(None), armed: Cell::new(false), roll_at: Cell::new(0.0), spots: RefCell::new(Vec::new()) });
static BANNER: Slot = Slot::new();
static REMINDER: Kept = Kept::new();

pub fn current() -> u8 { S.current.get() }
/// Test plans roll their own twists.
#[cfg(debug_assertions)]
pub fn disarm() { S.armed.set(false); }

fn voting_time() -> f32 {
    GameManager::Instance().live().and_then(|g| g.LogicOptions().cast::<LogicOptionsNormal>().some()).map_or(0.0, |o| o.GetVotingTime() as f32)
}
fn plates(meeting: MeetingHud) -> Vec<PlayerVoteArea> { meeting.playerStates().iter().filter(|p| !p.is_null()).collect() }
/// Sattolo: nobody keeps his place. The same on every client out of the seed of the host.
fn shuffled(n: usize, seed: i32) -> Vec<usize> {
    let mut r = Seeded::new(seed);
    let mut order: Vec<usize> = (0..n).collect();
    for i in (1..n).rev() { let j = r.below(i as i32) as usize; order.swap(i, j); }
    order
}
fn name_plates(meeting: MeetingHud) {
    let Some(data) = GameData::Instance().live() else { return };
    for p in plates(meeting) {
        let info = data.GetPlayerById(p.TargetPlayerId());
        if info.alive() && p.NameText().alive() { p.NameText().set_text(info.PlayerName()); }
    }
}

/// `force` 0: by the options; otherwise that twist.
pub fn host_roll(force: u8) {
    if !now::am_host() || now::me().is_none() { return; }
    let mut twist = force;
    if twist == 0 {
        if TWISTS.sel() == 0 { return; }
        let chance = TWIST_CHANCE.num();
        if unit() * 100.0 >= chance as f64 { info!("[ChanceTwists] no twist this meeting (chance {chance:.0}%)"); return; }
        twist = between(1, NAMES.len() as i32) as u8;
        if twist == LIGHTNING && voting_time() <= 0.0 { twist = OVERTIME; }
    }
    let seed = between(0, i32::MAX);
    if let Err(e) = guard(|| net::send_extra(EXTRA_TWIST, |w| { w.Write_Byte(twist); w.Write_Int32(seed); })) { warning!("[ChanceTwists] send failed: {e}"); }
    S.pending.set(Some((twist, seed)));
}
pub fn receive(r: MessageReader, sender: PlayerControl) {
    if !common::net::is_host(sender) { info!("[ChanceTwists] rejected twist from non-host {}", if sender.alive() { sender.PlayerId().to_string() } else { String::new() }); return; }
    let twist = r.ReadByte();
    let seed = r.ReadInt32();
    if twist >= 1 && (twist as usize) < NAMES.len() { S.pending.set(Some((twist, seed))); }
}
fn apply(twist: u8, seed: i32) {
    let Some(meeting) = meeting_hud() else { return };
    clear();
    S.current.set(twist);
    info!("[ChanceTwists] twist {twist} {}", NAMES[twist as usize]);
    if let Err(e) = guard(|| crate::sounds::CHAOS.play(0.5)) { warning!("[ChanceTwists] sound: {e}"); }
    match twist {
        // the timer counts up to the end of the meeting
        OVERTIME => meeting.set_discussionTimer(meeting.discussionTimer() - 30.0),
        LIGHTNING => { let voting = voting_time(); if voting > 0.0 { meeting.set_discussionTimer(meeting.discussionTimer() + voting * 0.4); } }
        PLATES => {
            let mut list = plates(meeting);
            list.sort_by_key(|p| p.TargetPlayerId());
            let spots: Vec<Vector3> = list.iter().map(|p| p.transform().localPosition()).collect();
            *S.spots.borrow_mut() = list.iter().zip(&spots).map(|(p, s)| (p.TargetPlayerId(), *s)).collect();
            for (p, at) in list.iter().zip(shuffled(list.len(), seed)) { p.transform().set_localPosition(spots[at]); }
        }
        _ => {}
    }
    if let Err(e) = guard(|| banner(meeting, twist)) { warning!("[ChanceTwists] banner: {e}"); }
}
fn banner(meeting: MeetingHud, twist: u8) {
    let (name, blurb) = (NAMES[twist as usize], BLURBS[twist as usize]);
    let title = BANNER.show(meeting.transform(), "ChanceTwistBanner", v3(0.0, 0.2, -40.0), 4.5, 0.25, 2.8, 0.5,
        &format!("<size=55%><color=#FF8C00>MEETING TWIST</color></size>\n<color=#FFD23F>{name}</color>\n<size=45%>{blurb}</size>"));
    if let Some(t) = title { t.set_outlineWidth(0.25); t.set_outlineColor(Color32 { r: 0, g: 0, b: 0, a: 255 }); }
    REMINDER.show(meeting.transform(), "ChanceTwistReminder", v3(0.0, 1.9, -40.0), 1.6,
        &format!("<color=#FF8C00>Twist:</color> <color=#FFD23F>{name}</color> <size=80%>({blurb})</size>"));
}
pub fn clear() {
    if let Some(meeting) = meeting_hud() {
        match S.current.get() {
            PLATES => {
                for p in plates(meeting) {
                    let at = S.spots.borrow().iter().find(|s| s.0 == p.TargetPlayerId()).map(|s| s.1);
                    if let Some(at) = at { p.transform().set_localPosition(at); }
                }
            }
            MYSTERY => name_plates(meeting),
            _ => {}
        }
    }
    S.spots.borrow_mut().clear();
    S.current.set(0);
    REMINDER.clear();
}

fn tick(meeting: MeetingHud) {
    BANNER.tick();
    if S.armed.get() && engine::time() >= S.roll_at.get() && now::am_host() {
        S.armed.set(false);
        host_roll(0);
    }
    if meeting.state() != MeetingHud_VoteStates::Animating {
        if let Some((twist, seed)) = S.pending.take() { apply(twist, seed); }
    }
    if S.current.get() == MYSTERY && !matches!(meeting.state(), MeetingHud_VoteStates::Results | MeetingHud_VoteStates::Proceeding) {
        for p in plates(meeting) {
            if let Some(name) = p.NameText().live() { if name.text().to_string() != "???" { name.set_text("???"); } }
        }
    }
}

patch! { ANONYMOUS = LogicOptionsNormal::M_GetAnonymousVotes, (this: LogicOptionsNormal) -> (result: bool); while { S.current.get() == SECRET } postfix {
    if now::meeting() { result = true; }
} }
patch! { START = MeetingHud::M_Start, (this: MeetingHud); postfix {
    clear();
    S.armed.set(true);
    S.roll_at.set(engine::time() + 1.0);
} }
patch! { UPDATE = MeetingHud::M_Update, (this: MeetingHud); postfix @LAST {
    if let Err(e) = guard(|| tick(this)) { S.pending.set(None); warning!("[ChanceTwists] tick: {e}"); }
} }
patch! { RESULTS = MeetingHud::M_PopulateResults, (this: MeetingHud, states: Arr<MeetingHud_VoterState>); while { S.current.get() == MYSTERY } postfix {
    name_plates(this);
} }
patch! { CLOSE = MeetingHud::M_Close, (this: MeetingHud); postfix {
    S.current.set(0);
    S.spots.borrow_mut().clear();
    S.pending.set(None);
    S.armed.set(false);
    REMINDER.forget();
    BANNER.forget();
} }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shuffle_moves_everybody() {
        // System.Random(1987654321).Next(i) for i = 9 down to 2 decides the swaps
        for seed in [0, 12345, 1987654321] {
            let order = shuffled(9, seed);
            assert!(order.iter().enumerate().all(|(i, &at)| i != at));
            let mut sorted = order.clone();
            sorted.sort();
            assert_eq!(sorted, (0..9).collect::<Vec<_>>());
        }
    }
}
