//! What events, twists and crates share (ChanceExtras.cs): texts over the HUD and positions.
use crate::prelude::*;

/// The position of the transform that puts the feet of a player on a point.
pub fn feet_to_transform(p: PlayerControl, feet: Vector2) -> Vector2 {
    if !p.alive() { return feet; }
    let at = p.transform().position();
    feet - (p.GetTruePosition() - v2(at.x, at.y))
}

/// A text of its own over everything: a root that can be scaled, with the letters of the room tracker.
pub fn make_text(parent: Transform, name: &str, pos: Vector3, size: f32) -> (GameObject, TextMeshPro) {
    let root = GameObject::named(name);
    root.set_layer(5);
    root.transform().SetParent_Transform_Boolean(parent, false);
    root.transform().set_localPosition(pos);
    let go = GameObject::named("Text");
    go.set_layer(5);
    go.transform().SetParent_Transform_Boolean(root.transform(), false);
    let t = go.add::<TextMeshPro>();
    if let Some(src) = now::hud().and_then(|h| h.roomTracker().live()).and_then(|r| r.text().live()) {
        t.set_font(src.font());
        t.set_fontSharedMaterial(src.fontSharedMaterial());
    }
    t.set_fontSize(size);
    t.set_alignment(TextAlignmentOptions::Center);
    t.set_enableWordWrapping(false);
    t.set_color(Color::WHITE);
    t.rectTransform().set_sizeDelta(v2(12.0, 3.0));
    (root, t)
}

/// A text that grows in, stays, fades and goes: what the coroutines of the C# mod do.
struct Passing { root: Gc<GameObject>, text: Gc<TextMeshPro>, born: f32, pop: f32, hold: f32, fade: f32 }
/// One place for such a text: a new one takes the old one away.
pub struct Slot(MainCell<RefCell<Option<Passing>>>);
impl Slot {
    pub const fn new() -> Self { Slot(MainCell::new(RefCell::new(None))) }
    pub fn clear(&self) {
        let old = self.0.borrow_mut().take();
        if let Some(root) = old.and_then(|p| p.root.get().live()) { UObject::Destroy(root); }
    }
    pub fn forget(&self) { self.0.borrow_mut().take(); }
    /// `pop`: seconds it grows from 0.3 to 1; `hold`: seconds before `fade` begins.
    pub fn show(&self, parent: Transform, name: &str, pos: Vector3, size: f32, pop: f32, hold: f32, fade: f32, words: &str) -> Option<TextMeshPro> {
        self.clear();
        let (root, text) = make_text(parent, name, pos, size);
        text.set_text(words);
        if pop > 0.0 { root.transform().set_localScale(Vector3::ONE * 0.3); }
        *self.0.borrow_mut() = Some(Passing { root: Gc::new(root), text: Gc::new(text), born: engine::time(), pop, hold, fade });
        Some(text)
    }
    /// Called every frame.
    pub fn tick(&self) {
        let Some((root, text, born, p_pop, p_hold, p_fade)) = self.0.borrow().as_ref().map(|p| (p.root.get(), p.text.get(), p.born, p.pop, p.hold, p.fade)) else { return };
        let (Some(root), Some(text)) = (root.live(), text.live()) else { self.forget(); return };
        let age = engine::time() - born;
        if age < p_pop { root.transform().set_localScale(Vector3::ONE * (0.3 + 0.7 * age / p_pop)); return; }
        if p_pop > 0.0 { root.transform().set_localScale(Vector3::ONE); }
        let fading = age - p_pop - p_hold;
        if fading <= 0.0 { return; }
        if fading >= p_fade { self.clear(); } else { text.set_alpha(1.0 - fading / p_fade); }
    }
}

/// A text that stays until it is taken away.
pub struct Kept(MainCell<RefCell<Option<(Gc<GameObject>, Gc<TextMeshPro>)>>>);
impl Kept {
    pub const fn new() -> Self { Kept(MainCell::new(RefCell::new(None))) }
    pub fn clear(&self) {
        let old = self.0.borrow_mut().take();
        if let Some(root) = old.and_then(|p| p.0.get().live()) { UObject::Destroy(root); }
    }
    pub fn show(&self, parent: Transform, name: &str, pos: Vector3, size: f32, words: &str) -> Option<TextMeshPro> {
        self.clear();
        let (root, text) = make_text(parent, name, pos, size);
        text.set_text(words);
        *self.0.borrow_mut() = Some((Gc::new(root), Gc::new(text)));
        Some(text)
    }
    /// The object went with its parent: only the handle is dropped.
    pub fn forget(&self) { self.0.borrow_mut().take(); }
    pub fn text(&self) -> Option<TextMeshPro> { self.0.borrow().as_ref().and_then(|p| p.1.get().live()) }
}
