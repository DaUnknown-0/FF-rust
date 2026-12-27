//! "What has changed since the last round?" A window for the host with one button that takes everything back, and one for each option.
use crate::{options, paced_option_sync, settings_change_feed as feed, settings_change_marks as marks, settings_search_ui as search};
use ff_base::prelude::*;

const W: f32 = 1240.0;
const H: f32 = 800.0;
const ROW: f32 = 50.0;
const STEP: f32 = 56.0;
/// Another preset changes hundreds. "All" still means all of them.
const MOST: usize = 120;
/// Of a value that is not the one of the last round.
pub const CHANGED: Color = Color::rgb(1.0, 0.74, 0.25);
struct Window { root: Gc<GameObject>, content: Gc<RectTransform>, count: Gc<TextMeshProUGUI> }
static WINDOW: MainCell<RefCell<Option<Window>>> = MainCell::new(RefCell::new(None));

fn possible() -> bool { now::lobby_screen().is_some() && now::am_host() }
on_load! { menu::add("uts.lastround", 14, || possible() && marks::any_changed(), || tr("uts.lastround.button"), ui::AMBER, open); }
every_frame! { TICK @16; {
    if WINDOW.borrow().is_none() { return; }
    stay();
    if !possible() || Input::GetKeyDown(KeyCode::Escape) { close(); }
} }
fn close() { if let Some(w) = WINDOW.take() { if w.root.alive() { UObject::Destroy(w.root.get()); } } }
fn open() {
    close();
    let root = ui::canvas("UTSSettingsRestore", 9600, true);
    let done = guard(|| {
        let w = build(root);
        *WINDOW.borrow_mut() = Some(w);
        fill();
        TICK.wake();
    });
    if let Err(e) = done { warning!("[LastRound] panel failed: {e}"); WINDOW.take(); UObject::Destroy(root); }
}
fn build(root: GameObject) -> Window {
    ui::backdrop(root, close);
    let panel = ui::center_panel(root, v2(W, H));
    let y = ui::title(panel, &tr("uts.lastround.title"));
    ui::close_button(panel, close);
    let field = ui::field(panel, v2(34.0, y - 8.0), v2(W - 68.0, H + y - 8.0 - 108.0));
    let (_, content) = ui::scroll_area(field, v2(12.0, 10.0), v2(-10.0, -10.0));
    let count = ui::label(panel, "", 19.0, ui::MUTED, [Vector2::ZERO; 3], v2(46.0, 30.0), v2(560.0, 56.0), TextAlignmentOptions::Left);
    ui::button_at(panel, &tr("uts.lastround.all"), [v2(1.0, 0.0); 3], v2(-46.0, 30.0), v2(420.0, 58.0), ui::GREEN, 0.0, || restore(marks::differences()));
    Window { root: Gc::new(root), content: Gc::new(content), count: Gc::new(count) }
}
fn fill() {
    let changes = marks::differences();
    if changes.is_empty() { return close(); }
    let w = WINDOW.borrow();
    let Some(w) = &*w else { return };
    let content = w.content.get();
    for i in (0..content.childCount()).rev() { UObject::Destroy(content.GetChild(i).gameObject()); }
    let (all, chosen) = options::chosen();
    let arrow = feed::symbol("→", ">");
    let mut y = 0.0;
    for &(id, before) in changes.iter().take(MOST) {
        let Some(i) = all.find(id) else { continue };
        let row = ui::row(content.gameObject(), y, ROW, 0.0, ui::FIELD);
        let text = |text: &str, color: Color, x: f32, width: f32| ui::fit(ui::label(row, text, 20.0, color, [v2(0.0, 0.5); 3], v2(x, 0.0), v2(width, ROW - 6.0), TextAlignmentOptions::Left), 12.0, 20.0);
        text(&feed::label(&all, i), Color::WHITE, 16.0, 560.0);
        text(&format!("{} {arrow} <color=#9EFFA1>{}</color>", all.value(i, chosen[i]), all.value(i, before)), CHANGED, 590.0, 330.0);
        ui::button_at(row, &tr("uts.lastround.one"), [v2(1.0, 0.5); 3], v2(-8.0, 0.0), v2(190.0, ROW - 10.0), ui::BLUE, 0.0, move || restore(vec![(id, before)]));
        y -= STEP;
    }
    content.set_sizeDelta(v2(0.0, -y));
    ui::set_text(*w.count, &trf("uts.lastround.count", &[&changes.len()]));
}
fn restore(changes: Vec<(i32, i32)>) {
    if !possible() || changes.is_empty() { return close(); }
    let done = guard(|| {
        let all = options::all();
        let rows: Vec<_> = changes.iter().filter_map(|(id, before)| Some((all.get(*id)?.opt.clone(), *before))).collect();
        options::apply(&rows);
        marks::touch();
        paced_option_sync::send_paced(&changes.iter().map(|c| c.0).collect::<Vec<_>>());
        search::raise(search::Redraw::Values);
        info!("[LastRound] {} setting(s) back to the last round.", changes.len());
        toast::show(&trf("uts.lastround.done", &[&changes.len()]), ui::GOOD, 3.0);
        fill();
    });
    if let Err(e) = done { warning!("[LastRound] restore failed: {e}"); close(); }
}
