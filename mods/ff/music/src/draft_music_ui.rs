//! The panel for the player's own music, one tab per slot: what plays there, its playlist and its volume. The list: the slot's
//! base, random, the playlist, the kinds of built-in music, own files, tracks of other mods. A kind opens its versions.
//! It opens from the lobby menu, and everywhere else from TOR's Mod Options (`music_options_button`).
use crate::music_library::{self as library, Dl, Kind, Version};
use crate::music_slot::{self as slots, MusicSlot};
use crate::tracks::{self, changed, PLAYLIST, RANDOM};
use crate::{clips, draft_music, preview};
use ff_base::prelude::*;
use ui::{Anchor, AMBER, BAD, BLUE, FIELD, FIELD_LIGHT, GOOD, GREEN, GREY, MUTED, PINK, RED, TEAL, TEAL_BRIGHT, TOP_LEFT, WARN};
use TextAlignmentOptions as Align;

const HEAD_H: f32 = 246.0;
const FOOTER_H: f32 = 100.0;
const MAX_H: f32 = 1040.0;
const INSET: f32 = 34.0;
const WIDTH: f32 = 1080.0;
const GAP: f32 = 10.0;
/// Base, random and playlist are on every page, below them so many tracks.
const FIXED: usize = 3;
const PAGE: usize = 12;
const LEFT: Anchor = [v2(0.0, 0.0), v2(0.0, 1.0), v2(0.0, 0.5)];
const RIGHT: Anchor = [v2(1.0, 0.5); 3];
const BOTTOM_LEFT: Anchor = [v2(0.0, 0.0); 3];
const BOTTOM_RIGHT: Anchor = [v2(1.0, 0.0); 3];
/// Title, line under the title, name and style of the base, by tab.
const TABS: [[&str; 4]; 5] = [
    ["uts.music.tab_draft", "uts.draftmusic.subtitle", "uts.draftmusic.original", "uts.draftmusic.original_style"],
    ["uts.music.tab_menu", "uts.music.sub_menu", "uts.draftmusic.original", "uts.music.menu_original_style"],
    ["uts.music.tab_lobby", "uts.music.sub_lobby", "uts.draftmusic.original", "uts.music.lobby_original_style"],
    ["uts.music.tab_meeting", "uts.music.sub_meeting", "uts.music.off", "uts.music.off_style"],
    ["uts.music.tab_reactor", "uts.music.sub_reactor", "uts.music.reactor_default", "uts.music.reactor_default_style"],
];

/// `outside`: opened from the Mod Options, the panel and its previews may live outside of a lobby.
struct State { root: RefCell<Gc<GameObject>>, shown: Cell<i32>, poll: Cell<f32>, tab: Cell<usize>, page: Cell<usize>, kind: Cell<Option<&'static Kind>>, outside: Cell<bool>, when_closed: RefCell<Option<Box<dyn FnOnce()>>> }
static S: MainCell<State> = MainCell::new(State { root: RefCell::new(Gc::empty(GameObject::NULL)), shown: Cell::new(0), poll: Cell::new(0.0), tab: Cell::new(0), page: Cell::new(0), kind: Cell::new(None), outside: Cell::new(false), when_closed: RefCell::new(None) });

fn slot() -> &'static MusicSlot { slots::ALL[S.tab.get()] }
/// The volume of the open tab, for the preview.
pub fn level() -> f32 { slot().level() }
pub fn outside_lobby() -> bool { S.outside.get() }

on_load! {
    panels::register("music", close);
    menu::add("uts.draftmusic", 50, now::in_lobby_screen, || tr("uts.music.lobby_button"), PINK, || if S.root.borrow().get().alive() { close() } else { open() });
}
every_frame! { TICK @8; {
    if !S.root.borrow().get().alive() { return; }
    stay();
    if Input::GetKeyDown(KeyCode::Escape) { close(); return; }
    ui_slider::tick();
    // Never under a held slider.
    if tracks::version() != S.shown.get() && !ui_slider::dragging() { rebuild(); return; }
    let t = engine::real_time();
    if t < S.poll.get() { return; }
    S.poll.set(t + 0.5);
    if !now::in_lobby_screen() && !S.outside.get() { close(); }
} }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { close(); } }

fn open() {
    panels::close_others("music");
    tracks::refresh();
    rebuild();
}
/// From TOR's Mod Options, anywhere. `when_closed` runs once.
pub fn open_from_options(when_closed: impl FnOnce() + 'static) {
    S.outside.set(true);
    *S.when_closed.borrow_mut() = Some(Box::new(when_closed));
    open();
}
pub fn close() {
    preview::stop();
    teardown();
    S.outside.set(false);
    if let Some(f) = S.when_closed.take() { f(); }
}
fn teardown() {
    let root = S.root.take().get();
    if !root.alive() { return; }
    ui_slider::finish_drag(root);
    UObject::Destroy(root);
    panels::closed();
}
fn rebuild() {
    teardown();
    if let Err(e) = guard(build) { error!("[DraftMusic] panel failed: {e}"); teardown(); }
}

/// `list`: can go on the playlist. `kind`: the row opens its versions. `missing`: none of them is on this computer.
struct Choice { key: String, name: String, style: String, listen: bool, list: bool, kind: Option<&'static Kind>, missing: bool }
fn choices(slot: &MusicSlot) -> Vec<Choice> {
    let row = |key: &str, name: String, style: String, listen: bool, list: bool| Choice { key: key.into(), name, style, listen, list, kind: None, missing: false };
    let tab = S.tab.get();
    let [_, _, base, base_style] = TABS[tab];
    let n = slot.playlist_count();
    let mut all = vec![
        row(slot.base, tr(base), tr(base_style), tab == 0 && draft_music::tor_clip().is_some(), slot.base_on_playlist),
        row(RANDOM, tr("uts.draftmusic.random"), tr(if tab == 0 { "uts.draftmusic.random_style" } else { "uts.music.random_style" }), false, false),
        row(PLAYLIST, tr("uts.draftmusic.playlist"), if n > 0 { trf("uts.draftmusic.playlist_style", &[&n]) } else { tr("uts.draftmusic.playlist_empty") }, false, false),
    ];
    all.extend(library::KINDS.iter().map(kind_choice));
    all.extend(tracks::files().iter().map(|t| row(&t.key, t.title.clone(), tr("uts.draftmusic.own_file"), true, true)));
    all.extend(tracks::external_for(slot.name).iter().map(|t| row(&t.key, t.title.clone(), if t.style.is_empty() { tr("uts.music.ext_style") } else { t.style.clone() }, true, true)));
    all
}
/// Its name, and what plays: the one version that is on, or how many are.
fn kind_choice(k: &'static Kind) -> Choice {
    let n = k.versions.len();
    let missing = library::ready_count(k) == 0;
    let style = if missing { tr(if k.versions.iter().any(|v| matches!(library::state_of(v), Dl::Queued | Dl::Running)) { "uts.music.downloading_short" } else { "uts.music.not_loaded" }) }
        else { match library::on_count(k) { 1 => k.versions.iter().find(|v| library::is_on(v)).map_or(String::new(), |v| v.title.into()), on => trf("uts.music.n_versions", &[&on, &n]) } };
    Choice { key: k.key.into(), name: if n > 1 { format!("{} ({n})", k.style) } else { k.style.into() }, style, listen: library::playable(k), list: true, kind: Some(k), missing }
}

fn build() {
    let slot = slot();
    let kind = S.kind.get();
    let mut rows = choices(slot);
    let tracks = rows.len() - FIXED;
    let pages = tracks.div_ceil(PAGE).max(1);
    let page = S.page.get().min(pages - 1);
    S.page.set(page);
    rows = rows.into_iter().enumerate().filter(|(i, _)| *i < FIXED || (i - FIXED) / PAGE == page).map(|r| r.1).collect();

    let root = ui::canvas("UTSDraftMusicUI", 9500, true);
    S.root.borrow_mut().set(root);
    panels::track(root);
    ui::backdrop(root, close);

    // As high as a full page, so that it does not jump while paging.
    let n = (FIXED + tracks.min(PAGE)) as f32;
    let step = ((MAX_H - HEAD_H - FOOTER_H) / n).clamp(40.0, 56.0);
    let panel = ui::center_panel(root, v2(WIDTH, HEAD_H + n * step + FOOTER_H));
    let y = ui::title_at(panel, &tr("uts.music.title"), 16.0, 34.0, PINK);
    let sub = match kind { Some(k) => trf("uts.music.versions_sub", &[&k.style]), None => tr(TABS[S.tab.get()][1]) };
    ui::label(panel, &sub, 15.0, MUTED, ui::TOP, v2(0.0, y - 6.0), v2(-2.0 * (ui::FRAME_W + 30.0), 40.0), Align::Top);
    ui::close_button(panel, close);

    let w = (WIDTH - 2.0 * INSET - (TABS.len() - 1) as f32 * GAP) / TABS.len() as f32;
    for (i, tab) in TABS.iter().enumerate() {
        ui::button_at(panel, &tr(tab[0]), TOP_LEFT, v2(INSET + i as f32 * (w + GAP), -122.0), v2(w, 46.0), if i == S.tab.get() { TEAL_BRIGHT } else { GREY }, 0.0, move || if S.tab.replace(i) != i { S.page.set(0); show(None); });
    }
    volume(panel, slot);
    let height = step - 6.0;
    match kind { Some(k) => versions(panel, k, height, step), None => for (i, c) in rows.iter().enumerate() { choice_row(panel, slot, c, -HEAD_H - i as f32 * step, height); } }

    load_button(panel);
    ui::button_at(panel, &tr("uts.draftmusic.folder"), BOTTOM_LEFT, v2(INSET + 282.0, 28.0), v2(220.0, 50.0), BLUE, 0.0, tracks::open_folder);
    let paged = pages > 1 && kind.is_none();
    let hint = INSET + 516.0;
    ui::label(panel, &tr("uts.draftmusic.folder_hint"), 14.0, MUTED, [v2(0.0, 0.0), v2(1.0, 0.0), v2(0.0, 0.0)], v2(hint, 28.0), v2(-hint - INSET - if paged { 250.0 } else { 0.0 }, 50.0), Align::Left);
    if paged {
        let turn = |text, x, to: Option<usize>| ui::button_at(panel, text, BOTTOM_RIGHT, v2(x, 28.0), v2(60.0, 50.0), if to.is_some() { BLUE } else { GREY }, 0.0, move || if let Some(p) = to { S.page.set(p); changed(); });
        turn("<", -INSET - 170.0, page.checked_sub(1));
        bold(ui::label(panel, &format!("{} / {pages}", page + 1), 18.0, Color::WHITE, BOTTOM_RIGHT, v2(-INSET - 70.0, 28.0), v2(100.0, 50.0), Align::Center));
        turn(">", -INSET, Some(page + 1).filter(|p| *p < pages));
    }
    S.shown.set(tracks::version());
}
/// The versions of a kind, or the list again.
fn show(kind: Option<&'static Kind>) { S.kind.set(kind); changed(); }
fn bold(t: TextMeshProUGUI) -> TextMeshProUGUI { t.set_fontStyle(FontStyles::Bold); t }

/// In percent of full volume, the same scale on every tab. Heard while dragging, saved on release.
fn volume(panel: GameObject, slot: &'static MusicSlot) {
    const TOP: f32 = -182.0;
    let percent = |v: f32| format!("{} %", (v * 100.0).round_ties_even());
    let snap = |v: f32| (v.clamp(0.0, 1.0) * 20.0).round_ties_even() / 20.0;
    bold(ui::text(panel, &tr("uts.music.volume"), 18.0, Color::WHITE, v2(INSET + 18.0, TOP - 4.0), v2(170.0, 40.0)));
    let value = bold(ui::label(panel, &percent(slot.percent()), 18.0, Color::WHITE, TOP_LEFT, v2(INSET + 820.0, TOP - 4.0), v2(90.0, 40.0), Align::TopRight));
    ui::text(panel, &tr("uts.music.volume_hint"), 14.0, MUTED, v2(INSET + 186.0, TOP - 34.0), v2(760.0, 24.0));
    let value = Gc::new(value);
    ui_slider::create(panel, v2(INSET + 190.0, TOP - 4.0), 600.0, 16.0, slot.percent(), PINK,
        move |v| { slot.live.set(Some(snap(v))); ui::set_text(value.get(), &percent(snap(v))); },
        move |v| { slot.save_percent(snap(v)); slot.live.set(None); });
}

/// Name and state on the left of a row.
fn row(parent: GameObject, y: f32, height: f32, lit: bool, name: &str, state: &str, color: Color, width: f32) -> GameObject {
    let go = ui::row(parent, y, height, INSET, if lit { FIELD_LIGHT } else { FIELD });
    bold(ui::label(go, name, 18.0, Color::WHITE, LEFT, v2(18.0, 0.0), v2(300.0, 0.0), Align::Left));
    ui::label(go, state, 14.0, color, LEFT, v2(330.0, 0.0), v2(width, 0.0), Align::Left);
    go
}
/// Buttons from the right edge of a row to the left.
struct Buttons { row: GameObject, x: f32, size: Vector2 }
impl Buttons {
    fn new(row: GameObject, width: f32, row_height: f32) -> Self { Buttons { row, x: -10.0, size: v2(width, (row_height - 8.0).min(40.0)) } }
    fn gap(&mut self) { self.x -= self.size.x + GAP; }
    fn add(&mut self, key: &str, color: Color, click: impl Fn() + 'static) {
        ui::button_at(self.row, &tr(key), RIGHT, v2(self.x, 0.0), self.size, color, 0.0, click);
        self.gap();
    }
    fn listen(&mut self, key: &str, playing: bool, pending: bool) {
        let (text, color) = if playing { ("uts.draftmusic.stop", AMBER) } else if pending { ("uts.draftmusic.loading", GREY) } else { ("uts.draftmusic.listen", BLUE) };
        let key = key.to_string();
        self.add(text, color, move || preview::toggle(&key));
    }
}
fn choice_row(panel: GameObject, slot: &'static MusicSlot, c: &Choice, y: f32, height: f32) {
    let selected = *slot.selected() == *c.key;
    let failed = clips::failed(&c.key);
    let cannot = tr("uts.draftmusic.cannot_play");
    let go = row(panel, y, height, selected, &c.name, if failed { &cannot } else { &c.style }, if failed { BAD } else if c.missing { WARN } else { MUTED }, 230.0);
    if let Some(k) = c.kind { ui::clickable(go, move || show(Some(k))); } // the buttons lie on top
    let mut b = Buttons::new(go, 136.0, height);
    let key = c.key.clone();
    b.add(if selected { "uts.draftmusic.selected" } else { "uts.draftmusic.use" }, if selected { TEAL } else if failed { GREY } else { GREEN }, move || if !clips::failed(&key) { slot.select(&key) });
    if c.listen && !failed { b.listen(&c.key, preview::is_playing(&c.key), preview::is_pending(&c.key)); } else { b.gap(); }
    // What cannot play may still be taken off the playlist, never put on it.
    let listed = slot.on_playlist(&c.key);
    if !c.list || (failed && !listed) { return; }
    let key = c.key.clone();
    b.add(if listed { "uts.draftmusic.playlist_in" } else { "uts.draftmusic.playlist_add" }, if listed { PINK } else { GREY }, move || slot.toggle_playlist(&key));
}

/// "Load music": the click is the player's go-ahead, so the button names the size first.
fn load_button(panel: GameObject) {
    let missing = library::missing();
    let (text, color, click): (_, _, fn()) = if library::busy() { (trf("uts.music.loading_left", &[&library::pending()]), GREY, || {}) }
        else if !missing.is_empty() { (trf("uts.music.load", &[&library::mb(library::bytes(&missing))]), PINK, library::download_all) }
        else { (tr("uts.music.loaded"), GREY, || {}) };
    ui::button_at(panel, &text, BOTTOM_LEFT, v2(INSET, 28.0), v2(270.0, 50.0), color, 0.0, click);
}

fn versions(panel: GameObject, kind: &'static Kind, height: f32, step: f32) {
    ui::button_at(panel, &tr("uts.music.back"), TOP_LEFT, v2(INSET, -HEAD_H), v2(200.0, height.min(44.0)), BLUE, 0.0, || show(None));
    for (i, v) in kind.versions.iter().enumerate() { version_row(panel, v, -HEAD_H - (i + 1) as f32 * step, height); }
}
fn version_row(panel: GameObject, v: &'static Version, y: f32, height: f32) {
    let (on, ready, failed, dl) = (library::is_on(v), library::ready(v), clips::failed(v.key), library::state_of(v));
    let (state, color) = match dl {
        _ if failed => (tr("uts.draftmusic.cannot_play"), BAD),
        Dl::Running => (trf("uts.music.downloading", &[&(library::progress(v) * 100.0).round_ties_even()]), BLUE),
        Dl::Queued => (tr("uts.music.queued"), BLUE),
        Dl::Failed => (tr("uts.music.download_failed"), BAD),
        Dl::None if ready => (format!("{} MB", library::mb(v.size)), GOOD),
        Dl::None => (tr(if library::is_deleted(v) { "uts.music.deleted" } else { "uts.music.not_loaded" }), WARN),
    };
    let go = row(panel, y, height, on, v.title, &state, color, 150.0);
    let mut b = Buttons::new(go, 120.0, height);
    b.add("uts.music.only", if on && library::on_count(v.kind()) == 1 { TEAL } else { GREEN }, move || library::only(v));
    b.add(if on { "uts.music.on" } else { "uts.music.off_short" }, if on { TEAL } else { GREY }, move || library::toggle(v));
    if ready && !failed { b.listen(v.key, preview::key_is(v.key), preview::is_pending(v.key)); } else { b.gap(); }
    if ready { b.add("uts.music.delete", RED, move || library::delete(v)); }
    else if !matches!(dl, Dl::Running | Dl::Queued) { b.add("uts.music.download", PINK, move || library::download(v)); }
}
