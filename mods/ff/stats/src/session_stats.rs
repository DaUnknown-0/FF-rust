//! The statistics of the evening for everybody: every client records its rounds, the lobby shows the numbers of the host.
//! Rounds come in when the game ends; the winners are only known when the end screen is built. Other mods add titles and
//! count for them through the AppDomain ("UTS.SessionStats.AddTitle", "UTS.SessionStats.Count").
use crate::session_book::{Book, Table};
use crate::{session_stats_ui as ui_, session_wire as wire};
use ff_base::prelude::*;
use ports::Round;
use std::rc::Rc;

pub static ON: Opt = Opt::new();
pub fn create_options() {
    ON.on_off(1395, Kind::General, "Session Statistics In The Lobby", true, With::HEADER);
    ON.title("uts.sessionstats.option_name");
}
const MODULE: u8 = 238;
const SHIELDED: &str = "uts.shielded";
const SHARPSHOOTER: &str = "uts.sharpshooter";

// ---------------------------------------------------------------------------------------------- the rounds

static BOOK: MainCell<RefCell<Book>> = MainCell::new(RefCell::new(Book::new()));
/// The file is there but could not be read (a virus scanner, for example): writing it would drop the rest of the evening.
static LOCKED: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
fn file() -> std::path::PathBuf { host::path(host::Dir::Config).join("UTSSessionStats.txt") }
fn utc() -> i64 { kit::Clock::utc().seconds() }
/// Works with the rounds, which are read from the file the first time.
fn book<R>(f: impl FnOnce(&mut Book) -> R) -> R {
    let mut b = BOOK.borrow_mut();
    if !b.loaded {
        b.loaded = true;
        match std::fs::read(file()) {
            Ok(d) => info!("[SessionStats] {}", b.read(&String::from_utf8_lossy(&d), utc())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => { LOCKED.set(true); warning!("[SessionStats] load failed: {e} (the file is left untouched this session)"); }
        }
    }
    f(&mut b)
}
fn save(b: &Book) {
    if LOCKED.get() { return; }
    let tmp = file().with_extension("txt.tmp");
    if let Err(e) = std::fs::write(&tmp, b.write()).and_then(|_| std::fs::rename(&tmp, file())) { warning!("[SessionStats] save failed: {e}"); }
}
pub fn rename_key(old: &str, new: &str) -> bool { book(|b| b.rename(old, new) && { save(b); true }) }
pub fn round_captured(r: &Round) { if !r.entries.is_empty() { BOOK.borrow_mut().captured(r.start, r.end, r.entries.clone()); } }
pub fn clear_round_counts() { BOOK.borrow_mut().clear_counts() }

// First of all: the end screen of others may change what is shown, not who has won.
patch! { END_SCREEN = EndGameManager::M_SetEverythingUp, (this: EndGameManager); prefix @FIRST { finish(); Run } }
fn finish() {
    if !BOOK.borrow().is_waiting() { return; }
    // while the Bug of Unknown's Collection wins, the game's list still holds the team he robbed
    let winners = guard(|| match host::data("UC.EndGame.SoleWinner").as_text().filter(|s| !s.is_empty()) {
        Some(one) => vec![one],
        None => EndGameResult::CachedWinners().iter().filter(|w| !w.is_null()).map(|w| w.PlayerName().to_string()).filter(|n| !n.is_empty()).collect(),
    });
    let winners = match winners { Ok(w) => w, Err(e) => { BOOK.borrow_mut().drop_pending(); return warning!("[SessionStats] winner list not readable ({e}) - round not recorded."); } };
    book(|b| {
        let Some((dropped, [players, won, rounds])) = b.finish(&winners, utc()) else { return };
        save(b);
        if dropped > 0 { info!("[SessionStats] no round for over 120 min - new session, {dropped} old round(s) dropped."); }
        info!("[SessionStats] round recorded: {players} player(s), {won} winner(s), {rounds} round(s) in this session.");
    });
}

// ---------------------------------------------------------------------------------------------- titles by counting

/// `name` is the heading, `value` the line under it. None when the other mod fails to answer.
struct Words { id: String, order: i32, name: Box<dyn Fn() -> Option<String>>, value: Box<dyn Fn(i32) -> Option<String>> }
static WORDS: MainCell<RefCell<Vec<Rc<Words>>>> = MainCell::new(RefCell::new(Vec::new()));
fn clean(id: &str) -> String { id.replace(['\t', '\n', '\r', ';', '='], "").trim().into() }
fn add_title(id: &str, order: i32, name: impl Fn() -> Option<String> + 'static, value: impl Fn(i32) -> Option<String> + 'static) {
    let id = clean(id);
    if id.is_empty() { return; }
    let mut w = WORDS.borrow_mut();
    w.retain(|x| x.id != id);
    info!("[SessionStats] title '{id}' added by another plugin ({} in all).", w.len() + 1);
    w.push(Rc::new(Words { id, order, name: Box::new(name), value: Box::new(value) }));
    w.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.id.cmp(&b.id)));
}
fn words(id: &str) -> Option<Rc<Words>> { WORDS.borrow().iter().find(|w| w.id == id).cloned() }
/// The words of a title in the language of this client. None: the mod it belongs to is not here.
pub fn title_name(id: &str) -> Option<String> { let w = words(id)?; guard(|| (w.name)()).ok().flatten() }
pub fn title_value(id: &str, n: i32) -> Option<String> { let w = words(id)?; guard(|| (w.value)(n)).ok().flatten() }

/// Counts for a player under a title. Every client counts, the numbers of the host are shown.
fn count(id: &str, player: u8, n: i32) {
    let id = clean(id);
    if id.is_empty() || n == 0 || !now::in_round() { return; }
    let Some(key) = now::player(player).map(people::key).filter(|k| !k.is_empty()) else { return };
    BOOK.borrow_mut().count(key, &id, n);
}
/// A shield was given to a player. Only the list at the start of the round counts, in the lobby it is a preview.
pub fn count_shield(player: u8) {
    if !now::in_round() || now::lobby() { return; }
    let Some(key) = now::player(player).map(people::key).filter(|k| !k.is_empty()) else { return };
    if BOOK.borrow_mut().first_shield(&key) { count(SHIELDED, player, 1); }
}
/// A shot of a guesser: right when the guessed player dies, wrong when he dies himself.
pub fn guess(killer: u8, dying: u8, guessed: u8) { if killer != dying && dying == guessed && !now::lobby() { count(SHARPSHOOTER, killer, 1); } }

on_load! {
    let text = |s: Str| if s.is_null() { None } else { Some(s.to_string()) };
    host::set_data("UTS.SessionStats.AddTitle", &net_fn!("System.Action{string,int,System.Func{string},System.Func{int,string}}", |id: Str, order: i32, name: Managed, value: Managed| {
        if id.is_null() || name.is_null() { return; }
        add_title(&id.to_string(), order,
            move || text(thunk!("call|System.Func{string}|Invoke" => Str, &name => &Managed)),
            move |n| if value.is_null() { None } else { text(thunk!("call|System.Func{int,string}|Invoke" => Str, &value => &Managed, n => i32)) });
    }));
    host::set_data("UTS.SessionStats.Count", &net_fn!("System.Action{string,byte,int}", |id: Str, player: u8, n: i32| { if !id.is_null() { count(&id.to_string(), player, n); } }));
    for (id, order, key) in [(SHIELDED, 50, "shielded"), (SHARPSHOOTER, 51, "sharpshooter")] {
        add_title(id, order, move || Some(tr(&format!("uts.sessionstats.title_{key}_name"))), move |n| Some(trf(&format!("uts.sessionstats.title_{key}_value"), &[&n])));
    }
    rpc::register(MODULE, receive);
}

// ---------------------------------------------------------------------------------------------- the table of the host

/// What the last table was made from: version of the rounds, session running, who is here.
type Source = (u32, bool, Vec<(String, u8)>);
struct Net { table: RefCell<Option<Rc<Table>>>, arriving: RefCell<Option<Table>>, sent: RefCell<Option<Source>>, sent_at: Cell<f32>, requested: Cell<bool>, next: Cell<f32>, seq: Cell<u8> }
static NET: MainCell<Net> = MainCell::new(Net { table: RefCell::new(None), arriving: RefCell::new(None), sent: RefCell::new(None), sent_at: Cell::new(-100.0), requested: Cell::new(false), next: Cell::new(0.0), seq: Cell::new(0) });

/// The numbers to show. A new table is another `Rc`.
pub fn table() -> Option<Rc<Table>> { NET.table.borrow().clone() }
/// The numbers of the last lobby are not valid any more.
pub fn new_lobby() { NET.table.take(); NET.arriving.take(); NET.sent.take(); }

/// The host sends when a round or the players changed, and when somebody asked: once for all who asked since the last time.
pub fn tick() {
    let t = engine::real_time();
    if t < NET.next.get() { return; }
    NET.next.set(t + 1.0);
    if !now::am_host() || !now::in_lobby_screen() || !ON.bool() { return; }
    let here: Vec<_> = now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected())).map(|p| (people::key(p), p.PlayerId())).collect();
    let source: Source = book(|b| (b.version, !b.over(utc()), here));
    if NET.sent.borrow().as_ref() == Some(&source) && (!NET.requested.get() || t - NET.sent_at.get() < 2.0) { return; }
    NET.requested.set(false);
    NET.sent_at.set(t);
    let titles: Vec<String> = WORDS.borrow().iter().map(|w| w.id.clone()).collect();
    let mut table = book(|b| b.table(utc(), &source.2, &titles));
    NET.sent.replace(Some(source));
    for x in &mut table.more_titles {
        x.name = title_name(&x.key).unwrap_or_else(|| x.key.clone());
        x.text = title_value(&x.key, x.value).unwrap_or_else(|| x.value.to_string());
    }
    // right after joining there is nobody to send as; the table stays here
    if rpc::can_send() {
        NET.seq.set(NET.seq.get().wrapping_add(1));
        table.seq = NET.seq.get();
        if let Err(e) = guard(|| for m in wire::encode(&table) { send(&m); }) { warning!("[SessionStats] send failed: {e}"); }
    }
    NET.table.replace(Some(Rc::new(table)));
}
fn send(message: &[u8]) { rpc::send(MODULE, |w| for b in message { w.Write_Byte(*b); }) }
/// Fresh numbers, please.
pub fn request() { if now::am_host() { NET.requested.set(true); NET.next.set(0.0); crate::tick_now(); } else { send(&[wire::REQUEST]); } }
/// The host opens the titles of the evening for everybody.
pub fn send_ceremony() { if now::am_host() { send(&[wire::CEREMONY]); ui_::open_ceremony(); } }

fn receive(r: MessageReader, sender: PlayerControl) {
    let mut p = match payload::Payload::peek(r) { Ok(p) => p, Err(e) => return warning!("[SessionStats] message refused: {e}") };
    match p.rest().first() {
        None => {}
        Some(&wire::REQUEST) => if now::am_host() { NET.requested.set(true); },
        Some(&wire::CEREMONY) => if net::require_host(sender, "SessionStats.Ceremony") { ui_::open_ceremony(); },
        Some(_) => {
            if !net::require_host(sender, "SessionStats.Table") { return; }
            let done = wire::decode(&mut NET.arriving.borrow_mut(), &mut p);
            match done { Ok(true) => { NET.table.replace(NET.arriving.take().map(Rc::new)); } Ok(false) => {} Err(e) => warning!("[SessionStats] message refused: {e}") }
        }
    }
}
