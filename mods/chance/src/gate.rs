//! ChanceLobbyPasswordGate.cs: the password in front of the start button. It stays out of the way when Forgotten Fixes has a gate of
//! its own. The verifier and the list of trusted players are the public files the C# mod reads.
use crate::password_hash as hash;
use crate::prelude::*;
use crate::VERSION;
use il2::host::data;
use il2::task;
use std::collections::HashSet;

macro_rules! file { ($name:literal) => { concat!("https://raw.githubusercontent.com/DaUnknown-0/Useful-TOR-stuff/main/", $name) }; }
const HASH_URL: &str = file!("password_hash.txt");
const TRUSTED_URL: &str = file!("trusted_hashes.txt");
const BUILT_IN: [&str; 2] = ["d10f0e308524211c45d93ec3300efca28e35488ea35598196c67b1ababb7fc19", "6000e7a041af292fa9c437cf6d85c0c0d813f67d354b55298fe25f5cb9c8a124"];
const ACTIVE: &str = "LobbyPasswordGate.Active";
const UNLOCKED: &str = "LobbyPasswordGate.Unlocked";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fetch { Loading, Ready, Failed }
struct Panel { root: Gc<GameObject>, hint: Gc<TextMeshProUGUI>, masked: Gc<TextMeshProUGUI>, status: Gc<TextMeshProUGUI> }
struct State {
    unlocked: Cell<bool>, fetch: Cell<Fetch>, retry_at: Cell<f32>, hash: RefCell<String>, checking: Cell<bool>,
    panel: RefCell<Option<Panel>>, shown: Cell<bool>, input: RefCell<String>, error_left: Cell<f32>, frozen: Cell<bool>,
    trusted: RefCell<Option<HashSet<String>>>, present: RefCell<Option<String>>, next_look: Cell<f32>,
}
static S: MainCell<State> = MainCell::new(State {
    unlocked: Cell::new(false), fetch: Cell::new(Fetch::Loading), retry_at: Cell::new(0.0), hash: RefCell::new(String::new()), checking: Cell::new(false),
    panel: RefCell::new(None), shown: Cell::new(false), input: RefCell::new(String::new()), error_left: Cell::new(0.0), frozen: Cell::new(false),
    trusted: RefCell::new(None), present: RefCell::new(None), next_look: Cell::new(0.0),
});

fn useful_active() -> bool { data(ACTIVE).as_bool() }
fn trusted_present() -> bool { S.present.borrow().is_some() }
fn is_unlocked() -> bool { if useful_active() { data(UNLOCKED).as_bool() } else { S.unlocked.get() || trusted_present() } }
/// Whether a panel stands in front of the lobby, for the test plans.
pub fn state() -> String {
    format!("panel={} fetch={} unlocked={} trusted={} other={}", S.shown.get(), match S.fetch.get() { Fetch::Loading => "loading", Fetch::Ready => "ready", Fetch::Failed => "failed" },
        S.unlocked.get(), trusted_present(), useful_active())
}
/// chancegate [nobody | type <text>]: nobody here is trusted any more; a password, confirmed with Enter.
#[cfg(debug_assertions)]
pub fn test(a: &[&str]) -> String {
    match a.first() {
        Some(&"nobody") => { *S.trusted.borrow_mut() = Some(HashSet::new()); trust_tick(true); }
        Some(&"type") => { *S.input.borrow_mut() = a[1..].join(" "); mask(); try_unlock(); }
        _ => {}
    }
    state()
}

pub fn start() {
    TICK.wake();
    if !useful_active() { load_hash(); load_trusted(); }
}

every_frame! { TICK @4; {
    stay();
    if useful_active() { return; }
    trust_tick(false);
    if S.shown.get() && now::lobby_screen().is_none() { hide(); return; }
    let now = engine::unscaled_time();
    if S.fetch.get() == Fetch::Failed {
        if S.retry_at.get() <= 0.0 { S.retry_at.set(now + 15.0); } else if now >= S.retry_at.get() { S.retry_at.set(now + 15.0); load_hash(); }
    }
    if !S.shown.get() { return; }
    if let Some(me) = now::me() { me.set_moveable(false); }
    S.frozen.set(true);
    if Input::GetKeyDown(KeyCode::Escape) { leave(); return; }
    if S.fetch.get() != Fetch::Ready { return; }
    if S.error_left.get() > 0.0 {
        S.error_left.set(S.error_left.get() - engine::delta_time());
        if S.error_left.get() <= 0.0 { with_panel(|p| p.status.set_text("")); }
    }
    typing();
} }
fn typing() {
    let held = |k| Input::GetKey(k);
    if ((held(KeyCode::LeftControl) || held(KeyCode::RightControl)) && Input::GetKeyDown(KeyCode::V)) || (held(KeyCode::LeftShift) && Input::GetKeyDown(KeyCode::Insert)) {
        let clip = GUIUtility::systemCopyBuffer();
        if clip.is_null() { return; }
        let pasted: String = clip.to_string().chars().filter(|c| !c.is_control()).collect();
        if !pasted.is_empty() { S.input.borrow_mut().push_str(&pasted); mask(); }
        return;
    }
    let typed = Input::inputString();
    if typed.is_null() || typed.is_empty() { return; }
    let mut changed = false;
    for c in typed.to_string().chars() {
        match c {
            '\u{8}' => changed |= S.input.borrow_mut().pop().is_some(),
            '\n' | '\r' => { try_unlock(); return; }
            c if !c.is_control() => { S.input.borrow_mut().push(c); changed = true; }
            _ => {}
        }
    }
    if changed { mask(); }
}
fn leave() {
    hide();
    if let Err(e) = guard(|| { if let Some(c) = now::client() { c.ExitGame(DisconnectReasons::ExitGame); } }) { error!("[ChanceLobbyPasswordGate] LeaveGame failed: {e}"); }
}

// ---------------------------------------------------------------------------------------------- password

fn try_unlock() {
    if S.fetch.get() != Fetch::Ready { return; }
    if S.checking.get() { S.input.borrow_mut().clear(); mask(); return; }
    S.error_left.set(0.0);
    let password = S.input.take();
    mask();
    S.checking.set(true);
    status("Checking password...", Color::rgb(1.0, 0.85, 0.4));
    let record = S.hash.borrow().clone();
    task::spawn(async move {
        let against = record.clone();
        let right = kit::work(move || hash::verify(password, &against)).await;
        S.checking.set(false);
        // the answer for an older verifier must not open the current gate
        if S.fetch.get() != Fetch::Ready || record != *S.hash.borrow() { return; }
        match right {
            Ok(true) => { S.unlocked.set(true); hide(); }
            Ok(false) => show_error("Wrong password."),
            Err(_) => show_error("Password check unavailable. Try again."),
        }
    });
}
fn show_error(message: &str) {
    status(message, Color::rgb(1.0, 0.3, 0.3));
    S.error_left.set(2.0);
}

// ---------------------------------------------------------------------------------------------- files

async fn get(url: &'static str) -> Result<String, String> {
    let agent = format!("TOR-ChanceModifier/{VERSION}");
    let r = kit::work(move || kit::http::Request { url, agent: &agent, silence: 15, ..Default::default() }.send()).await??;
    if r.ok() { Ok(r.text().trim().to_string()) } else { Err(format!("HTTP {}", r.status)) }
}
fn load_hash() {
    enter(Fetch::Loading);
    task::spawn(async {
        let ok = match get(HASH_URL).await {
            Err(e) => { error!("[ChanceLobbyPasswordGate] Hash file unreachable ({e})."); false }
            Ok(t) if hash::is_supported(&t) => { *S.hash.borrow_mut() = hash::normalize(&t); info!("[ChanceLobbyPasswordGate] Hash loaded successfully."); true }
            Ok(t) => { error!("[ChanceLobbyPasswordGate] Invalid hash file (length {}).", t.len()); false }
        };
        enter(if ok { Fetch::Ready } else { Fetch::Failed });
    });
}
/// On every join. Whatever goes wrong here changes nothing, a hiccup must not lock the host out.
fn check_again() {
    task::spawn(async {
        let new = match get(HASH_URL).await {
            Err(e) => { warning!("[ChanceLobbyPasswordGate] Re-check skipped, hash file unreachable ({e})."); return; }
            Ok(t) if hash::is_supported(&t) => hash::normalize(&t),
            Ok(t) => { warning!("[ChanceLobbyPasswordGate] Re-check skipped, invalid hash file (length {}).", t.len()); return; }
        };
        if S.fetch.get() != Fetch::Ready || S.hash.borrow().is_empty() {
            *S.hash.borrow_mut() = new;
            enter(Fetch::Ready);
            info!("[ChanceLobbyPasswordGate] Hash recovered on re-check.");
        } else if new != *S.hash.borrow() {
            *S.hash.borrow_mut() = new;
            S.unlocked.set(false);
            S.input.borrow_mut().clear();
            mask();
            enter(Fetch::Ready);
            info!("[ChanceLobbyPasswordGate] Password changed, locked again, re-entry required.");
        }
    });
}
fn load_trusted() {
    task::spawn(async {
        let set = match get(TRUSTED_URL).await {
            Err(e) => { warning!("[ChanceLobbyPasswordGate] trusted_hashes.txt unreachable ({e}), keeping the current list."); return; }
            Ok(t) => trusted_in(&t),
        };
        if set.is_empty() { warning!("[ChanceLobbyPasswordGate] trusted_hashes.txt has no valid hash, keeping the current list."); return; }
        info!("[ChanceLobbyPasswordGate] Trusted list loaded ({} entries).", set.len());
        *S.trusted.borrow_mut() = Some(set);
        S.next_look.set(0.0);
    });
}
/// One hash per line, '#' starts a remark.
fn trusted_in(text: &str) -> HashSet<String> {
    text.split('\n').map(|l| l.split('#').next().unwrap_or("").trim().trim_start_matches('\u{feff}').trim()).filter(|l| l.len() == 64 && l.bytes().all(|b| b.is_ascii_hexdigit())).map(str::to_ascii_lowercase).collect()
}

// ---------------------------------------------------------------------------------------------- trusted players

fn is_trusted(puid: Str) -> bool {
    if puid.is_null() || puid.is_empty() { return false; }
    let h = kit::hex(&kit::sha256(puid.to_string().as_bytes()));
    S.trusted.borrow().as_ref().map_or_else(|| BUILT_IN.contains(&h.as_str()), |t| t.contains(&h))
}
/// Twice a second, and at once when the start is pressed. Not during a round.
fn trust_tick(force: bool) {
    let now = engine::unscaled_time();
    if !force && now < S.next_look.get() { return; }
    S.next_look.set(now + 0.5);
    let client = now::client();
    if client.is_some_and(|c| matches!(c.GameState(), InnerNetClient_GameStates::Started | InnerNetClient_GameStates::Ended)) { return; }
    let who = guard(|| {
        if !client.is_some_and(|c| c.AmHost()) || now::lobby_screen().is_none() { return None; }
        now::players().into_iter().filter_map(now::data).find(|d| is_trusted(d.Puid())).map(|d| d.PlayerName().to_string())
    }).unwrap_or(None);
    if who.is_some() == trusted_present() { return; }
    match S.present.replace(who) {
        None => { info!("[ChanceLobbyPasswordGate] Trusted player '{}' in the lobby, password gate off.", S.present.borrow().as_deref().unwrap_or("?")); hide(); }
        Some(n) => info!("[ChanceLobbyPasswordGate] Trusted player '{n}' gone, password gate back on unless unlocked."),
    }
}

// ---------------------------------------------------------------------------------------------- patches

patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix {
    if !useful_active() { check_again(); load_trusted(); }
} }
patch! { UPDATE = GameStartManager::M_Update, (this: GameStartManager); postfix @LOW {
    if now::client().is_none() || !now::am_host() || useful_active() { return; }
    trust_tick(false);
    if is_unlocked() { hide() } else { show() }
} }
patch! { BEGIN = GameStartManager::M_BeginGame, (this: GameStartManager); prefix {
    if now::client().is_none() || !now::am_host() { return Run; }
    if !useful_active() { trust_tick(true); }
    if is_unlocked() { return Run; }
    show();
    info!("[ChanceLobbyPasswordGate] Game start blocked, password required.");
    Skip
} }

// ---------------------------------------------------------------------------------------------- panel

fn show() {
    if useful_active() || trusted_present() { return; }
    let there = S.panel.borrow().as_ref().is_some_and(|p| p.root.alive());
    if !there { if let Err(e) = guard(build) { error!("[ChanceLobbyPasswordGate] panel: {e}"); return; } }
    if !S.shown.replace(true) || !there { with_panel(|p| p.root.get().SetActive(true)); }
}
/// Lets the player go as well.
fn hide() {
    if S.shown.replace(false) { with_panel(|p| p.root.get().SetActive(false)); }
    if S.frozen.replace(false) { if let Some(me) = now::me() { me.set_moveable(true); } }
}
fn with_panel(f: impl FnOnce(&Panel)) { if let Some(p) = S.panel.borrow().as_ref().filter(|p| p.root.alive()) { f(p) } }
fn mask() { let dots = "\u{25cf}".repeat(S.input.borrow().chars().count()); with_panel(|p| p.masked.set_text(dots.as_str())); }
fn status(text: &str, color: Color) { with_panel(|p| { p.status.set_text(text); p.status.set_color(color); }); }
fn enter(state: Fetch) {
    S.fetch.set(state);
    let red = Color::rgb(1.0, 0.35, 0.35);
    with_panel(|p| match state {
        Fetch::Loading => { p.hint.set_text("Loading configuration..."); p.hint.set_color(Color::rgb(0.9, 0.9, 0.4)); p.masked.set_text(""); p.status.set_text(""); }
        Fetch::Failed => {
            p.hint.set_text("Error: password_hash.txt not reachable.");
            p.hint.set_color(red);
            p.masked.set_text("");
            p.status.set_text("Start blocked until reachable (retry every 15 s).");
            p.status.set_color(red);
        }
        Fetch::Ready => { p.hint.set_text("Enter password and confirm with Enter:"); p.hint.set_color(Color::rgb(0.82, 0.82, 0.82)); p.status.set_text(""); }
    });
}
/// A text across the box, `y` below its upper edge.
fn line(parent: GameObject, y: f32, size: Vector2, text: &str, font: f32, color: Color) -> TextMeshProUGUI {
    ui::label(parent, text, font, color, [v2(0.0, 1.0), v2(1.0, 1.0), v2(0.5, 1.0)], v2(0.0, y), size, TextAlignmentOptions::Center)
}
fn plate(parent: GameObject, name: &str, color: Color) -> GameObject {
    let image = ui::image(parent, name, Sprite::NULL, color);
    image.set_raycastTarget(true);
    image.gameObject()
}
fn build() {
    let root = ui::canvas("ChanceLobbyPasswordGatePanel", 8000, false);
    ui::stretch(plate(root, "Overlay", Color::new(0.0, 0.0, 0.0, 0.72)));
    let card = plate(root, "Box", Color::new(0.08, 0.08, 0.14, 0.98));
    ui::place(card, [v2(0.5, 0.5), v2(0.5, 0.5), v2(0.5, 0.5)], Vector2::ZERO, v2(560.0, 310.0));
    line(card, -22.0, v2(-20.0, 52.0), "LOBBY PASSWORD", 30.0, Color::rgb(0.3, 0.7, 1.0)).set_fontStyle(FontStyles::Bold);
    let hint = line(card, -82.0, v2(-30.0, 30.0), "", 17.0, Color::rgb(0.82, 0.82, 0.82));
    let field = plate(card, "InputBox", Color::rgb(0.14, 0.14, 0.22));
    ui::place(field, [v2(0.08, 1.0), v2(0.92, 1.0), v2(0.5, 1.0)], v2(0.0, -122.0), v2(0.0, 48.0));
    let masked = ui::label(field, "", 28.0, Color::WHITE, ui::FILL, Vector2::ZERO, v2(-20.0, 0.0), TextAlignmentOptions::Center);
    ui::fit(masked, 10.0, 28.0);
    masked.set_overflowMode(TextOverflowModes::Ellipsis);
    let status = line(card, -183.0, v2(-20.0, 28.0), "", 18.0, Color::rgb(1.0, 0.3, 0.3));
    line(card, -240.0, v2(-20.0, 24.0), "[Enter] confirm    [Backspace] delete    [Esc] leave lobby", 14.0, Color::rgb(0.5, 0.5, 0.5));
    *S.panel.borrow_mut() = Some(Panel { root: Gc::new(root), hint: Gc::new(hint), masked: Gc::new(masked), status: Gc::new(status) });
    mask();
    enter(S.fetch.get());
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
