//! Whole body costumes as hats in The Other Roles' wardrobe: "The Unknown" and the Feeling Cute cats. Everybody with the mod
//! gets them registered, so that all see them on the one who may wear them (`costume_locks`).
//!
//! The Other Roles makes a hat out of pictures in its folder: standing, behind the player, on a ladder. While the wearer runs, the
//! front layer gets one of 12 walk pictures in step with the game's own run animation. On the ladder and as a body the game
//! switches the layer behind the player off and shows a picture of its own.
use crate::costume_package::{walk_names, Archive, Pictures};
use crate::figures::{self, player_color, step, Figure, Layer, Look, WALK};
use ff_base::prelude::*;
use tor::{CustomHat, CustomHatManager, List_CustomHat, List_Str};

pub struct Costume {
    pub id: &'static str,
    pub package: Archive,
    /// Takes the place of body, skin and visor. What has the colour of the player is an extra picture ("accent").
    covers_body: bool,
    bounce: bool,
    pub pictures: Pictures,
    pub registered: MainCell<Cell<bool>>,
    view: MainCell<Held<HatViewData>>,
}
impl Costume {
    const fn new(id: &'static str, covers_body: bool, bounce: bool, names: fn() -> Vec<String>, package: Archive) -> Self {
        Self { id, package, covers_body, bounce, pictures: Pictures::new(names), registered: MainCell::new(Cell::new(false)), view: MainCell::new(Held::new(HatViewData::NULL)) }
    }
    /// The pictures of The Other Roles, None before it has made the hat.
    pub fn view(&self) -> Option<HatViewData> {
        if !self.view.get().alive() { self.view.set(CustomHatManager::ViewDataCache().get(&Str::new(self.package.label)).unwrap_or(HatViewData::NULL)); }
        self.view.get().live()
    }
}
fn walking() -> Vec<String> { walk_names("").collect() }
/// The accent of a step stands `WALK + 1` places behind its picture.
fn with_accents() -> Vec<String> { walk_names("").chain(["accent_idle.png".into()]).chain(walk_names("accent_")).chain(["accent_climb.png".into()]).collect() }
const ACCENT_IDLE: usize = WALK;
const ACCENT_CLIMB: usize = 2 * WALK + 1;

pub const UNKNOWN: usize = 0;
pub static COSTUMES: [Costume; 4] = [
    Costume::new("hat_The_Unknown", false, false, walking, Archive::new("The Unknown", "unknown-v1.zip", 2164958, "a44bf63c5ceb7444de79e12bde686812a797af825ad69ed8bb71b220b5318142",
        &[("main.png", "UTS_Unknown.png"), ("back.png", "UTS_Unknown_back.png"), ("climb.png", "UTS_Unknown_climb.png")], register)),
    Costume::new("hat_Feeling_Cute_Blue_Cat", true, true, with_accents, Archive::new("Feeling Cute Blue Cat", "feeling-cute-v1.zip", 1836671, "f35cbe6aea427288a6798615c02839ebb0f43e07d6c35983bec3c7a83b61879d",
        &[("UTS_FeelingCute.png", "UTS_FeelingCute.png"), ("UTS_FeelingCute_back.png", "UTS_FeelingCute_back.png"), ("UTS_FeelingCute_climb.png", "UTS_FeelingCute_climb.png")], register)),
    Costume::new("hat_Feeling_Cute_Pawprint_Cat", true, true, with_accents, Archive::new("Feeling Cute Pawprint Cat", "feeling-cute-v2.zip", 1945853, "12ba5c7dff534f8616cc6e54d38aabba61cbd151d28505e4e4f215a7a500a4f9",
        &[("UTS_FeelingCutePawprint.png", "UTS_FeelingCutePawprint.png"), ("UTS_FeelingCutePawprint_back.png", "UTS_FeelingCutePawprint_back.png"), ("UTS_FeelingCutePawprint_climb.png", "UTS_FeelingCutePawprint_climb.png")], register)),
    Costume::new("hat_Feeling_Cute_Overalls_Cat", false, true, walking, Archive::new("Feeling Cute Overalls Cat", "feeling-cute-v3-cat.zip", 436784, "d3410a58de903786996248987edd033c43a49d29bc2b806d7de1e4b7502c304e",
        &[("UTS_FeelingCuteOverallsCat.png", "UTS_FeelingCuteOverallsCat.png"), ("UTS_FeelingCuteOverallsCat_back.png", "UTS_FeelingCuteOverallsCat_back.png"), ("UTS_FeelingCuteOverallsCat_climb.png", "UTS_FeelingCuteOverallsCat_climb.png")], register)),
];
pub fn find(hat: HatData) -> Option<usize> {
    let id = hat.live()?.ProductId();
    COSTUMES.iter().position(|c| id.is(c.id) && c.registered.get())
}

// ---------------------------------------------------------------------------------------------- registration

fn register(p: &'static Archive) {
    let Some(c) = COSTUMES.iter().find(|c| std::ptr::eq(&c.package, p)) else { return };
    let list = CustomHatManager::UnregisteredHats();
    if CustomHatManager::ViewDataCache().has(&Str::new(p.label)) || list.to_vec().iter().any(|h| h.Name().is(p.label)) { warning!("[{0}] a hat named '{0}' is already registered, ours is skipped.", p.label); return; }
    let h = CustomHat::new();
    h.set_Name(p.label);
    h.set_Author("DaUnknown-0");
    h.set_Package("Unknown's Collective");
    h.set_Resource(p.disk[0].1);
    h.set_BackResource(p.disk[1].1);
    h.set_ClimbResource(p.disk[2].1);
    h.set_Adaptive(false);
    h.set_Bounce(c.bounce);
    h.set_Behind(true);
    list.add(&h);
    c.registered.set(true);
    info!("[{}] registered.", p.label);
    if !now::lobby() { return; }
    // it came after the players: whoever has it on was drawn without it until now
    for o in now::players().into_iter().filter_map(|p| Some((p, now::data(p)?.DefaultOutfit()))).filter(|(_, o)| !o.is_null() && o.HatId().is(c.id)) { o.0.RawSetHat(o.1.HatId(), o.1.ColorId()); }
}
// Our files are not in the repository of The Other Roles, and a hat without a checksum means "download me" there.
patch_tor! { STRIP = CustomHatManager::M_GenerateDownloadList, (hats: List_CustomHat) -> (files: List_Str); postfix {
    for (i, f) in files.to_vec().iter().enumerate().rev() { if COSTUMES.iter().any(|c| c.package.disk.iter().any(|(_, own)| f.is(own))) { files.remove_at(i); } }
} }

// ---------------------------------------------------------------------------------------------- drawing

/// A part of the figure that is hidden by its size, and the size it gets back.
#[derive(Default)]
struct Hidden { part: Held<Component>, transform: Held<Transform>, scale: Cell<Vector3> }
impl Hidden {
    fn hide(&self, part: Component) {
        if !part.same(self.part.get()) {
            self.reveal();
            let Some(t) = part.live().map(|p| p.transform()) else { return };
            if t.localScale() == Vector3::ZERO { return; }
            self.part.set(part);
            self.scale.set(t.localScale());
            self.transform.set(t);
        }
        let t = self.transform.get();
        if t.alive() && t.localScale() != Vector3::ZERO { t.set_localScale(Vector3::ZERO); }
    }
    fn reveal(&self) {
        if self.part.get().is_null() { return; }
        let t = self.transform.take();
        if t.alive() && t.localScale() == Vector3::ZERO { t.set_localScale(self.scale.get()); }
        self.part.take();
    }
}
/// What a cat changes on the figure under it.
#[derive(Default)]
pub struct Cover { body: Hidden, skin: Hidden, visor: Hidden, front: Hidden, accent: RefCell<Option<std::rc::Rc<Accent>>> }
struct Accent { layer: Layer, object: Gc<GameObject>, material: Held<Material>, on: Cell<i32> }
impl Cover {
    fn uncover(&self) {
        self.body.reveal();
        self.skin.reveal();
        self.visor.reveal();
        if let Some(a) = &*self.accent.borrow() { a.layer.hide(); }
    }
    /// Everything as the game wants it.
    pub fn restore(&self) { self.uncover(); self.front.reveal(); }
}

static FAILED: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
pub fn frame(f: &Figure, costume: usize) {
    if FAILED.get() { return; }
    let r = guard(|| if costume == UNKNOWN { unknown(f) } else { cat(f, &COSTUMES[costume]) });
    if let Err(e) = r {
        FAILED.set(true);
        for f in figures::all() { f.cover.restore(); }
        warning!("[{}] Die Kostümanimation wurde nach einem Fehler angehalten. {e}", COSTUMES[costume].package.label);
    }
}
/// The front layer and its picture, when it is on.
fn front(f: &Figure) -> Option<(SpriteRenderer, Sprite)> { let r = f.hat.FrontLayer().live().filter(|r| r.enabled())?; Some((r, r.sprite().live()?)) }
/// The layer behind the player is on: neither ladder nor body.
fn behind(f: &Figure) -> Option<SpriteRenderer> { f.hat.BackLayer().live().filter(|r| r.enabled()) }
fn unknown(f: &Figure) { if let (Some((front, shown)), Some(back)) = (front(f), behind(f)) { walk(f, &COSTUMES[UNKNOWN], front, shown, back); } }
/// Standing or running. Returns the step.
fn walk(f: &Figure, c: &'static Costume, front: SpriteRenderer, shown: Sprite, back: SpriteRenderer) -> Option<usize> {
    let i = step(f.player());
    follow_head(*f.hat, front, back);
    let want = i.and_then(|i| c.pictures.get(&c.package, i)).or_else(|| c.view()?.MainImage().live());
    if let Some(w) = want.filter(|w| !w.same(shown)) { front.set_sprite(w); }
    i
}
/// The walk pictures are drawn for a hat on the head (node 0): the front layer goes up and down with it, and the pictures only add
/// what the body does against it. The game moves the front layer alone.
fn follow_head(hat: HatParent, front: SpriteRenderer, back: SpriteRenderer) {
    let sync = hat.SpriteSyncNode().live().unwrap_or_else(|| hat.get::<SpriteAnimNodeSync>());
    if sync.alive() && sync.NodeId() != 0 { sync.set_NodeId(0); }
    let t = back.transform();
    let (a, b) = (engine::local_position(front.transform().obj()), engine::local_position(t.obj()));
    if (b.x - a.x).abs() > 0.0005 || (b.y - a.y).abs() > 0.0005 { t.set_localPosition(a.with_z(b.z)); }
}
fn cat(f: &Figure, c: &'static Costume) {
    let d = &f.cover;
    let Some((front, shown)) = front(f) else { d.restore(); return };
    let (cosmetics, player) = (f.cosmetics(), f.player());
    let other_body = cosmetics.is_some_and(|c| c.CurrentBodyType() != PlayerBodyTypes::Normal);
    if other_body || player.is_some_and(|p| now::data(p).is_none_or(|d| d.IsDead()) || p.inVent() || p.inMovingPlat()) { d.uncover(); d.front.hide(front.up()); return; }
    d.front.reveal();
    let back = behind(f);
    let climbs = back.is_none() && c.view().is_some_and(|v| v.ClimbImage().same(shown));
    if back.is_none() && !climbs { d.restore(); return; }
    if !c.covers_body { d.uncover(); }
    else if let Some((l, b)) = cosmetics.and_then(|l| Some((l, l.currentBodySprite().some()?))) {
        d.body.hide(b.BodySprite().up());
        d.skin.hide(l.skin().up());
        d.visor.hide(l.visor().up());
    }
    let i = back.and_then(|b| walk(f, c, front, shown, b));
    if c.covers_body { accent(f, front, c.pictures.get(&c.package, if climbs { ACCENT_CLIMB } else { i.map_or(ACCENT_IDLE, |i| ACCENT_IDLE + 1 + i) })); }
}
fn accent(f: &Figure, front: SpriteRenderer, sprite: Option<Sprite>) {
    let mut a = f.cover.accent.borrow().clone().filter(|a| a.layer.renderer.alive());
    let Some(sprite) = sprite else { if let Some(a) = a { a.layer.hide(); } return };
    if a.is_none() {
        let go = GameObject::named("FeelingCuteAccent");
        go.transform().SetParent_Transform_Boolean(front.transform(), false);
        go.transform().set_localPosition(v3(0.0, 0.0, -0.0002));
        a = Some(std::rc::Rc::new(Accent { layer: Layer::new(go), object: Gc::new(go), material: Held::new(Material::NULL), on: Cell::new(go.layer()) }));
        f.cover.accent.replace(a.clone());
    }
    let Some(a) = a else { return };
    let (material, on) = (front.sharedMaterial(), front.gameObject().layer());
    if !material.same(a.material.get()) { a.material.set(material); a.layer.renderer.set_sharedMaterial(material); }
    if a.on.replace(on) != on { a.object.set_layer(on); }
    let color = player_color(f.hat.matProperties().ColorId).alpha(front.color().a);
    a.layer.show(sprite, Look { flip: front.flipX(), color, mask: front.maskInteraction(), layer: front.sortingLayerID(), order: front.sortingOrder() });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picture_order() {
        let n = with_accents();
        assert_eq!((n[0].as_str(), n[11].as_str(), n[ACCENT_IDLE].as_str()), ("walk_01.png", "walk_12.png", "accent_idle.png"));
        assert_eq!((n[ACCENT_IDLE + 1].as_str(), n[ACCENT_IDLE + 12].as_str(), n[ACCENT_CLIMB].as_str(), n.len()), ("accent_walk_01.png", "accent_walk_12.png", "accent_climb.png", 26));
        for c in &COSTUMES { assert_eq!(c.id, format!("hat_{}", c.package.label.replace(' ', "_"))); }
    }
}
