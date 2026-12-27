//! The one button in the lower left corner of the lobby (also Tab) and the menu above it. The entries come from `ff_base::menu`, also those
//! of other mods. Three layouts, switched at the top right of the menu: headed sections in two columns, a tab per section, tiles with
//! symbols. Loud offers (rescue, plan, presets) stand at the top of each.
use crate::mod_sync_ui::{lobby_slot, Tile, TILE};
use ff_base::menu::{self, Entry};
use ff_base::prelude::*;
use ff_manager::menu_glyphs;
use il2::host::{set_data, Managed};
use std::rc::Rc;

il2::cfg! {
    LAYOUT: i32 = ("LobbyMenu", "Layout", 0, "Lobby menu: 0 = sections in two columns, 1 = tabs, 2 = tiles with symbols. The switch at the top right of the menu changes it.");
    TAB: i32 = ("LobbyMenu", "Tab", 0, "Lobby menu, tab layout: the tab that was open last.");
}
const SECTIONS: i32 = 0;
const TABS: i32 = 1;
const TILES: i32 = 2;
/// Where a button of a mod that has not joined the menu fits: right of our tiles.
const FREE: &str = "UTS.LobbyButtons.NextFreeX";

const GAP: f32 = 12.0;
const PAD: f32 = 22.0;
const ROW_H: f32 = 46.0;
const ROW: f32 = 53.0;
const HEAD: f32 = 32.0;
const COLUMN: f32 = 8.0;
const TILE_W: f32 = 142.0;
const TILE_H: f32 = 112.0;
const TILE_GAP: f32 = 8.0;
const OFFER_COLOR: Color = Color::rgb(0.12, 0.49, 0.26);
const ROW_COLOR: Color = Color::rgb(0.17, 0.17, 0.18);

const GROUPS: [&str; 4] = ["uts.lobbymenu.group_host", "uts.lobbymenu.group_round", "uts.lobbymenu.group_look", "uts.lobbymenu.group_extras"];
/// None: an offer. The mods keep giving nothing but an id, unknown ones land in the last section.
fn group_of(id: &str) -> Option<usize> {
    Some(match id {
        "hosttools.rescue" | "hosttools.plan" | "hostfix.presets.offer" => return None,
        "hosttools.panel" | "uts.presets" | "uts.lastround" | "uts.connections" | "uts.newcomershield" | "uts.consent" => 0,
        "uts.earlydeath" => !now::am_host() as usize, // guests see the numbers of the round there
        "uts.settingssearch" | "uts.sessionstats" | "uts.replay" => 1,
        "uts.draftmusic" | "uc.colorgrant" | "uts.trailer" | "halloween.radiomic" => 2,
        _ => 3,
    })
}
/// "Omens (on)" is the name "Omens" and the state "on".
fn split(label: &str) -> (&str, &str) {
    let label = label.trim();
    match label.strip_suffix(')').and_then(|l| l.rsplit_once(" (")) { Some((name, state)) if !name.is_empty() => (name, state), _ => (label, "") }
}

struct RowUi { entry: Rc<Entry>, text: Gc<TextMeshProUGUI>, state: Option<Gc<TextMeshProUGUI>> }
struct Menu { root: Gc<GameObject>, card: Gc<RectTransform>, scale: f32, rows: Vec<RowUi>, ids: Vec<String> }
struct State { tile: RefCell<Option<Tile>>, shown: Cell<bool>, menu: RefCell<Option<Menu>>, opened: Cell<f32>, still: Cell<bool>, next: Cell<f32>, free: Cell<f32>, beat: Cell<u32> }
static S: MainCell<State> = MainCell::new(State { tile: RefCell::new(None), shown: Cell::new(false), menu: RefCell::new(None), opened: Cell::new(0.0), still: Cell::new(false), next: Cell::new(0.0), free: Cell::new(-1.0), beat: Cell::new(0) });
provide! { close_lobby_menu = close; }

fn is_open() -> bool { S.menu.borrow().as_ref().is_some_and(|m| m.root.alive()) }
every_frame! { TICK @4; {
    let (open, shown) = (is_open(), S.shown.get());
    if open || shown { stay(); }
    let key = shown && Input::GetKeyDown(KeyCode::Tab);
    // Only the key and an open window are looked at in every frame
    let beat = S.beat.replace(S.beat.get().wrapping_add(1));
    if !open && !key && beat % 4 != 0 { return; }
    if (open || shown) && ports::overlay_open() { show_tile(false); close(); return; }
    if open {
        animate();
        if Input::GetKeyDown(KeyCode::Escape) { close(); return; }
    }
    if key && !chat_open() { toggle(); return; }

    let now = engine::real_time();
    if now < S.next.get() { return; }
    S.next.set(now + 0.5);
    if ports::overlay_open() { return; }
    let visible = visible();
    let show = !visible.is_empty();
    show_tile(show);
    if show {
        if let Some(t) = &*S.tile.borrow() {
            t.place(lobby_slot(0));
            let n: i32 = if open { 0 } else { visible.iter().map(|e| menu::badge_of(&e.id)).sum() };
            t.badge(&match n { 0 => String::new(), 1..=9 => n.to_string(), _ => "9+".into() }, ui::RED);
        }
    }
    let free = lobby_slot(0).x + if show { TILE + 8.0 } else { 0.0 };
    if S.free.replace(free) != free { set_data(FREE, &Managed::float(free)); }
    if !open { return; }
    if !show { close(); return; }
    if S.menu.borrow().as_ref().is_some_and(|m| !m.ids.iter().eq(visible.iter().map(|e| &e.id))) { rebuild(); return; }
    refresh();
    if let Some(m) = &*S.menu.borrow() { m.card.set_anchoredPosition(card_pos()); }
} }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { close(); } }

fn visible() -> Vec<Rc<Entry>> { if now::in_lobby_screen() { menu::entries().into_iter().filter(|e| e.visible()).collect() } else { Vec::new() } }
fn chat_open() -> bool { now::hud().and_then(|h| h.Chat().live()).is_some_and(|c| c.IsOpenOrOpening()) }
fn show_tile(on: bool) {
    let there = S.tile.borrow().as_ref().is_some_and(|t| t.root.alive());
    if on && !there { let t = Tile::new("UTSLobbyMenuButton", ui::glyph_menu(), Color::rgb(0.9, 0.92, 0.94), toggle); *S.tile.borrow_mut() = Some(t); }
    let t = S.tile.borrow();
    let t = t.as_ref().filter(|t| t.root.alive());
    S.shown.set(on && t.is_some());
    if let Some(t) = t { t.show(on); }
}
pub fn toggle() { if is_open() { close() } else { open(false) } }
pub fn close() { if let Some(m) = S.menu.take() { if m.root.alive() { UObject::Destroy(m.root.get()); } } }
fn rebuild() { close(); open(true); }
fn press(e: &Entry) { close(); e.click(); }

/// Above the button.
fn card_pos() -> Vector2 { lobby_slot(0) + v2(0.0, TILE + GAP) }
/// `again`: no second pop.
fn open(again: bool) {
    let visible: Vec<_> = menu::entries().into_iter().filter(|e| e.visible()).collect();
    if visible.is_empty() { return; }
    let root = Gc::new(ui::canvas("UTSLobbyMenu", 9400, true));
    match guard(|| build(&root, visible)) {
        Ok(m) => { *S.menu.borrow_mut() = Some(m); }
        Err(e) => { warning!("[LobbyMenu] menu failed: {e}"); UObject::Destroy(root.get()); return; }
    }
    refresh();
    if !again { S.opened.set(engine::unscaled_time()); }
    S.still.set(false);
    animate();
}
fn animate() {
    if S.still.get() { return; }
    let m = S.menu.borrow();
    let Some(m) = m.as_ref().filter(|m| m.root.alive()) else { return };
    let t = ((engine::unscaled_time() - S.opened.get()) / 0.14).clamp(0.0, 1.0);
    let s = m.scale * if t >= 1.0 { 1.0 } else { 0.88 + 0.12 * (1.0 + 2.2 * (t - 1.0).powi(3) + 1.2 * (t - 1.0).powi(2)) };
    m.card.set_localScale(v3(s, s, 1.0));
    S.still.set(t >= 1.0);
}
fn refresh() {
    let m = S.menu.borrow();
    for r in m.iter().filter(|m| m.root.alive()).flat_map(|m| &m.rows) {
        let label = r.entry.label();
        let (name, state) = if r.state.is_some() { split(&label) } else { (&*label, "") };
        ui::set_text(r.text.get(), name);
        if let Some(s) = &r.state { ui::set_text(s.get(), state); }
    }
}

fn build(root: &Gc<GameObject>, visible: Vec<Rc<Entry>>) -> Menu {
    let outside = ui::image(root.get(), "Outside", Sprite::NULL, Color::new(0.0, 0.0, 0.0, 0.001));
    outside.set_raycastTarget(true);
    ui::stretch(outside.gameObject());
    ui::Click::set(close, outside.gameObject().add::<Button>());

    let of = |g: Option<usize>| -> Vec<Rc<Entry>> { visible.iter().filter(|e| group_of(&e.id) == g).cloned().collect() };
    let offers = of(None);
    let groups: Vec<(usize, Vec<Rc<Entry>>)> = (0..GROUPS.len()).map(|g| (g, of(Some(g)))).filter(|g| !g.1.is_empty()).collect();
    let layout = Some(LAYOUT.get()).filter(|l| (SECTIONS..=TILES).contains(l)).unwrap_or(SECTIONS);
    let tiles: Vec<&Rc<Entry>> = groups.iter().flat_map(|g| &g.1).collect();
    let columns = tiles.len().clamp(3, 6);
    let tab = groups.iter().position(|g| g.0 as i32 == TAB.get()).unwrap_or(0);
    let pairs = |g: &(usize, Vec<Rc<Entry>>)| g.1.len().div_ceil(2) as f32 * ROW;

    let (inner, body) = match layout {
        TILES => (columns as f32 * (TILE_W + TILE_GAP) - TILE_GAP, tiles.len().div_ceil(columns) as f32 * (TILE_H + TILE_GAP)),
        TABS => (560.0, ROW_H + 12.0 + groups.iter().map(|g| g.1.len()).max().unwrap_or(0) as f32 * ROW), // every tab the same size
        _ => (600.0, groups.iter().map(|g| HEAD + pairs(g)).sum()),
    };
    let left = ui::FRAME_W + PAD;
    let head = 16.0 + 30.0 * 1.2 + 14.0 + 8.0; // title_at: top, height, line
    let size = v2(inner + 2.0 * left, 2.0 * ui::FRAME_W + head + 10.0 + offers.len() as f32 * ROW + body + PAD - (ROW - ROW_H));
    let card = ui::panel(root.get(), size, Vector2::ZERO, Vector2::ZERO, card_pos());
    Canvas::ForceUpdateCanvases();
    let screen = root.get().get::<RectTransform>().rect();
    let scale = ((screen.height - card_pos().y - 16.0) / size.y).min((screen.width - card_pos().x - 16.0) / size.x).min(1.0);

    let mut y = ui::title_at(card, &tr("uts.lobbymenu.title"), 16.0, 30.0, ui::TEAL) - 10.0;
    for i in 0..=TILES { layout_button(card, i, i == layout); }
    let mut rows = Vec::with_capacity(visible.len());
    for e in &offers { rows.push(row(card, e, v2(left, y), inner, true)); y -= ROW; }
    match layout {
        TILES => for (i, e) in tiles.iter().enumerate() { rows.push(tile(card, e, v2(left + (i % columns) as f32 * (TILE_W + TILE_GAP), y - (i / columns) as f32 * (TILE_H + TILE_GAP)))); },
        TABS => {
            let w = (inner + 6.0) / groups.len().max(1) as f32;
            for (i, (g, _)) in groups.iter().enumerate() {
                let g = *g;
                ui::button_at(card, &tr(GROUPS[g]), ui::TOP_LEFT, v2(left + i as f32 * w, y), v2(w - 6.0, ROW_H), if i == tab { ui::TEAL_BRIGHT } else { ui::TEAL }, 0.0, move || { TAB.set(g as i32); rebuild(); });
            }
            y -= ROW_H + 12.0;
            for e in groups.get(tab).iter().flat_map(|g| &g.1) { rows.push(row(card, e, v2(left, y), inner, false)); y -= ROW; }
        }
        _ => {
            let w = (inner - COLUMN) / 2.0;
            for g in &groups {
                let t = ui::text(card, &tr(GROUPS[g.0]), 19.0, ui::MUTED, v2(left + 4.0, y - 4.0), v2(inner, HEAD - 6.0));
                t.set_fontStyle(FontStyles(FontStyles::Bold.0 | FontStyles::UpperCase.0));
                t.set_enableWordWrapping(false);
                y -= HEAD;
                for (i, e) in g.1.iter().enumerate() { rows.push(row(card, e, v2(left + (i % 2) as f32 * (w + COLUMN), y - (i / 2) as f32 * ROW), w, false)); }
                y -= pairs(g);
            }
        }
    }
    Menu { root: root.clone(), card: Gc::new(card.get::<RectTransform>()), scale, rows, ids: visible.iter().map(|e| e.id.clone()).collect() }
}
fn layout_button(card: GameObject, layout: i32, on: bool) {
    let b = ui::rounded(card, if on { ui::TEAL } else { ui::FIELD }, 8);
    b.set_name(&format!("Layout_{layout}"));
    ui::place(b, ui::TOP_RIGHT, v2(-ui::FRAME_W - PAD - (TILES - layout) as f32 * 42.0, -ui::FRAME_W - 22.0), v2(36.0, 36.0));
    if let Some(g) = menu_glyphs::glyph(["layout.sections", "layout.tabs", "layout.tiles"][layout as usize]) { icon(b, g, if on { Color::WHITE } else { ui::MUTED }, 7.0); }
    ui::hover(b, 8, move || if !on { LAYOUT.set(layout); rebuild(); });
}
fn icon(parent: GameObject, sprite: Sprite, color: Color, margin: f32) {
    let i = ui::image(parent, "Glyph", sprite, color);
    i.set_preserveAspect(true);
    ui::inset(i.gameObject(), margin);
}
fn plate(card: GameObject, name: &str, at: Vector2, size: Vector2, c: Color) -> GameObject {
    let b = ui::rounded(card, c, 9);
    b.set_name(name);
    ui::place(b, ui::TOP_LEFT, at, size);
    ui::stretch(ui::ring(b, Color::rgb(c.r + 0.13, c.g + 0.13, c.b + 0.13), 9, 2));
    b
}
/// The entry's colour, strong enough on dark ground.
fn strong(c: Color) -> Color {
    let (max, min) = (c.r.max(c.g).max(c.b), c.r.min(c.g).min(c.b));
    let (s, v) = (if max > 0.0 { ((max - min) / max * 1.1).min(1.0) } else { 0.0 }, (max * 1.45).clamp(0.55, 0.92));
    let f = |x: f32| if max > min { v * (1.0 - s * (max - x) / (max - min)) } else { v };
    Color::rgb(f(c.r), f(c.g), f(c.b))
}
fn bold(parent: GameObject, size: f32, color: Color, a: ui::Anchor, pos: Vector2, area: Vector2, align: TextAlignmentOptions) -> TextMeshProUGUI {
    let t = ui::label(parent, "", size, color, a, pos, area, align);
    t.set_fontStyle(FontStyles::Bold);
    ui::fit(t, 11.0, size);
    t
}
fn row(card: GameObject, e: &Rc<Entry>, at: Vector2, w: f32, offer: bool) -> RowUi {
    let b = plate(card, &format!("Row_{}", e.id), at, v2(w, ROW_H), if offer { OFFER_COLOR } else { ROW_COLOR });
    let left = [v2(0.0, 0.5); 3];
    ui::place(ui::rounded(b, if offer { Color::WHITE } else { strong(e.color) }, 3), left, v2(11.0, 0.0), v2(6.0, ROW_H - 20.0));
    let state_w = (w * 0.3).min(96.0);
    let has_state = !offer && !split(&e.label()).1.is_empty();
    let text = bold(b, 21.0, Color::WHITE, ui::FILL, Vector2::ZERO, Vector2::ZERO, TextAlignmentOptions::Left);
    ui::offsets(text.gameObject(), v2(27.0, 0.0), v2(if has_state { -state_w - 12.0 } else { -12.0 }, 0.0));
    let state = (!offer).then(|| Gc::new(bold(b, 17.0, ui::GOOD, [v2(1.0, 0.0), v2(1.0, 1.0), v2(1.0, 0.5)], v2(-12.0, 0.0), v2(state_w, 0.0), TextAlignmentOptions::Right)));
    let entry = e.clone();
    ui::clickable(b, move || press(&entry));
    RowUi { entry: e.clone(), text: Gc::new(text), state }
}
fn tile(card: GameObject, e: &Rc<Entry>, at: Vector2) -> RowUi {
    let b = plate(card, &format!("Tile_{}", e.id), at, v2(TILE_W, TILE_H), ROW_COLOR);
    let disc = ui::image(b, "Disc", ui::circle(), strong(e.color)).gameObject();
    ui::place(disc, [v2(0.5, 1.0); 3], v2(0.0, -8.0), v2(48.0, 48.0));
    let ink = Color::rgb(0.08, 0.08, 0.1);
    let label = e.label();
    match menu_glyphs::glyph(&e.id) {
        Some(g) => icon(disc, g, ink, 10.0),
        None => {
            let first: String = label.trim().chars().take(1).flat_map(char::to_uppercase).collect();
            ui::label(disc, &first, 30.0, ink, ui::FILL, Vector2::ZERO, Vector2::ZERO, TextAlignmentOptions::Center).set_fontStyle(FontStyles::Bold);
        }
    }
    let bottom = [v2(0.0, 0.0), v2(1.0, 0.0), v2(0.5, 0.0)];
    let (low, high) = if split(&label).1.is_empty() { (6.0, 46.0) } else { (21.0, 34.0) };
    let text = bold(b, 17.0, Color::WHITE, bottom, v2(0.0, low), v2(-10.0, high), TextAlignmentOptions::Center);
    text.set_enableWordWrapping(true);
    text.set_lineSpacing(-18.0);
    let state = bold(b, 15.0, ui::GOOD, bottom, v2(0.0, 4.0), v2(-10.0, 18.0), TextAlignmentOptions::Center);
    let entry = e.clone();
    ui::clickable(b, move || press(&entry));
    RowUi { entry: e.clone(), text: Gc::new(text), state: Some(Gc::new(state)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn labels_and_colours() {
        assert_eq!((split(" Omens (on) "), split("Music"), split("A (b) (c d)"), split(" (on)"), split("X(on)")), (("Omens", "on"), ("Music", ""), ("A (b)", "c d"), ("(on)", ""), ("X(on)", "")));
        let same = |a: Color, b: Color| [a.r - b.r, a.g - b.g, a.b - b.b].iter().all(|d| d.abs() < 1e-4);
        assert!(same(strong(Color::rgb(0.2, 0.2, 0.2)), Color::rgb(0.55, 0.55, 0.55)));
        // hue 30 degrees, s 0.5 -> 0.55, v 0.6 -> 0.87
        assert!(same(strong(Color::rgb(0.6, 0.45, 0.3)), Color::rgb(0.87, 0.630_75, 0.3915)));
    }
}
