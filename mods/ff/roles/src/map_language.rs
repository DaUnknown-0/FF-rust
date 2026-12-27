//! On the map in a meeting: a small list, lower right, that changes the language of the mod. Room names on a foreign map are
//! what people argue about.
use crate::shared::world_text;
use ff_base::prelude::*;

const CODES: [&str; 27] = [
    "auto", "en", "german", "french", "spanish", "latam", "italian", "dutch", "portuguese", "brazilian", "russian", "japanese", "korean", "schinese",
    "tchinese", "filipino", "irish", "tr", "pl", "cs", "hu", "ro", "sv", "fi", "uk", "id", "vi",
];
const NAMES: [&str; 27] = [
    "auto", "English", "Deutsch", "Français", "Español", "Español (LA)", "Italiano", "Nederlands", "Português", "Português (BR)", "Русский", "Japanese", "Korean", "Chinese (S)",
    "Chinese (T)", "Filipino", "Gaeilge", "Türkçe", "Polski", "Czech", "Magyar", "Română", "Svenska", "Suomi", "Ukrainian", "Indonesia", "Tieng Viet",
];
const COLUMNS: usize = 3;
const ROWS: usize = CODES.len().div_ceil(COLUMNS);
const CELL: Vector2 = Vector2::new(1.62, 0.31);
const PANEL: Vector2 = Vector2::new(COLUMNS as f32 * CELL.x + 0.2, ROWS as f32 * CELL.y + 0.2);
const HEIGHT: f32 = 0.34;

struct Menu { root: Gc<GameObject>, back: Gc<SpriteRenderer>, text: Gc<TextMeshPro>, panel: Gc<GameObject>, cells: Vec<Gc<TextMeshPro>> }
/// `click`: frame and place of the last click, the map asks later (it runs at another beat). `handled`, `eaten`: frames of clicks.
struct State { menu: RefCell<Option<Menu>>, open: Cell<bool>, shows: Cell<Option<(bool, i32)>>, width: Cell<f32>, camera: Held<Camera>, click: Cell<(i32, Vector3)>, handled: Cell<i32>, eaten: Cell<i32> }
static S: MainCell<State> = MainCell::new(State {
    menu: RefCell::new(None), open: Cell::new(false), shows: Cell::new(None), width: Cell::new(1.6), camera: Held::new(Camera::NULL),
    click: Cell::new((-1, Vector3::ZERO)), handled: Cell::new(-1), eaten: Cell::new(-1),
});
/// Frame (-1 none yet) and place on the screen of the last click in a meeting.
pub fn last_click() -> (i32, Vector3) { S.click.get() }
every_frame! { CLICK @8; { if !now::meeting() { return; } stay(); if Input::GetMouseButtonDown(0) { S.click.set((engine::frame_count(), Input::mousePosition())); } } }
// the click that opened the map is not one on the map
patch! { SHOW = MapBehaviour::M_Show, (this: MapBehaviour, options: MapOptions); postfix { S.handled.set(S.click.get().0); crate::meeting_map_ping::skip_click(); } }

/// The camera that shows this layer: the one of the UI, not the world's.
pub fn camera_of(layer: i32) -> Option<Camera> {
    let shows = |c: &Camera| c.alive() && c.cullingMask() & 1 << layer != 0;
    let old = S.camera.get();
    if old.alive() && old.isActiveAndEnabled() && shows(&old) { return Some(old); }
    let (all, main) = (Camera::allCameras(), Camera::main());
    let c = all.iter().filter(shows).find(|c| c.name().is("UI Camera")).or_else(|| all.iter().filter(shows).find(|c| !c.same(main))).unwrap_or(main);
    S.camera.set(c);
    c.live()
}

patch! { MAP = MapBehaviour::M_FixedUpdate, (this: MapBehaviour);
    postfix {
        let root = S.menu.borrow().as_ref().map_or(GameObject::NULL, |m| *m.root);
        if !now::meeting() {
            if engine::active_self(root) { open(false); root.SetActive(false); }
            return;
        }
        if !root.alive() { if !this.HerePoint().alive() { return; } let m = build(this); *S.menu.borrow_mut() = Some(m); S.open.set(false); S.shows.set(None); }
        else if !engine::active_self(root) { root.SetActive(true); }
        let menu = S.menu.borrow();
        let Some(m) = &*menu else { return };
        let Some(camera) = camera_of(m.root.layer()) else { return };
        refresh(m, camera);
        let Some(chosen) = click(m, camera) else { return };
        // a new language calls back into everything that shows text
        drop(menu);
        choose(chosen);
    }
}
fn build(map: MapBehaviour) -> Menu {
    let here = map.HerePoint();
    let make = |parent: Transform, name: &str| {
        let go = GameObject::named(name);
        go.set_layer(map.gameObject().layer());
        go.transform().SetParent_Transform_Boolean(parent, false);
        go
    };
    let plate = |parent: GameObject, name: &str, above: i32, color: Color| {
        let r = make(parent.transform(), name).add::<SpriteRenderer>();
        r.set_sprite(unit());
        r.set_color(color);
        r.set_sortingLayerID(here.sortingLayerID());
        r.set_sortingOrder(here.sortingOrder() + above);
        r
    };
    let root = make(map.transform(), "UTSMapLangDropdown");
    let back = plate(root, "btnBg", 20, Color::new(0.0, 0.0, 0.0, 0.55));
    let text = world_text(root.transform(), "btnText", Vector3::ZERO, 1.3, here, 21);
    let panel = make(root.transform(), "panel");
    plate(panel, "panelBg", 22, Color::new(0.05, 0.05, 0.09, 0.92)).transform().set_localScale(v3(PANEL.x, PANEL.y, 1.0));
    let cells = NAMES.iter().enumerate().map(|(i, name)| {
        let at = cell(i);
        let t = world_text(panel.transform(), "cell", v3(at.x, at.y, -0.02), 1.05, here, 23);
        t.set_text(*name);
        t.into()
    }).collect();
    panel.SetActive(false);
    Menu { root: Gc::new(root), back: Gc::new(back), text: Gc::new(text), panel: Gc::new(panel), cells }
}
/// A white square, one unit wide: its scale is its size.
fn unit() -> Sprite {
    static WHITE: MainCell<RefCell<Option<Gc<Sprite>>>> = MainCell::new(RefCell::new(None));
    WHITE.borrow_mut().get_or_insert_with(|| {
        let s = Sprite::Create_Texture2D_Rect_Vector2_Single(ui::solid().texture(), Rect::new(0.0, 0.0, 1.0, 1.0), v2(0.5, 0.5), 1.0);
        keep(s);
        Gc::new(s)
    }).get()
}
/// Middle of a cell in the panel.
fn cell(i: usize) -> Vector2 { v2(((i % COLUMNS) as f32 - (COLUMNS - 1) as f32 / 2.0) * CELL.x, ((ROWS - 1) as f32 / 2.0 - (i / COLUMNS) as f32) * CELL.y) }
fn cell_at(p: Vector2) -> Option<usize> { (0..CODES.len()).find(|i| { let d = p - cell(*i); d.x.abs() <= CELL.x / 2.0 && d.y.abs() <= CELL.y / 2.0 }) }

fn refresh(m: &Menu, camera: Camera) {
    let shows = (S.open.get(), loc::epoch());
    if S.shows.replace(Some(shows)) != Some(shows) {
        let (chosen, active) = (loc::LANGUAGE.get().trim().to_lowercase(), loc::code());
        let find = |code: &str| CODES.iter().position(|c| *c == code).unwrap_or(0);
        let mut current = find(&chosen);
        let name = if current == 0 { format!("auto ({active})") } else { NAMES[current].into() };
        if current == 0 { current = find(&active); }
        m.text.set_text(format!("{}{}", trf("uts.maplang.label", &[&name]), if shows.0 { "  ^" } else { "  v" }).as_str());
        m.text.ForceMeshUpdate(false, false);
        S.width.set((m.text.textBounds().extents.x * 2.0 + 0.3).max(1.6));
        for (i, c) in m.cells.iter().enumerate() { c.set_color(if i == current { Color::new(1.0, 0.83, 0.2, 1.0) } else { Color::new(1.0, 1.0, 1.0, 0.92) }); }
    }
    let width = S.width.get();
    let corner = m.root.transform().parent().InverseTransformPoint(camera.ViewportToWorldPoint(v3(0.985, 0.03, 10.0)));
    let middle = v3(corner.x - width / 2.0, corner.y + HEIGHT / 2.0, -3.0);
    let back = m.back.transform();
    if back.localPosition() == middle && back.localScale().x == width { return; }
    back.set_localPosition(middle);
    back.set_localScale(v3(width, HEIGHT, 1.0));
    m.text.transform().set_localPosition(middle + v3(0.0, 0.0, -0.02));
    m.panel.transform().set_localPosition(middle + v3((width - PANEL.x) / 2.0, (HEIGHT + PANEL.y) / 2.0 + 0.06, -0.05));
}
fn open(on: bool) { S.open.set(on); if let Some(m) = &*S.menu.borrow() { if m.panel.alive() { m.panel.SetActive(on); } } }
fn over_button(m: &Menu, world: Vector3) -> bool { m.back.alive() && { let p = m.back.transform().InverseTransformPoint(world); p.x.abs() <= 0.55 && p.y.abs() <= 0.65 } }
/// None: nothing to do. Some(None): the list opens or closes. Some(Some(i)): a language.
#[allow(clippy::option_option)]
fn click(m: &Menu, camera: Camera) -> Option<Option<usize>> {
    let (frame, at) = S.click.get();
    if frame < 0 || S.handled.replace(frame) == frame { return None; }
    let world = camera.ScreenToWorldPoint(at);
    if S.open.get() { S.eaten.set(frame); return Some(cell_at(m.panel.transform().InverseTransformPoint(world).xy())); }
    if !over_button(m, world) { return None; }
    S.eaten.set(frame);
    Some(None)
}
fn choose(language: Option<usize>) {
    if let Some(code) = language.map(|i| CODES[i]) {
        // a language of the game is switched in the game, and the mod follows
        let game = guard(|| switch_game(code)).unwrap_or_else(|e| { warning!("[MapLang] vanilla switch failed: {e}"); false });
        loc::LANGUAGE.set(if game { "auto" } else { code }.into());
        loc::watch_config();
    }
    open(!S.open.get());
}
fn switch_game(code: &str) -> bool {
    let Some(lang) = loc::GAME.iter().position(|c| *c == code).map(|i| SupportedLangs(i as i32)) else { return false };
    let settings = DataManager::Settings();
    if settings.is_null() || settings.Language().is_null() || settings.Language().CurrentLanguage() == lang { return true; }
    settings.Language().set_CurrentLanguage(lang);
    if let Err(e) = guard(|| settings.Save()) { warning!("[MapLang] saving failed: {e}"); }
    if let Some(t) = TranslationController::Instance().live() { if let Some((_, set)) = t.Languages().iter().find(|(l, _)| *l == lang) { t.SetLanguage(set); } }
    true
}
/// The last click belongs to this list, not to the map below it.
pub fn takes_click() -> bool {
    let (frame, at) = S.click.get();
    if S.open.get() || frame >= 0 && frame == S.eaten.get() { return true; }
    let menu = S.menu.borrow();
    let Some(m) = menu.as_ref().filter(|m| m.root.alive()) else { return false };
    camera_of(m.root.layer()).is_some_and(|c| over_button(m, c.ScreenToWorldPoint(at)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cells() {
        for i in 0..CODES.len() { assert_eq!(cell_at(cell(i)), Some(i)); }
        assert_eq!((cell(0), cell_at(v2(9.0, 0.0))), (v2(-1.62, 1.24), None));
        // every language of the game and of the mod is in the list
        for c in loc::GAME.iter().chain(&loc::EXTRA) { assert!(CODES.contains(c), "{c}"); }
    }
}
