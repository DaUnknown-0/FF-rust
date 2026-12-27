//! How long every player survives: for each of the last rounds the share of the playing time (meetings left out) up to the
//! death. The host's shield for early deaths reads it, and the session statistics get every finished round from here.
//! A round counts for the running session only: after two hours without a round all shares are gone.
use crate::shield::{Ids, Start};
use crate::{chase_mode, living};
use ff_base::prelude::*;
use ports::{Round, RoundEntry};
use std::collections::BTreeMap;
use tor::{DeadPlayer, DeadPlayer_CustomDeathReason as Reason};

/// What the host has set for a player: the numbers of the file.
pub const AUTO: i32 = 0;
pub const ON: i32 = 1;
pub const OFF: i32 = -1;
pub const MAX_MEETINGS: u8 = 3;
/// Rounds kept per player.
const WINDOW: usize = 20;
const SESSION_GAP: i64 = 120 * 60;
const MAX_AGE: i64 = 24 * 3600;

// ---------------------------------------------------------------------------------------------- the file

#[derive(Clone, Copy, Debug, PartialEq)]
struct Share { share: f32, end: i64 }
#[derive(Clone, Debug, PartialEq)]
struct Entry { name: String, choice: i32, meetings: u8, shares: Vec<Share> }
impl Default for Entry { fn default() -> Self { Entry { name: String::new(), choice: AUTO, meetings: 1, shares: Vec::new() } } }
impl Entry {
    fn add(&mut self, shares: &[Share]) {
        self.shares.extend(shares);
        self.shares.sort_by_key(|s| s.end);
        let n = self.shares.len();
        self.shares.drain(..n.saturating_sub(WINDOW));
    }
}
/// `newest`: when the last round ended, 0 for none.
#[derive(Default, Debug, PartialEq)]
struct Book { people: BTreeMap<String, Entry>, newest: i64 }
impl Book {
    /// One line per player: key, name, choice, "share@time,...", meetings; tabs in between. Shares of old versions have no
    /// time, they get the one of the file. Also says how many rounds were too old.
    fn read(text: &str, file_time: i64, now: i64) -> (Book, usize) {
        let (mut b, mut old) = (Book::default(), 0);
        for line in text.trim_start_matches('\u{feff}').lines() {
            let p: Vec<&str> = line.split('\t').collect();
            if p.len() < 3 || p[0].is_empty() { continue; }
            let choice = p[2].trim().parse().ok().filter(|c| (OFF..=ON).contains(c)).unwrap_or(AUTO);
            let meetings = p.get(4).and_then(|m| m.trim().parse::<i32>().ok()).map_or(1, |m| m.clamp(1, MAX_MEETINGS as i32) as u8);
            let mut shares = Vec::new();
            for s in p.get(3).unwrap_or(&"").split(',') {
                let (share, end) = s.split_once('@').map_or((s, None), |(s, t)| (s, t.trim().parse().ok()));
                let (Ok(share), end) = (share.trim().parse::<f32>(), end.unwrap_or(file_time)) else { continue };
                if end < now - MAX_AGE { old += 1; continue; }
                b.newest = b.newest.max(end);
                shares.push(Share { share: share.clamp(0.0, 1.0), end });
            }
            let e = b.people.entry(p[0].into()).or_default();
            if !p[1].is_empty() { e.name = p[1].into(); }
            (e.choice, e.meetings) = (choice, meetings);
            e.add(&shares);
        }
        (b, old)
    }
    fn write(&self) -> String {
        let mut o = String::new();
        for (key, e) in &self.people {
            let shares: Vec<_> = e.shares.iter().map(|s| { let t = format!("{:.3}", s.share); format!("{}@{}", t.trim_end_matches('0').trim_end_matches('.'), s.end) }).collect();
            o += &format!("{}\t{}\t{}\t{}\t{}\n", people::no_control(key), e.name, e.choice, shares.join(","), e.meetings);
        }
        o
    }
    fn session_over(&self, now: i64) -> bool { self.newest == 0 || now - self.newest > SESSION_GAP }
    fn drop_rounds(&mut self) -> usize { self.newest = 0; self.people.values_mut().map(|e| std::mem::take(&mut e.shares).len()).sum() }
    /// Rounds and mean share.
    fn mean(&self, key: &str, now: i64) -> (i32, f32) {
        let Some(e) = self.people.get(key).filter(|_| !self.session_over(now)) else { return (0, 0.0) };
        let l: Vec<f64> = e.shares.iter().filter(|s| s.end >= now - MAX_AGE).map(|s| s.share as f64).collect();
        if l.is_empty() { (0, 0.0) } else { (l.len() as i32, (l.iter().sum::<f64>() / l.len() as f64) as f32) }
    }
    /// The entries of the old key go to the new one.
    fn rename(&mut self, old: &str, new: &str) -> bool {
        let Some(o) = self.people.remove(old) else { return false };
        let Some(e) = self.people.get_mut(new) else { self.people.insert(new.into(), o); return true };
        e.add(&o.shares);
        if e.choice == AUTO { (e.choice, e.meetings) = (o.choice, o.meetings); }
        if e.name.is_empty() { e.name = o.name; }
        true
    }
    fn entry(&mut self, key: &str, name: &str) -> &mut Entry {
        let e = self.people.entry(key.into()).or_default();
        if !name.is_empty() { e.name = people::no_control(name); }
        e
    }
}

fn file() -> std::path::PathBuf { host::path(host::Dir::Config).join("UTSDeathTimes.txt") }
fn seconds() -> i64 { kit::Clock::utc().seconds() }
static BOOK: MainCell<RefCell<Option<Book>>> = MainCell::new(RefCell::new(None));
/// Works with the book, which is read from the file the first time.
fn book<R>(f: impl FnOnce(&mut Book) -> R) -> R { f(BOOK.borrow_mut().get_or_insert_with(load)) }
fn load() -> Book {
    let Ok(text) = std::fs::read_to_string(file()) else { return Book::default() };
    let now = seconds();
    let written = std::fs::metadata(file()).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(now, |d| d.as_secs() as i64);
    let (mut b, old) = Book::read(&text, written, now);
    let minutes = (now - b.newest) / 60;
    let session = if b.newest == 0 { String::new() } else if b.session_over(now) { format!(", last round {minutes} min ago - new session, {} round(s) dropped", b.drop_rounds()) } else { format!(", session continues (last round {minutes} min ago)") };
    info!("[DeathTimeHistory] loaded {} player(s), {old} round(s) older than 24 h left out{session}.", b.people.len());
    b
}
fn save(b: &Book) {
    let tmp = file().with_extension("txt.tmp");
    if let Err(e) = std::fs::write(&tmp, b.write()).and_then(|_| std::fs::rename(&tmp, file())) { warning!("[DeathTimeHistory] save failed: {e}"); }
}

/// Rounds, mean share, the host's choice and the meetings of a forced shield.
pub fn of(key: &str) -> (i32, f32, i32, u8) {
    let now = seconds();
    book(|b| { let (n, mean) = b.mean(key, now); let (choice, meetings) = b.people.get(key).map_or((AUTO, 1), |e| (e.choice, e.meetings)); (n, mean, choice, meetings) })
}
fn change(key: &str, name: &str, f: impl FnOnce(&mut Entry)) {
    if key.is_empty() { return; }
    book(|b| { f(b.entry(key, name)); save(b); });
}
pub fn set_choice(key: &str, name: &str, choice: i32) { change(key, name, |e| e.choice = choice) }
pub fn set_meetings(key: &str, name: &str, meetings: u8) { change(key, name, |e| e.meetings = meetings) }
pub fn rename(old: &str, new: &str) -> bool { !old.is_empty() && book(|b| b.rename(old, new) && { save(b); true }) }

// ---------------------------------------------------------------------------------------------- the clock of the round

/// Times are UTC in seconds since 1970, with fractions.
#[derive(Default)]
struct Clock { start: Option<f64>, meetings: Vec<(f64, f64)>, open: Option<f64> }
impl Clock {
    /// Playing time up to `t`.
    fn played(&self, t: f64) -> f64 {
        let Some(start) = self.start else { return 0.0 };
        let paused: f64 = self.meetings.iter().copied().chain(self.open.map(|o| (o, t))).map(|(a, b)| (b.min(t) - a.max(start)).max(0.0)).sum();
        (t - start - paused).max(0.0)
    }
}
/// Somebody who was there at the start; `meetings` counts the ones survived.
struct Player { id: u8, key: String, name: String, meetings: i32 }
#[derive(Default)]
struct State { clock: Clock, players: Vec<Player>, intro_over: f64 }
static S: MainCell<RefCell<Option<State>>> = MainCell::new(RefCell::new(None));
static WHEN: Start = Start::new();
static SEEN: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
fn utc() -> f64 { let c = kit::Clock::utc(); c.seconds() as f64 + c.milli as f64 / 1000.0 }
fn state<R>(f: impl FnOnce(&mut State) -> R) -> R { f(S.borrow_mut().get_or_insert_default()) }

/// The first one of the round counts.
pub fn intro_over() { if !WHEN.is_intro_over() { WHEN.intro_is_over(); let t = utc(); state(|s| s.intro_over = t); } }
every_frame! { TICK @4; {
    if !now::in_round() {
        if SEEN.replace(false) { info!("[DeathTimeHistory] round left (clock {}).", running()); }
        return;
    }
    if !SEEN.replace(true) { WHEN.reset(); state(|s| *s = State::default()); }
    if !WHEN.done() {
        let intro = WHEN.is_intro_over();
        if !intro && WHEN.age() < 10.0 { return; }
        WHEN.set_done(true);
        let players: Vec<_> = now::players().into_iter().filter(|p| living(*p)).map(|p| Player { id: p.PlayerId(), key: people::key(p), name: people::name(p), meetings: 0 }).filter(|p| !p.key.is_empty()).collect();
        info!("[DeathTimeHistory] round clock started ({}), {} participant(s).", if intro { "intro end" } else { "fallback" }, players.len());
        let now = utc();
        state(|s| { s.clock.start = Some(if intro { s.intro_over } else { now }); s.players = players; });
        return;
    }
    let meeting = now::meeting_or_exile();
    if meeting == state(|s| s.clock.open.is_some()) { return; }
    let (t, alive) = (utc(), if meeting { Ids::NONE } else { now::players().into_iter().filter(|p| living(*p)).map(|p| p.PlayerId()).collect() });
    state(|s| match s.clock.open.take() {
        Some(from) => { s.clock.meetings.push((from, t)); for p in &mut s.players { p.meetings += alive.has(p.id) as i32; } }
        None => s.clock.open = Some(t),
    });
} }
fn running() -> &'static str { if state(|s| s.clock.start.is_some()) { "running" } else { "not started" } }

// ---------------------------------------------------------------------------------------------- the end of the round

fn is_kill(r: Reason) -> bool { [Reason::Kill, Reason::Guess, Reason::Bomb, Reason::Arson, Reason::WitchExile].contains(&r) }
/// A death as the statistics need it.
struct Death { id: u8, reason: Reason, at: f64, killer: Option<(u8, PlayerControl)> }
impl Death {
    fn of(d: &DeadPlayer) -> Option<Death> {
        const YEAR_1970: i64 = 621_355_968_000_000_000;
        let ticks = thunk!("get|System.DateTime|Ticks" => i64, &d.timeOfDeath() => &Managed);
        Some(Death { id: d.player().live()?.PlayerId(), reason: d.deathReason(), at: (ticks - YEAR_1970) as f64 / 1e7, killer: d.killerIfExisting().live().map(|k| (k.PlayerId(), k)) })
    }
    /// Killed by somebody else, voted out or dead of a broken heart. Whoever kills himself or leaves has not died early.
    fn counts(&self) -> bool { [Reason::Exile, Reason::LoverSuicide, Reason::LawyerSuicide].contains(&self.reason) || (is_kill(self.reason) && self.killer.is_some_and(|k| k.0 != self.id)) }
}
// Before The Other Roles empties its list of the dead.
patch! { GAME_END = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); prefix @FIRST { finish(); Run } }
fn finish() {
    let (clock, players) = state(|s| (std::mem::take(&mut s.clock), std::mem::take(&mut s.players)));
    let Some(start) = clock.start.filter(|_| !players.is_empty()) else {
        info!("[DeathTimeHistory] round not recorded: clock {}, {} participant(s).", if clock.start.is_some() { "running" } else { "not started" }, players.len());
        return;
    };
    if chase_mode() { return; }
    let end = utc();
    let length = clock.played(end);
    if length < 30.0 { info!("[DeathTimeHistory] round too short ({length:.0}s gameplay) - not recorded."); return; }
    let mut deaths: BTreeMap<u8, Death> = BTreeMap::new();
    for d in tor::GameHistory::deadPlayers().to_vec().iter().filter_map(Death::of) { deaths.entry(d.id).or_insert(d); }
    let share = |d: &Death| (clock.played(d.at) / length).clamp(0.0, 1.0) as f32;

    let alive: Ids = now::players().into_iter().filter(|p| living(*p)).map(|p| p.PlayerId()).collect();
    let (mut died, mut survived) = (0, 0);
    let end_s = end as i64;
    book(|b| {
        if b.newest != 0 && start as i64 - b.newest > SESSION_GAP { let n = b.drop_rounds(); info!("[DeathTimeHistory] no round for over 120 min - new session, {n} old round(s) dropped."); }
        for p in &players {
            let share = match deaths.get(&p.id) {
                Some(d) if d.counts() => { died += 1; share(d) }
                None if alive.has(p.id) => { survived += 1; 1.0 }
                _ => continue,
            };
            b.entry(&p.key, &p.name).add(&[Share { share, end: end_s }]);
        }
        b.newest = end_s; // a round keeps the session alive even when everybody was left out
        save(b);
    });

    let key_of = |k: (u8, PlayerControl)| players.iter().find(|p| p.id == k.0).map_or_else(|| people::key(k.1), |p| p.key.clone());
    let entries = players.iter().filter_map(|p| {
        let (body, death) = (now::player(p.id)?, deaths.get(&p.id));
        let data = now::data(body)?;
        let (team, role) = team_and_role(body, data);
        let left = death.map_or(data.Disconnected(), |d| d.reason == Reason::Disconnect);
        Some(RoundEntry {
            code: p.key.clone(), name: p.name.clone(), team, role, meetings: p.meetings,
            kills: deaths.values().filter(|d| is_kill(d.reason) && d.id != p.id && d.killer.is_some_and(|k| k.0 == p.id)).count() as i32,
            reason: death.map_or(if left { Reason::Disconnect.0 } else { RoundEntry::SURVIVED }, |d| d.reason.0),
            killer_code: death.and_then(|d| d.killer).map(key_of).unwrap_or_default(),
            share: if left { -1.0 } else { death.map_or(1.0, share) },
            death_seconds: if left { -1.0 } else { death.map_or(-1.0, |d| clock.played(d.at).min(length) as f32) },
            ..RoundEntry::default()
        })
    }).collect();
    let (map_id, map_name) = map();
    ports::round_captured(&Round { entries, start: start as i64, end: end_s, gameplay_seconds: length as f32, map_id, map_name });
    info!("[DeathTimeHistory] round recorded ({length:.0}s gameplay): {died} died, {survived} survived, {} left out.", players.len() - died - survived);
}
fn team_and_role(p: PlayerControl, data: NetworkedPlayerInfo) -> (u8, String) {
    let role = guard(|| tor::RoleInfo::getRoleInfoForPlayer(p, false).to_vec().into_iter().find(|i| !i.is_null() && !i.isModifier()).map(|i| (if i.isImpostor() { 1 } else if i.isNeutral() { 2 } else { 0 }, i.name().to_string())));
    if let Ok(Some(r)) = role { return r; }
    if data.Role().live().is_some_and(|r| r.IsImpostor()) { (1, "Impostor".into()) } else { (0, "Crewmate".into()) }
}
/// The number the game gives the map, -1 for maps of mods.
fn map() -> (i32, String) {
    let Some(ship) = ShipStatus::Instance().live() else { return (-1, String::new()) };
    if let Some(name) = maps::atlas_name() { return (-1, name); }
    let class = ship.obj().class_name();
    let (id, name) = match class.as_str() {
        "SkeldShipStatus" => if ship.transform().localScale().x < 0.0 { (3, "dlekS") } else { (0, "The Skeld") },
        "MiraShipStatus" => (1, "MIRA HQ"),
        "PolusShipStatus" => (2, "Polus"),
        "AirshipStatus" => (4, "Airship"),
        "FungleShipStatus" => (5, "The Fungle"),
        _ => { let n = ship.gameObject().name().to_string().replace("(Clone)", ""); return (-1, if n.trim().is_empty() { class } else { n.trim().into() }); }
    };
    (id, name.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: i64 = 1_800_000_000;
    #[test]
    fn file_format() {
        let line = |end: i64| format!("puid:a\tAnna\t1\t0.5@{end},1@{end}\t3");
        let (b, old) = Book::read(&format!("{}\nname:b\tBen\t-1\t0.25,x,0.1@5\n\tno key\t0\ncode\t\t7\t\t9\n", line(NOW - 60)), NOW - 600, NOW);
        assert_eq!((b.people.len(), old, b.newest), (3, 1, NOW - 60));
        assert_eq!((b.mean("puid:a", NOW), b.mean("name:b", NOW), b.mean("nobody", NOW)), ((2, 0.75), (1, 0.25), (0, 0.0)));
        let c = &b.people["code"];
        assert_eq!((c.choice, c.meetings), (AUTO, 3));
        assert_eq!((b.people["name:b"].choice, b.people["name:b"].meetings), (OFF, 1));
        assert!(b.write().contains(&(line(NOW - 60) + "\n")));
        assert_eq!(Book::read(&b.write(), 0, NOW).0, b);
        assert_eq!(b.mean("puid:a", NOW + SESSION_GAP), (0, 0.0), "the session is over");
    }
    #[test]
    fn renaming() {
        let s = |share, end| Share { share, end };
        let mut b = Book::default();
        b.entry("old", "Old").add(&(0..15).map(|i| s(0.0, i * 2)).collect::<Vec<_>>());
        b.entry("old", "").choice = ON;
        b.entry("old", "").meetings = 2;
        assert!(b.rename("old", "new") && !b.rename("old", "new"));
        b.entry("later", "").add(&(0..15).map(|i| s(1.0, i * 2 + 1)).collect::<Vec<_>>());
        assert!(b.rename("new", "later"));
        let e = &b.people["later"];
        assert_eq!((e.name.as_str(), e.choice, e.meetings, e.shares.len(), e.shares[0].end, e.shares[19].end), ("Old", ON, 2, WINDOW, 10, 29));
    }
    #[test]
    fn playing_time() {
        let mut c = Clock { start: Some(100.0), meetings: vec![(150.0, 170.0), (90.0, 105.0)], open: None };
        assert_eq!((c.played(100.0), c.played(140.0), c.played(160.0), c.played(200.0), c.played(50.0)), (0.0, 35.0, 45.0, 75.0, 0.0));
        c.open = Some(190.0);
        assert_eq!((c.played(200.0), c.played(180.0)), (65.0, 55.0));
        assert_eq!(Clock::default().played(5.0), 0.0);
    }
}
