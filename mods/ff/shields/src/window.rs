//! The panel of a shield in the lobby: a list of the players with buttons, rebuilt after every click. One is open at a time.
use ff_base::prelude::*;

const TOP_OF_ALL: i32 = 9500;
const MAX_HEIGHT: f32 = 1010.0;
const FOOTER: f32 = 90.0;
pub const INSET: f32 = 34.0;
pub const LEFT: ui::Anchor = [v2(0.0, 0.0), v2(0.0, 1.0), v2(0.0, 0.5)];
pub const RIGHT: ui::Anchor = [v2(1.0, 0.0), v2(1.0, 1.0), v2(1.0, 0.5)];

static ROOT: MainCell<RefCell<Gc<GameObject>>> = MainCell::new(RefCell::new(Gc::empty(GameObject::NULL)));
/// The panel that is open, by the name of its canvas.
static OPEN: MainCell<Cell<&'static str>> = MainCell::new(Cell::new(""));
pub fn is_open(name: &str) -> bool { OPEN.get() == name && ROOT.borrow().get().alive() }
pub fn close() {
    OPEN.set("");
    let root = ROOT.take();
    if root.get().alive() { UObject::Destroy(root.get()); panels::closed(); }
}
/// `build` gets the canvas and puts the panel on it.
pub fn open(name: &'static str, build: impl FnOnce(GameObject)) {
    close();
    panels::close_others("shields");
    let root = ui::canvas(name, TOP_OF_ALL, true);
    *ROOT.borrow_mut() = Gc::new(root);
    OPEN.set(name);
    panels::track(root);
    ui::backdrop(root, close);
    if let Err(e) = guard(|| build(root)) { error!("[Shields] {name} failed: {e}"); close(); }
}
on_load! { panels::register("shields", close); }
pub fn tick() { if !OPEN.get().is_empty() && !now::in_lobby_screen() { close(); } }
every_frame! { ESCAPE @8; { if OPEN.get().is_empty() { return; } stay(); if Input::GetKeyDown(KeyCode::Escape) { close(); } } }

/// The panel with title and subtitle, high enough for `rows` rows below `top`. Also returns the distance from row to row.
pub fn panel(root: GameObject, width: f32, top: f32, min_height: f32, rows: usize, title: &str, subtitle: &str) -> (GameObject, f32) {
    let n = rows as f32;
    let step = if rows == 0 { 56.0 } else { ((MAX_HEIGHT - top - FOOTER) / n).clamp(32.0, 56.0) };
    let p = ui::center_panel(root, v2(width, (top + n * step + FOOTER).clamp(min_height, MAX_HEIGHT)));
    let y = ui::title(p, &tr(title));
    ui::subtitle(p, &tr(subtitle), y - 6.0);
    ui::close_button(p, close);
    (p, step)
}
/// A sentence over the whole width.
pub fn sentence(panel: GameObject, text: &str, size: f32, color: Color, y: f32, height: f32) { bold(ui::label(panel, text, size, color, ui::TOP, v2(0.0, y), v2(-2.0 * INSET, height), TextAlignmentOptions::Top)); }
pub fn text(row: GameObject, text: &str, size: f32, color: Color, x: f32, width: f32) -> TextMeshProUGUI { ui::label(row, text, size, color, LEFT, v2(x, 0.0), v2(width, 0.0), TextAlignmentOptions::Left) }
/// The name of a player, which opens the page of this player.
pub fn name(row: GameObject, name: &str, color: Color, x: f32, width: f32, height: f32, link: f32, player: u8) {
    bold(text(row, name, 17.0, color, x, width));
    ports::link_name(row, v2(4.0, -3.0), v2(link, height), player);
}
fn bold(t: TextMeshProUGUI) { t.set_fontStyle(FontStyles::Bold) }
/// `x` from the right edge.
pub fn button(row: GameObject, text: &str, x: f32, width: f32, step: f32, color: Color, click: impl Fn() + 'static) {
    ui::button_at(row, text, [v2(1.0, 0.5); 3], v2(x, 0.0), v2(width, (step - 14.0).min(40.0)), color, 0.0, click);
}
