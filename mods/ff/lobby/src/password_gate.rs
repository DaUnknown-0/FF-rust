//! The password in front of the start button. The verifier (password_hash.txt in the repo of the mod) is loaded at start and compared
//! again on every join; a changed one locks again. Only the host sees the window, the password never leaves this process, and once right
//! it stays open until the game is closed.
//!
//! While a trusted player is in the lobby (host or guest) the gate is off. They are known by the SHA-256 of their account id, from
//! trusted_hashes.txt, or the two below while that file cannot be had. An account id itself never goes into code, files or logs.
use crate::password_hash as hash;
use ff_base::prelude::*;
use il2::host::{data, set_data, Managed};
use std::collections::HashSet;

macro_rules! file { ($name:literal) => { concat!("https://raw.githubusercontent.com/DaUnknown-0/Useful-TOR-stuff/main/", $name) }; }
const HASH_URL: &str = file!("password_hash.txt");
const TRUSTED_URL: &str = file!("trusted_hashes.txt");
const TRUSTED: [&str; 2] = ["d10f0e308524211c45d93ec3300efca28e35488ea35598196c67b1ababb7fc19", "6000e7a041af292fa9c437cf6d85c0c0d813f67d354b55298fe25f5cb9c8a124"];
/// Other mods ask Chance: is there a gate, does it let the start through, is that because of a trusted player. A host's own web page
/// puts a password into SUBMIT and reads ok, wrong, notready, inactive or checking.
const ACTIVE: &str = "LobbyPasswordGate.Active";
const UNLOCKED: &str = "LobbyPasswordGate.Unlocked";
const TRUSTED_HERE: &str = "LobbyPasswordGate.Trusted";
const SUBMIT: &str = "LobbyPasswordGate.Submit";
const RESULT: &str = "LobbyPasswordGate.SubmitResult";
const SOFT_RED: Color = Color::rgb(1.0, 0.35, 0.35);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Verifier { Loading, Ready, Failed }
struct Panel { root: Gc<GameObject>, hint: Gc<TextMeshProUGUI>, masked: Gc<TextMeshProUGUI>, status: Gc<TextMeshProUGUI> }
struct State {
    verifier: Cell<Verifier>, hash: RefCell<String>, unlocked: Cell<bool>, checking: Cell<bool>,
    trusted: RefCell<Option<HashSet<String>>>, /** Account ids seen so far, and whether they are trusted */ seen: RefCell<Vec<(String, bool)>>, who: RefCell<Option<String>>, next_look: Cell<f32>,
    panel: RefCell<Option<Panel>>, shown: Cell<bool>, input: RefCell<String>, clear_at: Cell<f32>, leave_until: Cell<f32>, retry: Cell<f32>,
    /// We hold the player. Let go exactly once: the game does the same while he walks in.
    frozen: Cell<bool>,
}
static S: MainCell<State> = MainCell::new(State {
    verifier: Cell::new(Verifier::Loading), hash: RefCell::new(String::new()), unlocked: Cell::new(false), checking: Cell::new(false),
    trusted: RefCell::new(None), seen: RefCell::new(Vec::new()), who: RefCell::new(None), next_look: Cell::new(0.0),
    panel: RefCell::new(None), shown: Cell::new(false), input: RefCell::new(String::new()), clear_at: Cell::new(f32::MAX), leave_until: Cell::new(0.0), retry: Cell::new(0.0),
    frozen: Cell::new(false),
});
fn trusted_here() -> bool { S.who.borrow().is_some() }
fn open() -> bool { S.unlocked.get() || trusted_here() }
fn ready() -> bool { S.verifier.get() == Verifier::Ready }
fn publish() { set_data(UNLOCKED, &Managed::bool(open())); set_data(TRUSTED_HERE, &Managed::bool(trusted_here())); }
fn result(r: &str) { set_data(RESULT, &Managed::text(r)); }

on_load! {
    set_data(ACTIVE, &Managed::bool(true));
    publish();
    loc::on_language(|| if S.panel.borrow().is_some() { drop_panel(); if S.shown.get() { build(); } });
    load_hash();
    load_trusted();
}
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { check_again(); load_trusted(); } }
patch! { BEGIN = GameStartManager::M_BeginGame, (this: GameStartManager); prefix {
    if now::client().is_none() || !now::am_host() || S.unlocked.get() { return Run; }
    look_for_trusted(); // he may have left a moment ago
    if trusted_here() { return Run; }
    show();
    info!("[LobbyPasswordGate] Game start blocked, password required.");
    Skip
} }

every_frame! { TICK @4; {
    submitted();
    if engine::unscaled_time() >= S.next_look.get() { look_for_trusted(); }
    if now::lobby_screen().is_some() && now::am_host() { if open() { hide() } else { show() } }
    if !S.shown.get() { return; }
    stay();
    if !now::in_lobby_screen() { hide(); return; }

    if let Some(me) = now::me() { me.set_moveable(false); }
    S.frozen.set(true);
    let now = engine::unscaled_time();
    if Input::GetKeyDown(KeyCode::Escape) {
        if now < S.leave_until.get() { hide(); if let Some(c) = now::client() { c.ExitGame(DisconnectReasons::ExitGame); } return; }
        S.leave_until.set(now + 2.0);
        fail("uts.lobbypasswordgate.esc_again");
    }
    if S.verifier.get() == Verifier::Failed {
        if S.retry.get() <= 0.0 { S.retry.set(now + 15.0); } else if now >= S.retry.get() { S.retry.set(now + 15.0); load_hash(); }
    }
    if !ready() { return; }
    if engine::time() >= S.clear_at.get() { status("", ui::BAD); S.clear_at.set(f32::MAX); }
    typing();
} }
fn typing() {
    let held = |k| Input::GetKey(k);
    if ((held(KeyCode::LeftControl) || held(KeyCode::RightControl)) && Input::GetKeyDown(KeyCode::V)) || (held(KeyCode::LeftShift) && Input::GetKeyDown(KeyCode::Insert)) {
        let c = GUIUtility::systemCopyBuffer();
        if !c.is_null() { S.input.borrow_mut().extend(c.to_string().chars().filter(|c| !c.is_control())); mask(); }
        return;
    }
    let typed = Input::inputString();
    if typed.is_null() || typed.is_empty() { return; }
    for c in typed.to_string().chars() {
        match c {
            '\u{8}' => { S.input.borrow_mut().pop(); }
            '\n' | '\r' => { try_unlock(); return; }
            c if !c.is_control() => S.input.borrow_mut().push(c),
            _ => {}
        }
    }
    mask();
}

// ---------------------------------------------------------------------------------------------- password

/// A password from outside. Taken out before anything else, so nothing can make it come again, and also while the window is closed:
/// otherwise the next lobby would swallow it.
fn submitted() {
    let s = data(SUBMIT);
    if s.is_null() { return; }
    let Some(s) = s.as_text() else { return };
    set_data(SUBMIT, &Managed::NULL);
    if open() { result("ok") } else if !S.shown.get() { result("inactive") } else if !ready() { result("notready") } else { *S.input.borrow_mut() = s; try_unlock(); }
}
fn try_unlock() {
    if !ready() { result("notready"); return; }
    let password = S.input.take();
    mask();
    result("checking");
    if S.checking.replace(true) { return; }
    S.clear_at.set(f32::MAX);
    status("uts.lobbypasswordgate.checking", Color::rgb(1.0, 0.85, 0.4));
    let record = S.hash.borrow().clone();
    task::spawn(async move {
        let against = record.clone();
        let right = kit::work(move || hash::verify(password, &against)).await;
        S.checking.set(false);
        // the answer for an older verifier must not open the current gate
        if !ready() || record != *S.hash.borrow() { result("notready"); return; }
        match right {
            Ok(true) => { S.unlocked.set(true); publish(); result("ok"); hide(); }
            Ok(false) => { result("wrong"); fail("uts.lobbypasswordgate.wrong_password"); }
            Err(_) => { fail("uts.lobbypasswordgate.check_unavailable"); result("notready"); }
        }
    });
}

// ---------------------------------------------------------------------------------------------- files

async fn fetch(url: &'static str) -> Result<String, String> {
    let agent = format!("UsefulTORStuff/{}", ff_base::VERSION);
    let r = kit::work(move || kit::http::Request { url, agent: &agent, silence: 15, ..Default::default() }.send()).await??;
    if r.ok() { Ok(r.text().trim().to_string()) } else { Err(format!("HTTP {}", r.status)) }
}
fn load_hash() {
    enter(Verifier::Loading);
    task::spawn(async {
        let ok = match fetch(HASH_URL).await {
            Err(e) => { error!("[LobbyPasswordGate] Hash file unreachable ({e}). URL: {HASH_URL}"); false }
            Ok(t) if hash::is_supported(&t) => { *S.hash.borrow_mut() = hash::normalize(&t); info!("[LobbyPasswordGate] Hash loaded successfully."); true }
            Ok(t) => { error!("[LobbyPasswordGate] Invalid hash file (length {}; expected a supported password verifier).", t.len()); false }
        };
        enter(if ok { Verifier::Ready } else { Verifier::Failed });
    });
}
/// On every join. Whatever goes wrong here changes nothing, a hiccup must not lock the host out.
fn check_again() {
    task::spawn(async {
        let new = match fetch(HASH_URL).await {
            Err(e) => { warning!("[LobbyPasswordGate] Re-check skipped, hash file unreachable ({e})."); return; }
            Ok(t) if hash::is_supported(&t) => hash::normalize(&t),
            Ok(t) => { warning!("[LobbyPasswordGate] Re-check skipped, invalid hash file (length {}).", t.len()); return; }
        };
        let was_ready = ready();
        if was_ready && new == *S.hash.borrow() { return; }
        *S.hash.borrow_mut() = new;
        if was_ready { S.unlocked.set(false); publish(); S.input.borrow_mut().clear(); mask(); }
        enter(Verifier::Ready);
        info!("[LobbyPasswordGate] {}", if was_ready { "Password changed, locked again, re-entry required." } else { "Hash recovered on re-check." });
    });
}
fn load_trusted() {
    task::spawn(async {
        let set = match fetch(TRUSTED_URL).await {
            Err(e) => { warning!("[LobbyPasswordGate] trusted_hashes.txt unreachable ({e}), keeping the current list."); return; }
            Ok(t) => trusted_in(&t),
        };
        if set.is_empty() { warning!("[LobbyPasswordGate] trusted_hashes.txt has no valid hash, keeping the current list."); return; }
        info!("[LobbyPasswordGate] Trusted list loaded ({} entries).", set.len());
        *S.trusted.borrow_mut() = Some(set);
        S.seen.borrow_mut().clear();
        S.next_look.set(0.0);
    });
}
/// One hash per line, '#' starts a remark.
fn trusted_in(text: &str) -> HashSet<String> {
    text.lines().map(|l| l.split('#').next().unwrap_or("").trim().trim_start_matches('\u{feff}').trim()).filter(|l| l.len() == 64 && l.bytes().all(|b| b.is_ascii_hexdigit())).map(str::to_ascii_lowercase).collect()
}

// ---------------------------------------------------------------------------------------------- trusted players

/// Twice a second, and once more when the start is pressed. Only the host decides, only in a lobby.
fn look_for_trusted() {
    S.next_look.set(engine::unscaled_time() + 0.5);
    let who = if now::am_host() && now::in_lobby_screen() { now::players().into_iter().filter_map(now::data).find(|d| is_trusted(d.Puid())).map(|d| d.PlayerName().to_string()) } else { None };
    if who.is_some() == trusted_here() { return; }
    let before = S.who.replace(who);
    publish();
    match before {
        None => { info!("[LobbyPasswordGate] Trusted player '{}' in the lobby, password gate off.", S.who.borrow().as_deref().unwrap_or("?")); hide(); }
        Some(n) => info!("[LobbyPasswordGate] Trusted player '{n}' gone, password gate {}", if S.unlocked.get() { "stays open (unlocked by password)." } else { "back on." }),
    }
}
fn is_trusted(puid: Str) -> bool {
    if puid.is_null() || puid.is_empty() { return false; }
    let puid = puid.to_string();
    let mut seen = S.seen.borrow_mut();
    if let Some(s) = seen.iter().find(|s| s.0 == puid) { return s.1; }
    let h = kit::hex(&kit::sha256(puid.as_bytes()));
    let yes = S.trusted.borrow().as_ref().map_or_else(|| TRUSTED.contains(&h.as_str()), |t| t.contains(&h));
    seen.push((puid, yes));
    yes
}

// ---------------------------------------------------------------------------------------------- window

fn show() {
    if open() { return; }
    TICK.wake();
    match S.panel.borrow().as_ref().filter(|p| p.root.alive()) {
        Some(p) => { if !S.shown.get() { p.root.SetActive(true); S.shown.set(true); } return; }
        None => {}
    }
    build();
}
/// Lets the player go as well.
fn hide() {
    if S.shown.replace(false) { if let Some(p) = S.panel.borrow().as_ref().filter(|p| p.root.alive()) { p.root.SetActive(false); } }
    if S.frozen.replace(false) { if let Some(me) = now::me() { me.set_moveable(true); } }
}
fn drop_panel() { if let Some(p) = S.panel.take() { if p.root.alive() { UObject::Destroy(p.root.get()); } } }
fn build() {
    S.shown.set(true);
    let root = Gc::new(ui::canvas("LobbyPasswordGatePanel", 8000, false));
    ui::backdrop(root.get(), ());
    let card = ui::center_panel(root.get(), v2(600.0, 340.0));
    let y = ui::title_at(card, &tr("uts.lobbypasswordgate.title"), 16.0, 30.0, ui::TEAL);
    let line = |name: &str, text: &str, size: f32, y: f32, area: Vector2| { let t = ui::label(card, text, size, ui::MUTED, ui::TOP, v2(0.0, y), area, TextAlignmentOptions::Center); t.gameObject().set_name(name); t };
    let hint = line("Hint", "", 17.0, y - 8.0, v2(-60.0, 30.0));
    let field = ui::rounded(card, ui::FIELD, ui::RADIUS_BOX);
    field.set_name("InputBox");
    ui::place(field, [v2(0.08, 1.0), v2(0.92, 1.0), v2(0.5, 1.0)], v2(0.0, y - 50.0), v2(0.0, 50.0));
    let masked = ui::label(field, "", 28.0, Color::WHITE, ui::FILL, Vector2::ZERO, v2(-20.0, 0.0), TextAlignmentOptions::Center);
    ui::fit(masked, 10.0, 28.0);
    masked.set_overflowMode(TextOverflowModes::Ellipsis);
    let status = line("Status", "", 18.0, y - 112.0, v2(-40.0, 28.0));
    line("Footer", &tr("uts.lobbypasswordgate.footer"), 14.0, -340.0 + ui::FRAME_W + 40.0, v2(-40.0, 24.0));
    *S.panel.borrow_mut() = Some(Panel { root, hint: Gc::new(hint), masked: Gc::new(masked), status: Gc::new(status) });
    mask();
    enter(S.verifier.get());
}
fn with_panel(f: impl FnOnce(&Panel)) { if let Some(p) = S.panel.borrow().as_ref().filter(|p| p.root.alive()) { f(p) } }
fn mask() { let dots = "\u{25cf}".repeat(S.input.borrow().chars().count()); with_panel(|p| ui::set_text(p.masked.get(), &dots)); }
/// `key`: the text, "" for none.
fn status(key: &str, color: Color) { with_panel(|p| { p.status.set_color(color); ui::set_text(p.status.get(), &if key.is_empty() { String::new() } else { tr(key) }); }) }
fn fail(key: &str) { status(key, Color::rgb(1.0, 0.3, 0.3)); S.clear_at.set(engine::time() + 2.0); }
fn enter(v: Verifier) {
    S.verifier.set(v);
    let (key, color) = match v {
        Verifier::Loading => ("uts.lobbypasswordgate.hint_loading", Color::rgb(0.9, 0.9, 0.4)),
        Verifier::Failed => ("uts.lobbypasswordgate.hint_failed", SOFT_RED),
        Verifier::Ready => ("uts.lobbypasswordgate.hint_ready", Color::rgb(0.82, 0.82, 0.82)),
    };
    with_panel(|p| { p.hint.set_color(color); ui::set_text(p.hint.get(), &tr(key)); });
    if v == Verifier::Failed { status("uts.lobbypasswordgate.status_blocked", SOFT_RED) } else { status("", ui::BAD) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn list_of_trusted_players() {
        let (a, b) = ("aB".repeat(32), "0".repeat(64));
        let t = super::trusted_in(&format!("\u{feff}{a}  # one\r\n# {b}\n\n  {b}\nabc\n{}\n", "g".repeat(64)));
        assert!(t.len() == 2 && t.contains(&a.to_lowercase()) && t.contains(&b));
    }
}
