//! One entry per hat holder (`HatParent`) in the scene. It remembers what hangs there, so that a frame costs one comparison for
//! everybody who wears nothing of ours.
use crate::{costume_hats, feeling_cute_skin, ByPointer};
use ff_base::prelude::*;
use std::rc::Rc;

/// Pictures of a walk cycle.
pub const WALK: usize = 12;

pub struct Figure {
    pub hat: Gc<HatParent>,
    worn: Held<HatData>,
    /// Number in `costume_hats::COSTUMES`
    pub costume: Cell<Option<usize>>,
    asked: Cell<bool>,
    cosmetics: Held<CosmeticsLayer>,
    player: Held<PlayerControl>,
    pub cover: costume_hats::Cover,
    pub skin: RefCell<Option<Rc<feeling_cute_skin::Overlay>>>,
}
impl Figure {
    fn ask(&self) {
        if self.asked.replace(true) && (self.cosmetics.get().is_null() || self.cosmetics.get().alive()) { return; }
        self.cosmetics.set(above(*self.hat));
        self.player.set(above(*self.hat));
    }
    pub fn cosmetics(&self) -> Option<CosmeticsLayer> { self.ask(); self.cosmetics.get().live() }
    /// None for figures without a player: wardrobe, meeting, end screen.
    pub fn player(&self) -> Option<PlayerControl> { self.ask(); self.player.get().live() }
}
/// `GetComponentInParent<T>()`
fn above<T: Typed>(c: HatParent) -> T { T::from_ptr(c.GetComponentInParent(il2::obj::type_of::<T>(), false).ptr()) }

static ALL: MainCell<RefCell<ByPointer<Rc<Figure>>>> = MainCell::new(RefCell::new(ByPointer::with_hasher(crate::Pointers)));
pub fn all() -> Vec<Rc<Figure>> { ALL.borrow().values().cloned().collect() }
fn of(hat: HatParent) -> Rc<Figure> {
    ALL.borrow_mut().entry(hat.0 as usize).or_insert_with(|| Rc::new(Figure {
        hat: Gc::new(hat), worn: Held::new(HatData::NULL), costume: Cell::new(None), asked: Cell::new(false), cosmetics: Held::new(CosmeticsLayer::NULL), player: Held::new(PlayerControl::NULL),
        cover: Default::default(), skin: RefCell::new(None),
    })).clone()
}
patch! { FRAME = HatParent::M_LateUpdate, (this: HatParent); postfix {
    let f = of(this);
    let hat = this.Hat();
    if !hat.same(f.worn.get()) {
        f.worn.set(hat);
        f.asked.set(false);
        if let Some(old) = f.costume.replace(costume_hats::find(hat)) { if Some(old) != f.costume.get() { f.cover.restore(); } }
    }
    feeling_cute_skin::frame(&f);
    if let Some(i) = f.costume.get() { costume_hats::frame(&f, i); }
} }
/// Once a second: forgets figures that are gone and gives back pictures that nobody wears.
pub fn tidy() {
    ALL.borrow_mut().retain(|_, f| f.hat.alive());
    let all = all();
    for (i, c) in costume_hats::COSTUMES.iter().enumerate() { c.pictures.in_use(all.iter().any(|f| f.costume.get() == Some(i))); }
    feeling_cute_skin::tidy(&all);
}

/// The picture of the walk cycle that belongs to the game's own run animation right now, None while the player does not run.
pub fn step(p: Option<PlayerControl>) -> Option<usize> {
    let p = p?;
    if now::data(p)?.IsDead() || p.onLadder() || p.inVent() || p.inMovingPlat() { return None; }
    let a = p.MyPhysics().live()?.Animations().live()?;
    if !a.IsPlayingRunAnimation() { return None; }
    Some(picture_at(a.Animator().live()?.m_animator().live()?.GetCurrentAnimatorStateInfo(0).m_NormalizedTime))
}
/// `time` counts the passes through the animation.
fn picture_at(time: f32) -> usize { (((time - time.floor()) * WALK as f32) as usize).min(WALK - 1) }

#[derive(Clone, Copy, PartialEq)]
pub struct Look { pub flip: bool, pub color: Color, pub mask: SpriteMaskInteraction, pub layer: i32, pub order: i32 }
/// A renderer of ours on a figure. Only what differs from the last frame is written.
pub struct Layer { pub renderer: Gc<SpriteRenderer>, sprite: Held<Sprite>, look: Cell<Option<Look>> }
impl Layer {
    pub fn new(on: GameObject) -> Layer { Layer { renderer: Gc::new(on.get::<SpriteRenderer>().live().unwrap_or_else(|| on.add())), sprite: Held::new(Sprite::NULL), look: Cell::new(None) } }
    pub fn show(&self, sprite: Sprite, look: Look) {
        let (r, last) = (*self.renderer, self.look.replace(Some(look)));
        if !sprite.same(self.sprite.get()) { self.sprite.set(sprite); r.set_sprite(sprite); }
        if last != Some(look) {
            if last.map(|l| l.flip) != Some(look.flip) { r.set_flipX(look.flip); }
            if last.map(|l| l.color) != Some(look.color) { r.set_color(look.color); }
            if last.map(|l| (l.mask, l.layer, l.order)) != Some((look.mask, look.layer, look.order)) { r.set_maskInteraction(look.mask); r.set_sortingLayerID(look.layer); r.set_sortingOrder(look.order); }
        }
        if !r.enabled() { r.set_enabled(true); }
    }
    pub fn hide(&self) { if self.renderer.alive() && self.renderer.enabled() { self.renderer.set_enabled(false); } }
}
pub fn player_color(id: i32) -> Color { usize::try_from(id).ok().and_then(|i| Palette::PlayerColors().slice().get(i).copied()).map_or(Color::WHITE, Color::from) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn walk_pictures() {
        assert_eq!([0.0, 0.0833, 0.0834, 0.5, 0.9999, 3.25, -0.01].map(picture_at), [0, 0, 1, 6, 11, 3, 11]);
        assert_eq!(picture_at(1.0 - f32::EPSILON), 11);
    }
}
