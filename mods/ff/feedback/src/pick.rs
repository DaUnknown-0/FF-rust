//! Choosing the place of a note with the mouse: a point or an area, in the picture of the game or on the map.
use crate::panel;
use crate::text::get;
use ff_base::prelude::*;

pub const HERE: u8 = 0;
pub const POINT: u8 = 1;
pub const AREA: u8 = 2;

struct View { root: Gc<GameObject>, frame: Gc<GameObject>, hint: Gc<TextMeshProUGUI>, map: Gc<GameObject>, map_text: Gc<TextMeshProUGUI> }
struct State { active: Cell<bool>, area: Cell<bool>, /** Where the button went down, and whether the map was open. */ down: Cell<Option<(Vector3, bool)>>, camera: Held<Camera>, view: RefCell<Option<View>> }
static S: MainCell<State> = MainCell::new(State { active: Cell::new(false), area: Cell::new(false), down: Cell::new(None), camera: Held::new(Camera::NULL), view: RefCell::new(None) });

pub fn active() -> bool { S.active.get() }
fn view<R>(f: impl FnOnce(&View) -> R) -> Option<R> { S.view.borrow().as_ref().filter(|v| v.root.get().alive()).map(f) }

pub fn begin(area: bool) {
    S.area.set(area);
    S.down.set(None);
    build();
    view(|v| {
        v.frame.get().SetActive(false);
        ui::set_text(v.hint.get(), &format!("{}  ·  {}", get(if area { "pick.area" } else { "pick.point" }), get("pick.esc")));
        v.root.get().SetActive(true);
    });
    S.active.set(true);
}
pub fn end() { S.active.set(false); S.down.set(None); view(|v| v.root.get().SetActive(false)); }

/// Every frame while it is active. The keys are ours.
pub fn tick() {
    if Input::GetKeyDown(KeyCode::Escape) { end(); return panel::picked(None); }
    let open = map_open();
    view(|v| {
        let ship = now::ship();
        if v.map.get().activeSelf() != ship { v.map.get().SetActive(ship); }
        ui::set_text(v.map_text.get(), get(if open { "pick.map_close" } else { "pick.map_open" }));
    });
    let mouse = Input::mousePosition();
    // The arrow that closes the map stands at the top
    if Input::GetMouseButtonDown(0) && !over_ui() && !(open && mouse.y > Screen::height() as f32 * 0.85) { S.down.set(Some((mouse, open))); }
    let Some((start, on_map)) = S.down.get() else { return };
    if S.area.get() && Input::GetMouseButton(0) { show_frame(start, mouse); }
    if Input::GetMouseButtonUp(0) {
        S.down.set(None);
        view(|v| v.frame.get().SetActive(false));
        complete(start, mouse, on_map);
    }
}
/// A press and a release in pixels of the screen.
fn complete(start: Vector3, end_at: Vector3, on_map: bool) {
    let (Some(a), Some(b)) = (to_world(start, on_map), to_world(end_at, on_map)) else { return toast::show(get("pick.failed"), ui::WARN, 2.5) };
    let r = shape_of(start.xy(), end_at.xy(), a, b, S.area.get());
    if on_map { close_map(); }
    end();
    panel::picked(Some(r));
}
/// Shape, centre and size. An area begins at 12 pixels.
fn shape_of(start: Vector2, end: Vector2, a: Vector2, b: Vector2, area: bool) -> (u8, Vector2, Vector2) {
    if area && (start - end).magnitude() >= 12.0 { (AREA, (a + b) * 0.5, v2((a.x - b.x).abs(), (a.y - b.y).abs())) } else { (POINT, b, Vector2::ZERO) }
}

fn to_world(screen: Vector3, on_map: bool) -> Option<Vector2> {
    guard(|| {
        if !on_map { return Some(Camera::main().live()?.ScreenToWorldPoint(screen).xy()); }
        let map = MapBehaviour::Instance().live()?;
        let here = map.HerePoint().live()?;
        let at = map_camera(map.gameObject().layer())?.ScreenToWorldPoint(screen);
        let ship = ShipStatus::Instance().live()?;
        let p = here.transform().parent().InverseTransformPoint(at);
        // A mirrored ship is scaled by -1
        let sign = if ship.transform().localScale().x < 0.0 { -1.0 } else { 1.0 };
        Some(v2(p.x * ship.MapScale() * sign, p.y * ship.MapScale()))
    }).ok().flatten()
}
/// The camera that draws the map.
fn map_camera(layer: i32) -> Option<Camera> {
    let sees = |c: &Camera| c.alive() && c.cullingMask() & (1 << layer) != 0;
    let old = S.camera.get();
    if old.alive() && old.isActiveAndEnabled() && sees(&old) { return Some(old); }
    let (all, main) = (Camera::allCameras(), Camera::main());
    let c = all.iter().find(|c| sees(c) && c.gameObject().name().is("UI Camera")).or_else(|| all.iter().find(|c| sees(c) && !c.same(main))).or(main.live())?;
    S.camera.set(c);
    Some(c)
}

fn map_open() -> bool { MapBehaviour::Instance().live().is_some_and(|m| m.IsOpen()) }
fn open_map() {
    let r = guard(|| {
        let (Some(hud), Some(me)) = (now::hud(), now::me()) else { return };
        // The game refuses the map to a player who cannot move, and it is us who hold him
        let held = !me.moveable();
        if held { me.set_moveable(true); }
        let o = MapOptions::new();
        o.set_Mode(MapOptions_Modes::Normal);
        let r = guard(|| hud.ToggleMapVisible(o));
        if held { me.set_moveable(false); }
        if let Err(e) = r { warning!("[Feedback] map open failed: {e}"); }
    });
    if let Err(e) = r { warning!("[Feedback] map open failed: {e}"); }
}
fn close_map() { let _ = guard(|| if map_open() { MapBehaviour::Instance().Close(); }); }
fn over_ui() -> bool { EventSystem::current().live().is_some_and(|e| e.IsPointerOverGameObject()) }

fn show_frame(a: Vector3, b: Vector3) {
    view(|v| {
        let s = ui::scale(v.root.get());
        let size = v2((a.x - b.x).abs() / s, (a.y - b.y).abs() / s);
        let f = v.frame.get();
        let rt = f.get::<RectTransform>();
        rt.set_anchoredPosition(v2(a.x.min(b.x) / s, a.y.min(b.y) / s));
        rt.set_sizeDelta(size);
        f.SetActive(size.x > 2.0 || size.y > 2.0);
    });
}
fn build() {
    if view(|_| ()).is_some() { return; }
    let root = ui::canvas("UnknownsFeedbackPick", 31001, true);
    let frame = ui::ring(root, ui::AMBER, 6, 4);
    ui::rect(frame, [Vector2::ZERO; 3]);
    ui::stretch(ui::rounded(frame, Color::new(1.0, 0.75, 0.2, 0.15), 6));
    // At the bottom: at the top it covered rooms of the map and its arrow
    let bottom = v2(0.5, 0.0);
    let banner = ui::panel(root, v2(1280.0, 92.0), bottom, bottom, v2(0.0, 16.0));
    let inset = ui::FRAME_W + 22.0;
    let hint = ui::label(banner, "", 22.0, ui::TEXT, [Vector2::ZERO, Vector2::ONE, v2(0.0, 0.5)], Vector2::ZERO, Vector2::ZERO, TextAlignmentOptions::Left);
    hint.rectTransform().set_offsetMin(v2(inset, 6.0));
    hint.rectTransform().set_offsetMax(v2(-260.0 - inset, -6.0));
    let (map, map_text) = ui::button_at(banner, "", [v2(1.0, 0.5); 3], v2(-inset, 0.0), v2(240.0, 54.0), ui::TEAL, 0.0, || if map_open() { close_map() } else { open_map() });
    root.SetActive(false);
    *S.view.borrow_mut() = Some(View { root: Gc::new(root), frame: Gc::new(frame), hint: Gc::new(hint), map: Gc::new(map), map_text: Gc::new(map_text) });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn point_or_area() {
        let (a, b) = (v2(4.0, 1.0), v2(1.0, 3.0));
        assert_eq!(shape_of(v2(0.0, 0.0), v2(12.0, 0.0), a, b, true), (AREA, v2(2.5, 2.0), v2(3.0, 2.0)));
        assert_eq!(shape_of(v2(0.0, 0.0), v2(11.0, 0.0), a, b, true), (POINT, b, Vector2::ZERO));
        assert_eq!(shape_of(v2(0.0, 0.0), v2(99.0, 0.0), a, b, false), (POINT, b, Vector2::ZERO));
    }
}
