//! Pictures, movement, effects and sounds of the circle (C# WinterSummonArt.cs). Pictures come from `wmanor.summon_*.png`; without the file
//! a plain one is painted. Walking is bobbing and tilting, the action has a second picture.
use super::beings::{self, CAT, KRAMPUS, PERCHTA, WENDIGO};
use super::{candle_at, player, BOOK_SPOT, CENTER, CIRCLE_H, CIRCLE_W, RING_RX, RING_RY};
use atlas_base::{maps, place};
use cc_base::prelude::*;
use common::assets::Cue;
use season::sdf::{self, Paint};
use std::f32::consts::{PI, TAU};
use std::rc::Rc;

const INK: Color = Color::rgb(0.09, 0.11, 0.16);
pub fn depth(y: f32) -> f32 { place::depth(y) - 0.0002 }

// ---------------------------------------------------------------------------------------------- pictures

/// A picture of the package, brought to a height in world metres (at most `max_w` wide). NULL without the file.
fn art(file: &str, height: f32, pivot: Vector2, max_w: f32) -> Sprite {
    let name = format!("wmanor.{file}");
    SEASON.made(&format!("{name}|{height}|{max_w}|{}|{}", pivot.x, pivot.y), || {
        let t = SEASON.texture(&name).live()?;
        let ppu = (t.height() as f32 / height).max(t.width() as f32 / max_w);
        Some(season::art::cut(t, season::art::whole(t), pivot, ppu))
    })
}
fn painted(key: &str, make: impl FnOnce() -> Paint) -> Sprite { SEASON.made(&format!("summon:{key}"), || Some(make().sprite())) }
fn or(s: Sprite, other: impl FnOnce() -> Sprite) -> Sprite { if s.alive() { s } else { other() } }

pub fn circle_sprite() -> Sprite {
    or(art("summon_circle.png", 2.5, v2(0.5, 0.5), 3.9), || painted("circle", || {
        let mut c = Paint::new(4.0, 2.8, 80.0, 2.0, 1.4);
        c.fill(|x, y| sdf::ellipse(x, y, 0.0, 0.0, RING_RX + 0.12, RING_RY + 0.12).abs() - 0.07, Color::new(0.62, 0.85, 1.0, 0.85), 0.03);
        c.fill(|x, y| sdf::ellipse(x, y, 0.0, 0.0, RING_RX - 0.28, RING_RY - 0.22).abs() - 0.025, Color::new(0.78, 0.92, 1.0, 0.7), 0.02);
        for i in 0..10 {
            let a = i as f32 * PI / 5.0 + PI / 10.0;
            let (cx, cy) = (a.cos() * (RING_RX - 0.08), a.sin() * (RING_RY - 0.06));
            c.fill(|x, y| sdf::slab(x, y, cx, cy, (0.05, 0.05), 0.01), Color::new(0.85, 0.95, 1.0, 0.9), 0.02);
        }
        c
    }))
}
fn frost_sprite() -> Sprite {
    or(art("summon_frost.png", 1.5, v2(0.5, 0.5), 3.4), || painted("frost", || {
        let mut c = Paint::new(4.2, 2.8, 60.0, 2.1, 1.4);
        let mut rnd = season::dice::Seeded::new(3);
        for _ in 0..26 {
            let (cx, cy, r) = ((rnd.unit() as f32 * 2.0 - 1.0) * 1.6, (rnd.unit() as f32 * 2.0 - 1.0) * 1.0, 0.25 + rnd.unit() as f32 * 0.35);
            c.fill(|x, y| sdf::circle(x, y, cx, cy, r), Color::new(0.9, 0.96, 1.0, 0.35), 0.15);
        }
        c
    }))
}
pub fn candle_sprite(lit: bool) -> Sprite {
    let h = if lit { 0.72 } else { 0.5 };
    or(art(if lit { "summon_candle_on.png" } else { "summon_candle_off.png" }, h, v2(0.5, 0.04), 99.0), || painted(if lit { "candle_on" } else { "candle_off" }, || {
        let mut c = Paint::new(0.4, h, 120.0, 0.2, 0.02);
        c.shape(|x, y| sdf::slab(x, y, 0.0, 0.05, (0.14, 0.04), 0.02), Color::rgb(0.2, 0.2, 0.24), INK, 0.015);
        c.shape(|x, y| sdf::slab(x, y, 0.0, 0.25, (0.08, 0.17), 0.02), Color::rgb(0.96, 0.94, 0.88), INK, 0.015);
        if lit { c.shape(|x, y| sdf::ellipse(x, y, 0.0, 0.53, 0.05, 0.1), Color::rgb(1.0, 0.78, 0.3), Color::rgb(0.75, 0.35, 0.05), 0.012); }
        c
    }))
}
fn book_sprite() -> Sprite {
    or(art("summon_book.png", 1.15, v2(0.5, 0.04), 99.0), || painted("book", || {
        let mut c = Paint::new(0.9, 1.15, 100.0, 0.45, 0.02);
        let (wood, page) = (Color::rgb(0.38, 0.24, 0.14), Color::rgb(0.95, 0.92, 0.84));
        c.shape(|x, y| sdf::slab(x, y, 0.0, 0.45, (0.06, 0.42), 0.02), wood, INK, 0.02);
        c.shape(|x, y| sdf::slab(x, y, 0.0, 0.05, (0.22, 0.04), 0.02), wood, INK, 0.02);
        c.shape(|x, y| sdf::slab(x, y, 0.0, 0.9, (0.4, 0.13), 0.03), Color::rgb(0.55, 0.75, 0.92), INK, 0.02);
        c.shape(|x, y| sdf::slab(x, y, -0.18, 0.93, (0.17, 0.08), 0.02), page, INK, 0.012);
        c.shape(|x, y| sdf::slab(x, y, 0.18, 0.93, (0.17, 0.08), 0.02), page, INK, 0.012);
        c
    }))
}
fn ice_sprite() -> Sprite {
    or(art("summon_ice.png", 1.3, v2(0.5, 0.05), 1.2), || painted("ice", || {
        let mut c = Paint::new(1.1, 1.3, 90.0, 0.55, 0.04);
        c.shape(|x, y| sdf::slab(x, y, 0.0, 0.62, (0.46, 0.56), 0.12), Color::new(0.7, 0.88, 1.0, 0.55), Color::new(0.3, 0.5, 0.75, 0.95), 0.025);
        c.fill(|x, y| sdf::capsule(x, y, (-0.25, 0.95), (-0.05, 1.05), 0.03), Color::new(1.0, 1.0, 1.0, 0.8), 0.01);
        c
    }))
}
const KEYS: [&str; 4] = ["krampus", "perchta", "wendigo", "julkatze"];
/// Height and greatest width in world metres of a being, standing and acting.
fn size(b: u8, act: bool) -> (f32, f32) {
    match b {
        KRAMPUS => if act { (2.05, 2.4) } else { (2.2, 2.0) },
        PERCHTA => if act { (2.05, 2.0) } else { (2.15, 1.9) },
        WENDIGO => if act { (1.9, 2.7) } else { (2.6, 2.0) },
        _ => if act { (1.55, 2.6) } else { (1.9, 2.4) },
    }
}
fn being_sprite(b: u8, act: bool) -> Sprite {
    let file = match (b, act) {
        (PERCHTA, a) => format!("summon_perchta_{}.png", if a { "ugly" } else { "fair" }),
        (_, a) => format!("summon_{}{}.png", KEYS[b as usize], if a { "_act" } else { "" }),
    };
    let (h, w) = size(b, act);
    let s = art(&file, h, v2(0.5, 0.03), w);
    if s.alive() { return s; }
    if act { return being_sprite(b, false); }
    painted(&format!("being_{b}"), || {
        // a dark figure with glowing eyes in the colour of the being
        let mut c = Paint::new(1.6, h, 70.0, 0.8, 0.02);
        let body = [Color::rgb(0.36, 0.22, 0.14), Color::rgb(0.86, 0.9, 0.96), Color::rgb(0.75, 0.76, 0.78), Color::rgb(0.08, 0.08, 0.1)][b as usize];
        c.shape(|x, y| sdf::ellipse(x, y, 0.0, h * 0.42, 0.5, h * 0.4), body, INK, 0.03);
        c.shape(|x, y| sdf::circle(x, y, 0.0, h * 0.84, 0.3), body, INK, 0.03);
        let eye = match b { WENDIGO => Color::rgb(0.5, 0.85, 1.0), CAT => Color::rgb(0.75, 1.0, 0.35), _ => Color::rgb(1.0, 0.85, 0.2) };
        c.fill(|x, y| sdf::circle(x, y, -0.11, h * 0.86, 0.05), eye, 0.01);
        c.fill(|x, y| sdf::circle(x, y, 0.11, h * 0.86, 0.05), eye, 0.01);
        c
    })
}
pub fn portrait(b: u8) -> Sprite { or(art(&format!("summon_portrait_{}.png", KEYS[b as usize]), 1.0, v2(0.5, 0.5), 99.0), || being_sprite(b, false)) }
pub fn dot() -> Sprite {
    painted("dot", || { let mut c = Paint::new(0.32, 0.32, 100.0, 0.16, 0.16); c.fill(|x, y| sdf::circle(x, y, 0.0, 0.0, 0.02), Color::WHITE, 0.14); c })
}
fn shadow() -> Sprite {
    painted("shadow", || { let mut c = Paint::new(1.6, 0.6, 80.0, 0.8, 0.3); c.fill(|x, y| sdf::ellipse(x, y, 0.0, 0.0, 0.55, 0.16), Color::WHITE, 0.12); c })
}
fn glow() -> Sprite {
    painted("glow", || { let mut c = Paint::new(1.2, 1.2, 64.0, 0.6, 0.6); c.fill(|x, y| sdf::circle(x, y, 0.0, 0.0, 0.05), Color::WHITE, 0.5); c })
}
fn eyes() -> Sprite {
    painted("eyes", || {
        let mut c = Paint::new(0.8, 0.4, 100.0, 0.4, 0.2);
        for ex in [-0.16, 0.16] {
            c.fill(|x, y| sdf::ellipse(x, y, ex, 0.0, 0.07, 0.05), Color::new(0.7, 1.0, 0.35, 0.55), 0.09);
            c.fill(|x, y| sdf::ellipse(x, y, ex, 0.0, 0.055, 0.04), Color::new(0.85, 1.0, 0.45, 1.0), 0.012);
            c.fill(|x, y| sdf::ellipse(x, y, ex, 0.0, 0.012, 0.035), Color::new(0.05, 0.08, 0.02, 1.0), 0.008);
        }
        c
    })
}
fn streak() -> Sprite {
    painted("streak", || { let mut c = Paint::new(0.5, 0.12, 100.0, 0.25, 0.06); c.fill(|x, y| sdf::capsule(x, y, (-0.2, 0.0), (0.2, 0.0), 0.012), Color::WHITE, 0.03); c })
}
fn shard() -> Sprite {
    painted("shard", || {
        let mut c = Paint::new(0.24, 0.24, 100.0, 0.12, 0.12);
        c.shape(|x, y| sdf::tri(x, y, (-0.08, -0.07), (0.09, -0.03), (-0.01, 0.09)), Color::rgb(0.78, 0.92, 1.0), Color::rgb(0.3, 0.5, 0.75), 0.012);
        c
    })
}
fn slash() -> Sprite {
    painted("slash", || {
        let mut c = Paint::new(1.2, 1.2, 90.0, 0.6, 0.6);
        for i in -1..=1 {
            let o = i as f32 * 0.18;
            c.fill(|x, y| sdf::capsule(x, y, (-0.42 + o, 0.42 + o), (0.42 + o, -0.42 + o), 0.035), Color::rgb(0.92, 0.97, 1.0), 0.02);
        }
        c
    })
}
fn haze() -> Sprite {
    // thin in the middle, dense at the rim
    painted("haze", || { let mut c = Paint::new(3.2, 1.8, 40.0, 1.6, 0.9); c.fill(|x, y| 0.55 - ((x / 1.6).powi(2) + (y / 0.9).powi(2)).sqrt() * 0.62, Color::new(0.93, 0.96, 1.0, 1.0), 0.6); c })
}
fn sack_sprite() -> Sprite {
    // the sack of the Krampus event of the cookies
    let from_file = SEASON.made("summon:sack_file", || {
        let t = SEASON.texture("cookies.krampus_sack.png").live()?;
        Some(season::art::cut(t, season::art::whole(t), v2(0.5, 0.09), t.width() as f32 / 1.25))
    });
    or(from_file, || painted("sack", || { let mut c = Paint::new(1.25, 1.3, 80.0, 0.62, 0.1); c.shape(|x, y| sdf::ellipse(x, y, 0.0, 0.5, 0.5, 0.55), Color::rgb(0.55, 0.4, 0.24), INK, 0.03); c }))
}

// ---------------------------------------------------------------------------------------------- objects

struct Scene {
    root: Gc<GameObject>, layer: i32,
    circle: Gc<SpriteRenderer>, frost: Gc<SpriteRenderer>, book_glow: Gc<SpriteRenderer>, circle_glow: Gc<SpriteRenderer>,
    candles: [(Gc<SpriteRenderer>, Gc<SpriteRenderer>); 5],
}
struct Body { go: Gc<GameObject>, body: Gc<SpriteRenderer>, shadow: Gc<SpriteRenderer>, eyes: Option<Gc<SpriteRenderer>> }
struct Fx { r: Gc<SpriteRenderer>, born: f32, life: f32, at: Vector3, v: Vector2, color: Color, falls: bool }
struct Streak { r: Gc<SpriteRenderer>, x: f32, y: f32, speed: f32, phase: f32 }
struct Storm { haze: Gc<SpriteRenderer>, streaks: Vec<Streak>, on: bool, alpha: f32 }
struct State {
    scene: RefCell<Option<Rc<Scene>>>, body: RefCell<Option<Rc<Body>>>,
    lit_at: [Cell<f32>; 5], awake_at: Cell<f32>, spent_at: Cell<f32>,
    /// What is on screen: only changes go to the engine.
    candle_shown: [Cell<u8>; 5], frost_a: Cell<f32>, ring_a: Cell<f32>, circle_shown: Cell<u8>, seen_at: Cell<f32>,
    ice: RefCell<Vec<(u8, Gc<SpriteRenderer>)>>, fx: RefCell<Vec<Fx>>, storm: RefCell<Option<Storm>>,
    sack: RefCell<Option<(Gc<SpriteRenderer>, f32, Vector2)>>,
    shown: Cell<Vector2>, face_left: Cell<bool>, next_step: Cell<f32>, next_bell: Cell<f32>, next_call: Cell<f32>, next_dust: Cell<f32>,
    top_z: Cell<f32>, top_at: Cell<f32>,
}
static V: MainCell<State> = MainCell::new(State {
    scene: RefCell::new(None), body: RefCell::new(None),
    lit_at: [const { Cell::new(-1.0) }; 5], awake_at: Cell::new(-1.0), spent_at: Cell::new(-1.0),
    candle_shown: [const { Cell::new(0) }; 5], frost_a: Cell::new(0.0), ring_a: Cell::new(-1.0), circle_shown: Cell::new(0), seen_at: Cell::new(0.0),
    ice: RefCell::new(Vec::new()), fx: RefCell::new(Vec::new()), storm: RefCell::new(None), sack: RefCell::new(None),
    shown: Cell::new(Vector2::ZERO), face_left: Cell::new(false), next_step: Cell::new(0.0), next_bell: Cell::new(0.0), next_call: Cell::new(0.0), next_dust: Cell::new(0.0),
    top_z: Cell::new(0.0), top_at: Cell::new(-100.0),
});
fn scene() -> Option<Rc<Scene>> { V.scene.borrow().clone().filter(|s| s.root.alive()) }

fn make(s: &Scene, parent: Option<GameObject>, name: &str, sprite: Sprite, at: Vector3) -> SpriteRenderer {
    let go = place::child(parent.unwrap_or(s.root.get()), name, s.layer);
    go.transform().set_localPosition(at);
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(sprite);
    r
}
fn remove(r: &Gc<SpriteRenderer>) { if r.alive() { UObject::Destroy(r.get().gameObject()); } }
/// Stretches a floor picture to a width and height in world metres.
fn fit(r: SpriteRenderer, w: f32, h: f32) {
    let Some(s) = r.sprite().live() else { return };
    let e = s.bounds().extents;
    if e.x < 0.005 || e.y < 0.005 { return; }
    r.transform().set_localScale(v3(w / (e.x * 2.0), h / (e.y * 2.0), 1.0));
}

pub fn build(root: GameObject, layer: i32) {
    destroy();
    let s = Scene { root: Gc::new(root), layer, circle: Gc::new(SpriteRenderer::NULL), frost: Gc::new(SpriteRenderer::NULL), book_glow: Gc::new(SpriteRenderer::NULL), circle_glow: Gc::new(SpriteRenderer::NULL),
        candles: std::array::from_fn(|_| (Gc::new(SpriteRenderer::NULL), Gc::new(SpriteRenderer::NULL))) };
    let circle = make(&s, None, "SummonCircle", circle_sprite(), v3(CENTER.x, CENTER.y, place::FLOOR_Z - 1.4));
    fit(circle, CIRCLE_W, CIRCLE_H);
    let frost = make(&s, None, "SummonFrost", frost_sprite(), v3(CENTER.x, CENTER.y, place::FLOOR_Z - 1.45));
    fit(frost, CIRCLE_W * 0.88, CIRCLE_H * 0.74);
    frost.set_color(Color::new(1.0, 1.0, 1.0, 0.0));
    let circle_glow = make(&s, None, "SummonCircleGlow", glow(), v3(CENTER.x, CENTER.y, place::FLOOR_Z - 1.5));
    circle_glow.transform().set_localScale(v3(4.6, 3.2, 1.0));
    circle_glow.set_color(Color::new(0.6, 0.85, 1.0, 0.0));
    let candles = std::array::from_fn(|k| {
        let p = candle_at(k);
        let c = make(&s, None, &format!("SummonCandle_{k}"), candle_sprite(false), v3(p.x, p.y, depth(p.y)));
        let g = make(&s, Some(c.gameObject()), "Glow", glow(), v3(0.0, 0.6, -0.0005));
        g.transform().set_localScale(v3(0.9, 0.9, 1.0));
        g.set_color(Color::new(1.0, 0.75, 0.35, 0.0));
        V.lit_at[k].set(-1.0);
        V.candle_shown[k].set(0);
        (Gc::new(c), Gc::new(g))
    });
    let book = make(&s, None, "SummonBook", book_sprite(), v3(BOOK_SPOT.x, BOOK_SPOT.y + 0.15, depth(BOOK_SPOT.y + 0.15)));
    let book_glow = make(&s, Some(book.gameObject()), "Glow", glow(), v3(0.0, 1.0, -0.0005));
    book_glow.transform().set_localScale(v3(1.2, 0.9, 1.0));
    V.awake_at.set(-1.0); V.spent_at.set(-1.0); V.frost_a.set(0.0); V.ring_a.set(-1.0); V.circle_shown.set(0); V.seen_at.set(-1.0); V.top_at.set(-100.0);
    *V.scene.borrow_mut() = Some(Rc::new(Scene { circle: Gc::new(circle), frost: Gc::new(frost), book_glow: Gc::new(book_glow), circle_glow: Gc::new(circle_glow), candles, ..s }));
    warm();
}

/// Self test: how the floor picture stands.
pub fn floor_state() -> String {
    let Some(s) = scene() else { return "no scene".into() };
    let r = s.circle.get();
    if !r.alive() { return "no circle".into(); }
    let (p, k, c) = (r.transform().position(), r.transform().localScale(), r.color());
    let e = r.sprite().live().map(|s| (s.bounds().extents, s.name().to_string()));
    format!("circle at {:.2},{:.2},{:.2} scale {:.3},{:.3} alpha {:.2} on {} layer {} sprite {:?}", p.x, p.y, p.z, k.x, k.y, c.a, r.enabled() && r.gameObject().activeInHierarchy(), r.gameObject().layer(), e.map(|(e, n)| (e.x, e.y, n)))
}

pub fn destroy() {
    storm_destroy();
    V.ice.take().iter().for_each(|i| remove(&i.1));
    V.fx.take().iter().for_each(|f| remove(&f.r));
    being_end();
    // the objects of the scene go with their root
    V.scene.borrow_mut().take();
}

// ---------------------------------------------------------------------------------------------- the circle

fn in_view(at: Vector2, r: f32) -> bool {
    let Some(cam) = Camera(engine::main_camera().0).live() else { return true };
    let c = cam.transform().position();
    let h = cam.orthographicSize();
    (c.x - at.x).abs() < h * cam.aspect() + r && (c.y - at.y).abs() < h + r
}

pub fn circle(now: f32, lit: u8, cold: bool, locked: bool) {
    let Some(s) = scene() else { return };
    let mut frost = if cold { 0.7 } else if locked { 0.45 + 0.15 * (now * 6.0).sin() } else { 0.0 };
    if V.spent_at.get() >= 0.0 && cold { frost *= ((now - V.spent_at.get()) / 1.2).clamp(0.0, 1.0); }
    let was = V.frost_a.get();
    let step = engine::delta_time() * 1.5;
    let a = if (frost - was).abs() <= step { frost } else { was + step.copysign(frost - was) };
    if a != was { V.frost_a.set(a); s.frost.get().set_color(Color::new(1.0, 1.0, 1.0, a)); }
    // out of the picture (the security cameras still see the circle) the flicker runs five times a second
    if !in_view(CENTER, 3.5) && !in_view(BOOK_SPOT, 2.0) && now - V.seen_at.get() < 0.2 && now >= V.seen_at.get() { return; }
    V.seen_at.set(now);
    let (on, off) = (candle_sprite(true), candle_sprite(false));
    for (k, (candle, glow)) in s.candles.iter().enumerate() {
        let r = candle.get();
        if !r.alive() { continue; }
        let is = lit & (1 << k) != 0;
        let state = 1 + u8::from(is) + if cold { 2 } else { 0 };
        if !is && V.candle_shown[k].get() == state { continue; }
        if V.candle_shown[k].get() != state {
            V.candle_shown[k].set(state);
            r.set_sprite(if is { on } else { off });
            r.set_color(if cold { Color::rgb(0.78, 0.88, 1.0) } else { Color::WHITE });
        }
        let at = V.lit_at[k].get();
        let pop = if is && at >= 0.0 { ((now - at) / 0.25).clamp(0.0, 1.0) } else { 1.0 };
        let flick = if is { 1.0 + 0.04 * (now * 13.0 + k as f32 * 2.1).sin() } else { 1.0 };
        r.transform().set_localScale(v3(1.0, (0.85 + 0.15 * pop) * flick, 1.0));
        if glow.alive() { glow.get().set_color(Color::new(1.0, 0.75, 0.35, if is { 0.55 + 0.2 * (now * 9.0 + k as f32 * 1.7).sin() } else { 0.0 })); }
    }
    let mut ring = if lit == 31 { 0.55 + 0.25 * (now * 5.0).sin() } else { 0.12 * lit.count_ones() as f32 };
    if V.awake_at.get() >= 0.0 { ring = f32::max(ring, 1.0 - (now - V.awake_at.get()) / 0.8); }
    if V.spent_at.get() >= 0.0 { ring = f32::max(ring, 1.0 - (now - V.spent_at.get()) / 1.2); }
    ring = ring.clamp(0.0, 1.0) * 0.7;
    if ring != V.ring_a.get() { V.ring_a.set(ring); s.circle_glow.get().set_color(Color::new(0.6, 0.85, 1.0, ring)); }
    let shown = if cold { 2 } else { 1 };
    if shown != V.circle_shown.get() { V.circle_shown.set(shown); s.circle.get().set_color(if cold { Color::new(0.85, 0.92, 1.0, 0.75) } else { Color::WHITE }); }
    if s.book_glow.alive() { s.book_glow.get().set_color(Color::new(0.55, 0.8, 1.0, if cold { 0.1 } else { 0.3 + 0.15 * (now * 2.2).sin() })); }
}

fn rand(a: f32, b: f32) -> f32 { Random::Range(a, b) }

pub fn candle_lit(k: usize) {
    V.lit_at[k].set(engine::time());
    let p = candle_at(k) + v2(0.0, 0.6);
    for _ in 0..6 { spawn(dot(), p, v2(rand(-0.6, 0.6), rand(0.3, 1.2)), Color::rgb(1.0, 0.8, 0.4), 0.5, 0.15, true, 0.0); }
    sfx("pop", candle_at(k), 0.6, 10.0);
}
pub fn circle_awake() {
    V.awake_at.set(engine::time());
    for i in 0..18 {
        let a = i as f32 * TAU / 18.0;
        spawn(dot(), CENTER + v2(a.cos() * RING_RX, a.sin() * RING_RY), v2(0.0, 0.8), Color::rgb(0.7, 0.9, 1.0), 0.9, 0.2, false, 0.0);
    }
    sfx("chime", CENTER, 0.8, 14.0);
}
pub fn circle_spent() {
    V.spent_at.set(engine::time());
    for k in 0..5 {
        for i in 0..4 { spawn(dot(), candle_at(k) + v2(0.0, 0.55), v2(rand(-0.2, 0.2), rand(0.4, 0.8)), Color::new(0.55, 0.55, 0.6, 0.7), 1.4, 0.3, false, i as f32 * 0.12); }
    }
    sfx("boom", CENTER, 0.55, 16.0);
    sfx("whoosh", CENTER, 0.7, 16.0);
}

// ---------------------------------------------------------------------------------------------- ice

pub fn freeze_fx(pid: u8, had_lit: bool) {
    let at = player(pid).map_or(CENTER, |p| p.GetTruePosition());
    for _ in 0..10 { spawn(shard(), at + v2(0.0, 0.5), v2(rand(-1.4, 1.4), rand(0.4, 1.8)), Color::WHITE, 0.6, 0.22, true, 0.0); }
    if had_lit { for k in 0..5 { spawn(dot(), candle_at(k) + v2(0.0, 0.55), v2(0.0, 0.6), Color::new(0.6, 0.6, 0.65, 0.7), 1.0, 0.25, false, 0.0); } }
    sfx("clack", at, 1.0, 12.0);
    sfx("whoosh", CENTER, 0.5, 12.0);
}
pub fn thaw_fx(pid: u8) {
    let Some(p) = player(pid) else { return };
    let at = p.GetTruePosition();
    for _ in 0..8 { spawn(shard(), at + v2(rand(-0.3, 0.3), rand(0.2, 1.0)), v2(rand(-1.0, 1.0), rand(0.0, 1.2)), Color::WHITE, 0.5, 0.22, true, 0.0); }
    sfx("splash", at, 0.45, 10.0);
}
/// The block of ice around everybody who is frozen: `(player, thaws at, frozen since)`.
pub fn ice(now: f32, frozen: &[(u8, f32, f32)], meeting: bool) {
    if V.ice.borrow().is_empty() && frozen.is_empty() { return; }
    let Some(s) = scene() else { return };
    V.ice.borrow_mut().retain(|(pid, r)| {
        let keep = !meeting && frozen.iter().any(|f| f.0 == *pid && now < f.1);
        if !keep { remove(r); }
        keep
    });
    for &(pid, until, since) in frozen {
        if now >= until || meeting { continue; }
        let Some(p) = player(pid).filter(|&p| super::alive(p)) else { continue };
        let r = V.ice.borrow().iter().find(|i| i.0 == pid && i.1.alive()).map(|i| i.1.get());
        let r = r.unwrap_or_else(|| {
            let r = make(&s, None, "SummonIce", ice_sprite(), Vector3::ZERO);
            let mut l = V.ice.borrow_mut();
            l.retain(|i| i.0 != pid);
            l.push((pid, Gc::new(r)));
            r
        });
        let feet = p.GetTruePosition();
        let grow = ((now - since) / 0.2).clamp(0.0, 1.0);
        let shake = if until - now < 0.8 { 0.03 * (now * 60.0).sin() } else { 0.0 };
        r.transform().set_localPosition(v3(feet.x + shake, feet.y - 0.12, depth(feet.y) - 0.0006));
        r.transform().set_localScale(v3(0.6 + 0.4 * grow, grow, 1.0));
        r.set_color(Color::new(1.0, 1.0, 1.0, 0.92));
    }
}

// ---------------------------------------------------------------------------------------------- the being

pub fn being_start(b: u8, at: Vector2) {
    being_end();
    let Some(s) = scene() else { return };
    let go = place::child(s.root.get(), "SummonBeing", s.layer);
    let shade = make(&s, Some(go), "Shadow", shadow(), v3(0.0, 0.02, 0.0004));
    shade.set_color(Color::new(0.0, 0.0, 0.0, 0.0));
    let body = make(&s, Some(go), "Body", being_sprite(b, false), Vector3::ZERO);
    body.set_color(Color::new(1.0, 1.0, 1.0, 0.0));
    // the eyes of the cat have their own depth above the shadows of sight
    let eyes = (b == CAT).then(|| { let e = make(&s, None, "Eyes", eyes(), Vector3::ZERO); e.set_color(Color::new(1.0, 1.0, 1.0, 0.0)); Gc::new(e) });
    *V.body.borrow_mut() = Some(Rc::new(Body { go: Gc::new(go), body: Gc::new(body), shadow: Gc::new(shade), eyes }));
    V.shown.set(at); V.face_left.set(false);
    V.next_step.set(0.0); V.next_bell.set(0.0); V.next_call.set(0.0); V.next_dust.set(0.0);
    let c = being_color(b);
    for i in 0..16 { spawn(dot(), CENTER + v2(rand(-0.8, 0.8), rand(-0.4, 0.3)), v2(0.0, rand(0.6, 1.6)), c, 1.1, 0.25, false, i as f32 * 0.03); }
    being_sound(b);
}
pub fn shown_at(at: Vector2) { V.shown.set(at) }
pub fn being_end() {
    let body = V.body.borrow_mut().take();
    if let Some(b) = body {
        if b.go.alive() { UObject::Destroy(b.go.get()); }
        if let Some(e) = &b.eyes { remove(e); }
    }
    let sack = V.sack.borrow_mut().take();
    if let Some((r, ..)) = sack { remove(&r); }
}
fn being_color(b: u8) -> Color {
    match b {
        KRAMPUS => Color::rgb(1.0, 0.55, 0.3),
        PERCHTA => if beings::variant() == 0 { Color::rgb(1.0, 0.95, 0.7) } else { Color::rgb(0.6, 0.75, 0.85) },
        WENDIGO => Color::rgb(0.75, 0.9, 1.0),
        _ => Color::rgb(0.75, 1.0, 0.4),
    }
}

pub fn being_tick(dt: f32, now: f32, host: bool) {
    let Some(v) = V.body.borrow().clone().filter(|v| v.go.alive() && v.body.alive()) else { return };
    let b = beings::being();
    let goal = if host { beings::position() } else { beings::net_position() };
    let before = V.shown.get();
    let shown = if host { goal } else { beings::toward(before, goal, (beings::walk_speed() * 1.3).max((goal - before).magnitude() * 4.0) * dt) };
    V.shown.set(shown);
    let step = shown - before;
    let moving = step.sqr_magnitude() > 1e-7;
    if step.x.abs() > 0.0005 { V.face_left.set(step.x < 0.0); }
    let left = V.face_left.get();

    let t = now - beings::start();
    let rise = (t / beings::RISE).clamp(0.0, 1.0);
    let leave = beings::leave_at();
    let fade = if leave >= 0.0 { 1.0 - ((now - leave) / beings::FADE).clamp(0.0, 1.0) } else { 1.0 };
    let mut alpha = rise * fade;
    let act = now < beings::act_until();
    // the Wendigo: hidden in the storm, seen only on the hunt and when it strikes
    if b == WENDIGO {
        let hunt = if beings::marked() != 255 { ((now - beings::marked_at()) / 0.6).clamp(0.0, 1.0) * (0.55 + 0.35 * ((now - beings::marked_at()) / beings::GRACE).clamp(0.0, 1.0)) } else { 0.0 };
        alpha *= f32::max(hunt, if act { 1.0 } else { 0.0 });
    }
    // Perchta with the ugly face: fair first, after the rise the face tips over
    let pic = if b == PERCHTA { being_sprite(b, beings::variant() == 1 && t > beings::RISE) } else { being_sprite(b, act) };
    let body = v.body.get();
    if !body.sprite().same(pic) {
        if b == PERCHTA && beings::variant() == 1 { perchta_flip(shown); }
        body.set_sprite(pic);
    }
    // walking bobs and tilts, Perchta floats, the Wendigo twitches
    let (mut bob, mut tilt, mut squash) = (0.0, 0.0, 1.0);
    match b {
        KRAMPUS | CAT => {
            if moving && !act {
                let ph = now * if b == KRAMPUS { 7.0 } else { 5.5 };
                bob = ph.sin().abs() * 0.07;
                tilt = ph.sin() * if b == KRAMPUS { 4.0 } else { 2.5 };
            }
            if act { squash = 1.0 + 0.12 * (((beings::act_until() - now) / beings::ACT).clamp(0.0, 1.0) * PI).sin(); }
        }
        PERCHTA => { bob = 0.12 + 0.08 * (now * 2.1).sin(); tilt = (now * 1.3).sin() * 2.0; }
        WENDIGO => { tilt = (now * 17.0).sin() * if act { 0.0 } else { 1.5 }; if act { squash = 1.1; } }
        _ => (),
    }
    let scale = if b == PERCHTA { 1.0 } else { 0.6 + 0.4 * rise };
    v.go.get().transform().set_localPosition(v3(shown.x, shown.y, depth(shown.y)));
    let tr = body.transform();
    tr.set_localPosition(v3(0.0, bob, 0.0));
    tr.set_localRotation(Quaternion::euler_z(if left { tilt } else { -tilt }));
    tr.set_localScale(v3(scale * (2.0 - squash), scale * squash, 1.0));
    body.set_flipX(!left); // the pictures look to the left
    body.set_color(Color::new(1.0, 1.0, 1.0, alpha));
    let shade = v.shadow.get();
    shade.set_color(Color::new(0.0, 0.0, 0.0, 0.3 * alpha));
    shade.transform().set_localScale(v3(if b == CAT { 1.6 } else { 1.1 }, 1.0, 1.0));

    if let Some(e) = v.eyes.as_ref().filter(|e| e.alive()) {
        let (h, _) = size(b, act);
        let blink = if now.rem_euclid(4.1) < 0.12 { 0.1 } else { 1.0 };
        // with the picture the head sits in front (about 0.3 of the width), the painted one is symmetrical
        let w = body.sprite().live().map_or(0.0, |s| s.bounds().extents.x * 2.0 * tr.localScale().x);
        let ex = if SEASON.has("wmanor.summon_julkatze.png") { w * if act { 0.25 } else { 0.3 } } else { 0.05 };
        let ey = if act { 0.72 } else { 0.64 };
        e.get().transform().set_localPosition(v3(shown.x + if left { -ex } else { ex }, shown.y + bob + h * ey, top_z() - 0.02));
        e.get().set_color(Color::new(1.0, 1.0, 1.0, alpha * blink * (0.75 + 0.25 * (now * 3.0).sin())));
    }
    // snow dust at the feet, a veil of flakes around Perchta
    if moving && alpha > 0.3 && now >= V.next_dust.get() && b != PERCHTA {
        V.next_dust.set(now + 0.12);
        spawn(dot(), shown + v2(rand(-0.3, 0.3), 0.05), v2(rand(-0.3, 0.3), 0.25), Color::new(0.92, 0.95, 1.0, 0.6), 0.6, 0.16, false, 0.0);
    }
    if b == PERCHTA && alpha > 0.3 && now >= V.next_dust.get() {
        V.next_dust.set(now + 0.18);
        spawn(dot(), shown + v2(rand(-0.5, 0.5), rand(0.2, 1.8)), v2(0.0, -0.25), being_color(b), 1.0, 0.12, false, 0.0);
    }
    sack_tick(now);
    if leave < 0.0 { being_sounds(b, now, shown, moving); }
}

fn perchta_flip(at: Vector2) {
    for _ in 0..12 { spawn(dot(), at + v2(rand(-0.6, 0.6), rand(0.3, 1.9)), v2(rand(-1.0, 1.0), rand(-0.5, 1.0)), Color::rgb(0.75, 0.85, 1.0), 0.5, 0.2, false, 0.0); }
    sfx("slam", at, 0.6, 14.0);
}

pub fn take_fx(b: u8, at: Vector2) {
    V.face_left.set(at.x < V.shown.get().x); // it looks at whom it takes
    match b {
        KRAMPUS => {
            let have = V.sack.borrow().as_ref().filter(|s| s.0.alive()).map(|s| s.0.get());
            let r = have.or_else(|| scene().map(|s| make(&s, None, "SummonSack", sack_sprite(), Vector3::ZERO)));
            if let Some(r) = r { *V.sack.borrow_mut() = Some((Gc::new(r), engine::time(), at)); }
            sfx("thud", at, 1.0, 14.0);
            sfx("slam", at, 0.6, 14.0);
        }
        PERCHTA => {
            for i in 0..24 {
                let a = i as f32 * TAU / 24.0;
                spawn(dot(), at + v2(a.cos() * 0.5, 0.4 + a.sin() * 0.3), v2(-a.sin(), a.cos() * 0.6 + 0.6) * 1.2, Color::rgb(0.85, 0.9, 1.0), 0.9, 0.22, false, 0.0);
            }
            sfx("whoosh", at, 1.0, 14.0);
        }
        WENDIGO => {
            spawn(slash(), at + v2(0.0, 0.6), Vector2::ZERO, Color::WHITE, 0.45, 1.0, false, 0.0);
            for _ in 0..20 { spawn(dot(), at + v2(rand(-0.4, 0.4), rand(0.0, 0.8)), v2(rand(-1.8, 1.8), rand(-0.3, 1.4)), Color::rgb(0.93, 0.96, 1.0), 0.9, 0.2, false, 0.0); }
            sfx("growl", at, 1.0, 16.0);
            sfx("slam", at, 0.7, 16.0);
        }
        _ => {
            spawn(slash(), at + v2(0.0, 0.55), Vector2::ZERO, Color::rgb(0.8, 1.0, 0.5), 0.4, 0.9, false, 0.0);
            for _ in 0..10 { spawn(dot(), at + v2(rand(-0.3, 0.3), 0.3), v2(rand(-1.0, 1.0), rand(0.2, 1.2)), Color::new(0.2, 0.2, 0.25, 0.8), 0.7, 0.18, false, 0.0); }
            sfx("growl", at, 1.0, 16.0);
            sfx("slam", at, 0.6, 16.0);
        }
    }
}
/// The sack falls over the victim from above, squashes and goes.
fn sack_tick(now: f32) {
    let Some((r, since, at)) = V.sack.borrow().as_ref().filter(|s| s.0.alive()).map(|s| (s.0.get(), s.1, s.2)) else { return };
    let t = now - since;
    let k = (t / 0.28).clamp(0.0, 1.0);
    let squash = 1.0 + 0.18 * (((t - 0.28) / 0.3).clamp(0.0, 1.0) * PI).sin();
    let fade = if t > 1.6 { 1.0 - ((t - 1.6) / 0.5).clamp(0.0, 1.0) } else { 1.0 };
    r.transform().set_localPosition(v3(at.x, at.y - 0.08 + (1.0 - k) * 1.1, depth(at.y) - 0.001));
    r.transform().set_localScale(v3(squash, 2.0 - squash, 1.0));
    r.set_color(Color::new(1.0, 1.0, 1.0, k * fade));
    if t > 2.2 { UObject::Destroy(r.gameObject()); V.sack.borrow_mut().take(); }
}
pub fn howl_fx(pid: u8, at: Vector2) {
    let near = player(pid).map_or(at, |p| p.GetTruePosition());
    sfx("roar", near, 0.9, 22.0);
    for _ in 0..14 { spawn(dot(), at + v2(rand(-0.6, 0.6), rand(0.0, 1.2)), v2(rand(-1.2, 1.2), rand(0.0, 1.0)), Color::rgb(0.93, 0.96, 1.0), 0.8, 0.2, false, 0.0); }
}
pub fn shield_fx(at: Vector2) {
    for i in 0..20 {
        let a = i as f32 * TAU / 20.0;
        spawn(dot(), at + v2(a.cos() * 0.7, 0.45 + a.sin() * 0.7), v2(a.cos(), a.sin()) * 0.4, Color::rgb(1.0, 0.9, 0.55), 0.8, 0.2, false, 0.0);
    }
    sfx("ding", at, 1.0, 16.0);
}

// ---------------------------------------------------------------------------------------------- sounds (the ones of Atlas)

macro_rules! cues { ($($n:literal)*) => { fn cue(name: &str) -> Option<&'static Cue> { match name { $($n => { static C: Cue = Cue::stored(&maps::STORE, concat!("sfx_", $n)); Some(&C) })* _ => None } } const CUES: &[&str] = &[$($n),*]; }; }
cues! { "pop" "chime" "boom" "whoosh" "clack" "splash" "thud" "slam" "organ" "rush" "roar" "growl" "ding" }
/// Decoded ahead, so that the first one does not hold a frame.
fn warm() { CUES.iter().filter_map(|n| cue(n)).for_each(Cue::warm); }
/// Quieter the farther away.
pub fn sfx(clip: &str, at: Vector2, vol: f32, range: f32) {
    let Some(me) = now::me() else { return };
    let near = (1.0 - (me.GetTruePosition() - at).magnitude() / range).clamp(0.0, 1.0);
    let v = vol * near * near;
    if v >= 0.03 { if let Some(c) = cue(clip) { c.play(v); } }
}
pub fn leave_sound() { sfx("whoosh", V.shown.get(), 0.6, 14.0); }
fn being_sound(b: u8) {
    match b {
        KRAMPUS => { sfx("chime", CENTER, 1.0, 20.0); sfx("thud", CENTER, 0.8, 16.0); }
        PERCHTA => sfx(if beings::variant() == 0 { "chime" } else { "organ" }, CENTER, 1.0, 20.0),
        WENDIGO => { sfx("rush", CENTER, 1.0, 60.0); sfx("roar", CENTER, 0.6, 24.0); }
        _ => sfx("growl", CENTER, 0.9, 20.0),
    }
}
/// The bells are heard before the Krampus is seen; steps, storm and the growl of the cat.
fn being_sounds(b: u8, now: f32, at: Vector2, moving: bool) {
    match b {
        KRAMPUS => {
            if now >= V.next_bell.get() { V.next_bell.set(now + if moving { 0.9 } else { 1.6 }); sfx("chime", at, if moving { 0.75 } else { 0.5 }, 14.0); }
            if moving && now >= V.next_step.get() { V.next_step.set(now + 0.55); sfx("thud", at, 0.4, 10.0); }
        }
        CAT => if now >= V.next_call.get() { V.next_call.set(now + 3.2); sfx("growl", at, 0.55, 13.0); }
        WENDIGO => if now >= V.next_call.get() { V.next_call.set(now + 2.4); if let Some(me) = now::me() { sfx("rush", me.GetTruePosition(), 0.45, 1.0); } }
        _ => (),
    }
}

// ---------------------------------------------------------------------------------------------- the blizzard (every computer)

const WIND: Vector2 = v2(-0.943858, -0.330350);
const STREAKS: usize = 110;

fn storm_show(s: &mut Storm, on: bool) {
    s.on = on;
    s.alpha = -1.0;
    if s.haze.alive() { s.haze.get().gameObject().SetActive(on); }
    for k in &s.streaks { if k.r.alive() { k.r.get().gameObject().SetActive(on); } }
}
pub fn storm(now: f32, dt: f32, amount: f32, meeting: bool) {
    if amount <= 0.001 || meeting {
        if let Some(s) = V.storm.borrow_mut().as_mut().filter(|s| s.on) { storm_show(s, false); }
        return;
    }
    let (Some(cam), Some(scene)) = (Camera(engine::main_camera().0).live(), scene()) else { return };
    let c = cam.transform().position();
    let half_h = cam.orthographicSize();
    let half_w = half_h * cam.aspect();
    let z = top_z() - 0.03;
    let mut storm = V.storm.borrow_mut();
    if !storm.as_ref().is_some_and(|s| s.haze.alive()) {
        let haze = Gc::new(make(&scene, None, "SummonHaze", haze(), Vector3::ZERO));
        let tilt = Quaternion::euler_z(WIND.y.atan2(WIND.x).to_degrees());
        let pic = streak();
        let streaks = (0..STREAKS).map(|_| {
            let (x, y) = (c.x + rand(-half_w, half_w), c.y + rand(-half_h, half_h));
            let r = make(&scene, None, "SummonStreak", pic, v3(x, y, z));
            r.transform().set_localRotation(tilt);
            Streak { r: Gc::new(r), x, y, speed: rand(5.0, 9.0), phase: rand(0.0, 6.28) }
        }).collect();
        *storm = Some(Storm { haze, streaks, on: true, alpha: -1.0 });
    }
    let Some(s) = storm.as_mut() else { return };
    if !s.on { storm_show(s, true); }
    let haze = s.haze.get();
    haze.transform().set_localPosition(v3(c.x, c.y, z + 0.01));
    haze.transform().set_localScale(v3(half_w * 2.0 / 3.2 * 1.08, half_h * 2.0 / 1.8 * 1.08, 1.0));
    let tint = s.alpha != amount;
    s.alpha = amount;
    if tint { haze.set_color(Color::new(1.0, 1.0, 1.0, 0.8 * amount)); }
    let color = Color::new(1.0, 1.0, 1.0, 0.75 * amount);
    for k in &mut s.streaks {
        if !k.r.alive() { continue; }
        k.x += WIND.x * k.speed * dt;
        k.y += WIND.y * k.speed * dt + (now * 3.0 + k.phase).sin() * 0.4 * dt;
        if k.x < c.x - half_w - 0.5 { k.x += 2.0 * half_w + 1.0; }
        if k.x > c.x + half_w + 0.5 { k.x -= 2.0 * half_w + 1.0; }
        if k.y < c.y - half_h - 0.5 { k.y += 2.0 * half_h + 1.0; }
        if k.y > c.y + half_h + 0.5 { k.y -= 2.0 * half_h + 1.0; }
        let r = k.r.get();
        r.transform().set_localPosition(v3(k.x, k.y, z));
        if tint { r.set_color(color); }
    }
}
fn storm_destroy() {
    let s = V.storm.borrow_mut().take();
    if let Some(s) = s { remove(&s.haze); s.streaks.iter().for_each(|k| remove(&k.r)); }
}
/// Just in front of the shadow of the camera (as the tops of Atlas): sight covers nothing there.
fn top_z() -> f32 {
    if engine::time() - V.top_at.get() < 5.0 { return V.top_z.get(); }
    V.top_at.set(engine::time());
    let z = UObject::find_all::<ShadowCollab>(false).iter().find_map(|s| s.ShadowQuad().live().map(|q| q.transform().position().z - 0.05)).unwrap_or(-1.0);
    V.top_z.set(z);
    z
}

// ---------------------------------------------------------------------------------------------- particles

#[allow(clippy::too_many_arguments)]
fn spawn(sprite: Sprite, at: Vector2, v: Vector2, color: Color, life: f32, size: f32, falls: bool, delay: f32) {
    let Some(s) = scene() else { return };
    if !sprite.alive() || V.fx.borrow().len() > 400 { return; }
    let z = depth(at.y - 1.5);
    let r = make(&s, None, "SummonFx", sprite, v3(at.x, at.y, z));
    r.set_color(color.alpha(0.0));
    let k = size / (sprite.bounds().extents.x * 2.0).max(0.01);
    r.transform().set_localScale(v3(k, k, 1.0));
    V.fx.borrow_mut().push(Fx { r: Gc::new(r), born: engine::time() + delay, life, at: v3(at.x, at.y, z), v, color, falls });
}
pub fn fx(now: f32, dt: f32) {
    V.fx.borrow_mut().retain_mut(|f| {
        if !f.r.alive() { return false; }
        let t = now - f.born;
        if t < 0.0 { return true; }
        let r = f.r.get();
        if t > f.life { UObject::Destroy(r.gameObject()); return false; }
        if f.falls { f.v.y -= 4.0 * dt; }
        f.at.x += f.v.x * dt;
        f.at.y += f.v.y * dt;
        r.transform().set_localPosition(f.at);
        let a = (t / 0.08).clamp(0.0, 1.0) * ((f.life - t) / (f.life * 0.6)).clamp(0.0, 1.0);
        r.set_color(f.color.alpha(f.color.a * a));
        true
    });
}
