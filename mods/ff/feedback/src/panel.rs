//! The window a note is written in, at the bottom of the screen: category, place, text with a real cursor, dictation, earlier
//! notes for editing, and what the author made of them.
use crate::edit::Edit;
use crate::multipart::{len16, MAX_TEXT};
use crate::store::{new_id, unix_now, Note};
use crate::text::{category, fmt, get, plain, tenth};
use crate::{context, hitboxes, module, net, owner, pick, skin_vote, speech};
use ff_base::prelude::*;
use il2::api;
use il2::meta::{field_offset, ClassRef};
use TextAlignmentOptions as Align;

const SHORT: usize = 20;
const DOUBLE_CLICK: f32 = 0.4;
const CATEGORIES: u8 = 6;
const BLUE_GREY: &str = "<color=#8a95a5>";
const DARK_RED: Color = Color::rgb(0.62, 0.18, 0.22);
const CURSOR_KEYS: [KeyCode; 7] = [KeyCode::LeftArrow, KeyCode::RightArrow, KeyCode::UpArrow, KeyCode::DownArrow, KeyCode::Home, KeyCode::End, KeyCode::Delete];

struct View {
    root: Gc<GameObject>, panel: Gc<GameObject>, done: Gc<GameObject>,
    place: Gc<TextMeshProUGUI>, text: Gc<TextMeshProUGUI>, counter: Gc<TextMeshProUGUI>,
    mic: Button2, replies: Button2, hitbox: Button2, categories: Vec<Gc<GameObject>>, places: Vec<Gc<GameObject>>,
    done_text: Gc<TextMeshProUGUI>, done_page: Gc<TextMeshProUGUI>,
}
struct Button2(Gc<GameObject>, Gc<TextMeshProUGUI>);
struct Note2 { note: Note, /** Own position when the window opened. */ own: Vector2, /** Which of the earlier notes, counted from the newest. */ earlier: Option<usize>, short_ok: bool }
/// What the colours and the short texts were last set for.
#[derive(Clone, PartialEq, Default)]
struct Look { category: u8, shape: u8, hitboxes: bool, replies: usize, mic: u8, place: String, counter: String, text: String }
struct State {
    open: Cell<bool>, note: RefCell<Option<Note2>>, edit: RefCell<Edit>, category: Cell<u8>,
    held: Cell<(KeyCode, f32)>, blink_from: Cell<f32>, mic_click: Cell<f32>, close_menu: Cell<u8>,
    view: RefCell<Option<View>>, look: RefCell<Option<Look>>,
}
static S: MainCell<std::cell::LazyCell<State>> = MainCell::new(std::cell::LazyCell::new(|| State {
    open: Cell::new(false), note: RefCell::new(None), edit: RefCell::new(Edit::default()), category: Cell::new(4), // "other" until the first choice, then the last one
    held: Cell::new((KeyCode::None, 0.0)), blink_from: Cell::new(0.0), mic_click: Cell::new(f32::NEG_INFINITY), close_menu: Cell::new(0), view: RefCell::new(None), look: RefCell::new(None),
}));

#[inline]
pub fn is_open() -> bool { S.open.get() }
fn view<R>(f: impl FnOnce(&View) -> R) -> Option<R> { S.view.borrow().as_ref().filter(|v| v.root.get().alive()).map(f) }
fn note<R>(f: impl FnOnce(&mut Note2) -> R) -> Option<R> { S.note.borrow_mut().as_mut().map(f) }
fn no_click() { S.mic_click.set(f32::NEG_INFINITY); }

// ---------------------------------------------------------------------------------------------- keys

every_frame! { WINDOW @16; {
    if !S.open.get() && S.close_menu.get() == 0 { return; }
    stay();
    input_lock::own(|| if let Err(e) = guard(tick) { error!("[Feedback] tick failed: {e}"); });
} }
fn tick() {
    if S.close_menu.get() > 0 {
        // Esc opens the game's menu on some screens as well, and this one was for us
        S.close_menu.set(S.close_menu.get() - 1);
        if let Some(m) = now::hud().and_then(|h| h.GameMenu().live()).filter(|m| m.IsOpen()) { m.Close(); S.close_menu.set(0); }
    }
    if !S.open.get() { return; }
    if now::hud().is_none() || now::me().is_none() { return close(); }
    if pick::active() { return pick::tick(); }
    let down = Input::GetKeyDown;
    if view(|v| v.done.get().activeSelf()) == Some(true) {
        if down(KeyCode::Escape) { return show_done(false); }
        if down(KeyCode::PageDown) || down(KeyCode::DownArrow) { flip_done(1); }
        if down(KeyCode::PageUp) || down(KeyCode::UpArrow) { flip_done(-1); }
        return;
    }
    if down(KeyCode::Escape) { close(); S.close_menu.set(3); return; }
    if let Some(words) = speech::drain() { S.edit.borrow_mut().say(&words); changed(); }
    if let Some(e) = speech::problem() { toast::show(&fmt("mic.failed", &[&e]), ui::WARN, 5.0); }
    typing();
    refresh();
}
pub fn can_open() -> bool {
    guard(|| {
        let (Some(_), Some(hud)) = (now::my_data(), now::hud()) else { return false };
        !hud.Chat().live().is_some_and(|c| c.IsOpenOrOpening()) && !hud.GameMenu().live().is_some_and(|m| m.IsOpen())
    }).unwrap_or(false)
}
fn changed() { note(|n| n.short_ok = false); S.blink_from.set(engine::real_time()); }
fn typing() {
    let (down, hold) = (Input::GetKeyDown, Input::GetKey);
    let ctrl = hold(KeyCode::LeftControl) || hold(KeyCode::RightControl);
    if ctrl && down(KeyCode::V) { let s = GUIUtility::systemCopyBuffer().to_string(); S.edit.borrow_mut().insert(&s); return changed(); }
    if ctrl && (down(KeyCode::Return) || down(KeyCode::KeypadEnter)) { return save(); }
    let now = engine::real_time();
    for k in CURSOR_KEYS {
        if down(k) { S.held.set((k, now + 0.4)); step(k, ctrl); }
        else if S.held.get().0 == k && now >= S.held.get().1 && hold(k) { S.held.set((k, now + 0.045)); step(k, ctrl); }
    }
    if S.held.get().0 != KeyCode::None && !hold(S.held.get().0) { S.held.set((KeyCode::None, 0.0)); }
    if ctrl && down(KeyCode::Backspace) { S.edit.borrow_mut().delete_word(); return changed(); }
    let typed = Input::inputString();
    if typed.is_empty() { return; }
    for c in typed.to_string().chars() {
        let mut e = S.edit.borrow_mut();
        match c {
            '\u{8}' => { if !e.backspace() { continue; } }
            // Enter is a new line; with Ctrl it saves, see above
            '\n' | '\r' => { if ctrl { continue; } e.insert("\n") }
            c if c.is_control() => continue,
            c => e.insert(c.encode_utf8(&mut [0; 4])),
        }
        drop(e);
        changed();
    }
}
fn step(k: KeyCode, ctrl: bool) {
    let e = S.edit.borrow();
    let (i, n) = (e.caret(), e.len());
    let to = match k {
        KeyCode::LeftArrow => if ctrl { e.word_left() } else { i.saturating_sub(1) },
        KeyCode::RightArrow => if ctrl { e.word_right() } else { i + 1 },
        KeyCode::Home => if ctrl { 0 } else { line_edge(&e, false) },
        KeyCode::End => if ctrl { n } else { line_edge(&e, true) },
        KeyCode::UpArrow => line_step(&e, -1),
        KeyCode::DownArrow => line_step(&e, 1),
        _ => i,
    };
    drop(e);
    if k == KeyCode::Delete { if S.edit.borrow_mut().delete() { changed(); } } else { S.edit.borrow_mut().set_caret(to); }
    S.blink_from.set(engine::real_time());
    refresh();
}

// The label shows the text with the cursor as one more letter in it: letters behind the cursor sit one further on.
static LETTER: ClassRef = ClassRef::new("Unity.TextMeshPro.dll\0", "TMPro\0", "TMP_CharacterInfo\0");
static LINE: ClassRef = ClassRef::new("Unity.TextMeshPro.dll\0", "TMPro\0", "TMP_LineInfo\0");
/// A field of element `i` of an array of structs.
fn item<T: Copy>(array: Obj, class: &'static ClassRef, i: usize, field: &str) -> Option<T> {
    const HEAD: usize = 8; // of an object: class and monitor. An array adds bounds and length.
    if array.is_null() { return None; }
    unsafe {
        let p = array.0 as *const u8;
        if i >= *(p.add(12) as *const usize) { return None; }
        let size = api::class_instance_size(class.get()) as usize - HEAD;
        Some((p.add(16 + i * size + field_offset(class.get(), field) - HEAD) as *const T).read_unaligned())
    }
}
fn info() -> Option<TMP_TextInfo> { let t = view(|v| v.text.get())?.live()?; t.ForceMeshUpdate(false, false); let i = t.textInfo(); if i.is_null() { None } else { Some(i) } }
/// Start or end of the shown line with the cursor.
fn line_edge(e: &Edit, end: bool) -> usize {
    let caret = e.caret();
    let r = guard(|| {
        let ti = info()?;
        if caret as i32 >= ti.characterCount() { return None; }
        let line: i32 = item(ti.characterInfo(), &LETTER, caret, "lineNumber")?;
        let r = item::<i32>(ti.lineInfo(), &LINE, line as usize, if end { "lastCharacterIndex" } else { "firstCharacterIndex" })?.max(0) as usize;
        Some(edge(e, r, end))
    });
    r.ok().flatten().unwrap_or(caret)
}
/// From letter `shown` of the label, the first or last one of the line, to a place in the text.
fn edge(e: &Edit, shown: usize, end: bool) -> usize {
    let mut b = if shown > e.caret() { shown - 1 } else { shown };
    // Before a line break, behind every other last letter
    if end && b < e.len() && shown != e.caret() && e.at(b) != Some('\n') { b += 1; }
    b.min(e.len())
}
/// One shown line up or down, as near as possible to where the cursor stands.
fn line_step(e: &Edit, dir: i32) -> usize {
    let caret = e.caret();
    let r = guard(|| {
        let ti = info()?;
        let n = ti.characterCount().max(0) as usize;
        if caret >= n { return None; }
        let all = ti.characterInfo();
        let line = |i: usize| item::<i32>(all, &LETTER, i, "lineNumber");
        let x = |i: usize| item::<f32>(all, &LETTER, i, "origin");
        let (to, from) = (line(caret)? + dir, x(caret)?);
        if to < 0 { return Some(0); }
        if to >= ti.lineCount() { return Some(e.len()); }
        let mut best = (f32::MAX, caret);
        for i in (0..n).filter(|i| *i != caret && line(*i) == Some(to)) { let d = (x(i)? - from).abs(); if d < best.0 { best = (d, i); } }
        Some(if best.1 > caret { best.1 - 1 } else { best.1 })
    });
    r.ok().flatten().unwrap_or(caret)
}

fn dictate() {
    match speech::state() { speech::State::Listening => { no_click(); return speech::stop(); } speech::State::Starting => return, _ => {} }
    // A double click, so nobody turns on the microphone by accident
    let now = engine::real_time();
    let since = now - S.mic_click.get();
    if !(0.0..=DOUBLE_CLICK).contains(&since) { return S.mic_click.set(now); }
    no_click();
    if !speech::available() { return toast::show(get("mic.unavailable"), ui::WARN, 5.0); }
    speech::start();
}

// ---------------------------------------------------------------------------------------------- open, close, save

pub fn open() {
    let Some(me) = now::me() else { return };
    let pos = me.transform().position().xy();
    let n = Note {
        id: new_id(), created: unix_now(), map: context::map_key(), x: pos.x, y: pos.y, shape: pick::HERE, phase: context::phase().into(), ghost: now::i_am_dead(),
        round_sec: context::round_seconds(), author: people::name(me), version: crate::version(), ..Note::default()
    };
    info!("[Feedback] panel open ({} {}|{}, {})", n.map, tenth(pos.x), tenth(pos.y), n.phase);
    *S.note.borrow_mut() = Some(Note2 { note: n, own: pos, earlier: None, short_ok: false });
    S.edit.borrow_mut().set("");
    no_click();
    build();
    view(|v| v.root.get().SetActive(true));
    S.open.set(true);
    WINDOW.wake(); // before the keys are locked: whatever fails below, Esc still closes the window
    // The player is held by `modal` as long as the window is there
    let _ = guard(|| if let Some(b) = me.MyPhysics().live().and_then(|p| p.body().live()) { b.set_velocity(Vector2::ZERO); });
    input_lock::engage("feedback");
    crate::button::hide();
    refresh();
}
pub fn close() {
    no_click();
    speech::stop();
    pick::end();
    S.open.set(false);
    *S.note.borrow_mut() = None;
    view(|v| { v.done.get().SetActive(false); v.panel.get().SetActive(true); v.root.get().SetActive(false); });
    // The search in the settings may hold the lock as well
    if input_lock::owner() == Some("feedback") { input_lock::release(); }
}
fn save() {
    if S.note.borrow().is_none() { return; }
    no_click();
    speech::stop();
    if let Some(words) = speech::drain() { S.edit.borrow_mut().say(&words); note(|n| n.short_ok = false); }
    let text = S.edit.borrow().text().trim().to_string();
    let len = len16(&text);
    if len == 0 { return toast::show(get("empty"), ui::WARN, 2.0); }
    if len < SHORT && note(|n| core::mem::replace(&mut n.short_ok, true)) == Some(false) { return toast::show(&fmt("short", &[&SHORT]), ui::WARN, 3.0); }
    let Some(Note2 { note: mut n, earlier, .. }) = S.note.borrow_mut().take() else { return };
    (n.text, n.category) = (text, S.category.get());
    if earlier.is_some() { n.edited = unix_now(); }
    let mine = owner::is_me();
    info!("[Feedback] note {} saved ({}, shape {}, {len} chars, {})", n.id, net::category_key(n.category), n.shape, if mine { "inbox" } else { "outbox" });
    module::with(|d| d.store.remember(&n));
    if mine {
        n.received = n.created;
        n.from_key = owner::key_of(PlayerControl::LocalPlayer());
        let count = module::with(|d| { d.store.add_to_inbox(&n); d.store.inbox_count() }).unwrap_or(0);
        toast::show(&fmt("saved.owner", &[&count]), ui::GOOD, 2.5);
    } else {
        let lobby = n.phase == "lobby";
        let waiting = module::with(|d| { d.store.add_to_outbox(n); d.store.outbox.len() }).unwrap_or(0);
        toast::show(&if lobby { get("saved.lobby").to_string() } else { fmt("saved.round", &[&waiting]) }, ui::GOOD, 3.0);
    }
    close();
}
fn start_pick(area: bool) {
    if S.note.borrow().is_none() { return; }
    no_click();
    speech::stop();
    view(|v| v.root.get().SetActive(false));
    pick::begin(area);
}
/// Back from choosing the place, None after Esc.
pub fn picked(p: Option<(u8, Vector2, Vector2)>) {
    if let Some((shape, at, size)) = p {
        if note(|n| (n.note.shape, n.note.x, n.note.y, n.note.w, n.note.h) = (shape, at.x, at.y, size.x, size.y)).is_some() { info!("[Feedback] picked shape {shape} at {}|{}, size {} x {}", tenth(at.x), tenth(at.y), tenth(size.x), tenth(size.y)); }
    }
    if S.open.get() { view(|v| v.root.get().SetActive(true)); }
}
/// The next older own note, behind the oldest a new one.
fn edit_earlier() {
    let i = note(|n| n.earlier.map_or(0, |i| i + 1)).unwrap_or(0);
    let (count, old) = module::with(|d| (d.store.mine.len(), d.store.mine.iter().rev().nth(i).cloned())).unwrap_or((0, None));
    if count == 0 { return toast::show(get("earlier.none"), ui::WARN, 2.0); }
    speech::stop();
    let Some(old) = old else { return new_note() };
    S.category.set(old.category);
    S.edit.borrow_mut().set(&old.text);
    note(|n| { n.note = old; n.earlier = Some(i); n.short_ok = false; });
    refresh();
}
fn new_note() { if now::me().is_some() { close(); open(); } }
fn here() { note(|n| (n.note.shape, n.note.x, n.note.y, n.note.w, n.note.h) = (pick::HERE, n.own.x, n.own.y, 0.0, 0.0)); refresh(); }

// ---------------------------------------------------------------------------------------------- picture

fn refresh() {
    let Some((map, phase, ghost, shape, at, size, id, earlier)) = note(|n| { let d = &n.note; (d.map.clone(), d.phase.clone(), d.ghost, d.shape, (d.x, d.y), (d.w, d.h), d.id.clone(), n.earlier) }) else { return };
    let now = engine::real_time();
    let listening = speech::state() == speech::State::Listening;
    let blink = ((now - S.blink_from.get()) * 2.0) as i32 % 2 == 0;
    let (replies, finished, mine) = module::with(|d| (d.replies.list.len(), earlier.is_some() && d.replies.has(&id), d.store.mine.len())).unwrap_or_default();
    let mic = if listening { if blink { 0 } else { 1 } } else if speech::state() == speech::State::Unavailable { 2 } else if speech::state() == speech::State::Starting { 5 } else if now - S.mic_click.get() <= DOUBLE_CLICK { 3 } else { 4 };
    let phase = format!("{}{}", get(&format!("phase.{phase}")), if ghost { format!(" {}", get("phase.ghost")) } else { String::new() });
    let look = Look {
        category: S.category.get(), shape, hitboxes: hitboxes::on(), replies, mic,
        place: fmt(["where.0", "where.1", "where.2"][shape.min(2) as usize], &[&maps::name(&map), &phase, &tenth(at.0), &tenth(at.1), &tenth(size.0), &tenth(size.1)]),
        counter: {
            let edit = earlier.map_or(String::new(), |i| format!("{}{}   ", fmt("editing", &[&(i + 1), &mine]), if finished { format!(" · {}", get("editing.done")) } else { String::new() }));
            format!("{edit}{}/{MAX_TEXT}", S.edit.borrow().units())
        },
        text: shown_text(&S.edit.borrow(), blink, &if listening { speech::guess() } else { String::new() }),
    };
    let old = S.look.replace(None);
    if old.as_ref() != Some(&look) { view(|v| paint(v, &look, old.as_ref())); }
    *S.look.borrow_mut() = Some(look);
}
fn shown_text(e: &Edit, blink: bool, heard: &str) -> String {
    let cursor = if blink { "<color=#5ee0d2>|</color>" } else { "<color=#00000000>|</color>" };
    if e.is_empty() && heard.is_empty() { return format!("{cursor}{BLUE_GREY}{}</color>", get("placeholder")); }
    let (before, after) = e.halves();
    let heard = if heard.is_empty() { String::new() } else { format!(" {BLUE_GREY}{}</color>", plain(heard)) };
    format!("{}{cursor}{}{heard}", plain(&before), plain(&after))
}
/// Only what has changed since the last time.
fn paint(v: &View, l: &Look, old: Option<&Look>) {
    let new = |f: fn(&Look, &Look) -> bool| old.is_none_or(|o| !f(o, l));
    if new(|a, b| a.place == b.place) { ui::set_text(v.place.get(), &l.place); }
    if new(|a, b| a.counter == b.counter) { v.counter.get().set_text(&l.counter); }
    if new(|a, b| a.text == b.text) {
        let t = v.text.get();
        t.set_text(&l.text);
        // Of a long note the page with the cursor
        let caret = S.edit.borrow().caret();
        let page = guard(|| { t.ForceMeshUpdate(false, false); let i = t.textInfo(); if (caret as i32) < i.characterCount() { item::<i32>(i.characterInfo(), &LETTER, caret, "pageNumber") } else { None } });
        if let Ok(Some(p)) = page { if t.pageToDisplay() != p + 1 { t.set_pageToDisplay(p + 1); } }
    }
    if new(|a, b| a.replies == b.replies) {
        v.replies.0.get().SetActive(l.replies > 0);
        if l.replies > 0 { ui::set_text(v.replies.1.get(), &fmt("done", &[&l.replies])); }
    }
    if new(|a, b| a.hitboxes == b.hitboxes) {
        ui::set_text(v.hitbox.1.get(), get(if l.hitboxes { "hitbox.on" } else { "hitbox.off" }));
        ui::recolor(v.hitbox.0.get(), if l.hitboxes { ui::PINK } else { ui::GREY });
    }
    if new(|a, b| a.category == b.category) { for (i, b) in v.categories.iter().enumerate() { ui::recolor(b.get(), if i == l.category as usize { ui::TEAL_BRIGHT } else { ui::GREY }); } }
    if new(|a, b| a.shape == b.shape) { for (i, b) in v.places.iter().enumerate() { ui::recolor(b.get(), if i == l.shape as usize { ui::AMBER } else { ui::GREY }); } }
    if new(|a, b| a.mic == b.mic) {
        let (color, key) = [(ui::RED, "mic.on"), (DARK_RED, "mic.on"), (ui::GREY, "mic.none"), (ui::BLUE, "mic.confirm"), (ui::BLUE, "mic"), (ui::GREY, "mic")][l.mic as usize];
        ui::recolor(v.mic.0.get(), color);
        ui::set_text(v.mic.1.get(), get(key));
    }
}

const W: f32 = 1080.0;
const H: f32 = 486.0;
const INSET: f32 = ui::FRAME_W + 26.0;
const LOW: f32 = ui::FRAME_W + 18.0;
const BOTTOM_LEFT: ui::Anchor = [v2(0.0, 0.0); 3];
const BOTTOM_RIGHT: ui::Anchor = [v2(1.0, 0.0); 3];
fn frame(root: GameObject, title: &str) -> (GameObject, f32) { let low = v2(0.5, 0.0); let p = ui::panel(root, v2(W, H), low, low, v2(0.0, 24.0)); (p, ui::title_at(p, get(title), 14.0, 28.0, ui::TEAL)) }
/// The label inside of a box for a text over several pages.
fn paged(parent: GameObject, size: f32) -> TextMeshProUGUI {
    let t = ui::label(parent, "", size, ui::TEXT, ui::FILL, Vector2::ZERO, v2(-32.0, -24.0), Align::TopLeft);
    t.set_richText(true);
    t.set_overflowMode(TextOverflowModes::Page);
    t
}
fn build() {
    if view(|_| ()).is_some() { return; }
    *S.look.borrow_mut() = None;
    let root = ui::canvas("UnknownsFeedbackPanel", 31000, true);
    let (panel, mut y) = frame(root, "title");
    let two = |b: (GameObject, TextMeshProUGUI)| Button2(Gc::new(b.0), Gc::new(b.1));
    // Next to the title, from the right
    let (tx, ty) = (-INSET, -ui::FRAME_W - 16.0);
    let hitbox = ui::button_at(panel, "", ui::TOP_RIGHT, v2(tx, ty), v2(200.0, 42.0), ui::GREY, 0.0, || { hitboxes::toggle(); refresh(); });
    let replies = ui::button_at(panel, "", ui::TOP_RIGHT, v2(tx - 212.0, ty), v2(200.0, 42.0), ui::GREEN, 0.0, || show_done(true));
    if owner::is_me() { ui::button_at(panel, get("vote.start"), ui::TOP_RIGHT, v2(tx - 424.0, ty), v2(220.0, 42.0), ui::PINK, 0.0, skin_vote::start); }
    let place = ui::text(panel, "", 19.0, ui::MUTED, v2(INSET, y - 4.0), v2(W - 2.0 * INSET, 28.0));
    y -= 40.0;
    let categories = (0..CATEGORIES).map(|c| Gc::new(ui::button_at(panel, category(c), ui::TOP_LEFT, v2(INSET + c as f32 * 172.0, y), v2(158.0, 46.0), ui::GREY, 0.0, move || { S.category.set(c); refresh(); }).0)).collect();
    y -= 60.0;
    ui::text(panel, get("loc"), 20.0, ui::MUTED, v2(INSET, y - 10.0), v2(70.0, 30.0));
    let spot = |key, x: f32, w: f32, click: fn()| Gc::new(ui::button_at(panel, get(key), ui::TOP_LEFT, v2(INSET + 76.0 + x, y), v2(w, 44.0), ui::GREY, 0.0, click).0);
    let places = vec![spot("loc.here", 0.0, 150.0, here), spot("loc.point", 164.0, 230.0, || start_pick(false)), spot("loc.area", 408.0, 240.0, || start_pick(true))];
    ui::button_at(panel, get("earlier"), ui::TOP_RIGHT, v2(-INSET - 112.0, y), v2(150.0, 44.0), ui::BLUE, 0.0, edit_earlier);
    ui::button_at(panel, get("new"), ui::TOP_RIGHT, v2(-INSET, y), v2(100.0, 44.0), ui::GREY, 0.0, new_note);
    y -= 58.0;
    let area = ui::field(panel, v2(INSET, y), v2(W - 2.0 * INSET, 140.0));
    let text = paged(area, 24.0);
    let counter = ui::label(area, "", 15.0, ui::MUTED, BOTTOM_RIGHT, v2(-12.0, 6.0), v2(120.0, 22.0), Align::BottomRight);
    // At the bottom: dictation, the keys, save, cancel
    let mic = ui::button_at(panel, get("mic"), BOTTOM_LEFT, v2(INSET, LOW), v2(180.0, 50.0), ui::BLUE, 0.0, dictate);
    ui::label(panel, get("hint"), 14.0, ui::MUTED, BOTTOM_LEFT, v2(INSET + 196.0, LOW - 2.0), v2(W - 2.0 * INSET - 586.0, 54.0), Align::MidlineLeft);
    ui::button_at(panel, get("save"), BOTTOM_RIGHT, v2(-INSET - 186.0, LOW), v2(176.0, 50.0), ui::GREEN, 0.0, save);
    ui::button_at(panel, get("cancel"), BOTTOM_RIGHT, v2(-INSET, LOW), v2(170.0, 50.0), ui::RED, 0.0, close);

    // What went into the game
    let (done, y) = frame(root, "done.title");
    let done_text = paged(ui::field(done, v2(INSET, y), v2(W - 2.0 * INSET, H + y - LOW - 64.0)), 19.0);
    ui::button_at(done, get("done.prev"), BOTTOM_LEFT, v2(INSET, LOW), v2(220.0, 50.0), ui::BLUE, 0.0, || flip_done(-1));
    ui::button_at(done, get("done.next"), BOTTOM_LEFT, v2(INSET + 234.0, LOW), v2(220.0, 50.0), ui::BLUE, 0.0, || flip_done(1));
    let done_page = ui::label(done, "", 16.0, ui::MUTED, BOTTOM_LEFT, v2(INSET + 474.0, LOW), v2(200.0, 50.0), Align::MidlineLeft);
    ui::button_at(done, get("done.back"), BOTTOM_RIGHT, v2(-INSET, LOW), v2(200.0, 50.0), ui::GREY, 0.0, || show_done(false));
    done.SetActive(false);
    root.SetActive(false);
    *S.view.borrow_mut() = Some(View {
        root: Gc::new(root), panel: Gc::new(panel), done: Gc::new(done), place: Gc::new(place), text: Gc::new(text), counter: Gc::new(counter), mic: two(mic), replies: two(replies), hitbox: two(hitbox),
        categories, places, done_text: Gc::new(done_text), done_page: Gc::new(done_page),
    });
}
fn show_done(on: bool) {
    let list = if on { module::with(|d| d.replies.list_text()).unwrap_or_default() } else { String::new() };
    view(|v| {
        v.done.get().SetActive(on);
        v.panel.get().SetActive(!on);
        if on { ui::set_text(v.done_text.get(), &list); v.done_text.get().set_pageToDisplay(1); }
    });
    if on { flip_done(0); }
}
fn flip_done(by: i32) {
    view(|v| {
        let t = v.done_text.get();
        t.ForceMeshUpdate(false, false);
        let pages = t.textInfo().pageCount().max(1);
        let page = (t.pageToDisplay() + by).clamp(1, pages);
        t.set_pageToDisplay(page);
        ui::set_text(v.done_page.get(), &fmt("done.page", &[&page, &pages]));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn edit(s: &str, caret: usize) -> Edit { let mut e = Edit::default(); e.set(s); e.set_caret(caret); e }
    /// "ab\ncd": in the label the cursor is one more letter.
    #[test]
    fn line_ends() {
        let e = edit("ab\ncd", 1); // a|b\n cd: letters 0..=3 are the first line
        assert_eq!((edge(&e, 0, false), edge(&e, 3, true)), (0, 2));
        let e = edit("ab\ncd", 3); // the second line is |cd, letters 3..=5
        assert_eq!((edge(&e, 3, false), edge(&e, 5, true)), (3, 5));
        let e = edit("ab\ncd", 5); // cd|, letters 3..=5
        assert_eq!((edge(&e, 3, false), edge(&e, 5, true)), (3, 5));
        let e = edit("one two", 1); // wrapped behind "one ", letters 0..=4
        assert_eq!(edge(&e, 4, true), 4);
    }
    #[test]
    fn label() {
        assert_eq!(shown_text(&edit("ab", 1), true, ""), "<noparse>a</noparse><color=#5ee0d2>|</color><noparse>b</noparse>");
        assert_eq!(shown_text(&edit("", 0), false, "hallo <b>"), "<noparse></noparse><color=#00000000>|</color><noparse></noparse> <color=#8a95a5><noparse>hallo <b></noparse></color>");
    }
}
