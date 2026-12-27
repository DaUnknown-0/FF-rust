//! The list of The Other Roles at the end of the game: earlier roles and wrong guesses of every player, and the players who
//! left in the middle of the round. What is needed for that is written down during the round, afterwards it is gone.
use crate::{ghost_kill_feed, tasks};
use ff_base::prelude::*;
use tor::{AdditionalTempData, AdditionalTempData_PlayerRoleInfo as Entry, DeadPlayer, Helpers, RoleInfo};

const ARROW: &str = "\u{2192}";
const LEFT: &str = " (left)";

/// One player: the roles he has now (plain and coloured), the coloured ones he had before, his wrong guesses.
#[derive(Default)]
struct Track { key: String, name: String, roles: String, colored: String, before: Vec<String>, guesses: Vec<String> }
/// What the list needs about somebody who may leave.
struct Seen { id: u8, name: String, roles: String, done: i32, all: i32, kills: Option<i32> }
struct State { tracks: RefCell<Vec<Track>>, seen: RefCell<Vec<Seen>>, beat: Cell<usize>, everybody: Cell<bool>, roles: Cell<u32> }
static S: MainCell<State> = MainCell::new(State { tracks: RefCell::new(Vec::new()), seen: RefCell::new(Vec::new()), beat: Cell::new(0), everybody: Cell::new(true), roles: Cell::new(0) });

/// When the intro is over and in a new lobby. Not in resetVariables: that already runs at the end of the game.
pub fn clear() {
    S.tracks.borrow_mut().clear();
    S.seen.borrow_mut().clear();
    S.everybody.set(true);
    crate::tick_now();
}

/// Four times a second. Everybody is written down once at the start and when he leaves; in between one player every fourth
/// second, for the case that somebody is gone without a word. The roles: all of them when The Other Roles has changed one, and
/// one player per second for the roles of other mods.
pub fn tick() {
    if !now::started() || now::me().is_none() { return; }
    let (beat, all, roles) = (S.beat.get(), S.everybody.replace(false), ports::role_version());
    S.beat.set(beat.wrapping_add(1));
    // without the counter of the frame package everybody is looked at once per second
    let everybody = S.roles.replace(roles) != roles || all || roles == 0 && beat % 4 == 0;
    let (look, write) = (beat % 4 == 1, beat % 16 == 1);
    if !everybody && !look { return; }
    let players: Vec<_> = now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected())).collect();
    if all || write {
        let dead = tor::GameHistory::deadPlayers().to_vec();
        for (_, p) in players.iter().enumerate().filter(|(i, _)| all || *i == beat / 16 % 16) { let _ = guard(|| see(*p, &dead)); }
    }
    // roles are final once the intro and the draft are over
    if now::intro() { return; }
    for (_, p) in players.iter().enumerate().filter(|(i, _)| everybody || *i == beat / 4 % 16) { let _ = guard(|| track(*p)); }
}
patch! { LEAVES = GameData::M_HandleDisconnect_PlayerControl_DisconnectReasons, (this: GameData, player: PlayerControl, reason: DisconnectReasons); prefix @FIRST {
    if now::started() && player.alive() { let _ = guard(|| see(player, &tor::GameHistory::deadPlayers().to_vec())); }
    Run
} }
fn see(p: PlayerControl, dead: &[DeadPlayer]) {
    let Some(d) = now::data(p) else { return };
    let (id, t) = (p.PlayerId(), tasks(d));
    let kills = dead.iter().filter(|d| d.killerIfExisting().live().is_some_and(|k| k.PlayerId() == id) && ghost_kill_feed::cause_of(d).is_empty()).count() as i32;
    // the last argument: without what only a ghost sees at this moment
    let s = Seen { id, name: people::name(p), roles: RoleInfo::GetRolesString(p, true, true, true).to_string(), done: t.done, all: t.all, kills: (kills > 0).then_some(kills) };
    let mut l = S.seen.borrow_mut();
    match l.iter_mut().find(|x| x.id == id) { Some(x) => *x = s, None => l.push(s) }
}
fn key(p: PlayerControl) -> String { let k = people::key(p); if k.is_empty() { format!("name:{}", people::name(p)) } else { k } }
/// Works with the entry of a player, with his current name.
fn with_track(p: PlayerControl, f: impl FnOnce(&mut Track)) {
    let (key, name) = (key(p), people::name(p));
    let mut l = S.tracks.borrow_mut();
    let i = l.iter().position(|t| t.key == key).unwrap_or_else(|| { l.push(Track { key, ..Track::default() }); l.len() - 1 });
    l[i].name = name;
    f(&mut l[i]);
}
fn track(p: PlayerControl) {
    let roles: Vec<(Color, String)> = RoleInfo::getRoleInfoForPlayer(p, false).to_vec().iter().filter(|r| !r.is_null() && !r.isModifier()).map(|r| (r.color(), r.name().to_string())).collect();
    if roles.is_empty() { return; }
    let plain = roles.iter().map(|r| r.1.as_str()).collect::<Vec<_>>().join("|");
    let mut changed = false;
    with_track(p, |t| changed = t.roles != plain);
    if !changed { return; }
    let colored = roles.iter().map(|(c, name)| Helpers::cs(*c, name).to_string()).collect::<Vec<_>>().join(" ");
    let mut first = true;
    with_track(p, |t| {
        t.roles = plain.clone();
        let old = std::mem::replace(&mut t.colored, colored);
        first = old.is_empty();
        if !first { t.before.push(old); }
    });
    if !first { rlog!("[EndScreenHistory] {}: role change -> {plain}", people::name(p)); }
}
pub fn wrong_guess(guesser: u8, target: u8, role: u8) {
    let alive = |id| now::player(id).filter(|p| now::data(*p).is_some());
    let (Some(g), Some(t)) = (alive(guesser), alive(target)) else { return };
    let role = RoleInfo::allRoleInfos().to_vec().into_iter().find(|r| !r.is_null() && r.roleId().0 as u8 == role).map(|r| (r.color(), r.name().to_string()));
    let colored = role.as_ref().map_or("?".into(), |(c, n)| Helpers::cs(*c, n).to_string());
    let line = trf("uts.endscreen.wrong_guess", &[&people::name(t), &colored]);
    with_track(g, |x| x.guesses.push(line));
    rlog!("[EndScreenHistory] wrong guess by {}: {} as {}", people::name(g), people::name(t), role.map(|r| r.1).unwrap_or_default());
}

// Last of all: the list of The Other Roles is complete then, and the round is over for the lines that were held back.
patch! { GAME_END = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); postfix @LAST { crate::each(&[round_log::flush, add_leavers, add_history]); } }
patch! { GAME_LEFT = AmongUsClient::M_ExitGame, (this: AmongUsClient, reason: DisconnectReasons); postfix { round_log::flush(); } }

fn add_leavers() {
    let list = AdditionalTempData::playerRoles();
    let there: Vec<String> = list.to_vec().iter().map(|e| e.PlayerName().to_string()).collect();
    let seen = S.seen.borrow();
    info!("[EndScreenLeavers] game end: {} snapshot(s), {} player(s) in TOR's summary.", seen.len(), there.len());
    let missing: Vec<&Seen> = seen.iter().filter(|s| !s.name.is_empty() && !there.contains(&s.name)).collect();
    for s in &missing {
        let e = Entry::new();
        e.set_PlayerName(format!("{}{LEFT}", s.name));
        e.set_RoleNames(&s.roles);
        e.set_Roles(&tor::List_RoleInfo::new());
        e.set_TasksCompleted(s.done);
        e.set_TasksTotal(s.all);
        e.set_IsGuesser(false);
        e.set_Kills(s.kills);
        e.set_IsAlive(false); // greys the line out
        list.add(&e);
    }
    if !missing.is_empty() { info!("[EndScreenLeavers] restored {} player(s) who left mid-round to the end screen.", missing.len()); }
}
fn add_history() {
    let tracks = S.tracks.borrow();
    let mut lines = 0;
    for e in AdditionalTempData::playerRoles().to_vec() {
        let name = e.PlayerName().to_string();
        let name = name.strip_suffix(LEFT).unwrap_or(&name);
        // the list only knows names: with two players of the same name nobody gets the wrong history
        let mut same = tracks.iter().filter(|t| t.name == name);
        let (Some(t), None) = (same.next(), same.next()) else { continue };
        if let Some(text) = extended(t, &e.RoleNames().to_string()) { e.set_RoleNames(text); lines += 1; }
    }
    info!("[EndScreenHistory] game end: {} role change(s), {} wrong guesser(s), {lines} line(s) extended.", tracks.iter().filter(|t| !t.before.is_empty()).count(), tracks.iter().filter(|t| !t.guesses.is_empty()).count());
}
fn extended(t: &Track, roles: &str) -> Option<String> {
    if t.before.is_empty() && t.guesses.is_empty() { return None; }
    let before: String = t.before.iter().map(|r| format!("{r} <color=#BFBFBF>{ARROW}</color> ")).collect();
    let guesses = if t.guesses.is_empty() { String::new() } else { format!(" <color=#FF7A7A><size=85%>({})</size></color>", t.guesses.join(", ")) };
    Some(format!("{before}{roles}{guesses}"))
}

// The font of the list may not have the arrow.
patch! { SCREEN = EndGameManager::M_SetEverythingUp, (this: EndGameManager); postfix @LAST {
    const UNIT: u16 = 0x2192;
    let mut replaced = false;
    for t in UObject::find_all::<TMP_Text>(false).iter() {
        let text = t.text();
        if text.is_null() || !text.units().contains(&UNIT) || t.font().live().is_some_and(|f| f.HasCharacter_Char_Boolean_Boolean(UNIT, true, true)) { continue; }
        t.set_text(text.to_string().replace(ARROW, "->"));
        replaced = true;
    }
    if !replaced { return; }
    let last = Helpers::previousEndGameSummary();
    if !last.is_null() && !last.is_empty() { Helpers::set_previousEndGameSummary(last.to_string().replace(ARROW, "->")); }
    info!("[EndScreenHistory] font has no arrow glyph, using \"->\".");
} }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_line() {
        let mut t = Track::default();
        assert_eq!(extended(&t, "Sheriff"), None);
        t.before = vec!["A".into(), "B".into()];
        assert_eq!(extended(&t, "C").as_deref(), Some("A <color=#BFBFBF>→</color> B <color=#BFBFBF>→</color> C"));
        (t.before, t.guesses) = (Vec::new(), vec!["x".into(), "y".into()]);
        assert_eq!(extended(&t, "C").as_deref(), Some("C <color=#FF7A7A><size=85%>(x, y)</size></color>"));
    }
}
