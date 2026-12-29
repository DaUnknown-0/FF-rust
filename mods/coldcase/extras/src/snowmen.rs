//! A dead body snows over and becomes a snowman (C# WinterSnowmen). Looks only, nothing goes over the network: the body stays what it is,
//! only its pictures fade out and a snowman grows in its place, as its child. The scarf has the victim's colour, his hat sits on top.
use crate::{art, info, Frame};
use cc_base::art::Drawn;
use cc_base::prelude::*;
use season::sdf::{self, Paint};
use std::collections::BTreeMap;

const GROW: f32 = 1.4;
const SIZE: f32 = 0.82;
/// Top of the head above the origin of the picture.
const HEIGHT: f32 = 1.06;
/// The neck of the drawn snowman lies higher than that of the painted one.
const DRAWN_NECK_LIFT: f32 = 0.05;
const LINE: Color = Color::rgb(0.10, 0.13, 0.20);

struct Snowed { body: Gc<DeadBody>, seen: f32, root: Gc<Transform>, old: Vec<(Gc<SpriteRenderer>, f32)>, finished: bool, scale: Vector3 }
static BODIES: MainCell<RefCell<BTreeMap<i32, Snowed>>> = MainCell::new(RefCell::new(BTreeMap::new()));
static NEXT_SCAN: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
static BUILT: MainCell<Cell<u32>> = MainCell::new(Cell::new(0));

pub(crate) fn tick(f: &Frame) {
    if !(options::SNOWMEN.bool() && f.round && SEASON.host_has()) {
        if !BODIES.borrow().is_empty() { clear(); }
        return;
    }
    if f.now >= NEXT_SCAN.get() {
        NEXT_SCAN.set(f.now + 0.4);
        // C# searches the whole scene (FindObjectsOfType, about 1 ms here); bodies have a collider on the player layers, as the
        // report button and the cleaners find them, so a physics query over the whole map gives the same list for a few dozen us
        for b in Physics2D::OverlapCircleAll(v2(0.0, 0.0), 1000.0, Constants::PlayersOnlyMask()).iter().filter(|c| c.alive()).filter_map(|c| c.gameObject().get::<DeadBody>().live()) {
            BODIES.borrow_mut().entry(b.GetInstanceID()).or_insert_with(|| Snowed { body: Gc::new(b), seen: f.now, root: Gc::default(), old: Vec::new(), finished: false, scale: Vector3::ONE });
        }
    }
    if BODIES.borrow().is_empty() { return; }
    let delay = options::SNOWMAN_DELAY.num();
    let mut all = BODIES.take();
    all.retain(|_, s| {
        let Some(body) = s.body.live() else { return false };
        let t = f.now - s.seen - delay;
        if s.finished || t < 0.0 { return true; }
        if !s.root.alive() { build(s, body); }
        let Some(root) = s.root.live() else { s.finished = true; return true };
        let k = (t / GROW).clamp(0.0, 1.0);
        // rises out of the ground with a small overshoot
        let e = 1.0 - (1.0 - k).powi(3);
        let over = 1.0 + 0.12 * (k * std::f32::consts::PI).sin() * (1.0 - k);
        root.set_localScale(v3(s.scale.x * (0.75 + 0.25 * e), s.scale.y * e * over, 1.0));
        let fade = (k * 2.0).clamp(0.0, 1.0);
        for (r, a) in &s.old {
            let Some(r) = r.live() else { continue };
            r.set_color(r.color().alpha(a * (1.0 - fade)));
            if k >= 1.0 { r.set_enabled(false); }
        }
        if k >= 1.0 { s.finished = true; }
        true
    });
    BODIES.borrow_mut().append(&mut all);
}

fn build(s: &mut Snowed, body: DeadBody) {
    let mut first: Option<SpriteRenderer> = None;
    s.old.clear();
    for r in body.gameObject().all_in_children::<SpriteRenderer>(true).iter().filter(|r| r.alive()) {
        if first.is_none() && r.enabled() { first = Some(r); }
        s.old.push((Gc::new(r), r.color().a));
    }
    let go = GameObject::named("ColdCase_Snowman");
    go.set_layer(body.gameObject().layer());
    go.transform().SetParent_Transform_Boolean(body.transform(), false);
    // the picture of the body lies around its transform; the snowman stands with its foot a little below
    let ls = body.transform().lossyScale();
    let (sx, sy) = (ls.x.abs().max(0.01), ls.y.abs().max(0.01));
    s.scale = v3(SIZE / sx, SIZE / sy, 1.0);
    go.transform().set_localPosition(v3(0.0, -0.28 / sy, -0.001));
    go.transform().set_localScale(v3(s.scale.x, 0.0, 1.0));
    s.root = Gc::new(go.transform());

    layer(go.transform(), "snow", base_sprite(), 0, first);
    let scarf = layer(go.transform(), "scarf", scarf_sprite(), 1, first);
    let mut color = Color::rgb(0.8, 0.2, 0.2);
    let mut victim = None;
    if let Some(d) = GameData::Instance().live().and_then(|g| g.GetPlayerById(body.ParentId()).live()) {
        victim = d.Object().live();
        if let Some(c) = d.DefaultOutfit().some().and_then(|o| Palette::PlayerColors().slice().get(o.ColorId().max(0) as usize).copied()) { color = c.into(); }
    }
    scarf.set_color(color);
    if let Some(v) = victim { if let Err(e) = guard(|| hat(go.transform(), v, first)) { info(format!("snowman hat: {e}")); } }
    BUILT.set(BUILT.get() + 1);
}
fn layer(parent: Transform, name: &str, sprite: Sprite, step: i32, like: Option<SpriteRenderer>) -> SpriteRenderer {
    let r = art::child(parent, name, sprite, v3(0.0, 0.0, -0.0001 * step as f32));
    if let Some(l) = like.filter(|l| l.alive()) { r.set_sortingLayerID(l.sortingLayerID()); r.set_sortingOrder(l.sortingOrder() + 1 + step); }
    r
}
/// The pictures the hat shows on the (now ghost) victim, copied onto the head of the snowman.
fn hat(root: Transform, victim: PlayerControl, like: Option<SpriteRenderer>) {
    let Some(parent) = victim.cosmetics().live().and_then(|c| c.hat().live()) else { return };
    let Some(data) = parent.Hat().live() else { return };
    // a costume whose picture is the whole figure would bury the snowman
    if ports::bodyless(&data.name().to_string()) { return; }
    let (front, back) = (parent.FrontLayer().live(), parent.BackLayer().live());
    let f = front.map(|r| r.sprite()).filter(|s| s.alive());
    let b = back.map(|r| r.sprite()).filter(|s| s.alive());
    let Some(big) = f.or(b) else { return };
    // costume hats of other mods are whole figures too: anything taller than a head and a half stays off
    let size = big.bounds().extents;
    if size.y * 2.0 > 2.4 || size.x * 2.0 > 2.4 { return; }
    let color = victim.Data().live().and_then(|d| d.DefaultOutfit().some()).map(|o| o.ColorId());
    let at = v2(0.0, HEIGHT - 0.26);
    for (name, sprite, source, step) in [("hatBack", b, back, -1), ("hatFront", f, front, 4)] {
        let (Some(sprite), Some(source)) = (sprite, source) else { continue };
        let r = art::child(root, name, sprite, v3(at.x, at.y, -0.0001 * step as f32));
        r.transform().set_localScale(v3(0.6, 0.6, 1.0));
        // colour adaptive hats draw with the material of the player, which needs the victim's colours
        if let Some(m) = source.sharedMaterial().live() { r.set_sharedMaterial(m); }
        if let Some(c) = color { PlayerMaterial::SetColors(c, r); }
        if let Some(l) = like.filter(|l| l.alive()) { r.set_sortingLayerID(l.sortingLayerID()); r.set_sortingOrder(l.sortingOrder() + 3 + step); }
    }
}

fn clear() {
    for s in BODIES.take().into_values() {
        if let Some(root) = s.root.live() { UObject::Destroy(root.gameObject()); }
        for (r, a) in s.old {
            let Some(r) = r.live() else { continue };
            r.set_color(r.color().alpha(a));
            r.set_enabled(true);
        }
    }
}

// ---------------------------------------------------------------------------------------------- pictures

static BASE: Drawn = Drawn::new("snowman.png", 1.245, (0.5, 0.0476), paint_base);
/// Also the Snowman Disguise of the cookies stands one where a player hides.
pub(crate) fn base_sprite() -> Sprite { BASE.get() }
/// White, so that the renderer can tint it. It follows the neck of the snowman in use.
pub(crate) fn scarf_sprite() -> Sprite {
    let drawn = cc_base::art::drawn("snowman.png", 1.245, v2(0.5, 0.0476)).alive();
    art::made(if drawn { "cc_snowman_scarf_drawn" } else { "cc_snowman_scarf" }, || paint_scarf(if drawn { DRAWN_NECK_LIFT } else { 0.0 }))
}
fn canvas() -> Paint { Paint::new(1.2, 1.2, 256.0, 0.6, 0.06) }
fn paint_base() -> Sprite {
    const SNOW: Color = Color::rgb(0.96, 0.98, 1.0);
    const SHADE: Color = Color::rgb(0.76, 0.84, 0.93);
    const COAL: Color = Color::rgb(0.13, 0.14, 0.18);
    const LW: f32 = 0.032;
    let mut c = canvas();
    c.fill(|x, y| sdf::ellipse(x, y, 0.02, 0.03, 0.40, 0.075), Color::new(0.0, 0.0, 0.0, 0.28), 0.05);
    let wood = Color::rgb(0.45, 0.30, 0.18);
    c.shape(|x, y| sdf::capsule(x, y, (-0.24, 0.44), (-0.50, 0.62), 0.028).min(sdf::capsule(x, y, (-0.42, 0.565), (-0.46, 0.70), 0.022)), wood, LINE, 0.018);
    c.shape(|x, y| sdf::capsule(x, y, (0.24, 0.44), (0.50, 0.58), 0.028).min(sdf::capsule(x, y, (0.40, 0.535), (0.50, 0.44), 0.022)), wood, LINE, 0.018);
    // white balls with a shadow crescent at the lower right: body and head
    for (cy, r) in [(0.34f32, 0.335f32), (0.82, 0.24)] {
        c.shape(|x, y| sdf::circle(x, y, 0.0, cy, r), SNOW, LINE, LW);
        c.fill(|x, y| sdf::circle(x, y, 0.0, cy, r - LW).max(-sdf::circle(x, y, -r * 0.2, cy + r * 0.2, r * 1.02)), SHADE, 0.0);
    }
    for by in [0.40f32, 0.27, 0.14] { c.fill(|x, y| sdf::circle(x, y, 0.005, by, 0.032), COAL, 0.0); }
    c.fill(|x, y| sdf::circle(x, y, -0.085, 0.875, 0.03), COAL, 0.0);
    c.fill(|x, y| sdf::circle(x, y, 0.08, 0.875, 0.03), COAL, 0.0);
    c.fill(|x, y| sdf::circle(x, y, -0.094, 0.885, 0.009), Color::WHITE, 0.0);
    c.fill(|x, y| sdf::circle(x, y, 0.071, 0.885, 0.009), Color::WHITE, 0.0);
    // the mouth: five pieces of coal on a curve
    for i in 0..5 {
        let off = (i as f32 - 2.0).abs() / 2.0;
        let (mx, my) = (-0.09 + 0.045 * i as f32, 0.735 - 0.022 * (1.0 - off) - 0.008);
        c.fill(move |x, y| sdf::circle(x, y, mx, my + 0.03 * off, 0.014), COAL, 0.0);
    }
    c.shape(|x, y| sdf::tri(x, y, (-0.005, 0.85), (-0.005, 0.77), (0.22, 0.79)), Color::rgb(0.96, 0.55, 0.14), LINE, 0.018);
    c.sprite()
}
fn paint_scarf(up: f32) -> Sprite {
    let mut c = canvas();
    // the end that hangs down
    c.shape(|x, y| sdf::slab(x, y - up, 0.15, 0.50, (0.055, 0.12), 0.02), Color::WHITE, LINE, 0.022);
    c.fill(|x, y| sdf::slab(x, y - up, 0.15, 0.40, (0.035, 0.012), 0.004), Color::rgb(0.62, 0.62, 0.66), 0.0);
    // the band around the neck
    c.shape(|x, y| sdf::slab(x, y - up, 0.0, 0.61, (0.235, 0.058), 0.05), Color::WHITE, LINE, 0.022);
    c.fill(|x, y| sdf::slab(x, y - up, 0.0, 0.61, (0.213, 0.036), 0.03).max(y - up - 0.595), Color::rgb(0.80, 0.80, 0.84), 0.0);
    c.sprite()
}

il2::on_test! {
    // cxsnowmen: bodies seen, snowmen built
    "cxsnowmen" =>|_| format!("bodies {} built {} shown [{}]", BODIES.borrow().len(), BUILT.get(),
        BODIES.borrow().values().filter_map(|s| s.root.live().map(|r| format!("{:.1},{:.1}", r.position().x, r.position().y))).collect::<Vec<_>>().join(" "));
}
