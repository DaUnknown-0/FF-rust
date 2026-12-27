//! Who joins the group for the first time cannot be killed before the first meeting of that round. The host remembers the
//! keys of all who have played with them, decides at the start of a round and sends the ids. Module 242.
//! Not covered on purpose: a Lover dies with the other Lover.
use crate::shield::{Ids, Shield, Start, DURING_MEETING};
use crate::shield_notice::{self, Kind as Notice};
use crate::{chase_mode, living, tick_now, window};
use ff_base::prelude::*;
use std::collections::BTreeSet;

const MODULE: u8 = 242;
pub const COLOR: Color = Color::rgb(1.0, 205.0 / 255.0, 40.0 / 255.0);
pub static LIST: Shield = Shield::new(MODULE, 1);
pub static START: Start = Start::new();
static ON: Opt = Opt::new();
pub static NOTIFY: Opt = Opt::new();
static MEETING: Opt = Opt::new();
pub fn create_options() {
    ON.on_off(1380, Kind::General, "Protect Players New To This Session", false, With::HEADER);
    let under = With { parent: Some(ON.opt()), ..With::NONE };
    NOTIFY.on_off(1381, Kind::General, "Tell The Killer Why The Kill Failed", true, under);
    MEETING.choice(1382, Kind::General, "Shield During The First Meeting", &DURING_MEETING, under);
    ON.title("uts.newcomershield.option_name");
    NOTIFY.title("uts.newcomershield.option_notify");
    MEETING.title("uts.newcomershield.option_meeting");
    MEETING.values(&["uts.newcomershield.option_meeting_values"]);
}
pub fn survives_meeting() -> bool { MEETING.sel() > 0 }
pub fn state() -> ports::ShieldState { crate::shield::state(&LIST, &MEETING) }

// ---------------------------------------------------------------------------------------------- who is new

/// The host's memory. The first round of a session shields nobody by itself: that is the regular group coming together.
struct Book { seen: BTreeSet<String>, marked: BTreeSet<String>, excluded: BTreeSet<String>, had_round: bool }
static BOOK: MainCell<RefCell<Book>> = MainCell::new(RefCell::new(Book { seen: BTreeSet::new(), marked: BTreeSet::new(), excluded: BTreeSet::new(), had_round: false }));
impl Book {
    /// The host's word comes before the rule.
    fn is_new(&self, key: &str) -> bool { !self.excluded.contains(key) && (self.marked.contains(key) || (self.had_round && !self.seen.contains(key))) }
}
fn would_shield(p: PlayerControl) -> bool { let k = people::key(p); !k.is_empty() && ON.bool() && BOOK.borrow().is_new(&k) }
fn is_marked(p: PlayerControl) -> bool { BOOK.borrow().marked.contains(&people::key(p)) }
/// The button in the panel: a protected player becomes excluded, any other marked.
fn toggle(p: PlayerControl) {
    let key = people::key(p);
    if key.is_empty() { return; }
    let on = would_shield(p);
    let b = &mut *BOOK.borrow_mut();
    let (from, to) = if on { (&mut b.marked, &mut b.excluded) } else { (&mut b.excluded, &mut b.marked) };
    from.remove(&key);
    to.insert(key);
}
fn rename(old: &str, new: &str) -> bool {
    let b = &mut *BOOK.borrow_mut();
    let mut any = false;
    for set in [&mut b.seen, &mut b.marked, &mut b.excluded] { if set.remove(old) { set.insert(new.into()); any = true; } }
    if any { save(b); }
    any
}

// A crash or a quick restart must not make everybody new again: the file carries the time, written every 30 seconds, and
// counts for ten minutes. Lines: time, "1" after the first round, then the keys.
fn file() -> std::path::PathBuf { host::path(host::Dir::Config).join("UTSNewcomerShield.state") }
fn write(b: &Book, t: &kit::Clock) -> String {
    let mut s = format!("{}T{}.{:03}0000Z\n{}\n", t.date(), t.time(), t.milli, b.had_round as u8);
    for k in &b.seen { s += &people::no_control(k); s.push('\n'); }
    s
}
/// The seconds since 1970 and the rest of the book.
fn read(s: &str) -> Option<(i64, bool, Vec<&str>)> {
    let mut lines = s.trim_start_matches('\u{feff}').lines();
    let (time, round) = (lines.next()?, lines.next()?);
    let n = |a: usize, b: usize| time.get(a..b)?.parse::<u16>().ok();
    let t = kit::Clock { year: n(0, 4)?, month: n(5, 7)?, day: n(8, 10)?, hour: n(11, 13)?, minute: n(14, 16)?, second: n(17, 19)?, milli: 0 };
    Some((t.seconds(), round == "1", lines.filter(|l| !l.trim().is_empty()).collect()))
}
fn save(b: &Book) { if let Err(e) = std::fs::write(file(), write(b, &kit::Clock::utc())) { warning!("[NewcomerShield] state save failed: {e}"); } }
fn restore() {
    let Ok(text) = std::fs::read_to_string(file()) else { return };
    let Some((time, round, keys)) = read(&text) else { return };
    let age = kit::Clock::utc().seconds() - time;
    if !(-300..=600).contains(&age) { info!("[NewcomerShield] stored session is {:.1} min old - starting fresh.", age as f32 / 60.0); return; }
    info!("[NewcomerShield] session restored ({} known player(s), heartbeat {age}s old) - a crash or quick restart does not re-shield anyone.", keys.len());
    let mut b = BOOK.borrow_mut();
    b.had_round = round;
    b.seen.extend(keys.into_iter().map(String::from));
}

// ---------------------------------------------------------------------------------------------- the list

on_load! {
    rpc::register(MODULE, receive);
    restore();
    people::register_store("NewcomerShield", rename);
    people::register_store("DeathTimeHistory", crate::death_time_history::rename);
    people::register_store("SessionStats", ports::rename_stats_key);
    menu::add("uts.newcomershield", 10, || now::in_lobby_screen() && now::am_host() && ON.bool(), || trf("uts.newcomershield.lobby_button", &[&PREVIEW.get().len()]), ui::GREEN, click);
    menu::badge("uts.newcomershield", || BY_RULE.get());
}
fn receive(r: MessageReader, sender: PlayerControl) {
    match r.ReadByte() {
        0 => { let ids = Ids::read(r); if net::require_host(sender, "NewcomerShield.SetShields") { apply(ids); } }
        1 => if net::require_host(sender, "NewcomerShield.Clear") { apply_clear(); },
        _ => {}
    }
}
fn send(ids: Ids) { LIST.send(ids); apply(ids); }
fn send_clear() { LIST.send_clear(); apply_clear(); }
fn apply(ids: Ids) {
    LIST.set(ids);
    for id in ids.iter() { ports::count_shield(id); }
    shield_notice::arrived(Notice::Newcomer, ids);
    if !ids.is_empty() { info!("[NewcomerShield] {} player(s) shielded until the first meeting.", ids.len()); }
}
fn apply_clear() { if LIST.active() { LIST.set(Ids::NONE); info!("[NewcomerShield] shield list cleared by the host."); } }
fn end() { if LIST.active() { if now::am_host() { send_clear(); } else { LIST.set(Ids::NONE); } } }

// ---------------------------------------------------------------------------------------------- the round

static MEETING_SEEN: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
static HEARTBEAT: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
pub fn tick() {
    people::migrate(false);
    let t = engine::real_time();
    if t >= HEARTBEAT.get() && !BOOK.borrow().seen.is_empty() { HEARTBEAT.set(t + 30.0); save(&BOOK.borrow()); }
    if !now::in_round() {
        START.reset();
        if now::am_host() && now::lobby_screen().is_some() && rpc::can_send() { preview(); }
        return;
    }
    // Either it ends when the meeting opens, or when this one meeting with its exile is over.
    if if survives_meeting() { MEETING_SEEN.get() && !now::meeting_or_exile() } else { now::meeting() } { end(); }
    if START.due(|| ON.bool()) { assign(); }
}
pub fn meeting_starts() { MEETING_SEEN.set(true); if !survives_meeting() { end(); } }
pub fn reset() { LIST.set(Ids::NONE); MEETING_SEEN.set(false); PREVIEW.set(Ids::NONE); }
/// The host's marks belong to the lobby they were made in.
pub fn new_lobby() { let mut b = BOOK.borrow_mut(); b.marked.clear(); b.excluded.clear(); }

fn assign() {
    if chase_mode() { return; }
    people::migrate(true);
    let players: Vec<_> = now::players().into_iter().filter(|p| living(*p)).map(|p| (p.PlayerId(), people::key(p), people::kind(p))).filter(|p| !p.1.is_empty()).collect();
    let mut b = BOOK.borrow_mut();
    let first = !b.had_round;
    let ids: Ids = players.iter().filter(|p| b.is_new(&p.1)).map(|p| p.0).collect();
    // Playing this round counts as having been here, and the host's marks were for this round.
    for (_, key, _) in &players { b.marked.remove(key); b.excluded.remove(key); b.seen.insert(key.clone()); }
    b.had_round = true;
    save(&b);
    drop(b);
    let count = |k| players.iter().filter(|p| p.2 == k).count();
    info!("[NewcomerShield] round start{}: {} player(s) with a PUID, {} on the friend code only, {} on the name fallback, {} to shield.",
        if first { " (first round, grace - automatic rule off)" } else { "" }, count(people::KeyKind::Puid), count(people::KeyKind::FriendCode), count(people::KeyKind::Name), ids.len());
    if !ids.is_empty() { send(ids); }
}

/// Lobby: who would be shielded, for the outlines, the menu and the badge (without the ones the host has marked).
static PREVIEW: MainCell<Cell<Ids>> = MainCell::new(Cell::new(Ids::NONE));
static BY_RULE: MainCell<Cell<i32>> = MainCell::new(Cell::new(0));
fn preview() {
    let new: Vec<_> = if ON.bool() { here().into_iter().filter(|p| would_shield(*p)).collect() } else { Vec::new() };
    BY_RULE.set(new.iter().filter(|p| !is_marked(**p)).count() as i32);
    let ids: Ids = new.iter().map(|p| p.PlayerId()).collect();
    if PREVIEW.replace(ids) == ids { return; }
    if ids.is_empty() { send_clear(); } else { send(ids); }
}
fn here() -> Vec<PlayerControl> { now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected())).collect() }

// ---------------------------------------------------------------------------------------------- the panel of the host

const PANEL: &str = "UTSNewcomerShieldUI";
fn click() { if window::is_open(PANEL) { window::close(); } else { open(); } }
fn open() {
    window::open(PANEL, |root| {
        const TOP: f32 = 128.0;
        let players = here();
        let (panel, step) = window::panel(root, 860.0, TOP, 340.0, players.len(), "uts.newcomershield.title", "uts.newcomershield.subtitle");
        for (i, p) in players.into_iter().enumerate() {
            let h = step - 6.0;
            let row = ui::row(panel, -TOP - i as f32 * step, h, window::INSET, ui::FIELD);
            let dot = (h - 10.0).min(18.0);
            ui::place(ui::image(row, "Dot", ui::circle(), now::color(p)).gameObject(), ui::TOP_LEFT, v2(14.0, -(h - dot) / 2.0), v2(dot, dot));
            window::name(row, &people::name(p), Color::WHITE, 14.0 + dot + 10.0, 280.0, h - 6.0, 300.0, p.PlayerId());
            let on = would_shield(p);
            let state = if !on { "uts.newcomershield.state_known" } else if is_marked(p) { "uts.newcomershield.state_manual" } else { "uts.newcomershield.state_new" };
            window::text(row, &tr(state), 14.0, if on { ui::GOOD } else { ui::MUTED }, 330.0, 270.0);
            let (text, color) = if on { ("uts.newcomershield.btn_unprotect", ui::RED) } else { ("uts.newcomershield.btn_protect", ui::GREEN) };
            window::button(row, &tr(text), -10.0, 190.0, step, color, move || { toggle(p); tick_now(); open(); });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn book(seen: &[&str], had_round: bool) -> Book { Book { seen: seen.iter().map(|s| s.to_string()).collect(), marked: BTreeSet::new(), excluded: BTreeSet::new(), had_round } }
    #[test]
    fn state_file() {
        let t = kit::Clock { year: 2026, month: 12, day: 27, hour: 13, minute: 5, second: 9, milli: 7 };
        let text = write(&book(&["puid:b", "name:a"], true), &t);
        assert_eq!(text, "2026-12-27T13:05:09.0070000Z\n1\nname:a\npuid:b\n");
        assert_eq!(read(&text), Some((t.seconds(), true, vec!["name:a", "puid:b"])));
        // as the C# mod wrote it
        assert_eq!(read("\u{feff}2026-12-27T13:05:09.1234567Z\r\n0\r\n\r\ncode#1\r\n"), Some((t.seconds(), false, vec!["code#1"])));
        assert_eq!(read("2026-12-27"), None);
        assert_eq!(read("nonsense\n1\n"), None);
    }
    #[test]
    fn who_is_new() {
        let mut b = book(&["old"], false);
        assert!(!b.is_new("x"), "first round of a session");
        b.marked.insert("old".into());
        assert!(b.is_new("old"));
        b.had_round = true;
        assert!(b.is_new("x"));
        b.excluded.extend(["x".to_string(), "old".into()]);
        assert!(!b.is_new("x") && !b.is_new("old"));
    }
}
