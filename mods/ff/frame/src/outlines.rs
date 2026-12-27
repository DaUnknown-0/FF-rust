//! What a player's body looks like in every physics step: its size, and the outline of shields.
use super::roles::{is, morphed, Look};
use super::*;
use il2::obj::Obj;

il2::icall! { fn get_float(m: Obj, id: i32) -> f32 = "UnityEngine.Material::GetFloatImpl" }
il2::icall! { fn set_float(m: Obj, id: i32, v: f32) = "UnityEngine.Material::SetFloatImpl" }
il2::icall! { fn get_color(m: Obj, id: i32, out: *mut Color) = "UnityEngine.Material::GetColorImpl_Injected" }
il2::icall! { fn set_color(m: Obj, id: i32, v: *const Color) = "UnityEngine.Material::SetColorImpl_Injected" }
il2::icall! { fn get_scale(t: Obj, out: *mut Vector3) = "UnityEngine.Transform::get_localScale_Injected" }
il2::icall! { fn get_radius(c: Obj) -> f32 = "UnityEngine.CircleCollider2D::get_radius" }
il2::icall! { fn get_offset(c: Obj, out: *mut Vector2) = "UnityEngine.Collider2D::get_offset_Injected" }

#[derive(Clone, Copy)]
struct Ids { outline: i32, color: i32, add: i32 }
static SHADER: MainCell<Cell<Option<Ids>>> = MainCell::new(Cell::new(None));
fn shader() -> Ids {
    SHADER.get().unwrap_or_else(|| {
        let s = Ids { outline: Shader::PropertyToID("_Outline"), color: Shader::PropertyToID("_OutlineColor"), add: Shader::PropertyToID("_AddColor") };
        SHADER.set(Some(s));
        s
    })
}
fn outline(m: Material, with: Option<Color>) {
    let (s, m) = (shader(), m.obj());
    let on = if with.is_some() { 1.0 } else { 0.0 };
    if get_float(m, s.outline) != on { set_float(m, s.outline, on); }
    if let Some(c) = with { let mut have = Color::CLEAR; get_color(m, s.color, &mut have); if have != c { set_color(m, s.color, &c); } }
}

/// The body of a player and its material. `Renderer.material` makes a copy the first time and searches it afterwards.
struct Body { player: Gc<PlayerControl>, sprite: Gc<SpriteRenderer>, material: Gc<Material>, age: u32 }
static BODIES: MainCell<RefCell<Vec<Body>>> = MainCell::new(RefCell::new(Vec::new()));
fn body(p: PlayerControl) -> Option<Material> {
    let cosmetics = p.cosmetics();
    if cosmetics.is_null() || cosmetics.currentBodySprite().is_null() { return None; }
    let sprite = cosmetics.currentBodySprite().BodySprite().live()?;
    let known = {
        let mut all = BODIES.borrow_mut();
        match all.iter_mut().find(|b| *b.player == p) {
            Some(b) => { b.age += 1; if *b.sprite == sprite && b.age % 8 != 0 { b.material.live() } else { None } }
            None => None,
        }
    };
    if known.is_some() { return known; }
    let material = sprite.material().live()?;
    let mut all = BODIES.borrow_mut();
    match all.iter_mut().find(|b| *b.player == p) {
        Some(b) => { b.sprite.set(sprite); b.material.set(material); }
        None => { all.retain(|b| b.player.alive()); let age = all.len() as u32; all.push(Body { player: Gc::new(p), sprite: Gc::new(sprite), material: Gc::new(material), age }); }
    }
    Some(material)
}

/// setBasePlayerOutlines: the outline of the Medic's shield, of the first dead of the last round, and of the armour for the dead.
/// Everybody else has none; the targets get theirs right after this.
pub fn base(l: &Look) {
    let w = &l.who;
    let hidden = roles::camouflage() || now::mushroom_mixup();
    let morph_target = if morphed() { tor::Morphling::morphTarget() } else { PlayerControl::NULL };
    let shielded = if hidden || !w.shielded.alive() { PlayerControl::NULL } else { w.shielded };
    let first = if hidden || !w.first_kill.alive() || !tor::TORMapOptions::shieldFirstKill() { PlayerControl::NULL } else { w.first_kill };
    for p in PlayerControl::AllPlayerControls().iter() {
        if !p.alive() { continue; }
        let Some(m) = body(p) else { continue };
        // Whom you see: a morphed Morphling is the other one.
        let seen = if p == w.morphling && morph_target.alive() { morph_target } else { p };
        let with = if is(seen, first) { Some(Color::BLUE) }
            else if is(seen, shielded) && tor::Medic::shieldVisible(p) { Some(tor::Medic::shieldedColor()) }
            else if l.dead && is(p, w.armored) && !tor::Armored::isBrokenArmor() { Some(Color::YELLOW) }
            else { None };
        outline(m, with);
    }
}

/// engineerUpdate: Impostors and team Jackal see the vents glow while the Engineer is inside of one.
pub fn vents(l: &Look) {
    let jackal = l.who.engineer_for_jackal != 0 && (l.me == l.who.jackal || l.me == l.who.sidekick);
    if !(jackal || l.who.engineer_for_impostors != 0 && l.impostor) { return; }
    let Some(ship) = ShipStatus::Instance().live() else { return };
    let inside = l.who.engineer.alive() && l.who.engineer.inVent();
    let s = shader();
    let glow = inside.then(|| thunk!("sget|TheOtherRoles.TheOtherRoles+Engineer|color" => Color));
    let mut known = VENTS.borrow_mut();
    let vents = ship.AllVents();
    known.age = known.age.wrapping_add(1);
    if known.list != vents.0 as usize || known.count != vents.len() || known.age % 32 == 0 {
        let material = |v: Vent| { let r: SpriteRenderer = il2::obj::read(v.0, VENT_RENDERER.offset(), "Vent.myRend"); r.live()?.material().live().map(Gc::new) };
        (known.list, known.count, known.materials) = (vents.0 as usize, vents.len(), vents.iter().filter(|v| v.alive()).filter_map(material).collect());
    }
    for m in &known.materials {
        let m = m.get();
        if !m.alive() { continue; }
        if inside { outline(m, glow); continue; }
        let mut add = Color::CLEAR;
        get_color(m.obj(), s.add, &mut add);
        if add != Color::RED { outline(m, None); }
    }
}
/// The materials of all vents. Asking a renderer for its material costs ten times what the look at it does.
struct Vents { list: usize, count: usize, age: u32, materials: Vec<Gc<Material>> }
static VENTS: MainCell<RefCell<Vents>> = MainCell::new(RefCell::new(Vents { list: 0, count: 0, age: 0, materials: Vec::new() }));
static VENT_RENDERER: il2::meta::Field = il2::meta::Field::new(&C_Vent, "myRend\0");

const SIZE: f32 = 0.7;
/// playerSizeUpdate: 0.7 for everybody, the Mini grows from half of it. Its collider stays as large as everybody's.
pub fn size(p: PlayerControl) {
    let scale = small(p).map_or(SIZE, |growing| growing * 0.35 + 0.35);
    let (t, collider) = (p.transform(), p.Collider());
    let mut have = Vector3::ZERO;
    get_scale(t.obj(), &mut have);
    let want = v3(scale, scale, 1.0);
    if have != want { t.set_localScale(want); }
    let radius = tor::Mini::defaultColliderRadius * SIZE / scale;
    let circle = collider.obj().cast::<CircleCollider2D>();
    if get_radius(circle.obj()) != radius { circle.set_radius(radius); }
    let mut at = Vector2::ZERO;
    get_offset(collider.obj(), &mut at);
    let down = v2(0.0, -tor::Mini::defaultColliderOffset);
    if at != down { collider.set_offset(down); }
}
/// The growing progress of somebody who is small right now.
fn small(p: PlayerControl) -> Option<f32> {
    let mini = tor::Mini::mini();
    if mini.alive() && !roles::camouflage() && !now::mushroom_mixup() {
        let (morphling, morphed) = (tor::Morphling::morphling(), morphed());
        if !(mini == morphling && morphed) && (p == mini || (morphed && is(p, morphling) && tor::Morphling::morphTarget() == mini)) { return Some(tor::Mini::growingProgress()); }
    }
    ports::mini_size(p)
}
