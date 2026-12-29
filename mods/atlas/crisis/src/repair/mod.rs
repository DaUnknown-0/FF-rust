//! The repair windows. All have a field in a frame, a meter on the right that says how good one is, and the bar of the crisis below. While the meter
//! is high enough, one works at the station.
use crate::{paint::Pic::{self, *}, specks::{Speck, Specks, Where}, tools::*};
use atlas_base::prelude::*;
pub use games::Input;

mod balance;
mod cold;
mod engine;
mod guns;
mod lava;
mod power;
pub use {balance::{Level, Rope}, cold::{Heater, Vane}, engine::{Leaks, Spark}, guns::{Shield, Turret}, lava::{Hose, Valves}, power::{Fuses, Wave}};

/// Middle of the field, and half its size.
pub const C: Vector2 = v2(-0.35, -0.15);
pub const HW: f32 = 2.65;
pub const HH: f32 = 1.6;
pub const NO: Vector2 = Vector2::ZERO;
pub const STEEL: (Color, Color) = (rgb(0.72, 0.75, 0.8), rgb(0.33, 0.35, 0.41));
pub const fn rgb(r: f32, g: f32, b: f32) -> Color { Color::rgb(r, g, b) }
pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Color { Color::new(r, g, b, a) }
pub fn within(p: Vector2) -> bool { kit::within(p, C, v2(HW, HH)) }
/// Somewhere in the field, so far from its edges.
pub fn somewhere(x: f32, y: f32) -> Vector2 { C + v2(roll(x - HW, HW - x), roll(y - HH, HH - y)) }

pub fn pic(on: &Thing, p: Pic, at: Vector2, size: f32, color: Color, order: i32) -> Thing { stretched(on, p, at, v2(size, size), color, order) }
pub fn stretched(on: &Thing, p: Pic, at: Vector2, size: Vector2, color: Color, order: i32) -> Thing { Thing::new(on.object(), p.get(), at, order, size, color) }
pub fn rect(on: &Thing, at: Vector2, size: Vector2, color: Color, order: i32) -> Thing { stretched(on, Solid, at, size, color, order) }
/// A sheet of metal with round corners, brighter at the top.
pub fn plate(on: &Thing, at: Vector2, (w, h, r): (f32, f32, f32), (top, bottom): (Color, Color), order: i32) -> Thing { pic(on, Plate { w, h, r, top, bottom }, at, 1.0, Color::WHITE, order) }
/// One that reaches from edge to edge of the field.
pub fn beam(on: &Thing, y: f32, h: f32, colors: (Color, Color), order: i32) -> Thing { plate(on, v2(C.x, y), (HW * 2.0 + 0.18, h, 0.02), colors, order) }
pub fn bit(p: Pic, at: Vector2, vel: Vector2, life: f32, size: (f32, f32), color: (Color, Color), order: i32) -> Speck { Speck { order, ..Speck::new(p, at, vel, life, size, color) } }
/// So bright `since` a moment, gone after `lasts` seconds.
pub fn flash(t: f32, since: f32, lasts: f32) -> f32 { (1.0 - (t - since) / lasts).clamp(0.0, 1.0) }
/// It gets harder in the first half minute.
pub fn harder(t: f32, by: f32) -> f32 { lerp(1.0, by, t / 30.0) }

pub struct Desk {
    /// Everything in the frame hangs here, it can shake.
    pub f: Thing, pub specks: Specks,
    /// Seconds since it was opened, what the meter shows (0 to 1), seconds it still shakes.
    pub t: f32, pub value: f32, pub shake: f32,
    enough: f32, grace: f32, fill: Thing, cap: Thing, says: Say, bar: Bar,
}
const X: f32 = 2.78;
const Y0: f32 = -1.45;
const H: f32 = 2.8;
const W: f32 = 0.24;
impl Desk {
    fn new(k: &Kit, (label, enough): (&str, f32), title: &str) -> Desk {
        let root = Thing::of_object(k.root.get());
        k.sprite(k.root.get(), link::which().panel.filter(|p| k.has(p)).unwrap_or("task_steel_panel.png"), NO, 0);
        k.text(k.root.get(), v2(0.0, 2.0), title, 2.1, Color::WHITE, 6);
        let middle = v2(X, Y0 + H / 2.0);
        plate(&root, middle, (W + 0.2, H + 0.2, 0.08), (rgb(0.2, 0.23, 0.28), rgb(0.11, 0.12, 0.16)), 3);
        rect(&root, middle, v2(W, H), rgb(0.03, 0.04, 0.06), 4);
        let fill = rect(&root, v2(X, Y0), v2(W, 0.01), Color::WHITE, 5);
        let cap = rect(&root, v2(X, Y0), v2(W, 0.04), Color::WHITE, 6);
        rect(&root, middle - v2(W * 0.28, 0.0), v2(W * 0.16, H), Color::WHITE.alpha(0.1), 6);
        for i in 1..10 { rect(&root, v2(X + W / 2.0 - 0.04, Y0 + H * i as f32 / 10.0), v2(0.08, 0.015), Color::WHITE.alpha(0.35), 7); }
        rect(&root, v2(X, Y0 + H * enough), v2(W + 0.26, 0.035), Color::WHITE, 8);
        k.text(k.root.get(), v2(X, Y0 - 0.22), label, 0.95, rgb(0.8, 0.8, 0.85), 8);
        let says = Say::new(k.text(k.root.get(), v2(C.x, 1.76), "", 1.3, Color::WHITE, 6));
        let bar = Bar::new(k, rgb(0.45, 0.75, 0.95));
        let f = Thing::node(k.root.get(), NO);
        pic(&root, Frame { w: HW * 2.0, h: HH * 2.0, t: 0.17 }, C, 1.0, Color::WHITE, 17);
        let specks = Specks::new(f.object(), Where::Window { middle: C, half: v2(HW, HH) });
        Desk { f, specks, t: 0.0, value: 0.0, shake: 0.0, enough, grace: 0.0, fill, cap, says, bar }
    }
    pub fn back(&self, top: Color, bottom: Color) { plate(&self.f, C, (HW * 2.0 + 0.18, HH * 2.0 + 0.18, 0.02), (top, bottom), 2); }
    /// Night sky on a screen.
    fn space(&self, k: &Kit) {
        pic(&self.f, Stars(HW * 2.0 + 0.18), C, 1.0, Color::WHITE, 2);
        stretched(&Thing::of_object(k.root.get()), Scan(HH * 2.0), C, v2(HW * 2.0 / 0.125, 1.0), Color::WHITE, 16);
        for _ in 0..46 { let b = roll(0.35, 1.0); pic(&self.f, Soft, somewhere(0.1, 0.1), roll(0.04, 0.1), rgba(0.8 + 0.2 * b, 0.85, 1.0, b), 3); }
    }
    pub fn high(&self) -> bool { self.value >= self.enough }
    pub fn fill(&mut self, by: f32) { self.value = (self.value + by).clamp(0.0, 1.0); }
    /// It works right now, and what stands above the field.
    fn tick(&mut self, dt: f32, on: bool, says: &'static str) {
        self.shake -= dt;
        self.f.at(if self.shake > 0.0 { inside() * (0.07 * (self.shake / 0.3).min(1.0)) } else { NO });
        self.specks.tick(dt, None);
        self.grace = if on { 0.3 } else { self.grace - dt };
        link::input(link::LEVER, self.grace > 0.0);
        let (h, c) = ((H * self.value.clamp(0.0, 1.0)).max(0.01), if on { rgb(0.36, 0.82, 0.46) } else { rgb(1.0, 0.58, 0.22) });
        self.fill.wide(v2(W, h)).at(v2(X, Y0 + h / 2.0)).color(c);
        self.cap.at(v2(X, Y0 + h - 0.02)).color(c.lerp(Color::WHITE, 0.6));
        self.says.words(says);
        self.says.color(if on { RIGHT } else { NOT_YET });
        let s = link::now();
        let n = [s.level.round() as i32, s.left.ceil() as i32];
        self.bar.show(1.0 - s.level / 100.0, n, || format!("{} {}%", link::which().bar, n[0]) + &if n[1] > 0 { format!("     {}s", n[1]) } else { String::new() });
    }
}

/// What is different in every window.
pub trait Part: Sized + 'static {
    /// Word below the meter, and from where on it is enough.
    const METER: (&'static str, f32);
    /// Of the second station of a crisis.
    const SECOND: bool = false;
    fn build(k: &Kit, d: &mut Desk) -> Self;
    /// Does it work right now, and what stands above the field?
    fn tick(&mut self, k: &Kit, d: &mut Desk, i: Input) -> (bool, &'static str);
    #[cfg(feature = "play")]
    fn play(&mut self, d: &Desk, dt: f32) -> (Vector2, bool);
}
struct Window<P> { on: Option<(Desk, P)>, leave: bool }
pub fn window<P: Part>(_: i32) -> Box<dyn Mechanic> { Box::new(Window::<P> { on: None, leave: false }) }
impl<P> Drop for Window<P> { fn drop(&mut self) { link::input(link::LEVER, false); } }
impl<P: Part> Mechanic for Window<P> {
    fn build(&mut self, k: &Kit) {
        let w = link::which();
        let mut d = Desk::new(k, P::METER, if P::SECOND { w.crank.title } else { w.lever.title });
        let mut p = P::build(k, &mut d);
        // the first picture is complete already
        let (_, says) = p.tick(k, &mut d, Input { at: v2(99.0, 99.0), ..Default::default() });
        d.tick(0.0, false, says);
        self.on = Some((d, p));
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        if self.leave || !link::now().active { link::input(link::LEVER, false); self.leave = true; return; }
        let Some((d, p)) = &mut self.on else { return };
        d.t += i.dt;
        let (on, says) = p.tick(k, d, i);
        d.tick(i.dt, on, says);
    }
    fn progress(&self) -> f32 { 1.0 - link::now().level / 100.0 }
    /// It ends when the crisis does.
    fn done(&self) -> bool { false }
    fn leave(&self) -> bool { self.leave }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) { match &mut self.on { Some((d, p)) => p.play(d, dt), None => (C, false) } }
}
/// A sheet of dots over the field: ice, darkness.
pub struct Sheet { t: Gc<Texture2D>, s: Gc<Sprite> }
impl Drop for Sheet { fn drop(&mut self) { for o in [self.s.up(), self.t.up()] as [UObject; 2] { if o.alive() { UObject::Destroy(o); } } } }
impl Sheet {
    pub const W: usize = 53;
    pub const H: usize = 32;
    /// Size of a dot.
    pub const STEP: f32 = HW * 2.0 / Sheet::W as f32;
    pub fn new(d: &Desk, order: i32) -> Sheet {
        let t = Texture2D::new_Int32_Int32_TextureFormat_Int32_Boolean(Sheet::W as i32, Sheet::H as i32, TextureFormat::RGBA32, 1, false);
        t.set_filterMode(FilterMode::Bilinear);
        t.set_wrapMode(TextureWrapMode::Clamp);
        let s = art::cut(t, art::whole(t), v2(0.5, 0.5), 1.0 / Sheet::STEP);
        Thing::new(d.f.object(), s, C, order, Vector2::ONE, Color::WHITE);
        Sheet { t: Gc::new(t), s: Gc::new(s) }
    }
    pub fn place(x: usize, y: usize) -> Vector2 { v2(C.x - HW + (x as f32 + 0.5) * Sheet::STEP, C.y - HH + (y as f32 + 0.5) * Sheet::STEP) }
    pub fn paint(&self, mut dot: impl FnMut(usize, usize) -> [u8; 4]) {
        let Some(px) = self.t.live().and_then(dots) else { return };
        for y in 0..Sheet::H { for x in 0..Sheet::W { px[y * Sheet::W + x] = dot(x, y); } }
        self.t.Apply_Boolean_Boolean(false, false);
    }
}
