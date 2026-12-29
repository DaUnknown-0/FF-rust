//! Everything small that flies, falls, glows or fades: sparks, smoke, snow, embers, rocks, cracks in the ground. In the world and in the repair windows.
use crate::{paint::Pic, tools::*};
use atlas_base::prelude::*;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Tag { #[default] None, /** a rock from the sky; it hits when its time is over */ Meteor, /** stays until there are too many */ Crater, Pool(u8) }
#[derive(Clone, Copy)]
pub struct Speck {
    pub pic: Pic, pub at: Vector2, pub vel: Vector2, pub life: f32, /** in the beginning and at the end */ pub size: (f32, f32), pub color: (Color, Color),
    /// How much wider than high.
    pub wide: f32,
    pub turn: f32, pub spin: f32, /** falls */ pub grav: f32, /** slows down */ pub drag: f32, /** seconds */ pub fade_in: f32, /** 0 to 1 */ pub flicker: f32,
    /// Points where it flies.
    pub along: bool,
    /// Lies on the ground: players walk over it.
    pub ground: bool,
    /// Does not go by itself.
    pub hold: bool,
    /// Only in windows.
    pub order: i32, pub tag: Tag,
}
impl Speck {
    pub fn new(pic: Pic, at: Vector2, vel: Vector2, life: f32, size: (f32, f32), color: (Color, Color)) -> Speck {
        Speck { pic, at, vel, life, size, color, wide: 1.0, turn: roll(0.0, 360.0), spin: 0.0, grav: 0.0, drag: 0.0, fade_in: 0.0, flicker: 0.0, along: false, ground: false, hold: false, order: 0, tag: Tag::None }
    }
}
struct Live { s: Speck, born: f32, r: Gc<SpriteRenderer>, t: Gc<Transform>, color: Color, scale: Vector2, turn: f32, at: Vector3, on: bool, odd: bool }
/// Where they fly: in the world, or in the field of a window, whose edge they do not cross.
#[derive(Clone, Copy, PartialEq)]
pub enum Where { World, Window { middle: Vector2, half: Vector2 } }
pub struct Specks { root: Gc<GameObject>, place: Where, most: usize, all: Vec<Live>, /** with the picture they still show */ pool: Vec<(Pic, Gc<SpriteRenderer>, Gc<Transform>)>, clock: f32, odd: bool }
/// What the camera shows: middle and half of the size. Nobody sees the rest move.
pub type Seen = (Vector2, Vector2);
const ALL: Seen = (Vector2::ZERO, v2(1e9, 1e9));
/// Who lives longer changes its look only in every other frame.
const SLOW: f32 = 1.0;
/// ... and if it is no faster than this, it moves only then, too. Units a second.
const CREEPS: f32 = 1.6;
/// So many wait with their old picture before one of them gets another one.
const SPARE: usize = 24;
/// Above everything in the world.
const ABOVE: f32 = -1.5;
/// Nothing: the engine is told every first value.
const UNSET: Color = Color::new(-1.0, -1.0, -1.0, -1.0);
impl Specks {
    pub fn new(root: GameObject, place: Where) -> Specks { Specks { root: Gc::new(root), place, most: if place == Where::World { 420 } else { 140 }, all: Vec::new(), pool: Vec::new(), clock: 0.0, odd: false } }
    pub fn len(&self) -> usize { self.all.len() }
    pub fn add(&mut self, s: Speck) {
        if self.all.len() >= self.most {
            // in the world the oldest one makes room
            let Some(i) = self.all.iter().position(|p| !p.s.hold).filter(|_| self.place == Where::World) else { return };
            let p = self.all.remove(i);
            self.put_away(p);
        }
        let sprite = s.pic.get();
        if !sprite.alive() || !self.root.alive() { return; }
        let same = self.pool.iter().rposition(|p| p.0 == s.pic);
        let old = match same { Some(i) => Some(self.pool.swap_remove(i)), None if self.pool.len() > SPARE => Some(self.pool.swap_remove(0)), None => None }.filter(|p| p.1.alive());
        let (r, t) = old.map(|p| (p.1, p.2)).unwrap_or_else(|| {
            let o = place::child(self.root.get(), "p", if self.place == Where::World { place::EFFECTS } else { place::UI });
            (Gc::new(o.add::<SpriteRenderer>()), Gc::new(o.transform()))
        });
        if same.is_none() || !r.sprite().same(sprite) { r.set_sprite(sprite); }
        if self.place != Where::World { r.set_sortingOrder(s.order); }
        let mut p = Live { s, born: self.clock, r, t, color: UNSET, scale: Vector2::ZERO, turn: f32::NAN, at: v3(f32::NAN, 0.0, 0.0), on: true, odd: self.odd ^ (self.all.len() % 2 == 0) };
        p.show(self.place, 0.0, 0.0, true);
        p.r.set_enabled(true);
        self.all.push(p);
    }
    fn put_away(&mut self, p: Live) { if p.r.alive() { p.r.set_enabled(false); self.pool.push((p.s.pic, p.r, p.t)); } }
    /// `n` of them in all directions.
    pub fn burst(&mut self, n: usize, speed: (f32, f32), s: Speck) { for _ in 0..n { self.add(Speck { vel: way() * roll(speed.0, speed.1), life: s.life * roll(0.7, 1.2), turn: roll(0.0, 360.0), ..s }); } }
    pub fn tagged(&mut self, f: impl Fn(Tag) -> bool) -> impl Iterator<Item = &mut Speck> { self.all.iter_mut().map(|p| &mut p.s).filter(move |s| f(s.tag)) }
    /// The oldest one with this tag begins to go.
    pub fn release(&mut self, tag: Tag, seconds: f32) {
        let now = self.clock;
        if let Some(p) = self.all.iter_mut().find(|p| p.s.tag == tag) { p.born = now; p.s = Speck { hold: false, life: seconds, fade_in: 0.0, tag: Tag::None, size: (p.s.size.1, p.s.size.1), color: (Color::WHITE, Color::WHITE.alpha(0.0)), ..p.s }; }
    }
    /// Says where the ones with a tag ended.
    pub fn tick(&mut self, dt: f32, seen: Option<Seen>) -> Vec<Speck> {
        self.clock += dt;
        self.odd = !self.odd;
        let (middle, half) = seen.unwrap_or(ALL);
        let (mut i, mut ended) = (0, Vec::new());
        while i < self.all.len() {
            let p = &mut self.all[i];
            let age = self.clock - p.born;
            let k = age / p.s.life.max(0.01);
            if k >= 1.0 && !p.s.hold {
                // the order decides which one is the oldest
                let p = self.all.remove(i);
                if p.s.tag != Tag::None { ended.push(p.s); }
                self.put_away(p);
                continue;
            }
            let s = &mut p.s;
            s.vel.y -= s.grav * dt;
            if s.drag > 0.0 { s.vel = s.vel * (1.0 - s.drag * dt).max(0.0); }
            s.at = s.at + s.vel * dt;
            s.turn += s.spin * dt;
            i += 1;
            let reach = s.size.0.max(s.size.1) * s.wide.max(1.0) * 0.75 + 0.4;
            let on = (s.at.x - middle.x).abs() < half.x + reach && (s.at.y - middle.y).abs() < half.y + reach;
            if !on && !p.on { continue; }
            // the root of all of them goes with the ship
            if !p.r.alive() { continue; }
            let back = on && !p.on;
            if p.on != on { p.on = on; p.r.set_enabled(on); }
            let look = back || p.s.life <= SLOW || p.odd == self.odd;
            if on && (look || p.s.vel.sqr_magnitude() > CREEPS * CREEPS) { p.show(self.place, k.min(1.0), age, look); }
        }
        ended
    }
}
impl Live {
    /// `look`: colour, size and angle, too.
    fn show(&mut self, place: Where, k: f32, age: f32, look: bool) {
        let s = &self.s;
        let size = s.size.0 + (s.size.1 - s.size.0) * k;
        let mut c = s.color.0.lerp(s.color.1, k);
        if s.fade_in > 0.0 { c.a *= (age / s.fade_in).clamp(0.0, 1.0); }
        if s.flicker > 0.0 { let t = self.born + age; c.a *= 1.0 - s.flicker * noise(t * 11.0, self.born * 3.7); }
        let z = match place {
            Where::World => if s.ground { (s.at.y + size * 0.4) / 1000.0 + 0.002 } else { ABOVE },
            Where::Window { middle, half } => {
                let edge = (half.x - (s.at.x - middle.x).abs()).min(half.y - (s.at.y - middle.y).abs());
                c.a *= ((edge - 0.35 * size + 0.2) / 0.15).clamp(0.0, 1.0);
                s.order as f32 * -0.01
            }
        };
        let at = s.at.xy0().with_z(z);
        if look {
            if self.color != c { self.color = c; self.r.set_color(c); }
            let scale = v2(size * s.wide, size);
            if self.scale != scale { self.scale = scale; self.t.set_localScale(scale.xy0().with_z(1.0)); }
            let turn = if s.along && s.vel.sqr_magnitude() > 1e-4 { angle(s.vel) } else { s.turn };
            if self.turn != turn {
                self.turn = turn;
                // the root in the world stands at zero: one call for both
                if place == Where::World { self.at = at; self.t.SetPositionAndRotation(at, Quaternion::euler_z(turn)); } else { self.t.set_localRotation(Quaternion::euler_z(turn)); }
            }
        }
        if self.at != at { self.at = at; self.t.set_localPosition(at); }
    }
}
