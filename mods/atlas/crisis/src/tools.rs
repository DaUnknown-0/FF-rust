//! Chance, soft noise, angles, and objects that are only touched when something about them changes.
use atlas_base::prelude::*;
pub use atlas_mechanics::tools::{angle, dots, part, to, towards, turn_to, Bar, Say, NOT_YET, RIGHT};

static SEED: MainCell<Cell<u32>> = MainCell::new(Cell::new(0));
fn next(mut x: u32) -> u32 { x ^= x << 13; x ^= x >> 17; x ^ x << 5 }
/// 0 to 1. Chance of this computer, nobody else sees it.
pub fn unit() -> f32 {
    let mut x = SEED.get();
    if x == 0 { x = engine::real_time().to_bits() | 1; }
    x = next(x);
    SEED.set(x);
    (x >> 8) as f32 / (1 << 24) as f32
}
pub fn roll(a: f32, b: f32) -> f32 { a + (b - a) * unit() }
pub fn pick(n: usize) -> usize { ((unit() * n as f32) as usize).min(n - 1) }
pub fn chance(p: f32) -> bool { unit() < p }
pub fn sign() -> f32 { if chance(0.5) { -1.0 } else { 1.0 } }
/// Somewhere in a circle of 1.
pub fn inside() -> Vector2 { to(roll(0.0, 360.0)) * unit().sqrt() }
/// A direction.
pub fn way() -> Vector2 { to(roll(0.0, 360.0)) }

pub fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t.clamp(0.0, 1.0) }
pub fn mix(a: Vector2, b: Vector2, t: f32) -> Vector2 { a + (b - a) * t }
pub fn smooth(from: f32, to: f32, v: f32) -> f32 { let k = part(v, from, to); k * k * (3.0 - 2.0 * k) }

static PERM: [u8; 256] = [
    151, 160, 137, 91, 90, 15, 131, 13, 201, 95, 96, 53, 194, 233, 7, 225, 140, 36, 103, 30, 69, 142, 8, 99, 37, 240, 21, 10, 23, 190, 6, 148, 247, 120, 234, 75, 0, 26, 197, 62, 94, 252, 219, 203, 117, 35, 11, 32, 57, 177, 33, 88, 237, 149, 56, 87, 174, 20, 125, 136, 171, 168, 68, 175,
    74, 165, 71, 134, 139, 48, 27, 166, 77, 146, 158, 231, 83, 111, 229, 122, 60, 211, 133, 230, 220, 105, 92, 41, 55, 46, 245, 40, 244, 102, 143, 54, 65, 25, 63, 161, 1, 216, 80, 73, 209, 76, 132, 187, 208, 89, 18, 169, 200, 196, 135, 130, 116, 188, 159, 86, 164, 100, 109, 198, 173, 186, 3, 64,
    52, 217, 226, 250, 124, 123, 5, 202, 38, 147, 118, 126, 255, 82, 85, 212, 207, 206, 59, 227, 47, 16, 58, 17, 182, 189, 28, 42, 223, 183, 170, 213, 119, 248, 152, 2, 44, 154, 163, 70, 221, 153, 101, 155, 167, 43, 172, 9, 129, 22, 39, 253, 19, 98, 108, 110, 79, 113, 224, 232, 178, 185, 112, 104,
    218, 246, 97, 228, 251, 34, 242, 193, 238, 210, 144, 12, 191, 179, 162, 241, 81, 51, 145, 235, 249, 14, 239, 107, 49, 192, 214, 31, 181, 199, 106, 157, 184, 84, 204, 176, 115, 121, 50, 45, 127, 4, 150, 254, 138, 236, 205, 93, 222, 114, 67, 29, 24, 72, 243, 141, 128, 195, 78, 66, 215, 61, 156, 180,
];
/// `Mathf.PerlinNoise`: about 0 to 1, soft. Works on every thread.
pub fn noise(x: f32, y: f32) -> f32 {
    let p = |i: usize| PERM[i & 255] as usize;
    let grad = |hash: usize, x: f32, y: f32| { let h = hash & 15; let u = if h < 8 { x } else { y }; let v = if h < 4 { y } else if h == 12 || h == 14 { x } else { 0.0 }; (if h & 1 == 0 { u } else { -u }) + if h & 2 == 0 { v } else { -v } };
    let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (x, y) = (x.abs(), y.abs());
    let (xi, yi, x, y) = (x as usize, y as usize, x.fract(), y.fract());
    let (a, b, u, v) = (p(xi) + (yi & 255), p(xi + 1) + (yi & 255), ease(x), ease(y));
    let line = |l: f32, r: f32, t: f32| l + (r - l) * t;
    let low = line(grad(p(p(a)), x, y), grad(p(p(b)), x - 1.0, y), u);
    let high = line(grad(p(p(a + 1)), x, y - 1.0), grad(p(p(b + 1)), x - 1.0, y - 1.0), u);
    (line(low, high, v) + 0.69) / 1.483
}
/// Several layers of it, each half as strong and twice as fine.
pub fn cloud(x: f32, y: f32, layers: i32) -> f32 {
    let (mut v, mut amp, mut f) = (0.0, 0.5, 1.0);
    for _ in 0..layers { v += amp * noise(x * f, y * f); f *= 2.03; amp *= 0.5; }
    v / (1.0 - 0.5f32.powi(layers))
}

/// An object that is moved, turned, scaled and coloured. The engine only hears of what changed.
#[derive(Default)]
pub struct Thing { t: Gc<Transform>, r: Gc<SpriteRenderer>, z: f32, at: Cell<Vector2>, size: Cell<Vector2>, turn: Cell<f32>, color: Cell<Color>, on: Cell<bool> }
impl Thing {
    /// Without a picture: other things hang on it.
    pub fn node(parent: GameObject, at: Vector2) -> Thing {
        let o = place::child(parent, "node", place::UI);
        o.transform().set_localPosition(at.xy0());
        Thing { t: Gc::new(o.transform()), at: Cell::new(at), size: Cell::new(Vector2::ONE), on: Cell::new(true), ..Default::default() }
    }
    /// Lies in the window at the depth of `order`.
    pub fn new(parent: GameObject, s: Sprite, at: Vector2, order: i32, size: Vector2, color: Color) -> Thing {
        let o = place::child(parent, "vc", place::UI);
        let (t, z) = (o.transform(), order as f32 * -0.01);
        t.set_localPosition(at.xy0().with_z(z));
        t.set_localScale(size.xy0().with_z(1.0));
        let r = o.add::<SpriteRenderer>();
        r.set_sprite(s);
        r.set_color(color);
        r.set_sortingOrder(order);
        Thing { t: Gc::new(t), r: Gc::new(r), z, at: Cell::new(at), size: Cell::new(size), turn: Cell::new(0.0), color: Cell::new(color), on: Cell::new(true) }
    }
    /// Something else hangs on it, or it is only shown and hidden.
    pub fn of_object(o: GameObject) -> Thing { let t = o.transform(); Thing { t: Gc::new(t), z: t.localPosition().z, at: Cell::new(t.localPosition().xy()), size: Cell::new(t.localScale().xy()), on: Cell::new(true), ..Default::default() } }
    /// A picture that is there already.
    pub fn of(r: SpriteRenderer) -> Thing {
        let t = r.transform();
        let (at, size) = (t.localPosition(), t.localScale());
        Thing { t: Gc::new(t), r: Gc::new(r), z: at.z, at: Cell::new(at.xy()), size: Cell::new(size.xy()), turn: Cell::new(0.0), color: Cell::new(r.color()), on: Cell::new(true) }
    }
    pub fn object(&self) -> GameObject { self.t.gameObject() }
    pub fn alive(&self) -> bool { self.t.alive() }
    pub fn at(&self, p: Vector2) -> &Self { if self.at.replace(p) != p { self.t.set_localPosition(p.xy0().with_z(self.z)); } self }
    pub fn wide(&self, s: Vector2) -> &Self { if self.size.replace(s) != s { self.t.set_localScale(s.xy0().with_z(1.0)); } self }
    pub fn size(&self, s: f32) -> &Self { self.wide(v2(s, s)) }
    pub fn turn(&self, degrees: f32) -> &Self { if self.turn.replace(degrees) != degrees { self.t.set_localRotation(Quaternion::euler_z(degrees)); } self }
    /// So many degrees further.
    pub fn spin(&self, degrees: f32) -> &Self { self.turn((self.turn.get() + degrees) % 360.0) }
    pub fn color(&self, c: Color) -> &Self { if self.color.replace(c) != c { self.r.set_color(c); } self }
    pub fn show(&self, on: bool) { if self.on.replace(on) != on { self.t.gameObject().SetActive(on); } }
    pub fn shown(&self) -> bool { self.on.get() }
    pub fn destroy(&self) { if self.t.alive() { UObject::Destroy(self.t.gameObject()); } }
}
/// A line whose colour may change.
#[derive(Default)]
pub struct Cord { pub l: Gc<LineRenderer>, order: i32, color: Cell<Color>, on: Cell<bool> }
impl Cord {
    pub fn new(k: &Kit, parent: GameObject, color: Color, width: f32, order: i32, points: i32) -> Cord { Cord { l: Gc::new(k.line(parent, color, width, order, points)), order, color: Cell::new(color), on: Cell::new(true) } }
    /// Part of a circle, both angles in degrees.
    pub fn arc(k: &Kit, parent: GameObject, middle: Vector2, r: f32, (from, till): (f32, f32), color: Color, width: f32, order: i32) -> Cord {
        let n = ((till - from).abs() / 7.5).ceil().max(8.0) as i32;
        let c = Cord::new(k, parent, color, width, order, n + 1);
        c.bend(middle, r, from, till, n);
        c
    }
    pub fn bend(&self, middle: Vector2, r: f32, from: f32, till: f32, n: i32) { for i in 0..=n { self.point(i, middle + to(from + (till - from) * i as f32 / n as f32) * r); } }
    pub fn point(&self, i: i32, p: Vector2) { kit::point(self.l.get(), i, p, self.order) }
    pub fn color(&self, c: Color) { if self.color.replace(c) != c { self.l.set_startColor(c); self.l.set_endColor(c); } }
    pub fn show(&self, on: bool) { if self.on.replace(on) != on { self.l.set_enabled(on); } }
    pub fn destroy(&self) { if self.l.alive() { UObject::Destroy(self.l.gameObject()); } }
}
macro_rules! cues { ($($n:ident $file:literal)*) => { $(pub static $n: Cue = Cue::stored(&maps::STORE, $file);)* }; }
cues! { RUSH "sfx_rush" BOOM "sfx_boom" POP "sfx_pop" CREAK "sfx_creak" WHOOSH "sfx_whoosh" ZAP "sfx_zap" CLACK "sfx_clack" CLICK "sfx_click" DING "sfx_ding" SPLASH "sfx_splash" }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn noise_stays_in_its_range() {
        for i in 0..4000 { let (x, y) = (i as f32 * 0.137, i as f32 * 0.071 + 3.3); assert!((-0.1..=1.1).contains(&noise(x, y))); assert!((-0.1..=1.1).contains(&cloud(x, y, 4))); }
        // on whole numbers it is the middle, as in Unity
        assert!((noise(3.0, 7.0) - 0.69 / 1.483).abs() < 1e-6);
    }
    #[test]
    fn ways_and_parts() {
        assert_eq!((towards(1.0, 5.0, 2.0), towards(1.0, 0.0, 2.0), part(3.0, 2.0, 4.0), part(9.0, 2.0, 4.0)), (3.0, 0.0, 0.5, 1.0));
        assert!((turn_to(170.0, -170.0, 5.0) - 175.0).abs() < 1e-4 && turn_to(170.0, -170.0, 50.0) == -170.0);
        assert!((smooth(1.0, 0.0, 0.25) - smooth(0.0, 1.0, 0.75)).abs() < 1e-6);
        assert!((angle(to(63.0)) - 63.0).abs() < 1e-3);
        let mut x = 1;
        assert!((0..1000).all(|_| { x = next(x); x != 0 }));
    }
}
