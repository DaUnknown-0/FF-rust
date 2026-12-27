//! The lobby votes on the next skin. The author starts it from his notes window; everybody who has the mod gets a small panel.
//! The choices come from skinvote.txt (one per line, # for remarks), without that file from the newest skin wishes.
use crate::net::{in_lobby, send, Message};
use crate::store::{json_text, new_id, unix_now, Note};
use crate::text::{fmt, get, plain};
use crate::{module, multipart::cut, owner};
use ff_base::prelude::*;
use kit::Json;
use std::collections::HashMap;
use std::io::Write;

pub const MAX_OPTIONS: usize = 4;
pub const MAX_OPTION: usize = 60;
const SECONDS: u8 = 40;
const SKIN: u8 = 5;

/// On the author's side.
struct Running { id: String, options: Vec<String>, ends: f32, votes: HashMap<String, u8> }
#[derive(Default)]
struct Shown { id: Option<String>, options: Vec<String>, ends: f32, mine: Option<usize> }
struct View { root: Gc<GameObject>, buttons: Vec<(Gc<GameObject>, Gc<TextMeshProUGUI>)>, left: Gc<TextMeshProUGUI> }
#[derive(Default)]
struct State { running: RefCell<Option<Running>>, shown: RefCell<Shown>, view: RefCell<Option<View>>, ticking: Cell<bool> }
static S: MainCell<std::cell::LazyCell<State>> = MainCell::new(std::cell::LazyCell::new(State::default));

// ---- author ----

pub fn start() {
    if !owner::is_me() { return; }
    let no = |key, seconds| toast::show(get(key), ui::WARN, seconds);
    if !in_lobby() { return no("vote.lobby", 3.0); }
    if S.running.borrow().is_some() { return no("vote.running", 3.0); }
    let options = module::with(|d| match std::fs::read(d.store.dir.join("skinvote.txt")) {
        Ok(b) => from_file(&String::from_utf8_lossy(&b)),
        Err(e) => { if e.kind() != std::io::ErrorKind::NotFound { warning!("[Feedback] skinvote.txt unreadable: {e}"); } from_wishes(d.store.read_inbox()) }
    }).unwrap_or_default();
    if options.len() < 2 { return no("vote.few", 4.0); }
    let id = new_id();
    info!("[Feedback] skin vote {id} started: {}", options.join(" | "));
    send(-1, &Message::Vote { id: id.clone(), seconds: SECONDS, options: options.clone() });
    *S.running.borrow_mut() = Some(Running { id: id.clone(), options: options.clone(), ends: engine::real_time() + SECONDS as f32, votes: HashMap::new() });
    show(id, SECONDS, options);
}
fn from_file(text: &str) -> Vec<String> { text.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).take(MAX_OPTIONS).map(|l| cut(l, MAX_OPTION)).collect() }
fn from_wishes(mut notes: Vec<Note>) -> Vec<String> {
    notes.retain(|n| n.category == SKIN);
    notes.sort_by_key(|n| std::cmp::Reverse(n.received));
    let mut list: Vec<String> = Vec::new();
    for n in notes {
        let s = cut(n.text.replace('\n', " ").trim(), MAX_OPTION);
        if !s.is_empty() && !list.contains(&s) { list.push(s); }
        if list.len() == MAX_OPTIONS { break; }
    }
    list
}
pub fn receive_choice(key: String, id: &str, choice: u8) {
    if let Some(r) = S.running.borrow_mut().as_mut() { if r.id == id && (choice as usize) < r.options.len() && engine::real_time() <= r.ends && !key.is_empty() { r.votes.insert(key, choice); } }
}
/// Votes per choice, and the first one with the most.
fn count(votes: impl Iterator<Item = u8>, options: usize) -> (Vec<u32>, Option<usize>) {
    let mut n = vec![0; options];
    for v in votes { n[v as usize] += 1; }
    let best = n.iter().copied().max().filter(|m| *m > 0);
    let winner = best.and_then(|b| n.iter().position(|x| *x == b));
    (n, winner)
}
fn finish(r: Running) {
    let (counts, winner) = count(r.votes.values().copied(), r.options.len());
    send(-1, &Message::Result { id: r.id.clone(), winner: winner.map_or(255, |w| w as u8), counts: counts.iter().map(|c| (*c).min(255) as u8).collect() });
    show_result(&r.id, winner, &counts);
    let number = winner.map_or(-1, |w| w as i32);
    let all = |sep: &str| counts.iter().map(u32::to_string).collect::<Vec<_>>().join(sep);
    let options = json_text(&Json::List(r.options.iter().map(|o| Json::from(o.as_str())).collect()), false);
    let line = format!("{{\"id\":\"{}\",\"at\":{},\"options\":{options},\"counts\":[{}],\"winner\":{number}}}\n", r.id, unix_now(), all(","));
    let saved = module::with(|d| std::fs::OpenOptions::new().create(true).append(true).open(d.store.dir.join("skinvotes.jsonl")).and_then(|mut f| f.write_all(line.as_bytes())));
    if let Some(Err(e)) = saved { warning!("[Feedback] skin vote result not saved: {e}"); }
    info!("[Feedback] skin vote {} over: {}, winner {number}", r.id, all("/"));
}

// ---- everybody ----

pub fn show(id: String, seconds: u8, options: Vec<String>) {
    if options.len() < 2 { return; }
    *S.shown.borrow_mut() = Shown { id: Some(id), options, ends: engine::real_time() + (seconds as f32).clamp(5.0, 120.0), mine: None };
    build();
    if let Some(r) = root() { r.SetActive(true); }
    refresh(true);
    if !S.ticking.replace(true) { task::spawn(async { while guard(tick).unwrap_or(true) { task::next_frame().await; } S.ticking.set(false); }); }
}
/// False once the panel is gone and no vote runs.
fn tick() -> bool {
    let (now, lobby) = (engine::real_time(), in_lobby());
    let over = S.running.borrow_mut().take_if(|r| now >= r.ends || !lobby);
    if let Some(r) = over { finish(r); }
    if S.shown.borrow().id.is_some() {
        // The round began, or the author left and no result came
        if !lobby || now > S.shown.borrow().ends + 8.0 { hide(); } else { refresh(false); }
    }
    S.shown.borrow().id.is_some() || S.running.borrow().is_some()
}
pub fn show_result(id: &str, winner: Option<usize>, counts: &[u32]) {
    let line = {
        let s = S.shown.borrow();
        if s.id.as_ref().is_some_and(|s| s != id) { return; }
        match winner.and_then(|w| Some((s.options.get(w)?, counts.get(w)?))) { Some((name, n)) => fmt("vote.result", &[&plain(name), n, &counts.iter().sum::<u32>()]), None => get("vote.none").into() }
    };
    toast::show(&line, ui::GOOD, 8.0);
    hide();
}
fn choose(i: usize) {
    let id = { let mut s = S.shown.borrow_mut(); if i >= s.options.len() { return; } let Some(id) = s.id.clone() else { return }; s.mine = Some(i); id };
    if owner::is_me() { receive_choice(owner::key_of(PlayerControl::LocalPlayer()), &id, i as u8); }
    else if let Some(a) = owner::find() { send(a.OwnerId(), &Message::Choice { id, choice: i as u8 }); }
    refresh(true);
}
fn root() -> Option<GameObject> { S.view.borrow().as_ref().and_then(|v| v.root.get().live()) }
fn hide() { S.shown.borrow_mut().id = None; if let Some(r) = root() { r.SetActive(false); } }
/// `all`: the choices as well, else only the seconds, and those only when they have changed.
fn refresh(all: bool) {
    static LAST: MainCell<Cell<i32>> = MainCell::new(Cell::new(-1));
    let (view, shown) = (S.view.borrow(), S.shown.borrow());
    let Some(v) = view.as_ref().filter(|v| v.root.get().alive()) else { return };
    let left = ((shown.ends - engine::real_time()).ceil() as i32).max(0);
    if LAST.replace(left) == left && !all { return; }
    for (i, (b, t)) in v.buttons.iter().enumerate() {
        if !all { break; }
        b.get().SetActive(i < shown.options.len());
        let Some(o) = shown.options.get(i) else { continue };
        ui::set_text(t.get(), o);
        ui::recolor(b.get(), if shown.mine == Some(i) { ui::TEAL_BRIGHT } else { ui::GREY });
    }
    let thanks = if shown.mine.is_some() { format!("{}  ·  ", get("vote.thanks")) } else { String::new() };
    ui::set_text(v.left.get(), &(thanks + &fmt("vote.left", &[&left])));
}
fn build() {
    if root().is_some() { return; }
    let root = ui::canvas("UnknownsFeedbackSkinVote", 30900, false);
    // Below the line of the toasts, which carries the result
    let (w, top) = (640.0, v2(0.5, 1.0));
    let panel = ui::panel(root, v2(w, 400.0), top, top, v2(0.0, -150.0));
    let mut y = ui::title_at(panel, get("vote.title"), 14.0, 26.0, ui::TEAL);
    let inset = ui::FRAME_W + 22.0;
    let wide = w - 2.0 * inset;
    ui::text(panel, get("vote.question"), 19.0, ui::TEXT, v2(inset, y - 2.0), v2(wide, 28.0));
    y -= 38.0;
    let buttons = (0..MAX_OPTIONS).map(|i| {
        let (b, t) = ui::button_at(panel, "", [top; 3], v2(0.0, y), v2(wide, 46.0), ui::GREY, 0.0, move || choose(i));
        // Written by the author: tags stay text
        t.set_richText(false);
        y -= 56.0;
        (Gc::new(b), Gc::new(t))
    }).collect();
    let left = ui::text(panel, "", 15.0, ui::MUTED, v2(inset, y - 2.0), v2(wide, 24.0));
    root.SetActive(false);
    *S.view.borrow_mut() = Some(View { root: Gc::new(root), buttons, left: Gc::new(left) });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn choices() {
        assert_eq!(from_file("\u{feff}# Kopf\r\n Hexe \r\n\r\nKürbis\n#x\nA\nB\nC"), ["Hexe", "Kürbis", "A", "B"]);
        let wish = |t: &str, received, category| Note { text: t.into(), received, category, ..Note::default() };
        assert_eq!(from_wishes(vec![wish("alt", 1, 5), wish("Bug", 9, 0), wish("neu\nzwei ", 5, 5), wish("alt", 3, 5), wish(" ", 7, 5)]), ["neu zwei", "alt"]);
        assert_eq!((count([1, 2, 2, 1].into_iter(), 3), count([].into_iter(), 2)), ((vec![0, 2, 2], Some(1)), (vec![0, 0], None)));
    }
}
