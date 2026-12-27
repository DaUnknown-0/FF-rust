//! The host decides about the lobby commands of the mod's author. Such a chat line is only a request: every client puts it aside, the
//! host gets a card (Allow, Decline, Always allow, Never allow), and nothing happens anywhere without his answer. None within 60 s is a
//! no. The host cannot start a command himself: his yes counts only where the author's line was seen. If the author is the host there is
//! nobody to ask. Module 226: [0][answer][chat line], only from the host.
//! Other mods call the AppDomain's "UTS.HostConsent.Ask" on every client when the line arrives: line, writer, what to do.
use crate::lobby_menu_ui;
use ff_base::prelude::*;
use ff_music::trailer_film;
use il2::host::{set_data, Managed};
use std::rc::Rc;

const MODULE: u8 = 226;
const ASK_SECONDS: f32 = 60.0;
il2::cfg! { ANSWER: String = ("LobbyCommands", "HostAnswer", "Ask", "Lobby commands of the mod author, when you are the host: Ask = a card asks every time, Always = always allowed, Never = never allowed. Also in the lobby menu under Host."); }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Reply { No, Yes, Never, Silence }
impl Reply { fn of(b: u8) -> Option<Reply> { [Reply::No, Reply::Yes, Reply::Never, Reply::Silence].get(b as usize).copied() } }
/// The answer that every command gets, None: ask.
fn lasting() -> Option<Reply> { let a = ANSWER.get(); if a.eq_ignore_ascii_case("Always") { Some(Reply::Yes) } else if a.eq_ignore_ascii_case("Never") { Some(Reply::Never) } else { None } }

struct Request { command: String, question: String, mine: bool, run: RefCell<Rc<dyn Fn()>>, until: f32 }
struct Question { request: Rc<Request>, until: f32, root: Gc<GameObject>, bar: Gc<RectTransform> }
struct Card { root: Gc<GameObject>, text: Gc<TextMeshProUGUI>, command: Gc<TextMeshProUGUI> }
struct State {
    open: RefCell<Vec<Rc<Request>>>, /** An answer that overtook the author's line */ early: RefCell<Option<(String, Reply, f32)>>,
    question: RefCell<Option<Question>>, card: RefCell<Option<Card>>, note: RefCell<Option<(String, f32)>>,
}
static S: MainCell<State> = MainCell::new(State { open: RefCell::new(Vec::new()), early: RefCell::new(None), question: RefCell::new(None), card: RefCell::new(None), note: RefCell::new(None) });

on_load! {
    rpc::register(MODULE, |r, sender| {
        if r.ReadByte() != 0 { return; }
        let (reply, command) = (Reply::of(r.ReadByte()), r.ReadString().to_string());
        if let Some(reply) = reply { if net::require_host(sender, "lobby command answer") { apply(&command, reply); } }
    });
    set_data("UTS.HostConsent.Ask", &net_fn!("System.Action{string,PlayerControl,System.Action}", |command: Str, author: PlayerControl, run: Managed| {
        if !command.is_null() && !run.is_null() { ask(&command.to_string(), author, None, move || thunk!("call|System.Action|Invoke" => (), &run => &Managed)); }
    }));
    menu::add("uts.consent", 12, || now::in_lobby_screen() && now::am_host() && !now::me().is_some_and(people::is_author),
        || format!("{} ({})", tr("uts.consent.menu"), tr(match lasting() { Some(Reply::Yes) => "uts.consent.state_always", Some(_) => "uts.consent.state_never", None => "uts.consent.state_ask" })), ui::TEAL, || {
        set_lasting(match lasting() { None => "Always", Some(Reply::Yes) => "Never", _ => "Ask" });
        lobby_menu_ui::toggle(); // the click closed the menu: show the new state
    });
}

// ---------------------------------------------------------------------------------------------- requests

/// A command of the author arrived on this client. `run` happens once the host allows it.
pub fn ask(command: &str, author: PlayerControl, question: Option<String>, run: impl Fn() + 'static) {
    let (command, run): (_, Rc<dyn Fn()>) = (command.trim(), Rc::new(run));
    if command.is_empty() || !now::in_lobby_screen() || !people::is_author(author) { return; }
    if net::is_host(author) { start(command, &run); return; }
    if let Some(r) = find(command) { *r.run.borrow_mut() = run; return; } // the same line again
    let n = S.open.borrow().len();
    if n >= 4 { info!("[HostConsent] {n} requests are open, ignored: {command}"); return; }
    let now = engine::real_time();
    let r = Rc::new(Request {
        command: command.into(), question: question.unwrap_or_else(|| trf("uts.consent.question", &[&people::name(author)])), mine: now::me().is_some_and(|m| m.same(author)), run: RefCell::new(run),
        until: now + 5.0 + ASK_SECONDS * (n + 1) as f32, // the host sees one card after the other
    });
    S.open.borrow_mut().push(r.clone());
    if now::am_host() { if let Some(a) = lasting() { answer(&r, a); } return; }
    let early = S.early.borrow().as_ref().filter(|e| e.0 == command && now < e.2).map(|e| e.1);
    if let Some(e) = early { apply(command, e); }
}
/// The author takes back what is still open.
pub fn cancel(start: &str) { S.open.borrow_mut().retain(|r| !r.command.get(..start.len()).is_some_and(|c| c.eq_ignore_ascii_case(start))) }
fn find(command: &str) -> Option<Rc<Request>> { S.open.borrow().iter().find(|r| r.command == command).cloned() }
fn is_open(r: &Rc<Request>) -> bool { S.open.borrow().iter().any(|o| Rc::ptr_eq(o, r)) }
fn answer(r: &Rc<Request>, reply: Reply) {
    if !now::am_host() || !is_open(r) { return; }
    if rpc::can_send() { rpc::send(MODULE, |w| { w.Write_Byte(0); w.Write_Byte(reply as u8); w.Write_String(&r.command); }); }
    apply(&r.command, reply);
}
fn apply(command: &str, reply: Reply) {
    let Some(r) = find(command) else {
        info!("[HostConsent] {reply:?} for a command the author did not ask for: {}", people::no_control(command));
        *S.early.borrow_mut() = Some((command.into(), reply, engine::real_time() + 2.0));
        return;
    };
    S.open.borrow_mut().retain(|o| !Rc::ptr_eq(o, &r));
    *S.early.borrow_mut() = None;
    if reply == Reply::Yes { *S.note.borrow_mut() = None; let run = r.run.borrow().clone(); start(command, &run); return; }
    info!("[HostConsent] {command}: {reply:?}");
    if r.mine { note(match reply { Reply::Never => "uts.consent.off", Reply::Silence => "uts.consent.no_answer", _ => "uts.consent.declined" }); }
}
fn start(command: &str, run: &Rc<dyn Fn()>) { info!("[HostConsent] runs: {command}"); if let Err(e) = guard(|| run()) { warning!("[HostConsent] {command} failed: {e}"); } }
fn note(key: &str) { *S.note.borrow_mut() = Some((tr(key), engine::real_time() + 4.0)); }
fn set_lasting(to: &str) {
    ANSWER.set(to.into());
    info!("[HostConsent] host answer: {to}");
    let open = S.open.borrow().clone();
    if let Some(a) = lasting() { for r in open { answer(&r, a); } }
}

every_frame! { TICK @8; {
    if S.open.borrow().is_empty() && S.question.borrow().is_none() && S.card.borrow().is_none() && S.note.borrow().is_none() { return; }
    stay();
    if !now::in_lobby_screen() { S.open.borrow_mut().clear(); *S.note.borrow_mut() = None; close_question(); close_card(); return; }
    let now = engine::real_time();
    let late: Vec<_> = S.open.borrow().iter().filter(|r| now >= r.until).cloned().collect();
    for r in late {
        S.open.borrow_mut().retain(|o| !Rc::ptr_eq(o, &r));
        info!("[HostConsent] {}: no answer of the host", r.command);
        if r.mine { note("uts.consent.no_answer"); }
    }
    if S.question.borrow().as_ref().is_some_and(|q| !is_open(&q.request)) { close_question(); }
    if S.question.borrow().is_none() && now::am_host() { let first = S.open.borrow().first().cloned(); if let Some(r) = first { *S.question.borrow_mut() = Some(question(r)); } }
    let over = S.question.borrow().as_ref().and_then(|q| {
        let left = q.until - now;
        if left > 0.0 && q.bar.alive() { q.bar.set_sizeDelta(v2((WIDTH - 72.0) * left / ASK_SECONDS, 6.0)); }
        (left <= 0.0).then(|| q.request.clone())
    });
    if let Some(r) = over { answer(&r, Reply::Silence); }
    author_card(now);
} }

// ---------------------------------------------------------------------------------------------- cards

const WIDTH: f32 = 640.0;
const TOP: Vector2 = v2(0.5, 1.0);
fn line(panel: GameObject, text: &str, size: f32, color: Color, y: f32, h: f32, style: FontStyles) -> TextMeshProUGUI {
    let t = ui::label(panel, text, size, color, ui::TOP, v2(0.0, y), v2(-72.0, h), TextAlignmentOptions::Center);
    t.set_fontStyle(style);
    ui::fit(t, 12.0, size);
    t.set_enableWordWrapping(true);
    t
}
fn question(r: Rc<Request>) -> Question {
    let root = Gc::new(ui::canvas("UTSHostConsent", 32100, false));
    let p = ui::panel(root.get(), v2(WIDTH, 318.0), TOP, TOP, v2(0.0, -150.0));
    line(p, &r.question, 23.0, Color::WHITE, -16.0, 58.0, FontStyles::Bold);
    line(p, &r.command, 20.0, ui::TEAL_BRIGHT, -78.0, 28.0, FontStyles::Bold).set_richText(false);
    let bar = ui::place(ui::image(p, "Bar", ui::solid(), ui::TEAL).gameObject(), ui::TOP_LEFT, v2(36.0, -114.0), Vector2::ZERO);
    let choice = |key: &str, x: f32, y: f32, h: f32, color: Color, click: Box<dyn Fn()>| { ui::button(p, &tr(key), v2(x, y), v2(264.0, h), color, move || click()); };
    let (yes, no) = (r.clone(), r.clone());
    choice("uts.consent.allow", -142.0, 130.0, 52.0, ui::GREEN, Box::new(move || answer(&yes, Reply::Yes)));
    choice("uts.consent.decline", 142.0, 130.0, 52.0, ui::RED, Box::new(move || answer(&no, Reply::No)));
    choice("uts.consent.always", -142.0, 80.0, 42.0, Color::rgb(0.17, 0.42, 0.25), Box::new(|| set_lasting("Always")));
    choice("uts.consent.never", 142.0, 80.0, 42.0, Color::rgb(0.48, 0.18, 0.20), Box::new(|| set_lasting("Never")));
    line(p, &trf("uts.consent.hint", &[&tr("uts.lobbymenu.group_host"), &tr("uts.consent.always"), &tr("uts.consent.never")]), 16.0, ui::MUTED, -248.0, 44.0, FontStyles::Normal);
    Question { request: r, until: engine::real_time() + ASK_SECONDS, root, bar: Gc::new(bar) }
}
fn close_question() { if let Some(q) = S.question.take() { if q.root.alive() { UObject::Destroy(q.root.get()); } } }
/// The author sees that the host is asked, and what became of it.
fn author_card(now: f32) {
    if S.note.borrow().as_ref().is_some_and(|n| now >= n.1) { *S.note.borrow_mut() = None; }
    let mine = S.open.borrow().iter().rfind(|r| r.mine).cloned();
    let note = S.note.borrow().as_ref().map(|n| n.0.clone());
    let text = match (&mine, note) { (Some(_), _) => tr("uts.consent.asking"), (None, Some(n)) => n, (None, None) => { close_card(); return; } };
    let c = S.card.take().filter(|c| c.root.alive()).unwrap_or_else(|| {
        let root = Gc::new(ui::canvas("UTSHostConsentCard", 9600, false));
        let p = ui::panel(root.get(), v2(560.0, 106.0), TOP, TOP, v2(0.0, if trailer_film::card_shown() { -284.0 } else { -150.0 }));
        let text = line(p, "", 23.0, Color::WHITE, -18.0, 32.0, FontStyles::Bold);
        let command = line(p, "", 18.0, ui::MUTED, -54.0, 26.0, FontStyles::Normal);
        command.set_richText(false);
        Card { root, text: Gc::new(text), command: Gc::new(command) }
    });
    ui::set_text(c.text.get(), &text);
    if let Some(r) = mine { ui::set_text(c.command.get(), &r.command); }
    *S.card.borrow_mut() = Some(c);
}
fn close_card() { if let Some(c) = S.card.take() { if c.root.alive() { UObject::Destroy(c.root.get()); } } }
