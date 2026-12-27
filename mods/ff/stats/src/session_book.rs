//! The rounds of this evening: the file, the sums per player and the titles. Nothing in here touches the game.
//! The evening is over after two hours without a round, and rounds older than a day do not count (as for the shield against
//! early deaths, so both mean the same evening).
use ff_base::prelude::*;
use ports::RoundEntry;
use std::collections::BTreeMap;
use tor::DeadPlayer_CustomDeathReason as Reason;

const SESSION_GAP: i64 = 120 * 60;
const MAX_AGE: i64 = 24 * 3600;
/// Players who left the lobby get ids from here up: above every real one.
pub const LEFT: u8 = 128;
/// Killers and victims who have no row of their own.
pub const OTHERS: u8 = 255;
/// How a round ended for a player, in the order of the pie chart.
const SURVIVED: usize = 0;
const KILLED: usize = 1;
const VOTED: usize = 2;
const GUESSED: usize = 3;
const OTHER: usize = 4;
const OWN_FAULT: usize = 5;
/// Titles that are shown in another way than the rest.
pub const TALKER: u8 = 4;
pub const NEMESIS: u8 = 6;
const MAX_ROLES: usize = 3;
const MAX_SLICES: usize = 7;

/// Mathf.RoundToInt
pub fn round(x: f32) -> i32 { x.round_ties_even() as i32 }
pub fn percent(a: i32, b: i32) -> i32 { if b <= 0 { 0 } else { round(100.0 * a as f32 / b as f32) } }

/// One digit behind the point, 2.25 is 2.3 as in C#.
pub fn tenth(x: f32) -> String { format!("{:.1}", (x * 10.0).round() / 10.0) }

pub type Counts = Vec<(String, i32)>;
fn add(c: &mut Counts, id: &str, n: i32) {
    match c.iter_mut().find(|x| x.0 == id) { Some(x) => x.1 = (x.1 + n).max(0), None => c.push((id.into(), n.max(0))) }
}

fn is_kill(r: i32) -> bool { [Reason::Kill, Reason::Guess, Reason::Bomb, Reason::Arson, Reason::WitchExile].iter().any(|k| k.0 == r) }
fn by_somebody(e: &RoundEntry) -> bool { is_kill(e.reason) && !e.killer_code.is_empty() && e.killer_code != e.code }
fn stayed(e: &RoundEntry) -> bool { e.reason != Reason::Disconnect.0 }
fn category(e: &RoundEntry) -> usize {
    match Reason(e.reason) {
        Reason(RoundEntry::SURVIVED) => SURVIVED,
        Reason::Exile => VOTED,
        Reason::LoverSuicide | Reason::LawyerSuicide => OTHER,
        Reason::Shift => OWN_FAULT,
        _ if !e.killer_code.is_empty() && e.killer_code == e.code => OWN_FAULT, // misfire, wrong guess, own bomb
        Reason::Kill => KILLED,
        Reason::Guess => GUESSED,
        _ => OTHER,
    }
}

// ---------------------------------------------------------------------------------------------- the store

struct Played { end: i64, entries: Vec<RoundEntry> }
#[derive(Default)]
pub struct Book {
    pub loaded: bool,
    /// Grows with every change.
    pub version: u32,
    rounds: Vec<Played>,
    /// The round that waits for its winners, and when it began.
    pending: Option<(i64, Played)>,
    /// Counts for titles that are in no round yet, by player.
    waiting: BTreeMap<String, Counts>,
    /// Who has already got his shield counted in this round.
    shielded: Vec<String>,
}
impl Book {
    pub const fn new() -> Book { Book { loaded: false, version: 0, rounds: Vec::new(), pending: None, waiting: BTreeMap::new(), shielded: Vec::new() } }
    fn newest(&self) -> Option<i64> { self.rounds.iter().map(|r| r.end).max() }
    pub fn over(&self, now: i64) -> bool { self.newest().is_none_or(|n| now - n > SESSION_GAP) }

    /// One line per player and round. Says what was found.
    pub fn read(&mut self, text: &str, now: i64) -> String {
        let (mut by_end, mut old) = (BTreeMap::<i64, Vec<RoundEntry>>::new(), 0);
        for (end, e) in text.trim_start_matches('\u{feff}').lines().filter_map(parse) {
            if end < now - MAX_AGE { old += 1; } else { by_end.entry(end).or_default().push(e); }
        }
        self.rounds = by_end.into_iter().map(|(end, entries)| Played { end, entries }).collect();
        self.version += 1;
        let mut session = String::new();
        if let Some(last) = self.newest().filter(|_| self.over(now)) {
            session = format!(", last round {} min ago - new session, {} round(s) dropped", ((now - last) as f64 / 60.0).round(), self.rounds.len());
            self.rounds.clear();
        }
        format!("loaded {} round(s), {old} player-round(s) older than 24 h left out{session}.", self.rounds.len())
    }
    pub fn write(&self) -> String { self.rounds.iter().flat_map(|r| r.entries.iter().map(|e| line(r.end, e))).collect() }

    /// The key of a player became another one, as killer and as victim.
    pub fn rename(&mut self, old: &str, new: &str) -> bool {
        let mut changed = false;
        let waiting = self.pending.iter_mut().flat_map(|p| &mut p.1.entries);
        for key in self.rounds.iter_mut().flat_map(|r| &mut r.entries).chain(waiting).flat_map(|e| [&mut e.code, &mut e.killer_code]) {
            if key == old { *key = new.into(); changed = true; }
        }
        self.version += changed as u32;
        changed
    }

    pub fn count(&mut self, key: String, id: &str, n: i32) { add(self.waiting.entry(key).or_default(), id, n); self.version += 1; }
    /// False when the shield of this player was counted before in this round.
    pub fn first_shield(&mut self, key: &str) -> bool { let new = !self.shielded.iter().any(|k| k == key); if new { self.shielded.push(key.into()); } new }
    pub fn clear_counts(&mut self) { self.waiting.clear(); self.shielded.clear(); self.version += 1; }

    /// A round is over, but nobody knows yet who has won.
    pub fn captured(&mut self, start: i64, end: i64, mut entries: Vec<RoundEntry>) {
        for e in &mut entries { for (id, n) in self.waiting.remove(&e.code).unwrap_or_default() { add(&mut e.extra, &id, n); } }
        self.pending = Some((start, Played { end, entries }));
    }
    pub fn is_waiting(&self) -> bool { self.pending.is_some() }
    pub fn drop_pending(&mut self) { self.pending = None; }
    /// Now the winners are known. Returns how many old rounds were dropped for a new session, players, winners and rounds.
    pub fn finish(&mut self, winners: &[String], now: i64) -> Option<(usize, [usize; 3])> {
        let (start, mut round) = self.pending.take()?;
        for e in &mut round.entries { e.won = winners.contains(&e.name); }
        let mut dropped = 0;
        if self.newest().is_some_and(|n| start - n > SESSION_GAP) { dropped = self.rounds.len(); self.rounds.clear(); }
        self.rounds.retain(|r| r.end >= now - MAX_AGE);
        let (players, won) = (round.entries.len(), round.entries.iter().filter(|e| e.won).count());
        self.rounds.push(round);
        self.version += 1;
        Some((dropped, [players, won, self.rounds.len()]))
    }

    /// The table for everyone of this evening: the players who are here (key and id), then those who played and left.
    /// `titles`: the ids of the titles that have no number, in their order. They get their words later.
    pub fn table(&self, now: i64, here: &[(String, u8)], titles: &[String]) -> Table {
        let rounds: Vec<&Played> = if self.over(now) { Vec::new() } else { self.rounds.iter().filter(|r| r.end >= now - MAX_AGE).collect() };
        let all: Vec<&RoundEntry> = rounds.iter().flat_map(|r| &r.entries).collect();
        // key, id and the name of who left
        let mut people: Vec<(&str, u8, Option<&str>)> = Vec::new();
        for (key, id) in here { if !key.is_empty() && !people.iter().any(|p| p.0 == key) { people.push((key, *id, None)); } }
        let mut left = BTreeMap::new();
        for e in all.iter().filter(|e| stayed(e) && !e.code.is_empty() && !people.iter().any(|p| p.0 == e.code)) { left.insert(e.code.as_str(), if e.name.is_empty() { "?" } else { e.name.as_str() }); }
        let mut left: Vec<_> = left.into_iter().collect();
        left.sort_by_key(|p| p.1.to_uppercase());
        people.extend(left.into_iter().zip(LEFT..OTHERS).map(|((key, name), id)| (key, id, Some(name))));

        let id_of = |key: &str| people.iter().find(|p| p.0 == key).map(|p| p.1);
        let mut t = Table { session_rounds: rounds.len() as i32, ..Table::default() };
        for &(key, id, left) in &people {
            let mut r = Row { id, left: left.map(Into::into), share: -1.0, ..Row::default() };
            let (mut roles, mut meetings, mut shares, mut known) = (Counts::new(), 0, 0.0, 0);
            for e in all.iter().filter(|e| e.code == key && stayed(e)) {
                let team = e.team.min(2) as usize;
                r.rounds += 1;
                r.team_rounds[team] += 1;
                if e.won { r.wins += 1; r.team_wins[team] += 1; }
                r.kills += e.kills;
                r.ends[category(e)] += 1;
                for (id, n) in &e.extra { add(&mut r.extra, id, *n); }
                add(&mut roles, &e.role, 1);
                meetings += e.meetings;
                if e.share >= 0.0 { shares += e.share as f64; known += 1; }
            }
            for (id, n) in self.waiting.get(key).into_iter().flatten() { add(&mut r.extra, id, *n); }
            if left.is_some() && r.rounds == 0 && r.extra.is_empty() { continue; }
            if r.rounds > 0 { r.meetings = (meetings as f64 / r.rounds as f64) as f32; }
            if known > 0 { r.share = (shares / known as f64) as f32; }
            roles.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            r.different_roles = roles.len() as i32;
            roles.truncate(MAX_ROLES);
            r.roles = roles;
            r.killed_by = slices(all.iter().filter(|e| e.code == key && by_somebody(e)).map(|e| id_of(&e.killer_code)));
            r.victims = slices(all.iter().filter(|e| e.killer_code == key && by_somebody(e)).map(|e| id_of(&e.code)));
            t.rows.push(r);
        }
        t.expected = t.rows.len();
        t.titles = VALUES.iter().filter_map(|(id, value)| best(&t.rows, value).map(|(value, holders)| Title { id: *id, value, holders, ..Title::default() })).collect();
        t.titles.extend(nemesis(all.iter().filter(|e| by_somebody(e)).filter_map(|e| Some((id_of(&e.killer_code)?, id_of(&e.code)?)))));
        t.titles.sort_by_key(|t| t.id);
        t.more_titles = titles.iter().filter_map(|key| {
            let (value, holders) = best(&t.rows, |r| r.extra.iter().find(|x| x.0 == *key).map_or(0, |x| x.1))?;
            Some(Title { id: u8::MAX, value, holders, key: key.clone(), ..Title::default() })
        }).collect();
        t
    }
}

/// unix time of the end, code, name, team, role, won, reason, killer, meetings, kills, share, "id=n;id=n" (missing in old files)
fn parse(line: &str) -> Option<(i64, RoundEntry)> {
    let f: Vec<&str> = line.split('\t').collect();
    if f.len() < 11 { return None; }
    let number = |i: usize, or: i32| f[i].trim().parse().unwrap_or(or);
    let extra = f.get(11).unwrap_or(&"").split(';').filter_map(|p| { let (id, n) = p.rsplit_once('=')?; Some((id.to_string(), n.trim().parse().ok().filter(|n| *n > 0)?)) }).filter(|x| !x.0.is_empty());
    Some((f[0].trim().parse().ok()?, RoundEntry {
        code: f[1].into(), name: f[2].into(), team: f[3].trim().parse().unwrap_or(0), role: f[4].into(), won: f[5] == "1", reason: number(6, RoundEntry::SURVIVED),
        killer_code: f[7].into(), meetings: number(8, 0), kills: number(9, 0), share: f[10].trim().parse().unwrap_or(-1.0), extra: extra.collect(), ..RoundEntry::default()
    }))
}
fn line(end: i64, e: &RoundEntry) -> String {
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    let share = format!("{:.3}", e.share);
    let extra: Vec<_> = e.extra.iter().filter(|x| x.1 > 0).map(|(id, n)| format!("{id}={n}")).collect();
    format!("{end}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\r\n", clean(&e.code), clean(&e.name), e.team, clean(&e.role), e.won as u8, e.reason, clean(&e.killer_code),
        e.meetings, e.kills, share.trim_end_matches('0').trim_end_matches('.'), extra.join(";"))
}

// ---------------------------------------------------------------------------------------------- the table

/// The numbers of one player.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Row {
    pub id: u8,
    /// The last known name of a player who left, None for the others.
    pub left: Option<String>,
    pub rounds: i32, pub wins: i32, pub kills: i32,
    /// Crew, impostors, neutrals.
    pub team_rounds: [i32; 3], pub team_wins: [i32; 3],
    /// Meetings survived per round.
    pub meetings: f32,
    /// How much of a round he survives, -1 unknown.
    pub share: f32,
    pub ends: [i32; 6],
    pub roles: Counts,
    pub killed_by: Vec<(u8, i32)>, pub victims: Vec<(u8, i32)>,
    // only for the titles, not sent
    pub extra: Counts, pub different_roles: i32,
}
/// `key`, `name` and `text` only for titles without a number (from other mods and the two of the session statistics).
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Title { pub id: u8, pub value: i32, pub holders: Vec<u8>, pub key: String, pub name: String, pub text: String }
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Table { pub seq: u8, pub session_rounds: i32, pub expected: usize, pub rows: Vec<Row>, pub titles: Vec<Title>, pub more_titles: Vec<Title> }
impl Table {
    pub fn complete(&self) -> bool { self.rows.len() >= self.expected }
    pub fn row(&self, id: u8) -> Option<&Row> { self.rows.iter().find(|r| r.id == id) }
    pub fn all_titles(&self) -> impl Iterator<Item = &Title> { self.titles.iter().chain(&self.more_titles) }
}

/// The titles with a number, 0: does not take part. Serial killer, survivor, lucky charm, unlucky, chatterbox, most wanted,
/// (6: nemesis), allrounder, mastermind.
const VALUES: [(u8, fn(&Row) -> i32); 8] = [
    (0, |r| r.kills),
    (1, |r| if r.rounds >= 2 { round(r.share * 100.0) } else { 0 }),
    (2, |r| if r.rounds >= 3 { percent(r.wins, r.rounds) } else { 0 }),
    (3, |r| r.ends[KILLED] + r.ends[GUESSED] + r.ends[OTHER]),
    (TALKER, |r| if r.rounds >= 2 { round(r.meetings * 100.0) } else { 0 }),
    (5, |r| r.ends[VOTED]),
    (7, |r| if r.different_roles >= 2 { r.different_roles } else { 0 }),
    (8, |r| r.team_wins[1]),
];
/// The highest value and at most three players who have it, those with more rounds first.
fn best(rows: &[Row], value: impl Fn(&Row) -> i32) -> Option<(i32, Vec<u8>)> {
    let max = rows.iter().map(&value).max().filter(|m| *m > 0)?;
    let mut holders: Vec<&Row> = rows.iter().filter(|r| value(r) == max).collect();
    holders.sort_by_key(|r| (-r.rounds, r.id));
    Some((max, holders.iter().take(3).map(|r| r.id).collect()))
}
/// Who killed the same player most often (at least twice): killer and victim.
fn nemesis(kills: impl Iterator<Item = (u8, u8)>) -> Option<Title> {
    let mut pairs: Vec<((u8, u8), i32)> = Vec::new();
    for k in kills { match pairs.iter_mut().find(|p| p.0 == k) { Some(p) => p.1 += 1, None => pairs.push((k, 1)) } }
    // the first one of equals
    let ((killer, victim), value) = pairs.into_iter().rev().max_by_key(|p| p.1).filter(|p| p.1 >= 2)?;
    Some(Title { id: NEMESIS, value, holders: vec![killer, victim], ..Title::default() })
}
/// How often each opponent, the biggest first. Those without a row and the smallest ones become "others".
fn slices(ids: impl Iterator<Item = Option<u8>>) -> Vec<(u8, i32)> {
    let mut n = BTreeMap::new();
    for id in ids { *n.entry(id.unwrap_or(OTHERS)).or_insert(0) += 1; }
    let mut others = n.remove(&OTHERS).unwrap_or(0);
    let mut list: Vec<_> = n.into_iter().collect();
    list.sort_by_key(|x| (-x.1, x.0));
    others += list.drain(list.len().min(MAX_SLICES - 1)..).map(|x| x.1).sum::<i32>();
    if others > 0 { list.push((OTHERS, others)); }
    list
}

#[cfg(test)]
pub mod tests {
    use super::*;
    pub const NOW: i64 = 1_800_000_000;
    fn e(code: &str, role: &str, team: u8, reason: i32, killer: &str) -> RoundEntry {
        RoundEntry { code: code.into(), name: code.to_uppercase(), role: role.into(), team, reason, killer_code: killer.into(), meetings: 2, share: 0.5, ..RoundEntry::default() }
    }
    /// Three rounds: a kills b every time, c was only there once and dropped out of the last one, d left the lobby.
    pub fn book() -> Book {
        let mut b = Book { loaded: true, ..Book::new() };
        for i in 0..3 {
            let mut l = vec![e("a", ["Vampire", "Vampire", "Morphling"][i], 1, RoundEntry::SURVIVED, ""), e("b", "Medic", 0, Reason::Kill.0, "a"), e("d", "Jester", 2, Reason::Exile.0, "")];
            l[0].kills = 1;
            if i < 2 { l.push(e("c", "Sheriff", 0, if i == 0 { Reason::Kill.0 } else { Reason::Disconnect.0 }, "c")); }
            let end = NOW - 3000 + i as i64 * 900;
            b.captured(end - 600, end, l);
            assert_eq!(b.finish(&["A".into()], NOW).map(|f| f.0), Some(0));
        }
        b
    }
    pub fn here() -> Vec<(String, u8)> { vec![("a".into(), 3), ("b".into(), 1), ("a".into(), 9), (String::new(), 4), ("c".into(), 0)] }

    #[test]
    fn file() {
        let old = "1799999000\tpuid:x\tMax\t1\tVampire\t1\t1\t\t2\t3\t0.25\r\nrubbish\n1799999000\tcode\tBen\tx\tMedic\t0\t-1\tpuid:x\t\tz\t-1\tuts.shielded=2;a=b=3;c=0;=4\n1799000000\ta\tb\t0\tc\t0\t0\t\t0\t0\t1\n";
        let mut b = Book::new();
        assert_eq!(b.read(old, NOW), "loaded 1 round(s), 1 player-round(s) older than 24 h left out.");
        let l = &b.rounds[0].entries;
        assert_eq!((l[0].team, l[0].won, l[0].reason, l[0].meetings, l[0].kills, l[0].share), (1, true, 1, 2, 3, 0.25));
        assert_eq!((l[1].team, l[1].won, l[1].reason, l[1].kills, l[1].share), (0, false, RoundEntry::SURVIVED, 0, -1.0));
        assert_eq!(l[1].extra, [("uts.shielded".to_string(), 2), ("a=b".to_string(), 3)]);
        let text = b.write();
        assert!(text.starts_with("1799999000\tpuid:x\tMax\t1\tVampire\t1\t1\t\t2\t3\t0.25\t\r\n"));
        let mut again = Book::new();
        again.read(&text, NOW);
        assert_eq!(again.write(), text);
        assert_eq!(b.read(old, NOW + 7000), "loaded 0 round(s), 1 player-round(s) older than 24 h left out, last round 133 min ago - new session, 1 round(s) dropped.");
    }
    #[test]
    fn table() {
        let mut b = book();
        b.count("b".into(), "x", 2);
        b.count("b".into(), "x", -5);
        b.count("c".into(), "x", 4);
        let t = b.table(NOW, &here(), &["y".into(), "x".into()]);
        assert_eq!((t.session_rounds, t.complete(), t.rows.iter().map(|r| r.id).collect::<Vec<_>>()), (3, true, vec![3, 1, 0, LEFT]));
        let (a, c, d) = (&t.rows[0], &t.rows[2], &t.rows[3]);
        assert_eq!((a.rounds, a.wins, a.team_wins, a.kills, a.ends[SURVIVED], a.victims.clone()), (3, 3, [0, 3, 0], 3, 3, vec![(1, 3)]));
        assert_eq!(a.roles, [("Vampire".to_string(), 2), ("Morphling".to_string(), 1)]);
        assert_eq!((c.rounds, c.ends[OWN_FAULT], c.killed_by.len(), c.left.clone()), (1, 1, 0, None));
        assert_eq!((d.left.as_deref(), d.ends[VOTED], d.share), (Some("D"), 3, 0.5));
        let titles: Vec<_> = t.titles.iter().map(|t| (t.id, t.value, t.holders.clone())).collect();
        assert_eq!(titles, [(0, 3, vec![3]), (1, 50, vec![1, 3, LEFT]), (2, 100, vec![3]), (3, 3, vec![1]), (TALKER, 200, vec![1, 3, LEFT]), (5, 3, vec![LEFT]), (NEMESIS, 3, vec![3, 1]), (7, 2, vec![3]), (8, 3, vec![3])]);
        assert_eq!(t.more_titles, [Title { id: 255, value: 4, holders: vec![0], key: "x".into(), ..Title::default() }]);
        assert_eq!(b.table(NOW + SESSION_GAP, &here(), &[]).session_rounds, 0, "the session is over");
    }
    #[test]
    fn rounds() {
        let mut b = book();
        assert!(b.rename("a", "puid:1") && !b.rename("a", "puid:1"));
        assert_eq!(b.table(NOW, &[("puid:1".into(), 7), ("b".into(), 1)], &[]).row(1).map(|r| r.killed_by.clone()), Some(vec![(7, 3)]));
        assert!(b.first_shield("a") && !b.first_shield("a"));
        b.count("b".into(), "x", 1);
        b.captured(NOW + 9000, NOW + 9600, vec![e("b", "Medic", 0, RoundEntry::SURVIVED, "")]);
        assert_eq!(b.finish(&[], NOW + 9600), Some((3, [1, 0, 1])));
        assert_eq!((b.rounds[0].entries[0].extra.clone(), b.waiting.len(), b.is_waiting()), (vec![("x".to_string(), 1)], 0, false));
    }
    #[test]
    fn opponents() {
        let ids = [1u8, 1, 1, 2, 2, 3, 3, 4, 5, 6, 7, 8].into_iter().map(Some).chain([None]);
        assert_eq!(slices(ids), [(1, 3), (2, 2), (3, 2), (4, 1), (5, 1), (6, 1), (OTHERS, 3)]);
        assert_eq!(nemesis([(1, 2), (3, 4), (3, 4), (1, 2)].into_iter()).map(|t| t.holders), Some(vec![1, 2]));
        assert_eq!(nemesis([(1, 2), (3, 4)].into_iter()), None);
        assert_eq!([2.25, 2.35, 0.04, 3.0].map(tenth), ["2.3", "2.4", "0.0", "3.0"]);
    }
}
