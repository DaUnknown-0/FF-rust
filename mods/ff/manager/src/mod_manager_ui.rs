//! The Mod Manager window in the main menu, four tabs:
//!   Installed  every registered mod: on/off for the next start, update through its own updater, notes, DELETE, GitHub
//!   Catalog    every known mod: installed, switched off or missing, with a download of the newest release
//!   Modpacks   save the current set-up, apply, rename, delete, share as a code through the clipboard
//!   Music      the built-in music and the intro film: download after a confirmation, delete
//! Above them "Update all", the switch for test versions (it also changes the update channel of every mod), the result of the last
//! action, and "Restart now" once something waits for the next start.
use crate::mod_catalog::{self, CatalogEntry, LocalModState, ENTRIES};
use crate::mod_downloader::{self, JobState};
use crate::mod_manager_core::{self, ModInfo, Toggle};
use crate::modpacks::{self, Modpack};
use crate::{mod_manager_delete, restart, rust_switch, SHOW_TEST_VERSIONS};
use ff_base::prelude::*;
use ff_base::ui::Anchor;
use ff_base::version::{set_show_test_versions, show_test_versions, Version};
use ff_base::{input_lock, ui_slider};
use ff_music::music_library::{self as library, Dl};
use ff_music::{intro_film, tracks};
use std::rc::Rc;

const SIZE: Vector2 = v2(1240.0, 880.0);
const EDGE: f32 = ui::FRAME_W + 30.0;
const CARD_H: f32 = 92.0;
/// A label over the whole height, from the left
const LEFT: Anchor = [v2(0.0, 0.0), v2(0.0, 1.0), v2(0.0, 0.5)];
const RIGHT: Anchor = [v2(1.0, 0.5); 3];
/// Over the whole width, from the upper left corner
const WIDE: Anchor = [v2(0.0, 1.0), v2(1.0, 1.0), v2(0.0, 1.0)];
const SMALL: Vector2 = v2(160.0, 34.0);

/// A button and its text, both kept
#[derive(Clone)]
struct Btn(Gc<GameObject>, Gc<TextMeshProUGUI>);
impl From<(GameObject, TextMeshProUGUI)> for Btn { fn from(b: (GameObject, TextMeshProUGUI)) -> Btn { Btn(Gc::new(b.0), Gc::new(b.1)) } }
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab { Installed, Catalog, Modpacks, Music }
struct Card { mods: Rc<Vec<ModInfo>>, index: usize, status: Gc<TextMeshProUGUI>, update: Option<Btn>, notes: bool }
struct CatalogRow { entry: &'static CatalogEntry, status: Gc<TextMeshProUGUI>, download: Gc<GameObject> }
struct Music { film: Gc<TextMeshProUGUI>, film_delete: Gc<GameObject>, film_shown: Cell<Option<i32>>, summary: Gc<TextMeshProUGUI>, load: Btn, shown: Cell<Option<i32>>, songs: Vec<(&'static library::Version, Gc<TextMeshProUGUI>, Btn)> }
/// What the open tab refreshes while downloads run
enum Rows { Installed(Vec<Card>), Catalog(Vec<CatalogRow>), Modpacks(Option<TextMeshProUGUI>), Music(Music) }
struct Window { root: Gc<GameObject>, test_versions: Btn, update_all: Btn, summary: Gc<TextMeshProUGUI>, restart: Gc<GameObject>, confirm: Held<GameObject>, rows: Rows }

struct State {
    window: RefCell<Option<Rc<Window>>>, root: Held<GameObject>, tab: Cell<Tab>, next: Cell<f32>,
    /// "Update all" or a switch of the channel is running
    updating: Cell<bool>, rebuilt_for_notes: Cell<bool>,
    /// Stays when the window is built anew
    summary: RefCell<String>,
    /// "Enable Vanilla" or the choice for The Other Roles is at work.
    vanilla: Cell<bool>,
    /// The modpack being renamed and what has been typed
    renaming: RefCell<Option<(usize, String)>>,
    hidden: RefCell<Vec<Gc<GameObject>>>, disabled: RefCell<Vec<Gc<PassiveButton>>>,
}
static S: MainCell<State> = MainCell::new(State {
    window: RefCell::new(None), root: Held::new(GameObject::NULL), tab: Cell::new(Tab::Installed), next: Cell::new(0.0), updating: Cell::new(false), rebuilt_for_notes: Cell::new(false),
    summary: RefCell::new(String::new()), vanilla: Cell::new(false), renaming: RefCell::new(None), hidden: RefCell::new(Vec::new()), disabled: RefCell::new(Vec::new()),
});
fn window() -> Option<Rc<Window>> { S.window.borrow().clone() }
pub fn is_open() -> bool { S.window.borrow().is_some() }
provide! { mod_manager_open = is_open; }

pub fn show() {
    if is_open() { warning!("Mod Manager is already open."); return; }
    mod_manager_core::maybe_check_for_updates();
    build();
}
fn hide() {
    drop_window();
    show_background();
    S.tab.set(Tab::Installed);
    S.summary.borrow_mut().clear();
    S.renaming.take();
}
fn drop_window() {
    S.window.take();
    let root = S.root.replace(GameObject::NULL);
    if root.alive() { ui_slider::finish_drag(root); UObject::Destroy(root); }
}
fn rebuild() { drop_window(); build(); }
fn build() {
    if let Err(e) = guard(|| { *S.window.borrow_mut() = Some(Rc::new(make())); hide_background(); }) {
        error!("Failed to create Mod Manager UI: {e}");
        drop_window();
        show_background();
    }
    S.next.set(engine::real_time() + 0.25);
}
fn make() -> Window {
    let root = ui::canvas("ModManagerUI", 9999, true);
    S.root.set(root);
    ui::backdrop(root, hide);
    let panel = ui::center_panel(root, SIZE);
    let y = ui::title(panel, &tr("uts.modmanagerui.title")) - 10.0;
    // in vanilla there is nothing here that the other tabs could be about
    let tabs = if rust_switch::vanilla() { 1 } else { 4 };
    for (i, (tab, key)) in [(Tab::Installed, "tab_installed"), (Tab::Catalog, "tab_catalog"), (Tab::Modpacks, "tab_modpacks"), (Tab::Music, "tab_music")].into_iter().take(tabs).enumerate() {
        let color = if S.tab.get() == tab { ui::TEAL_BRIGHT } else { ui::TEAL };
        ui::button_at(panel, &say(key), ui::TOP_LEFT, v2(EDGE + i as f32 * 158.0, y), v2(150.0, 40.0), color, 0.0, move || if S.tab.replace(tab) != tab { rebuild(); });
    }
    let test_versions: Btn = ui::button_at(panel, "", ui::TOP_RIGHT, v2(-EDGE, y), v2(230.0, 40.0), ui::GREY, 0.0, ask_test_versions).into();
    show_channel(&test_versions);
    let update_all: Btn = ui::button_at(panel, &say("update_all_button"), ui::TOP_RIGHT, v2(-EDGE - 242.0, y), v2(190.0, 40.0), ui::BLUE, 0.0, || if !S.updating.get() { task::spawn(run_all(None)); }).into();
    refresh_update_all(&update_all);
    let summary = ui::label(panel, &S.summary.borrow().clone(), 15.0, ui::WARN, ui::TOP, v2(-121.0, y - 50.0), v2(-2.0 * EDGE - 242.0, 40.0), TextAlignmentOptions::Center);
    let restart = ui::button_at(panel, &say("restart_now"), ui::TOP_RIGHT, v2(-EDGE, y - 50.0), v2(230.0, 40.0), ui::AMBER, 0.0, || {
        if restart::busy() { summarize(say("restart_busy"), ui::WARN); } else { confirm(&say("restart_title"), &say("restart_msg"), false, restart::now); }
    }).0;
    restart.SetActive(restart::needed());

    let (scroll, content) = ui::scroll_area(panel, v2(EDGE, ui::FRAME_W + 84.0), v2(-EDGE, y - 102.0));
    let mut end = -4.0;
    let rows = match S.tab.get() { Tab::Installed => cards(content.gameObject(), &mut end), Tab::Catalog => catalog(content.gameObject(), &mut end), Tab::Modpacks => packs(content.gameObject(), &mut end), Tab::Music => music(content.gameObject(), &mut end) };
    content.set_sizeDelta(v2(0.0, end.abs() + 12.0));
    scroll.set_verticalNormalizedPosition(1.0);
    ui::close_button(panel, hide);
    Window { root: Gc::new(root), test_versions, update_all, summary: Gc::new(summary), restart: Gc::new(restart), confirm: Held::new(GameObject::NULL), rows }
}

// ---- small helpers

fn say(key: &str) -> String { tr(&format!("uts.modmanagerui.{key}")) }
fn sayf(key: &str, args: &[&dyn std::fmt::Display]) -> String { trf(&format!("uts.modmanagerui.{key}"), args) }
fn shown(v: Option<Version>) -> String { v.map_or("?".into(), |v| v.show()) }
fn put(t: TextMeshProUGUI, text: &str, color: Color) { t.set_color(color); ui::set_text(t, text); }
fn set_active(go: GameObject, on: bool) { if go.alive() && engine::active_self(go) != on { go.SetActive(on); } }
fn interactable(b: GameObject, on: bool) { if let Some(b) = b.get_in_children::<Button>(false).live() { b.set_interactable(on); } }
fn bold(t: TextMeshProUGUI) -> TextMeshProUGUI { t.set_fontStyle(FontStyles::Bold); t }
fn one_line(t: TextMeshProUGUI) -> TextMeshProUGUI { t.set_enableWordWrapping(false); t }
/// A coloured strip at the left end of a row.
fn strip(row: GameObject, height: f32, color: Color) -> GameObject { let s = ui::field_in(row, Vector2::ZERO, v2(6.0, height), color, 3); s.get::<Image>().set_raycastTarget(false); s }
/// "###......."
fn bar(part: f32) -> String { let n = (part.clamp(0.0, 1.0) * 10.0).ceil() as usize; "#".repeat(n) + &".".repeat(10 - n) }
fn percent(part: f32) -> i32 { (part * 100.0).round_ties_even() as i32 }
fn summarize(text: String, color: Color) {
    if let Some(w) = window() { put(*w.summary, &text, color); }
    *S.summary.borrow_mut() = text;
}
fn confirm(title: &str, message: &str, destructive: bool, yes: impl Fn() + 'static) {
    let Some(w) = window() else { return yes() };
    close_confirm(&w);
    let layer = ui::backdrop(*w.root, ());
    w.confirm.set(layer);
    layer.set_name("ConfirmOverlay");
    let bx = ui::center_panel(layer, v2(600.0, 320.0));
    let y = ui::title_at(bx, title, 14.0, 26.0, ui::TEAL);
    let side = ui::FRAME_W + 24.0;
    ui::label(bx, message, 15.0, Color::WHITE, ui::FILL, Vector2::ZERO, v2(-2.0 * side, -(ui::FRAME_W + 156.0)), TextAlignmentOptions::Top).rectTransform().set_offsetMax(v2(-side, y));
    let close = || if let Some(w) = window() { close_confirm(&w); };
    ui::button(bx, &say("confirm_yes"), v2(-100.0, ui::FRAME_W + 16.0), v2(180.0, 46.0), if destructive { ui::RED } else { ui::GREEN }, move || { close(); yes(); });
    ui::button(bx, &say("confirm_cancel"), v2(100.0, ui::FRAME_W + 16.0), v2(180.0, 46.0), ui::GREY, close);
}
fn close_confirm(w: &Window) { let c = w.confirm.replace(GameObject::NULL); if c.alive() { UObject::Destroy(c); } }

/// Nothing behind the window may react: hides what is called update, button, popup, dialog or confirm on the other canvases and
/// switches the buttons of the menu off. Adds to what is hidden already.
fn hide_background() {
    let root = S.root.get();
    for c in UObject::find_all::<Canvas>(false).iter().filter(|c| c.sortingOrder() < 9999 && c.gameObject().activeInHierarchy()) {
        for t in c.all_in_children::<Transform>(true).iter() {
            let go = t.gameObject();
            if !go.activeInHierarchy() || t.IsChildOf(root.transform()) { continue; }
            let name = t.name().to_string().to_lowercase();
            if ["update", "button", "popup", "dialog", "confirm"].iter().any(|w| name.contains(w)) { S.hidden.borrow_mut().push(go.into()); go.SetActive(false); }
        }
    }
    for b in UObject::find_all::<PassiveButton>(false).iter().filter(|b| b.enabled() && !b.transform().IsChildOf(root.transform())) { S.disabled.borrow_mut().push(b.into()); b.set_enabled(false); }
}
fn show_background() {
    for b in S.disabled.take() { if b.alive() { b.set_enabled(true); } }
    for go in S.hidden.take() { if go.alive() { go.SetActive(true); } }
}

// ---- while the window is open

every_frame! { WINDOW @8; {
    if !is_open() { return; }
    stay();
    let Some(w) = window() else { return };
    input_lock::own(|| keys(&w));
    if !S.window.borrow().as_ref().is_some_and(|n| Rc::ptr_eq(n, &w)) || engine::real_time() < S.next.get() { return; }
    S.next.set(engine::real_time() + 0.25);
    let mut new_notes = false;
    match &w.rows {
        Rows::Installed(l) => for c in l { refresh_card(c); new_notes |= !c.notes && notes_waiting(c.info()); },
        Rows::Catalog(l) => l.iter().for_each(refresh_catalog),
        Rows::Music(m) => refresh_music(m),
        Rows::Modpacks(_) => {}
    }
    // an update that was found after the window was built: its notes need a fresh card. Once.
    if new_notes && !S.updating.get() && !S.rebuilt_for_notes.replace(true) { rebuild(); return; }
    if !S.updating.get() { refresh_update_all(&w.update_all); }
    set_active(*w.restart, restart::needed());
} }
/// The name of a modpack takes typed text. Escape closes the innermost thing: the renaming, the confirmation, the window.
fn keys(w: &Window) {
    let escape = Input::GetKeyDown(KeyCode::Escape);
    if S.renaming.borrow().is_none() {
        if escape { if w.confirm.get().alive() { close_confirm(w) } else { hide() } }
        return;
    }
    if escape { S.renaming.take(); rebuild(); return; }
    let typed = Input::inputString().to_string();
    let mut text = S.renaming.borrow().as_ref().map(|r| r.1.clone()).unwrap_or_default();
    for c in typed.chars() {
        match c {
            '\u{8}' => { text.pop(); }
            '\n' | '\r' => { store_typed(&text); finish_rename(); return; }
            c if !c.is_control() && text.chars().count() < 40 => text.push(c),
            _ => {}
        }
    }
    if !typed.is_empty() { store_typed(&text); }
    if let Rows::Modpacks(Some(label)) = &w.rows { ui::set_text(*label, &(text + if engine::unscaled_time().rem_euclid(1.0) < 0.55 { "_" } else { " " })); }
}
fn store_typed(text: &str) { if let Some(r) = S.renaming.borrow_mut().as_mut() { r.1 = text.into(); } }
fn finish_rename() {
    let r = S.renaming.take();
    if let Some((i, name)) = r.filter(|r| !r.1.trim().is_empty()) {
        modpacks::rename(i, &name);
        if let Some(p) = modpacks::all().get(i) { summarize(sayf("modpack_renamed", &[&p.name]), ui::GOOD); }
    }
    rebuild();
}

// ---- test versions and "Update all"

fn show_channel(b: &Btn) {
    let on = show_test_versions();
    ui::set_text(*b.1, &say(if on { "test_versions_on" } else { "test_versions_off" }));
    ui::recolor(*b.0, if on { ui::GREEN } else { ui::GREY });
}
fn ask_test_versions() {
    if S.updating.get() { return; }
    let on = !show_test_versions();
    let (state, channel) = if on { ("ON", "TEST") } else { ("OFF", "STABLE") };
    let affected = mod_manager_core::all_mods().iter().filter(|m| m.running && m.has_channel_release(!on)).count();
    let msg = if affected > 0 { sayf("confirm_switch_msg_affected", &[&state, &affected, &channel]) } else { sayf("confirm_switch_msg_none", &[&state, &channel]) };
    confirm(&say("confirm_switch_title"), &msg, false, move || {
        set_show_test_versions(on);
        SHOW_TEST_VERSIONS.set(on);
        if let Some(w) = window() { show_channel(&w.test_versions); }
        if affected > 0 { task::spawn(run_all(Some(!on))); }
    });
}
fn refresh_update_all(b: &Btn) {
    let on = !S.updating.get() && mod_manager_core::all_mods().iter().any(|m| m.running && m.has_update());
    ui::recolor(*b.0, if on { ui::BLUE } else { ui::GREY });
    interactable(*b.0, on);
}
/// One mod after the other: None updates, Some(stable) installs the newest release of that channel, also an older one.
async fn run_all(channel: Option<bool>) {
    if S.updating.replace(true) { return; }
    if let Some(w) = window() { refresh_update_all(&w.update_all); if channel.is_none() { ui::set_text(*w.update_all.1, &say("updating_label")); } }
    let (mut done, mut failed) = (0, 0);
    for m in mod_manager_core::all_mods().iter() {
        if !m.running || !channel.map_or_else(|| m.has_update(), |c| m.has_channel_release(c)) { continue; }
        if (channel.is_none() && m.update_state() == 2) || install(m, channel).await { done += 1 } else { failed += 1 }
    }
    S.updating.set(false);
    let (text, color) = match channel {
        None if done + failed == 0 => (say("update_all_none"), ui::MUTED),
        None if failed == 0 => (sayf("update_all_ok", &[&done]), ui::GOOD),
        None => (sayf("update_all_partial", &[&done, &failed]), ui::WARN),
        Some(stable) if failed == 0 => (sayf("channel_switch_summary_ok", &[&done, if stable { &"Stable" } else { &"Test" }]), ui::GOOD),
        Some(_) => (sayf("channel_switch_summary_partial", &[&done, &failed]), ui::WARN),
    };
    summarize(text, color);
    if let Some(w) = window() { if channel.is_none() { ui::set_text(*w.update_all.1, &say("update_all_button")); } refresh_update_all(&w.update_all); }
}
/// An updater that is still checking ignores the order: repeated every 2 s, 20 s long. After that only 90 s without any progress count
/// as failed, a slow line may take as long as it needs.
async fn install(m: &ModInfo, channel: Option<bool>) -> bool {
    let start = || match channel { None => m.trigger_update(), Some(c) => m.switch_channel(c) };
    start();
    let (mut wait, mut retry) = (20.0, 2.0);
    while wait > 0.0 && !matches!(m.update_state(), 1..=3) {
        let dt = engine::delta_time();
        wait -= dt;
        retry -= dt;
        if retry <= 0.0 { retry = 2.0; start(); }
        task::next_frame().await;
    }
    let (mut left, mut last) = (90.0, -1.0);
    while left > 0.0 && !matches!(m.update_state(), 2 | 3) {
        let p = m.update_progress();
        if p != last { last = p; left = 90.0; }
        left -= engine::delta_time();
        task::next_frame().await;
    }
    m.update_state() == 2
}

// ---- tab 1: installed mods

impl Card { fn info(&self) -> &ModInfo { &self.mods[self.index] } }
fn has_repo(m: &ModInfo) -> bool { !m.owner.trim().is_empty() && !m.repo.trim().is_empty() }
fn wanted(m: &ModInfo) -> bool { m.enabled.as_ref().is_none_or(|e| e.get()) }
fn cards(parent: GameObject, y: &mut f32) -> Rows {
    if rust_switch::active() { vanilla(parent, y); if !rust_switch::vanilla() { original_tor(parent, y); } }
    let mods = mod_manager_core::all_mods();
    Rows::Installed((0..mods.len()).map(|i| card(parent, &mods, i, y)).collect())
}
/// "Enable Vanilla": every mod off and the normal The Other Roles on, or back again. Both with the next start, so the game restarts at once.
fn vanilla(parent: GameObject, y: &mut f32) {
    let on = rust_switch::vanilla();
    let row = ui::row(parent, *y, CARD_H, 2.0, ui::FIELD);
    row.set_name("Vanilla");
    strip(row, CARD_H, if on { ui::GREEN } else { ui::GREY });
    one_line(bold(ui::text(row, "Vanilla", 24.0, Color::WHITE, v2(20.0, -8.0), v2(700.0, 32.0))));
    let (text, color) = if on { ("vanilla_on", ui::GOOD) } else { ("vanilla_text", ui::MUTED) };
    ui::text(row, &say(text), 15.0, color, v2(20.0, -40.0), v2(820.0, 44.0));
    let label = if on { "vanilla_disable" } else { "vanilla_enable" };
    ui::button_at(row, &say(label), ui::TOP_RIGHT, v2(-14.0, -24.0), v2(240.0, 44.0), if on { ui::GREEN } else { ui::AMBER }, 0.0, move || {
        if restart::busy() || S.vanilla.get() { return summarize(say("restart_busy"), ui::WARN); }
        let mut ask = say(if on { "vanilla_ask_off" } else { "vanilla_ask" });
        if !on && !rust_switch::vanilla_fits() { ask = format!("{}\n\n{ask}", say("vanilla_missing")); }
        confirm(&say(label), &ask, false, move || if !S.vanilla.replace(true) { task::spawn(switch_vanilla(!on)); });
    });
    *y -= CARD_H + 10.0;
}
async fn switch_vanilla(on: bool) { switch_now(on, if on { "vanilla on" } else { "vanilla off" }, move || rust_switch::want_vanilla(on)).await }
/// Notes the wish and restarts. `original`: The Other Roles in C# is needed for it, and fetched where it was never installed.
async fn switch_now(original: bool, what: &str, note: impl FnOnce() -> std::io::Result<()>) {
    let fetched = if original && !rust_switch::vanilla_fits() {
        rust_switch::fetch_tor(|p| summarize(sayf("status_downloading_progress", &[&percent(p), &bar(p)]), ui::BLUE)).await
    } else { Ok(()) };
    S.vanilla.set(false);
    match fetched.and_then(|()| note().map_err(|e| e.to_string())) {
        Ok(()) => { info!("[RustSwitch] from the next start on: {what}"); restart::now(); }
        Err(e) => { warning!("[RustSwitch] {e}"); summarize(sayf("vanilla_failed", &[&e]), ui::BAD); }
    }
}
/// The Other Roles of its makers knows nothing of this window and never registers: without this card there would be no way back to Rust.
fn original_tor(parent: GameObject, y: &mut f32) {
    let tor = &mod_catalog::TOR;
    if rust_switch::is_rust(tor.guid) { return; }
    let all = crate::plugins::all();
    let Some(version) = all.iter().find(|p| p.guid == tor.guid).and_then(|p| p.version) else { return };
    let row = ui::row(parent, *y, CARD_H, 2.0, ui::FIELD);
    row.set_name(format!("Mod_{}", tor.guid));
    strip(row, CARD_H, Color::rgb(1.0, 0.21, 0.12));
    let name = format!("{} <size=70%><color=#B9C1C5>v{}</color> <color=#8C969B>C#</color></size>", tor.name, shown(Some(version)));
    one_line(bold(ui::text(row, &name, 24.0, Color::WHITE, v2(20.0, -8.0), v2(700.0, 32.0))));
    one_line(ui::text(row, &format!("{}   <color=#4D5C70>{}</color>", sayf("repository_line", &[&"TheOtherRolesAU", &"TheOtherRoles"]), tor.guid), 12.0, ui::MUTED, v2(20.0, -64.0), v2(760.0, 18.0)));
    tor_choice(row, false);
    ui::button_at(row, &say("github_button"), ui::TOP_RIGHT, v2(-14.0, -50.0), SMALL, ui::GREY, 0.0, || Application::OpenURL("https://github.com/TheOtherRolesAU/TheOtherRoles"));
    *y -= CARD_H + 10.0;
}
/// On the card of The Other Roles: C# as its makers released it, or ours in Rust. Everybody in a lobby needs the same one.
fn tor_choice(row: GameObject, in_rust: bool) {
    let label = sayf("tor_use", &[if in_rust { &"C#" } else { &"Rust" }]);
    let kept = if in_rust { None } else { rust_switch::tor_kept() };
    let color = if kept.is_some() || in_rust { ui::GREY } else { ui::GREEN };
    ui::button_at(row, &label, ui::TOP_RIGHT, v2(-184.0, -50.0), SMALL, color, 0.0, { let label = label.clone(); move || {
        if let Some(why) = &kept { return summarize(sayf("tor_kept", &[why]), ui::WARN); }
        if restart::busy() || S.vanilla.get() { return summarize(say("restart_busy"), ui::WARN); }
        let mut ask = format!("{}\n\n{}", say(if in_rust { "tor_original" } else { "tor_rust" }), say("tor_same"));
        if in_rust && !rust_switch::vanilla_fits() { ask = format!("{}\n\n{ask}", say("vanilla_missing")); }
        confirm(&label, &ask, false, move || if !S.vanilla.replace(true) {
            task::spawn(switch_now(in_rust, if in_rust { "The Other Roles in C#" } else { "The Other Roles in Rust" }, move || rust_switch::want_tor(!in_rust)));
        });
    } });
}
fn card(parent: GameObject, mods: &Rc<Vec<ModInfo>>, index: usize, y: &mut f32) -> Card {
    let m = &mods[index];
    let row = ui::row(parent, *y, CARD_H, 2.0, ui::FIELD);
    row.set_name(format!("Mod_{}", m.guid));
    let edge = strip(row, CARD_H, if m.running { m.color } else { ui::FRAME });
    let made = if m.rust { "<color=#E8A35C>Rust</color>" } else { "<color=#8C969B>C#</color>" };
    let name = format!("{} <size=70%><color=#B9C1C5>v{}</color> {made}</size>", m.name, if m.rust { m.version.map_or("?".into(), |v| v.name()) } else { shown(m.version) });
    one_line(bold(ui::text(row, &name, 24.0, if m.running { Color::WHITE } else { ui::MUTED }, v2(20.0, -8.0), v2(700.0, 32.0)))).set_overflowMode(TextOverflowModes::Ellipsis);
    let mut c = Card { mods: mods.clone(), index, status: Gc::new(ui::text(row, "", 15.0, ui::MUTED, v2(20.0, -40.0), v2(700.0, 22.0))), update: None, notes: false };

    // a mod deleted in this session runs until the restart: it keeps its card, without buttons
    if !mod_manager_delete::was_deleted(&m.guid) {
        let alone = rust_switch::vanilla();
        if m.guid != crate::mod_catalog::TOR.guid && !alone { switch(row, mods, index, v2(-184.0, -10.0), |m| m.enabled.as_ref(), |m, on| {
            if on != m.running { (say("restart_required"), ui::AMBER) } else if on { (say("disable_button"), ui::YELLOW) } else { (say("enable_button"), ui::GREEN) }
        }); }
        if m.guid == crate::mod_catalog::TOR.guid && !alone && rust_switch::active() { tor_choice(row, true); }
        let all = mods.clone();
        c.update = Some(ui::button_at(row, &say("update_now_button"), ui::TOP_RIGHT, v2(-14.0, -10.0), SMALL, ui::BLUE, 0.0, move || {
            info!("Triggering update for {}...", all[index].name);
            all[index].trigger_update();
            let Some(w) = window() else { return };
            if let Rows::Installed(l) = &w.rows { if let Some(c) = l.get(index) { update_button(c, Some((&say("downloading_button"), false))); } }
        }).into());
        if m.extra.is_some() && !alone {
            switch(row, mods, index, v2(-184.0, -50.0), |m| m.extra.as_ref(), |m, on| {
                let label = m.extra_label.clone().filter(|l| !l.is_empty()).unwrap_or_else(|| say("extra_toggle_default_label"));
                (sayf("extra_toggle_label", &[&label, if on { &"ON" } else { &"OFF" }]), if on { ui::GREEN } else { ui::GREY })
            });
        }
        if mod_manager_delete::can_delete(m) {
            let all = mods.clone();
            ui::button_at(row, &say("delete_button"), ui::TOP_RIGHT, v2(if m.extra.is_some() { -354.0 } else { -184.0 }, -50.0), SMALL, ui::RED, 0.0, move || ask_delete(&all, index));
        }
    }
    if has_repo(m) {
        let url = format!("https://github.com/{}/{}", m.owner, m.repo);
        ui::button_at(row, &say("github_button"), ui::TOP_RIGHT, v2(-14.0, -50.0), SMALL, ui::GREY, 0.0, move || Application::OpenURL(url.as_str()));
    }
    refresh_card(&c);

    let mut height = CARD_H;
    let notes = if m.has_update() { short_notes(&m.release_notes().unwrap_or_default()) } else { String::new() };
    if !notes.is_empty() {
        c.notes = true;
        let h = (notes.split('\n').count() as f32 * 18.0 + 26.0).clamp(50.0, 200.0);
        let width = SIZE.x - 2.0 * EDGE - 60.0;
        let area = ui::field_in(row, v2(20.0, -CARD_H), v2(width, h), ui::BODY, 6);
        area.get::<Image>().set_raycastTarget(false);
        ui::text(area, &sayf("whats_new", &[&notes]), 13.0, Color::rgb(0.82, 0.82, 0.86), v2(12.0, -8.0), v2(width - 24.0, h - 12.0)).set_overflowMode(TextOverflowModes::Truncate);
        height += h + 10.0;
    }
    let rect = row.get::<RectTransform>();
    rect.set_sizeDelta(v2(rect.sizeDelta().x, height));
    edge.get::<RectTransform>().set_sizeDelta(v2(6.0, height));

    let guid = if m.guid.chars().count() > 50 { m.guid.chars().take(47).collect::<String>() + "..." } else { m.guid.clone() };
    let repo = if has_repo(m) { sayf("repository_line", &[&m.owner, &m.repo]) } else { say("local_mod_line") };
    one_line(ui::text(row, &format!("{repo}   <color=#4D5C70>{guid}</color>"), 12.0, ui::MUTED, v2(20.0, -64.0), v2(760.0, 18.0)));
    *y -= height + 10.0;
    c
}
/// A button for one of the two switches of a mod.
fn switch(row: GameObject, mods: &Rc<Vec<ModInfo>>, index: usize, at: Vector2, of: fn(&ModInfo) -> Option<&Toggle>, look: fn(&ModInfo, bool) -> (String, Color)) {
    let button = Rc::new((Held::new(GameObject::NULL), Held::new(TextMeshProUGUI::NULL)));
    let apply = move |b: &(Held<GameObject>, Held<TextMeshProUGUI>), m: &ModInfo, on: bool| { let (text, color) = look(m, on); ui::set_text(b.1.get(), &text); ui::recolor(b.0.get(), color); };
    let (mine, all) = (button.clone(), mods.clone());
    let made = ui::button_at(row, "", ui::TOP_RIGHT, at, SMALL, ui::GREY, 0.0, move || {
        let m = &all[index];
        let Some(t) = of(m) else { return };
        let done = guard(|| { let on = !t.get(); t.set(on); on });
        match done {
            Ok(on) => { apply(&mine, m, on); info!("Toggled {} to {}", m.name, look(m, on).0); }
            Err(e) => { error!("Failed to toggle {}: {e}", m.name); ui::set_text(mine.1.get(), &say("error_label")); }
        }
    });
    button.0.set(made.0);
    button.1.set(made.1);
    apply(&button, &mods[index], of(&mods[index]).is_none_or(|t| t.get()));
}
fn ask_delete(mods: &Rc<Vec<ModInfo>>, index: usize) {
    let m = &mods[index];
    let mut msg = sayf("delete_msg", &[&m.name, &library::mb(mod_manager_delete::bytes(&mod_manager_delete::targets(m)))]);
    let dependents = mod_manager_delete::dependents(&m.guid);
    if !dependents.is_empty() { msg += "\n\n"; msg += &sayf("delete_deps", &[&dependents.join(", ")]); }
    let all = mods.clone();
    confirm(&say("delete_title"), &msg, true, move || {
        let m = &all[index];
        let r = mod_manager_delete::delete(m);
        rebuild();
        if r.unqueued > 0 { summarize(sayf("delete_failed", &[&m.name, &r.unqueued]), ui::BAD); }
        else { summarize(sayf("delete_result", &[&m.name, &r.removed, &r.pending]), if r.pending > 0 { ui::WARN } else { ui::GOOD }); }
    });
}
/// The status line and the update button.
fn refresh_card(c: &Card) {
    let m = c.info();
    let status = |key: &str, color| put(*c.status, &say(key), color);
    if mod_manager_delete::was_deleted(&m.guid) { status("status_deleted_restart", ui::WARN); return update_button(c, None); }
    match if m.running { m.update_state() } else { 0 } {
        1 => {
            let p = m.update_progress().clamp(0.0, 1.0);
            put(*c.status, &sayf("status_downloading_progress", &[&percent(p), &bar(p)]), ui::BLUE);
            return update_button(c, Some((&say("downloading_button"), false)));
        }
        2 => { status("status_updated_restart", ui::WARN); return update_button(c, None); }
        3 => { status("status_update_failed", ui::BAD); return update_button(c, Some((&say("retry_button"), true))); }
        _ => {}
    }
    let on = wanted(m);
    if on == m.running && on && m.has_update() { status("status_update_available", ui::AMBER); return update_button(c, Some((&say("update_now_button"), true))); }
    if on != m.running { status(if on { "status_restart_enable" } else { "status_restart_disable" }, ui::WARN) }
    else if !on { status("status_disabled", ui::MUTED) }
    else if !has_repo(m) { status("status_local", ui::MUTED) }
    else if !m.check_completed() { status("status_checking", ui::WARN) }
    else if !m.releases_loaded() { status("status_check_unavailable", ui::AMBER) }
    else { status("status_up_to_date", ui::GOOD) }
    update_button(c, None);
}
/// None: no button. Otherwise its text and whether it can be clicked.
fn update_button(c: &Card, look: Option<(&str, bool)>) {
    let Some(b) = c.update.as_ref().filter(|b| b.0.alive()) else { return };
    set_active(*b.0, look.is_some());
    let Some((text, on)) = look else { return };
    ui::set_text(*b.1, text);
    interactable(*b.0, on);
    ui::recolor(*b.0, if on { ui::BLUE } else { ui::GREY });
}
fn notes_waiting(m: &ModInfo) -> bool { m.has_update() && m.update_state() == 0 && m.release_notes().is_some_and(|n| !short_notes(&n).is_empty()) }
/// Release notes for a card: without the Markdown signs, 10 lines or 600 characters at most, and nothing that is read as a tag.
fn short_notes(raw: &str) -> String {
    let lines: Vec<String> = raw.replace("\r\n", "\n").replace('\r', "\n").split('\n').map(|l| {
        let l = l.trim();
        let signs = l.bytes().take(6).take_while(|b| *b == b'#').count();
        let l = if signs > 0 { l[signs..].trim_start() } else { l };
        let l = match l.strip_prefix(['*', '-', '+']) { Some(r) if r.starts_with(char::is_whitespace) => format!("\u{2022} {}", r.trim_start()), _ => l.into() };
        without_links(&l).replace("**", "").replace("__", "").replace('`', "")
    }).collect();
    let all = lines.join("\n");
    let all = all.trim();
    let mut out = all.split('\n').take(10).collect::<Vec<_>>().join("\n");
    if out.chars().count() > 600 { out = out.chars().take(600).collect::<String>().trim_end().into(); }
    let cut = out.len() < all.len();
    out.replace('<', "<\u{200B}") + if cut { " ..." } else { "" }
}
/// `[text](address)` becomes `text`.
fn without_links(line: &str) -> String {
    let (mut out, mut rest) = (String::new(), line);
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        let link = after.find(']').filter(|n| *n > 0).and_then(|n| Some((n, n + 2 + after[n + 1..].strip_prefix('(')?.find(')')?)));
        match link {
            Some((n, end)) => { out += &rest[..open]; out += &after[..n]; rest = &after[end + 1..]; }
            None => { out += &rest[..open + 1]; rest = after; }
        }
    }
    out + rest
}

// ---- tab 2: the catalog

fn catalog(parent: GameObject, y: &mut f32) -> Rows {
    ui::text(parent, &say("catalog_hint"), 14.0, ui::MUTED, v2(4.0, *y), v2(1000.0, 22.0));
    *y -= 30.0;
    let test = show_test_versions();
    Rows::Catalog(ENTRIES.iter().enumerate().map(|(i, entry)| {
        let row = ui::row(parent, *y, 66.0, 2.0, ui::FIELD);
        row.set_name(format!("Catalog_{}", entry.guid));
        *y -= 74.0;
        let state = mod_catalog::state_of(entry).0;
        strip(row, 66.0, match state { LocalModState::Active => ui::GREEN, LocalModState::Disabled => ui::AMBER, _ => ui::FRAME });
        let left = |text: &str, size, color, at| ui::label(row, text, size, color, LEFT, at, v2(420.0, 0.0), TextAlignmentOptions::Left);
        bold(left(entry.name, 20.0, if state == LocalModState::Missing { ui::MUTED } else { Color::WHITE }, v2(20.0, 8.0)));
        left(&sayf("repository_line", &[&entry.owner, &entry.repo]), 12.0, ui::RULE, v2(20.0, -16.0));
        let status = left("", 15.0, ui::MUTED, v2(450.0, 0.0));
        let download = ui::button_at(row, &say(if test { "download_pre_button" } else { "download_button" }), RIGHT, v2(-14.0, 0.0), v2(200.0, 40.0), ui::TEAL, 0.0, move || {
            mod_downloader::enqueue(entry, mod_downloader::latest(test));
            if let Some(w) = window() { if let Rows::Catalog(l) = &w.rows { l.get(i).inspect(|r| refresh_catalog(r)); } }
        }).0;
        let row = CatalogRow { entry, status: Gc::new(status), download: Gc::new(download) };
        refresh_catalog(&row);
        row
    }).collect())
}
fn refresh_catalog(r: &CatalogRow) {
    let v = |v: Option<Version>| v.map(|v| format!("v{}", v.show())).unwrap_or_default();
    let job = mod_downloader::job_of(r.entry.id);
    let (text, color, button) = match job.as_ref().map(|j| (j.state.get(), j)) {
        Some((JobState::Working, j)) => (trf("uts.modsync.row_downloading", &[&bar(j.progress.get()), &percent(j.progress.get())]), ui::BLUE, false),
        Some((JobState::Pending, _)) => (say("catalog_queued"), ui::BLUE, false),
        Some((JobState::Failed, j)) => (tr(j.error.get().unwrap_or("uts.modsync.error_download")), ui::BAD, true),
        Some((JobState::Done, j)) if j.no_change.get() => (sayf("catalog_current", &[&v(j.version.get())]), ui::GOOD, true),
        Some((JobState::Done, j)) => (sayf("catalog_installed_restart", &[&v(j.version.get())]), ui::WARN, false),
        None => match mod_catalog::state_of(r.entry) {
            (LocalModState::Active, ver) => (sayf("catalog_active", &[&v(ver)]), ui::GOOD, true),
            (LocalModState::Disabled, ver) => (sayf("catalog_disabled", &[&v(ver)]), ui::WARN, true),
            _ => (say("catalog_missing"), ui::MUTED, true),
        },
    };
    put(*r.status, &text, color);
    set_active(*r.download, button);
}

// ---- tab 3: modpacks

fn packs(parent: GameObject, y: &mut f32) -> Rows {
    ui::text(parent, &say("modpacks_hint"), 14.0, ui::MUTED, v2(4.0, *y), v2(1100.0, 40.0));
    *y -= 46.0;
    ui::button_at(parent, &say("modpack_new"), ui::TOP_LEFT, v2(4.0, *y), v2(300.0, 44.0), ui::TEAL, 0.0, || {
        let p = modpacks::from_current(&modpacks::free_name(&say("modpack_stem")));
        summarize(sayf("modpack_saved", &[&p.name, &p.mods.len()]), ui::GOOD);
        modpacks::add(p);
        rebuild();
    });
    ui::button_at(parent, &say("modpack_import"), ui::TOP_LEFT, v2(316.0, *y), v2(300.0, 44.0), ui::BLUE, 0.0, import);
    *y -= 60.0;
    let all = modpacks::all();
    if all.is_empty() {
        ui::text(parent, &say("modpack_none"), 15.0, ui::MUTED, v2(4.0, *y), v2(1000.0, 24.0)).set_fontStyle(FontStyles::Italic);
        *y -= 30.0;
    }
    let mut field = None;
    for (i, p) in all.into_iter().enumerate() { if let Some(t) = pack(parent, i, p, *y) { field = Some(t); } *y -= 94.0; }
    Rows::Modpacks(field)
}
fn import() {
    let (p, unknown) = match Modpack::from_code(&GUIUtility::systemCopyBuffer().to_string()) { Ok(r) => r, Err(key) => return summarize(tr(key), ui::BAD) };
    if modpacks::all().iter().any(|x| x.code() == p.code()) { return summarize(sayf("modpack_duplicate", &[&p.name]), ui::WARN); }
    if unknown > 0 { summarize(sayf("modpack_imported_unknown", &[&p.name, &unknown]), ui::WARN) } else { summarize(sayf("modpack_imported", &[&p.name]), ui::GOOD) }
    modpacks::add(p);
    rebuild();
}
/// One row; the typing field when this pack is being renamed (Enter saves, Escape cancels).
fn pack(parent: GameObject, i: usize, p: Modpack, y: f32) -> Option<TextMeshProUGUI> {
    let row = ui::row(parent, y, 86.0, 2.0, ui::FIELD);
    let typed = S.renaming.borrow().as_ref().filter(|r| r.0 == i).map(|r| r.1.clone());
    let field = typed.map(|typed| {
        let f = ui::field_in(row, v2(14.0, -6.0), v2(420.0, 34.0), ui::BODY, 8);
        f.get::<Image>().set_raycastTarget(false);
        one_line(bold(ui::text(f, &typed, 20.0, Color::WHITE, v2(10.0, -4.0), v2(400.0, 28.0))))
    });
    if field.is_none() { bold(ui::label(row, &p.name, 20.0, Color::WHITE, WIDE, v2(20.0, -10.0), v2(-700.0, 28.0), TextAlignmentOptions::Left)); }
    ui::label(row, &p.describe(), 14.0, ui::MUTED, WIDE, v2(20.0, -42.0), v2(-700.0, 36.0), TextAlignmentOptions::TopLeft);

    let p = Rc::new(p);
    let q = p.clone();
    ui::button_at(row, &say("modpack_apply"), RIGHT, v2(-14.0, 0.0), v2(160.0, 42.0), ui::TEAL, 0.0, move || {
        let p = q.clone();
        confirm(&say("modpack_apply_title"), &sayf("modpack_apply_msg", &[&p.name, &p.describe()]), false, move || {
            let r = modpacks::apply(&p);
            let mut text = sayf("modpack_applied", &[&r.downloads, &r.enabled, &r.disabled]);
            if !r.errors.is_empty() { text += " "; text += &sayf("modpack_apply_errors", &[&r.errors.join(", ")]); }
            summarize(text, if r.errors.is_empty() { ui::GOOD } else { ui::WARN });
            S.tab.set(Tab::Catalog);
            rebuild();
        });
    });
    let q = p.clone();
    ui::button_at(row, &say("modpack_copy"), RIGHT, v2(-186.0, 0.0), v2(190.0, 42.0), ui::BLUE, 0.0, move || {
        GUIUtility::set_systemCopyBuffer(q.code().as_str());
        summarize(sayf("modpack_copied", &[&q.name]), ui::GOOD);
    });
    let (key, color) = if field.is_some() { ("modpack_rename_save", ui::GREEN) } else { ("modpack_rename", ui::GREY) };
    let q = p.clone();
    ui::button_at(row, &say(key), RIGHT, v2(-530.0, 0.0), v2(130.0, 42.0), color, 0.0, move || {
        if S.renaming.borrow().as_ref().is_some_and(|r| r.0 == i) { return finish_rename(); }
        S.renaming.replace(Some((i, q.name.clone())));
        rebuild();
    });
    ui::button_at(row, &say("modpack_delete"), RIGHT, v2(-388.0, 0.0), v2(130.0, 42.0), ui::RED, 0.0, move || {
        confirm(&say("modpack_delete_title"), &sayf("modpack_delete_msg", &[&p.name]), false, move || {
            modpacks::delete(i);
            let r = S.renaming.take().filter(|r| r.0 != i).map(|(r, t)| (if r > i { r - 1 } else { r }, t));
            S.renaming.replace(r);
            rebuild();
        });
    });
    field
}

// ---- tab 4: music

fn music(parent: GameObject, y: &mut f32) -> Rows {
    let left = |row, text: &str, size, color, x, width| ui::label(row, text, size, color, LEFT, v2(x, 0.0), v2(width, 0.0), TextAlignmentOptions::Left);
    // the film loads by itself at the first start; once deleted only its button in the main menu brings it back
    let row = ui::row(parent, *y, 50.0, 2.0, ui::FIELD);
    let film = left(row, "", 16.0, ui::MUTED, 16.0, 880.0);
    let film_delete = ui::button_at(row, &say("film_delete"), RIGHT, v2(-12.0, 0.0), v2(200.0, 38.0), ui::RED, 0.0, || {
        let bytes = intro_film::local_bytes();
        if bytes == 0 && !intro_film::syncing() { return; }
        confirm(&say("film_delete"), &sayf("film_delete_msg", &[&library::mb(bytes)]), false, || { intro_film::delete(); refresh_open_music(true); });
    }).0;
    *y -= 62.0;
    ui::text(parent, &say("music_hint"), 14.0, ui::MUTED, v2(4.0, *y), v2(1100.0, 40.0));
    *y -= 46.0;
    let load = ui::button_at(parent, "", ui::TOP_LEFT, v2(4.0, *y), v2(300.0, 44.0), ui::PINK, 0.0, || {
        let missing = library::missing();
        if library::busy() || missing.is_empty() { return; }
        confirm(&say("music_load_title"), &sayf("music_load_msg", &[&missing.len(), &library::mb(library::bytes(&missing))]), false, library::download_all);
    });
    ui::button_at(parent, &say("music_delete_all"), ui::TOP_LEFT, v2(316.0, *y), v2(260.0, 44.0), ui::RED, 0.0, || {
        let here: Vec<_> = library::all_versions().filter(|v| library::ready(v)).collect();
        if here.is_empty() { return; }
        confirm(&say("music_delete_all"), &sayf("music_delete_msg", &[&here.len(), &library::mb(library::bytes(&here))]), false, library::delete_all);
    });
    let summary = ui::text(parent, "", 15.0, ui::MUTED, v2(592.0, *y - 10.0), v2(560.0, 30.0));
    *y -= 58.0;
    let songs = library::KINDS.iter().flat_map(|k| k.versions.iter().map(move |v| (k, v))).map(|(k, v)| {
        let row = ui::row(parent, *y, 46.0, 2.0, ui::FIELD);
        *y -= 52.0;
        left(row, k.style, 15.0, ui::MUTED, 16.0, 220.0);
        bold(left(row, v.title, 17.0, Color::WHITE, 244.0, 360.0));
        let status = left(row, "", 14.0, ui::MUTED, 620.0, 300.0);
        (v, status.into(), ui::button_at(row, "", RIGHT, v2(-12.0, 0.0), v2(170.0, 36.0), ui::GREY, 0.0, move || { if library::ready(v) { library::delete(v) } else { library::download(v) } refresh_open_music(false); }).into())
    }).collect();
    let m = Music { film: Gc::new(film), film_delete: Gc::new(film_delete), film_shown: Cell::new(None), summary: Gc::new(summary), load: load.into(), shown: Cell::new(None), songs };
    refresh_music(&m);
    Rows::Music(m)
}
fn refresh_open_music(film: bool) {
    let Some(w) = window() else { return };
    if let Rows::Music(m) = &w.rows { if film { m.film_shown.set(None); } refresh_music(m); }
}
fn refresh_music(m: &Music) {
    let changes = intro_film::changes();
    if m.film_shown.replace(Some(changes)) != Some(changes) {
        let (bytes, syncing) = (intro_film::local_bytes(), intro_film::syncing());
        if syncing { put(*m.film, &sayf("film_loading", &[&percent(intro_film::progress())]), ui::BLUE) }
        else if bytes > 0 { put(*m.film, &sayf("film_here", &[&library::mb(bytes)]), ui::GOOD) }
        else { put(*m.film, &say("film_none"), ui::MUTED) }
        set_active(*m.film_delete, bytes > 0 || syncing);
    }
    let version = tracks::version();
    if m.shown.replace(Some(version)) == Some(version) { return; }
    let here: Vec<_> = library::all_versions().filter(|v| library::ready(v)).collect();
    let deleted = library::all_versions().filter(|v| library::is_deleted(v)).count();
    ui::set_text(*m.summary, &sayf("music_summary", &[&here.len(), &library::all_versions().count(), &library::mb(library::bytes(&here)), &deleted]));
    let (missing, busy) = (library::missing(), library::busy());
    ui::set_text(*m.load.1, &if busy { trf("uts.music.loading_left", &[&library::pending()]) } else if !missing.is_empty() { trf("uts.music.load", &[&library::mb(library::bytes(&missing))]) } else { tr("uts.music.loaded") });
    ui::recolor(*m.load.0, if !busy && !missing.is_empty() { ui::PINK } else { ui::GREY });
    for (v, status, button) in &m.songs {
        let (ready, state) = (library::ready(v), library::state_of(v));
        let (text, color) = match state {
            Dl::Running => (trf("uts.music.downloading", &[&percent(library::progress(v))]), ui::BLUE),
            Dl::Queued => (tr("uts.music.queued"), ui::BLUE),
            Dl::Failed => (tr("uts.music.download_failed"), ui::BAD),
            Dl::None if ready => (trf("uts.music.ready", &[&library::mb(v.size)]), ui::GOOD),
            Dl::None if library::is_deleted(v) => (tr("uts.music.deleted"), ui::WARN),
            Dl::None => (trf("uts.music.not_loaded_size", &[&library::mb(v.size)]), ui::MUTED),
        };
        put(**status, &text, color);
        set_active(*button.0, !matches!(state, Dl::Running | Dl::Queued));
        ui::set_text(*button.1, &tr(if ready { "uts.music.delete" } else { "uts.music.download" }));
        ui::recolor(*button.0, if ready { ui::RED } else { ui::PINK });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn notes() {
        assert_eq!(short_notes(" \r\n"), "");
        assert_eq!(short_notes("## **New**\r\n- a [link](http://x) `code`\r\n-b\n* c <b>"), "New\n\u{2022} a link code\n-b\n\u{2022} c <\u{200B}b>");
        assert_eq!(short_notes("####### x"), "# x");
        let long = short_notes(&"line\n".repeat(12));
        assert_eq!((long.lines().count(), long.ends_with("line ...")), (10, true));
        assert_eq!(short_notes(&"x".repeat(601)), "x".repeat(600) + " ...");
        assert_eq!(short_notes(&"line\n".repeat(10)), "line\n".repeat(10).trim_end());
    }
    #[test]
    fn links() { assert_eq!(without_links("[a](b) [c] [] [d](e [f](g)!"), "a [c] [] d!"); }
    #[test]
    fn bars() { assert_eq!((bar(0.0), bar(0.11), bar(1.5), percent(0.125)), ("..........".into(), "##........".into(), "#".repeat(10), 12)); }
}
