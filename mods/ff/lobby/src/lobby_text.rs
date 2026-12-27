//! Our messages in the upper left corner of the lobby. They have a text object of their own: The Other Roles empties and hides the
//! one above the start button in every frame, and filling it again each time made this the most expensive part of the lobby.
use ff_base::prelude::*;

const SCALE: f32 = 1.5;
/// From the corner to the text, in world units
const INSET: Vector2 = v2(0.7, 0.5);
struct State {
    text: RefCell<String>,
    /// Wanted by the handshake
    on: Cell<bool>, visible: Cell<bool>, frames: Cell<u32>,
    root: Held<GameObject>, label: Held<TextMeshPro>,
    /// What others have written above the start button, as shown now
    theirs: RefCell<Vec<u16>>, dirty: Cell<bool>, view: Cell<(f32, f32)>,
}
static S: MainCell<State> = MainCell::new(State { text: RefCell::new(String::new()), on: Cell::new(false), visible: Cell::new(false), frames: Cell::new(0), root: Held::new(GameObject::NULL), label: Held::new(TextMeshPro::NULL), theirs: RefCell::new(Vec::new()), dirty: Cell::new(false), view: Cell::new((0.0, 0.0)) });

pub fn set(text: &str) { if *S.text.borrow() != text { *S.text.borrow_mut() = text.into(); S.dirty.set(true); } }
pub fn show(on: bool) { let on = on && !S.text.borrow().is_empty(); S.on.set(on); if on { DRAW.wake(); } }

// After all Updates: The Other Roles and the other mods have written their lines above the start button by then. Those lines go in front
// of ours, in one block, as when all shared one text.
late_frame! { DRAW @4; {
    if S.on.get() { stay(); }
    if !S.on.get() || ports::overlay_open() { if S.visible.take() && S.root.get().alive() { S.root.get().SetActive(false); } return; }
    let Some(screen) = now::lobby_screen() else { return S.on.set(false) };
    let (parent, original) = (screen.GameStartTextParent(), screen.GameStartText());
    if !S.label.get().alive() { build(parent, original); }
    if !S.visible.replace(true) { S.root.get().SetActive(true); }

    let theirs = if engine::active_self(parent) { original.text() } else { Str::NULL };
    if !theirs.is_null() && !theirs.is_empty() { original.transform().set_localPosition(v3(0.0, 1000.0, 0.0)); }
    let units: &[u16] = if theirs.is_null() { &[] } else { theirs.units() };
    if *S.theirs.borrow() != units { *S.theirs.borrow_mut() = units.to_vec(); S.dirty.set(true); }
    let dirty = S.dirty.take();
    // The size of the screen: four times a second
    let frame = S.frames.replace(S.frames.get().wrapping_add(1));
    if !dirty && frame % 16 != 0 { return; }
    let view = engine::camera_half();
    if !dirty && S.view.get() == view { return; }
    S.view.set(view);
    if dirty {
        let ours = S.text.borrow();
        if units.is_empty() { S.label.get().set_text(ours.as_str()); } else { S.label.get().set_text(format!("{theirs}\n{ours}")); }
    }
    place(parent);
} }
fn build(parent: GameObject, original: TextMeshPro) {
    let label = instantiate(original, parent.transform().parent());
    let root = label.gameObject();
    root.set_name("UTSLobbyText");
    label.set_alignment(TextAlignmentOptions::TopLeft);
    label.set_enableWordWrapping(true);
    label.set_overflowMode(TextOverflowModes::Overflow);
    label.rectTransform().set_pivot(v2(0.0, 1.0));
    let s = parent.transform().localScale();
    root.transform().set_localScale(v3(SCALE * s.x, SCALE * s.y, 1.0));
    S.label.set(label);
    S.root.set(root);
    S.visible.set(false);
    S.dirty.set(true);
}
/// As wide as the screen, whatever its shape.
fn place(parent: GameObject) {
    let cam = Camera(engine::main_camera().0);
    if !cam.alive() { return; }
    let (left, right) = (cam.ViewportToWorldPoint(v3(0.0, 1.0, 10.0)), cam.ViewportToWorldPoint(v3(1.0, 1.0, 10.0)));
    let t = S.root.get().transform();
    t.set_position(v3(left.x + INSET.x, left.y - INSET.y, parent.transform().position().z));
    let (scale, width) = (t.lossyScale().x, right.x - left.x - 2.0 * INSET.x);
    let rect = S.label.get().rectTransform();
    if scale > 0.0001 && width > 0.5 { rect.set_sizeDelta(v2(width / scale, rect.sizeDelta().y)); }
}
