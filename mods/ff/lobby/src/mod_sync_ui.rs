//! The tile in the corner of the lobby and the panel for the mod sync: what differs from the host, a button per mod, one for all.
//! Nothing is downloaded without a click.
use crate::mod_sync::{self, Action, Row};
use ff_base::prelude::*;
use ff_manager::mod_downloader::{self, JobState, Want};
use ff_manager::{mod_check, modpacks, restart, MOD_SYNC};

/// The tiles have the size of the game's own corner buttons and stand 10 apart: first this one while it is there, then the lobby menu.
pub const TILE: f32 = 92.0;
const EDGE: f32 = 24.0;
pub fn lobby_slot(slot: i32) -> Vector2 { v2(EDGE + (TILE + 10.0) * (S.shown.get() as i32 + slot) as f32, EDGE) }

/// A tile in the lower left corner with a round badge.
pub struct Tile { pub root: Gc<GameObject>, pub tile: Gc<GameObject>, badge: Gc<Image>, text: Gc<TextMeshProUGUI> }
impl Tile {
    pub fn new(name: &str, glyph: Sprite, color: Color, click: fn()) -> Tile {
        let root = ui::canvas(name, 9000, false);
        let tile = ui::tile(root, TILE, glyph, color, click);
        let badge = ui::image(tile, "Badge", ui::circle(), ui::RED);
        ui::place(badge.gameObject(), [v2(1.0, 1.0), v2(1.0, 1.0), v2(0.5, 0.5)], v2(-10.0, -10.0), v2(30.0, 30.0));
        let text = ui::label(badge.gameObject(), "", 17.0, Color::WHITE, ui::FILL, Vector2::ZERO, Vector2::ZERO, TextAlignmentOptions::Center);
        text.set_fontStyle(FontStyles::Bold);
        Tile { root: Gc::new(root), tile: Gc::new(tile), badge: Gc::new(badge), text: Gc::new(text) }
    }
    /// "" hides the badge.
    pub fn badge(&self, text: &str, color: Color) {
        let go = self.badge.gameObject();
        if engine::active_self(go) == text.is_empty() { go.SetActive(!text.is_empty()); }
        self.badge.set_color(color);
        ui::set_text(self.text.get(), text);
    }
    pub fn place(&self, at: Vector2) { self.tile.get().get::<RectTransform>().set_anchoredPosition(at); }
    pub fn show(&self, on: bool) { if engine::active_self(self.root.get()) != on { self.root.SetActive(on); } }
}

struct RowUi { row: Row, status: Gc<TextMeshProUGUI>, button: Option<Gc<GameObject>> }
struct Panel { root: Gc<GameObject>, rows: Vec<RowUi>, footer: Gc<TextMeshProUGUI>, bulk: Gc<GameObject>, bulk_text: Gc<TextMeshProUGUI>, restart: Gc<GameObject> }
struct State { shown: Cell<bool>, next: Cell<f32>, tile: RefCell<Option<Tile>>, panel: RefCell<Option<Panel>>, refresh: Cell<f32>, note_until: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { shown: Cell::new(false), next: Cell::new(0.0), tile: RefCell::new(None), panel: RefCell::new(None), refresh: Cell::new(0.0), note_until: Cell::new(0.0) });

fn is_open() -> bool { S.panel.borrow().as_ref().is_some_and(|p| p.root.alive()) }
every_frame! { TICK @4; {
    let open = is_open();
    if open {
        stay();
        if Input::GetKeyDown(KeyCode::Escape) { close(); return; }
        if engine::time() >= S.refresh.get() { S.refresh.set(engine::time() + 0.2); refresh(); }
    }
    if S.shown.get() && ports::overlay_open() { show_tile(false); return; }
    let now = engine::real_time();
    if now < S.next.get() { return; }
    S.next.set(now + 0.5);
    if open && !now::in_lobby_screen() { close(); }
    show_tile(wanted());
} }
/// Only for guests of a host who has the mod sync too, and only when there is something to do.
fn wanted() -> bool {
    MOD_SYNC.get() && now::in_lobby_screen() && now::client().is_some() && !now::am_host() && !ports::overlay_open()
        && crate::mod_inventory::of_host().is_some() && (mod_sync::actionable() > 0 || mod_downloader::any_fetched())
}
fn show_tile(on: bool) {
    let there = S.tile.borrow().as_ref().is_some_and(|t| t.root.alive());
    if on && !there { let t = Tile::new("UTSModSyncLobbyButton", ui::glyph_download(), ui::BLUE, open); *S.tile.borrow_mut() = Some(t); }
    let t = S.tile.borrow();
    let Some(t) = t.as_ref().filter(|t| t.root.alive()) else { S.shown.set(false); return };
    S.shown.set(on);
    t.show(on);
    if !on { return; }
    t.place(v2(EDGE, EDGE));
    let n = mod_sync::actionable();
    if n > 0 { t.badge(&n.to_string(), ui::RED); } else { t.badge(if mod_downloader::any_fetched() { "!" } else { "" }, ui::AMBER); }
    if !mod_sync::NOTICE.get() { mod_sync::NOTICE.set(guard(|| crate::say(&trf("uts.modsync.notice_chat", &[&n]))).unwrap_or(true)); }
}

pub fn close() { if let Some(p) = S.panel.take() { if p.root.alive() { UObject::Destroy(p.root.get()); } } }
pub fn open() {
    if is_open() { return; }
    let root = Gc::new(ui::canvas("UTSModSyncUI", 9500, true));
    match guard(|| build(&root)) {
        Ok(p) => { *S.panel.borrow_mut() = Some(p); refresh(); }
        Err(e) => { error!("[ModSync] panel failed: {e}"); UObject::Destroy(root.get()); }
    }
}
const INSET: f32 = 34.0;
const ROW: f32 = 54.0;
const STEP: f32 = 62.0;
const LEFT: ui::Anchor = [v2(0.0, 0.0), v2(0.0, 1.0), v2(0.0, 0.5)];
fn build(root: &Gc<GameObject>) -> Panel {
    ui::backdrop(root.get(), close);
    let rows: Vec<Row> = mod_sync::rows().iter().filter(|r| r.action != Action::None).copied().collect();
    let unknown = crate::mod_inventory::of_host().map_or(0, |i| i.unknown);
    let height = (310.0 + rows.len() as f32 * STEP + if unknown > 0 { 34.0 } else { 0.0 }).clamp(360.0, 800.0);
    let panel = ui::center_panel(root.get(), v2(960.0, height));
    let mut y = ui::title(panel, &tr("uts.modsync.title"));
    let sub = ui::subtitle(panel, &tr("uts.modsync.subtitle"), y - 6.0).rectTransform();
    sub.set_sizeDelta(v2(sub.sizeDelta().x, 44.0));
    y -= 58.0;
    let rows = rows.into_iter().map(|r| { y -= STEP; row(panel, r, y + STEP) }).collect();
    if unknown > 0 { ui::label(panel, &trf("uts.modsync.unknown_mods", &[&unknown]), 14.0, ui::MUTED, ui::TOP, v2(0.0, y - 4.0), v2(-2.0 * INSET, 34.0), TextAlignmentOptions::Left).set_fontStyle(FontStyles::Italic); }
    let footer = ui::label(panel, "", 15.0, ui::WARN, [v2(0.0, 0.0), v2(1.0, 0.0), v2(0.5, 0.0)], v2(0.0, ui::FRAME_W + 76.0), v2(-2.0 * INSET, 60.0), TextAlignmentOptions::Bottom);
    let (low, size) = (ui::FRAME_W + 16.0, v2(320.0, 48.0));
    let (bulk, bulk_text) = ui::button_at(panel, "", ui::BOTTOM, v2(-150.0, low), size, ui::TEAL, 0.0, || { for r in mod_sync::bulk() { fetch(r); } refresh(); });
    let restart = ui::button(panel, &tr("uts.modmanagerui.restart_now"), v2(-150.0, low), size, ui::AMBER, || if !restart::busy() { restart::now() });
    restart.SetActive(false);
    ui::button(panel, &tr("uts.modsync.save_pack"), v2(190.0, low), size, ui::BLUE, save_pack);
    ui::close_button(panel, close);
    S.note_until.set(0.0);
    Panel { root: root.clone(), rows, footer: Gc::new(footer), bulk: Gc::new(bulk), bulk_text: Gc::new(bulk_text), restart: Gc::new(restart) }
}
fn row(panel: GameObject, r: Row, y: f32) -> RowUi {
    let holder = ui::row(panel, y, ROW, INSET, ui::FIELD);
    holder.set_name(&format!("Row{}", r.entry.id));
    ui::label(holder, r.entry.name, 17.0, Color::WHITE, LEFT, v2(16.0, 0.0), v2(300.0, 0.0), TextAlignmentOptions::Left).set_fontStyle(FontStyles::Bold);
    let status = ui::label(holder, "", 14.0, ui::MUTED, LEFT, v2(324.0, 0.0), v2(350.0, 0.0), TextAlignmentOptions::Left);
    let button = r.downloadable().then(|| {
        let color = if r.action == Action::Downgrade { ui::RED } else if r.confirm { ui::AMBER } else { ui::GREEN };
        let text = tr(match r.action { Action::Upgrade => "uts.modsync.btn_upgrade", Action::Downgrade => "uts.modsync.btn_downgrade", _ => "uts.modsync.btn_install" });
        Gc::new(ui::button_at(holder, &text, [v2(1.0, 0.5); 3], v2(-10.0, 0.0), v2(190.0, ROW - 12.0), color, 0.0, move || { fetch(r); refresh(); }).0)
    });
    RowUi { row: r, status: Gc::new(status), button }
}
/// The host's exact version, or nothing.
fn fetch(r: Row) { if let Some(v) = r.host { mod_downloader::enqueue(r.entry, Want::Exact(v)); } }
fn save_pack() {
    let Some(pack) = modpacks::from_host(&modpacks::free_name(&tr("uts.modsync.pack_stem"))).filter(|p| !p.mods.is_empty()) else { return };
    let text = trf("uts.modsync.pack_saved", &[&pack.name, &pack.mods.len()]);
    modpacks::add(pack);
    if let Some(p) = &*S.panel.borrow() { ui::set_text(p.footer.get(), &text); }
    S.note_until.set(engine::real_time() + 4.0);
}
fn refresh() {
    let panel = S.panel.borrow();
    let Some(p) = panel.as_ref().filter(|p| p.root.alive()) else { return };
    for r in &p.rows {
        let (text, color, button) = status(&r.row);
        r.status.set_color(color);
        ui::set_text(r.status.get(), &text);
        if let Some(b) = &r.button { if engine::active_self(b.get()) != button { b.SetActive(button); } }
    }
    if engine::real_time() > S.note_until.get() {
        ui::set_text(p.footer.get(), &tr(if mod_downloader::is_running() { "uts.modsync.footer_working" } else if mod_downloader::any_fetched() { "uts.modsync.footer_restart" } else { "uts.modsync.footer_hint" }));
    }
    let left = mod_sync::bulk().iter().filter(|r| mod_downloader::job_of(r.entry.id).is_none_or(|j| j.state.get() == JobState::Failed)).count();
    let bulk = !mod_downloader::is_running() && left > 0;
    let show = |go: GameObject, on: bool| if engine::active_self(go) != on { go.SetActive(on) };
    show(p.bulk.get(), bulk);
    ui::set_text(p.bulk_text.get(), &trf("uts.modsync.btn_bulk", &[&left]));
    // same place as the button for all
    show(p.restart.get(), !bulk && restart::needed() && !restart::busy());
}
/// Text, colour, and whether the row's button is there.
fn status(r: &Row) -> (String, Color, bool) {
    let ver = |v| mod_check::full(v);
    let job = mod_downloader::job_of(r.entry.id);
    match job.as_ref().map(|j| j.state.get()) {
        Some(JobState::Working) => {
            let p = job.map_or(0.0, |j| j.progress.get());
            let blocks = ((p * 10.0).ceil() as usize).min(10);
            return (trf("uts.modsync.row_downloading", &[&("#".repeat(blocks) + &".".repeat(10 - blocks)), &((p * 100.0).round_ties_even() as i32)]), ui::BLUE, false);
        }
        Some(JobState::Failed) => return (tr(job.and_then(|j| j.error.get()).unwrap_or("uts.modsync.error_download")), ui::BAD, true),
        s if s == Some(JobState::Done) || r.fetched() => return (tr("uts.modsync.row_done"), ui::GOOD, false),
        _ => {}
    }
    let (mut text, color) = match r.action {
        Action::Install => (trf("uts.modsync.row_missing", &[&ver(r.host)]), ui::WARN),
        Action::Upgrade => (trf("uts.modsync.row_upgrade", &[&ver(r.local), &ver(r.host)]), ui::WARN),
        Action::Downgrade => (trf("uts.modsync.row_downgrade", &[&ver(r.local), &ver(r.host)]), ui::BAD),
        Action::Enable => (tr("uts.modsync.row_disabled"), ui::WARN),
        Action::HostMissing => (tr("uts.modsync.row_host_missing"), ui::MUTED),
        Action::None => (trf("uts.modsync.row_ok", &[&ver(r.local)]), ui::GOOD),
    };
    if r.confirm && r.action != Action::Downgrade { text += "  "; text += &tr("uts.modsync.row_testbuild_note"); }
    (text, color, true)
}
