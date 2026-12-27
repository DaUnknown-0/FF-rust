//! "Feeling Cute Overalls" as a real skin: its own entry in the wardrobe and its own id on the wire, known to everybody with the
//! mod, so that they see it on the wearer (who may wear it: `costume_locks`).
//!
//! The game's skins are animation clips, and those cannot be made at run time. So the game is always given the empty skin instead
//! of ours, the skin layers it was meant for are remembered as wearers, and each of them gets a layer of ours next to the front
//! layer of the hat: the pictures are drawn on the canvas of the hats. It shows standing, 12 steps and the ladder, and is hidden
//! in all other animations (spawn, vent, kill, ghost).
use crate::costume_locks::NO_SKIN;
use crate::costume_package::{picture, walk_names, Archive, Pictures};
use crate::figures::{step, Figure, Layer, Look, WALK};
use ff_base::prelude::*;
use std::{cell::OnceCell, rc::Rc};

pub const ID: &str = "skin_Feeling_Cute_Overalls";
const NAME: &str = "Feeling Cute Overalls";
pub static PACKAGE: Archive = Archive::new(NAME, "feeling-cute-v3-overalls.zip", 989679, "babf3dfc78222380bf678b2c07c101938e7efc5d62006e7542cbd962fd73ddf8", &[], |_| {
    S.loaded.set(true);
    info!("[{NAME}] Skin geladen.");
});
static PICTURES: Pictures = Pictures::new(|| walk_names("").chain(["idle.png".into(), "climb.png".into()]).collect());
const IDLE: usize = WALK;
const CLIMB: usize = WALK + 1;

struct State { loaded: Cell<bool>, failed: Cell<bool>, ours: Held<SkinData>, empty: Held<SkinData>, icon: Held<Sprite>, wearers: RefCell<Vec<Gc<SkinLayer>>> }
static S: MainCell<State> = MainCell::new(State { loaded: Cell::new(false), failed: Cell::new(false), ours: Held::new(SkinData::NULL), empty: Held::new(SkinData::NULL), icon: Held::new(Sprite::NULL), wearers: RefCell::new(Vec::new()) });
/// The pictures are here. Before that the skin is not in the wardrobe.
pub fn loaded() -> bool { S.loaded.get() }

// ---------------------------------------------------------------------------------------------- the entry in the catalogue

fn register(m: HatManager) {
    if S.failed.get() || !m.alive() || S.ours.get().alive() || m.allSkins().is_null() { return; }
    if let Err(e) = guard(|| add(m)) { S.failed.set(true); warning!("[{NAME}] Registrierung abgebrochen: {e}"); }
}
fn add(m: HatManager) {
    let mut all = m.allSkins().slice().to_vec();
    let find = |id: &str| all.iter().copied().find(|s| s.alive() && s.ProductId().is(id));
    let Some(none) = find(NO_SKIN) else { return };
    S.empty.set(none);
    if let Some(s) = find(ID) { S.ours.set(s); return; }
    let s = SkinData::from_ptr(ScriptableObject::CreateInstance(il2::obj::type_of::<SkinData>()).ptr());
    s.set_name(NAME);
    s.set_ProductId(ID);
    s.set_StoreName(NAME);
    // whatever loads it after all gets the empty skin
    s.set_ViewDataRef(none.ViewDataRef());
    s.set_PreviewData(none.PreviewData());
    s.set_ChipOffset(none.ChipOffset());
    s.set_displayOrder(99);
    s.set_Free(true);
    s.set_NotInStore(true);
    s.set_PreviewCrewmateColor(false);
    keep(s);
    all.push(s);
    m.set_allSkins(Arr::refs(&all));
    S.ours.set(s);
    info!("[{NAME}] Skin im Katalog registriert ({ID}).");
}
fn is_ours(data: impl Ref) -> bool { !data.is_null() && data.same(S.ours.get()) }
patch! { LOOKUP = HatManager::M_GetSkinById, (this: HatManager, id: Str) -> (found: SkinData); prefix @FIRST { register(this); Run } }
patch! { UNLOCKED = HatManager::M_GetUnlockedSkins, (this: HatManager) -> (list: Arr<SkinData>); prefix @FIRST { register(this); Run } }
patch! { PREVIEW = CosmeticData::M_SetPreview, (this: CosmeticData, to: SpriteRenderer, color: i32); prefix {
    if !is_ours(this) { return Run; }
    if to.alive() { to.set_sprite(icon()); }
    Skip
} }
patch! { TITLE = CosmeticData::M_GetItemName, (this: CosmeticData) -> (name: Str); postfix { if is_ours(this) { name = Str::new(NAME); } } }
fn icon() -> Sprite {
    if !loaded() { return Sprite::NULL; }
    if !S.icon.get().alive() {
        match PACKAGE.files(&["icon.png".into()]) { Ok(f) => S.icon.set(picture(&f[0], v2(0.5, 0.5), |w| w / 0.9)), Err(e) => warning!("[{NAME}] {e}") }
    }
    S.icon.get()
}

// ---------------------------------------------------------------------------------------------- who wears it

fn wears(l: SkinLayer) -> bool { S.wearers.borrow().iter().any(|w| w.get().same(l)) }
fn set_wearer(l: SkinLayer, on: bool) {
    if l.is_null() || wears(l) == on { return; }
    let mut w = S.wearers.borrow_mut();
    if on { w.push(Gc::new(l)); } else { w.retain(|w| !w.get().same(l)); }
}
patch! { PUT_ON = SkinLayer::M_SetSkin_SkinData_Int32_Boolean_CosmeticsLayer_Action, (this: SkinLayer, data: SkinData, color: i32, left: bool, cosmetics: CosmeticsLayer, done: Delegate); prefix {
    let ours = is_ours(data);
    set_wearer(this, ours);
    if ours { data = S.empty.get(); }
    Run
} }
// other mods set the pictures of a skin directly
patch! { DIRECT = CosmeticsLayer::M_SetSkin, (this: CosmeticsLayer, view: SkinViewData, color: i32); prefix { if !S.wearers.borrow().is_empty() { set_wearer(this.skin(), false); } Run } }
// setLook (camouflage, morphing and their end) asks the cache of the game for the pictures of the skin and ends with an error for
// an id that is not in there.
patch_tor! { LOOK = tor::Helpers::M_setLook, (target: PlayerControl, name: Str, color: i32, hat: Str, visor: Str, skin: Str, pet: Str, night_vision: bool); prefix {
    let ours = skin.is(ID);
    if ours { skin = Str::new(NO_SKIN); }
    if let Some(c) = target.live().and_then(|t| t.cosmetics().live()) { set_wearer(c.skin(), ours); }
    Run
} }
patch! { CACHE = CosmeticsCache::M_CoAddSkin, (this: CosmeticsCache, id: Str) -> (wait: Obj); prefix { if id.is(ID) { id = Str::new(NO_SKIN); } Run } }

// ---------------------------------------------------------------------------------------------- drawing

pub struct Overlay { anchor: Gc<Transform>, place: Gc<Transform>, layer: Layer, sync: Gc<SpriteAnimNodeSync>, depth: Cell<u32> }

/// For every figure and frame, from the LateUpdate of its hat.
pub fn frame(f: &Figure) {
    let has = f.skin.borrow().is_some();
    if S.failed.get() || !has && S.wearers.borrow().is_empty() { return; }
    if has && !f.skin.borrow().as_ref().is_some_and(|o| o.layer.renderer.alive()) { f.skin.replace(None); }
    if let Err(e) = guard(|| if !draw(f) { hide(f) }) {
        S.failed.set(true);
        for f in crate::figures::all() { hide(&f); }
        warning!("[{NAME}] Anzeige nach einem Fehler angehalten: {e}");
    }
}
fn hide(f: &Figure) { if let Some(o) = &*f.skin.borrow() { o.layer.hide(); } }
pub fn tidy(all: &[Rc<Figure>]) {
    S.wearers.borrow_mut().retain(|w| w.alive());
    PICTURES.in_use(!S.wearers.borrow().is_empty() || all.iter().any(|f| f.skin.borrow().as_ref().is_some_and(|o| o.layer.renderer.alive() && o.layer.renderer.enabled())));
}
/// false: nothing to see
fn draw(f: &Figure) -> bool {
    let Some(cosmetics) = f.cosmetics() else { return false };
    let skin = cosmetics.skin();
    if !loaded() || !skin.alive() || !wears(skin) { return false; }
    let Some(body) = cosmetics.currentBodySprite().some().and_then(|b| b.BodySprite().live()).filter(|b| b.enabled()) else { return false };
    if cosmetics.CurrentBodyType() != PlayerBodyTypes::Normal { return false; }
    let Some(sprite) = pose(f.player()).and_then(|i| PICTURES.get(&PACKAGE, i)) else { return false };
    let front = f.hat.FrontLayer().live();
    let had = f.skin.borrow().clone();
    let o = had.unwrap_or_else(|| { let o = Rc::new(make(*f.hat, front)); f.skin.replace(Some(o.clone())); o });
    place(&o, front);
    // seen and masked like the body (invisible players, wardrobe, exile), in the order of the real skin
    let order = skin.layer().live().unwrap_or(body);
    o.layer.show(sprite, Look { flip: front.map_or_else(|| cosmetics.FlipX(), |f| f.flipX()), color: Color::WHITE.alpha(body.color().a), mask: body.maskInteraction(), layer: order.sortingLayerID(), order: order.sortingOrder() });
    // as deep as the real skin: in front of the body, behind visor and hat, which are only 1e-7 apart
    if o.depth.replace(o.depth.get().checked_sub(1).unwrap_or(14)) == 0 {
        if let Some(l) = skin.layer().live() {
            let d = engine::position(l.transform().obj()).z - engine::position(o.place.obj()).z;
            if d != 0.0 { let at = engine::local_position(o.anchor.obj()); o.anchor.set_localPosition(at.with_z(at.z + d)); }
        }
    }
    true
}
/// The canvas hangs on the head (node 0) like that of the hats. The layer lies where the front layer of the hat lies; when the
/// hat hangs on another node, the way from there to the head is added.
fn place(o: &Overlay, front: Option<SpriteRenderer>) {
    let mut at = front.map_or(Vector2::ZERO, |f| engine::local_position(f.transform().obj()).xy());
    if let Some(sync) = o.sync.live() {
        let (node, nodes) = (sync.NodeId(), sync.Parent());
        if node != 0 && nodes.alive() { at = at + (nodes.GetLocalPosition(0, false) - nodes.GetLocalPosition(node, false)).xy(); }
    }
    if engine::local_position(o.place.obj()) != at.xy0() { o.place.set_localPosition(at.xy0()); }
}
/// Number of the picture, None while the body shows something else.
fn pose(player: Option<PlayerControl>) -> Option<usize> {
    let Some(p) = player else { return Some(IDLE) }; // wardrobe, exile, end screen
    if now::data(p)?.IsDead() || p.inVent() || p.inMovingPlat() { return None; }
    let Some(a) = p.MyPhysics().live().and_then(|p| p.Animations().live()) else { return Some(IDLE) };
    let (group, clip) = (a.group(), a.Animator().live().map_or(AnimationClip::NULL, |a| a.GetCurrentAnimation()));
    if group.is_null() || !clip.alive() { return Some(IDLE); }
    let [run, idle, up, down] = clips(group);
    if clip.same(up) || clip.same(down) || p.onLadder() { return Some(CLIMB); }
    if clip.same(run) { return Some(step(player).unwrap_or(IDLE)); }
    clip.same(idle).then_some(IDLE)
}
/// Out of the class PlayerAnimationGroup, which the bindings do not have.
fn clips(group: Obj) -> [Obj; 4] {
    static AT: MainCell<OnceCell<[usize; 4]>> = MainCell::new(OnceCell::new());
    AT.get_or_init(|| ["RunAnim\0", "IdleAnim\0", "ClimbUpAnim\0", "ClimbDownAnim\0"].map(|n| il2::meta::field_offset(group.class(), n))).map(|at| il2::obj::read(group.0, at, "PlayerAnimationGroup"))
}
fn make(hat: HatParent, front: Option<SpriteRenderer>) -> Overlay {
    let parent = front.and_then(|f| f.transform().parent().live()).unwrap_or_else(|| hat.transform());
    let on = hat.gameObject().layer();
    let child = |name: &str, parent: Transform| { let g = GameObject::named(name); g.set_layer(on); g.transform().SetParent_Transform_Boolean(parent, false); g };
    let anchor = child("FeelingCuteSkin", parent).transform();
    let go = child("Layer", anchor);
    if let Some(f) = front { go.transform().set_localScale(f.transform().localScale()); }
    let layer = Layer::new(go);
    if let Some(m) = HatManager::InstanceRaw().live().and_then(|m| m.DefaultShader().live()) { layer.renderer.set_sharedMaterial(m); }
    let sync = hat.SpriteSyncNode().live().unwrap_or_else(|| hat.get());
    Overlay { anchor: Gc::new(anchor), place: Gc::new(go.transform()), layer, sync: Gc::new(sync), depth: Cell::new(0) }
}
