//! What happens around the player while a crisis runs: smoke and sparks at the engines, meteors, gusts, lava, dust from the ceiling. Only a picture:
//! everybody sees his own.
use crate::kinds::{Fx, Kind, KINDS};
use crate::{crisis, paint::{self, Pic}, screen, specks::*, tools::*};
use atlas_base::prelude::*;

/// Behind the overlays of the screen, in front of everything in the world.
const SCREEN: f32 = -0.95;
#[derive(Default)]
struct State {
    root: Gc<GameObject>, specks: Option<Specks>,
    /// A sheet over the screen, a second one, and the flicker of the night.
    sheet: Thing, second: Thing, flicker: Thing,
    next: [f32; 2], until: f32, roll: f32, craters: u8,
}
static S: MainCell<RefCell<Option<State>>> = MainCell::new(RefCell::new(None));
/// The camera jumps: how much, until when.
static KICK: MainCell<Cell<(f32, f32)>> = MainCell::new(Cell::new((0.0, 0.0)));

fn bump(amount: f32, seconds: f32) { let (t, (old, until)) = (engine::time(), KICK.get()); KICK.set((if t < until { amount.max(old) } else { amount }, t + seconds)); }
/// How much the camera shakes because of it.
pub fn kick(t: f32) -> f32 { let (amount, until) = KICK.get(); if t < until { amount * ((until - t) / 0.4 + 0.3) } else { 0.0 } }

struct View { at: Vector2, half: Vector2, camera: Camera }
fn view() -> Option<View> { let c = Camera::main().live()?; let h = c.orthographicSize(); Some(View { at: c.transform().position().xy(), half: v2(h * c.aspect(), h), camera: c }) }
/// Somebody at the cameras sees the whole map.
fn cameras() -> bool { Minigame::Instance().live().is_some_and(|m| m.is::<SurveillanceMinigame>() || m.is::<PlanetSurveillanceMinigame>() || m.is::<FungleSurveillanceMinigame>()) }
impl View { /** On the screen, or this far beside it. */ fn near(&self, p: Vector2, beside: f32) -> bool { cameras() || ((p.x - self.at.x).abs() < self.half.x + beside && (p.y - self.at.y).abs() < self.half.y + beside) } }
fn me(v: &View) -> Vector2 { now::me().map_or(v.at, |m| m.transform().position().xy()) }
fn rgba(r: f32, g: f32, b: f32, a: f32) -> Color { Color::new(r, g, b, a) }

impl State {
    fn add(&mut self, s: Speck) { if let Some(l) = &mut self.specks { l.add(s); } }
    fn sparks(&mut self, at: Vector2, n: usize, speed: f32, hot: Color, size: f32) {
        for _ in 0..n {
            let vel = way() * roll(speed * 0.5, speed) + v2(0.0, roll(0.5, 2.0));
            self.add(Speck { along: true, wide: 2.6, grav: 7.0, drag: 1.5, ..Speck::new(Pic::Streak, at, vel, roll(0.3, 0.6), (size, size * 0.4), (hot, rgba(1.0, 0.25, 0.05, 0.0))) });
        }
    }
    fn smoke(&mut self, at: Vector2, vel: Vector2, life: f32, size: (f32, f32), dark: f32, alpha: f32) {
        let c = (rgba(dark, dark, dark * 1.05, alpha), rgba(dark + 0.15, dark + 0.15, dark + 0.17, 0.0));
        self.add(Speck { spin: roll(-30.0, 30.0), drag: 0.4, fade_in: 0.15, ..Speck::new(Pic::Smoke(pick(3) as u8), at, vel, life, size, c) });
    }
    fn ember(&mut self, at: Vector2) { self.add(Speck { flicker: 0.6, ..Speck::new(Pic::Soft, at, v2(roll(-0.4, 0.4), roll(0.6, 1.4)), roll(1.4, 2.6), (roll(0.12, 0.2), 0.04), (rgba(1.0, roll(0.55, 0.85), 0.2, 1.0), rgba(1.0, 0.2, 0.0, 0.0))) }); }
    /// A picture as big as the screen.
    fn quad(&self, name: &str, s: Sprite) -> Thing {
        let o = place::child(self.root.get(), name, place::EFFECTS);
        o.transform().set_localPosition(v3(0.0, 0.0, SCREEN));
        let r = o.add::<SpriteRenderer>();
        r.set_sprite(s);
        Thing::of(r)
    }
}
/// So big that it covers `margin` times the screen.
fn cover(v: &View, wide: f32, high: f32, margin: f32) -> Vector2 { v2(v.half.x * 2.0 * margin / wide, v.half.y * 2.0 * margin / high) }

pub fn begin(_: &'static Kind) {
    end();
    let o = GameObject::new_String("Atlas_VCrisisFx");
    o.set_layer(place::EFFECTS);
    *S.borrow_mut() = Some(State { root: Gc::new(o), specks: Some(Specks::new(o, Where::World)), ..Default::default() });
}
pub fn end() {
    KICK.set((0.0, 0.0));
    let Some(s) = S.take() else { return };
    if s.root.alive() { UObject::Destroy(s.root.get()); }
    s.flicker.destroy();
    if s.roll != 0.0 { if let Some(c) = Camera::main().live() { c.transform().set_localRotation(Quaternion::IDENTITY); } }
}
pub fn count() -> usize { S.borrow().as_ref().and_then(|s| s.specks.as_ref()).map_or(0, |l| l.len()) }
/// The night flickers: a sheet that hangs on it.
pub fn flicker_on(night: GameObject, wide: f32) {
    let Some(s) = &mut *S.borrow_mut() else { return };
    let o = place::child(night, "Atlas_VCrisisDarkFlicker", night.layer());
    o.transform().set_localPosition(v3(0.0, 0.0, -0.01));
    o.transform().set_localScale(v3(wide, wide, 1.0));
    let r = o.add::<SpriteRenderer>();
    r.set_sprite(Pic::Solid.get());
    r.set_color(Color::CLEAR);
    s.flicker = Thing::of(r);
}

pub fn tick(k: &'static Kind, dt: f32, t: f32, meeting: bool) {
    let Some(v) = view() else { return };
    let (out, dark) = (k.fx == Fx::Blizzard && screen::outside(), k.fx == Fx::Blackout && screen::is_dark());
    let hits = {
        let mut all = S.borrow_mut();
        let Some(s) = &mut *all else { return };
        if !s.root.alive() { return; }
        if s.root.activeSelf() == meeting { s.root.SetActive(!meeting); }
        let mut roll = 0.0;
        if !meeting {
            let lv = crisis::level();
            match k.fx {
                Fx::Engine => s.engine(&v, dt, t, lv),
                Fx::Meteor => s.meteor(&v, t, lv),
                Fx::Blizzard => s.blizzard(&v, dt, t, out),
                Fx::Lava => s.lava(&v, dt, t, lv),
                Fx::Turbulence => roll = s.turbulence(&v, dt, t, lv),
                Fx::Blackout => s.blackout(&v, dark, t),
                Fx::Comms => s.comms(&v, t),
            }
        }
        if calm::on() { roll = 0.0; }
        if s.roll != roll { s.roll = roll; v.camera.transform().set_localRotation(Quaternion::euler_z(roll)); }
        if meeting { return; }
        let hits: Vec<Speck> = s.specks.as_mut().map(|l| l.tick(dt, (!cameras()).then_some((v.at, v.half)))).unwrap_or_default().into_iter().filter(|p| p.tag == Tag::Meteor).collect();
        for h in &hits { s.impact(h.at, h.size.0, &v); }
        hits
    };
    for h in hits { screen::impact(h.at - v.at); }
}

impl State {
    fn engine(&mut self, v: &View, dt: f32, t: f32, lv: f32) {
        for at in crisis::place().map_or(&[][..], |p| p.stations) {
            // smoke that is not seen before it is gone
            if !v.near(*at, 6.0) { continue; }
            let nozzle = *at + v2(-0.7, 0.6);
            if chance(dt * (8.0 + 12.0 * lv)) {
                self.smoke(*at + v2(roll(-0.9, 0.9), roll(0.3, 0.7)), v2(roll(-0.8, -0.2), roll(0.3, 0.8)), roll(2.4, 3.6), (roll(0.7, 1.0), roll(2.6, 3.6)), roll(0.32, 0.48), 0.85);
            }
            if chance(dt * (0.8 + 1.6 * lv)) {
                self.sparks(nozzle + v2(roll(-0.3, 0.3), roll(-0.3, 0.3)), 6 + pick(6), 5.0, Color::rgb(1.0, 0.9, 0.45), 0.32);
                if me(v).distance(nozzle) < 6.0 { POP.play(0.25); }
            }
            if chance(dt * 6.0) {
                self.add(Speck { flicker: 0.5, ..Speck::new(Pic::Soft, nozzle + v2(roll(-0.2, 0.1), roll(-0.25, 0.25)), v2(roll(-2.6, -1.4), roll(-0.2, 0.3)), roll(0.25, 0.45), (roll(0.6, 0.9), 0.15), (rgba(1.0, 0.6, 0.15, 0.85), rgba(0.9, 0.15, 0.02, 0.0))) });
            }
        }
        // now and then the lights of the whole ship fail for a moment
        if !self.sheet.alive() { self.sheet = self.quad("Atlas_VCrisisDim", Pic::Solid.get()); }
        if t >= self.next[0] { self.next[0] = t + roll(1.6, 4.5) * (1.3 - lv * 0.6); self.until = t + roll(0.12, 0.35); }
        let on = t < self.until && !calm::on();
        self.sheet.show(on);
        if on { self.sheet.at(v.at).wide(cover(v, 1.0, 1.0, 1.3)).color(rgba(0.02, 0.01, 0.0, (if (t * 23.0).fract() < 0.55 { 0.55 } else { 0.2 }) * (0.6 + 0.4 * lv))); }
    }
    fn meteor(&mut self, v: &View, t: f32, lv: f32) {
        if t >= self.next[0] {
            self.next[0] = t + roll(0.9, 2.4) * (1.25 - lv * 0.5);
            let to = me(v) + v2(roll(-4.8, 4.8), roll(-2.6, 2.6));
            let (from, flight, size) = (to + v2(roll(5.0, 8.0), roll(6.0, 8.0)), roll(0.5, 0.75), roll(0.35, 0.6));
            self.add(Speck { spin: roll(-400.0, 400.0), tag: Tag::Meteor, ..Speck::new(Pic::Rock, from, (to - from) * (1.0 / flight), flight, (size, size * 0.85), (Color::WHITE, Color::WHITE)) });
        }
        let rocks: Vec<(Vector2, Vector2, f32)> = self.specks.iter_mut().flat_map(|l| l.tagged(|t| t == Tag::Meteor)).map(|p| (p.at, p.vel, p.size.0)).collect();
        for (at, vel, size) in rocks {
            self.add(Speck { flicker: 0.3, ..Speck::new(Pic::Soft, at + way() * 0.08, vel * -0.05, roll(0.2, 0.35), (size * 1.5, 0.1), (rgba(1.0, 0.75, 0.3, 0.9), rgba(1.0, 0.2, 0.02, 0.0))) });
            if chance(0.5) { self.smoke(at, vel * -0.03 + way() * 0.2, roll(0.8, 1.3), (0.3, 1.0), 0.22, 0.55); }
        }
    }
    fn impact(&mut self, at: Vector2, size: f32, v: &View) {
        self.add(Speck { ground: true, hold: true, fade_in: 0.1, tag: Tag::Crater, ..Speck::new(Pic::Scorch(pick(2) as u8), at, Vector2::ZERO, 0.25, (size * 2.6, size * 3.4), (Color::WHITE, Color::WHITE)) });
        if self.craters < 24 { self.craters += 1; } else if let Some(l) = &mut self.specks { l.release(Tag::Crater, 1.5); }
        self.sparks(at, 16, 7.0, Color::rgb(1.0, 0.92, 0.55), 0.38);
        for _ in 0..6 { self.smoke(at + way() * 0.3, way() * roll(0.4, 1.2) + v2(0.0, 0.4), roll(1.2, 2.2), (0.5, 1.8), 0.2, 0.75); }
        self.add(Speck::new(Pic::Soft, at, Vector2::ZERO, 0.4, (size * 5.0, size * 7.0), (rgba(1.0, 0.85, 0.5, if calm::on() { 0.3 } else { 0.95 }), rgba(1.0, 0.4, 0.05, 0.0))));
        let far = me(v).distance(at) / 6.0;
        BOOM.play(lerp(0.6, 0.25, far));
        bump(lerp(0.16, 0.05, far), 0.4);
    }
    fn blizzard(&mut self, v: &View, dt: f32, t: f32, out: bool) {
        let k = if out { 1.0 } else { 0.3 };
        if !self.sheet.alive() { self.sheet = self.quad("Atlas_VCrisisFrost", Pic::Frost.get()); }
        if t >= self.next[0] { self.next[0] = t + roll(3.0, 7.0); self.until = t + 2.4; }
        let gust = if t < self.until { (core::f32::consts::PI * (1.0 - (self.until - t) / 2.4)).sin() } else { 0.0 };
        self.sheet.at(v.at).wide(cover(v, 16.0, 9.0, 1.12)).color(rgba(0.86, 0.94, 1.0, (0.55 + 0.25 * gust) * k));
        let (hw, hh) = (v.half.x + 1.0, v.half.y + 0.5);
        for _ in 0..((if out { 40.0 } else { 6.0 }) * (1.0 + 1.5 * gust) * dt + unit()) as usize {
            let size = roll(0.35, 0.7);
            self.add(Speck { along: true, wide: 3.2, ..Speck::new(Pic::Streak, v.at + v2(roll(-hw, hw + 3.0), roll(-hh, hh)), v2(roll(-14.0, -9.0), roll(-3.5, -1.5)), roll(0.3, 0.6), (size, size), (Color::WHITE.alpha(roll(0.25, 0.5) * k), Color::WHITE.alpha(0.0))) });
        }
    }
    fn lava(&mut self, v: &View, dt: f32, t: f32, lv: f32) {
        let is_pool = |t| matches!(t, Tag::Pool(_));
        if self.next[1] == 0.0 {
            self.next[1] = 1.0;
            for (n, at) in crisis::place().map_or(&[][..], |p| p.stations).iter().enumerate() {
                for i in 0..2 {
                    let p = *at + v2((if i == 0 { -1.0 } else { 1.0 }) * roll(1.4, 2.2), roll(-1.6, -0.9));
                    self.add(Speck { ground: true, hold: true, fade_in: 1.0, turn: 0.0, tag: Tag::Pool((n * 2 + i) as u8), ..Speck::new(Pic::Lava(i as u8), p, Vector2::ZERO, 0.6, (1.0, 1.0), (Color::WHITE, Color::WHITE)) });
                }
            }
        }
        let mut embers = Vec::new();
        for p in self.specks.iter_mut().flat_map(|l| l.tagged(is_pool)) {
            let Tag::Pool(i) = p.tag else { continue };
            let i = i as f32;
            let s = (0.6 + 1.2 * lv) * (0.85 + 0.2 * (i % 2.0)) * (1.0 + 0.04 * (t * 1.3 + i).sin());
            let glow = 0.85 + 0.15 * (t * 2.2 + i * 1.7).sin();
            p.size = (s, s);
            p.color = (Color::rgb(glow, glow, glow), Color::rgb(glow, glow, glow));
            if chance(dt * 2.0) && v.near(p.at, 2.0) { embers.push(p.at + way() * (s * 0.3)); }
        }
        for e in embers { self.ember(e); }
        if t >= self.next[0] {
            self.next[0] = t + roll(1.8, 4.0) * (1.3 - lv * 0.6);
            let at = me(v) + v2(roll(-4.5, 4.5), roll(-2.6, 2.6));
            self.add(Speck { ground: true, fade_in: 0.8, ..Speck::new(Pic::Crack(pick(3) as u8), at, Vector2::ZERO, roll(7.0, 11.0), (roll(1.2, 1.8), roll(2.0, 2.8)), (Color::WHITE, rgba(1.0, 0.6, 0.4, 0.0))) });
            self.smoke(at, v2(0.0, 0.6), 1.6, (0.4, 1.4), 0.3, 0.45);
        }
        if chance(dt * (10.0 + 14.0 * lv)) { self.ember(v.at + v2(roll(-6.5, 6.5), roll(-4.0, 3.0))); }
    }
    /// How far the ship leans, in degrees.
    fn turbulence(&mut self, v: &View, dt: f32, t: f32, lv: f32) -> f32 {
        let mut lean = (1.4 + 1.8 * lv) * (0.7 * (t * 0.85).sin() + 0.6 * (noise(t * 0.5, 7.3) - 0.5));
        if t < self.until { lean += 1.6 * ((t - (self.until - 0.6)) * 18.0).sin() * ((self.until - t) / 0.6); }
        if t >= self.next[0] {
            self.next[0] = t + roll(3.5, 7.5) * (1.3 - lv * 0.5);
            self.until = t + 0.6;
            bump(0.14 + 0.1 * lv, 0.5);
            CREAK.play(0.5);
            for i in 0..26 {
                let (at, vel, life, size, grav) = (v.at + v2(roll(-v.half.x, v.half.x), v.half.y + roll(-0.5, 0.8)), v2(roll(-0.5, 0.5), roll(-1.0, 0.0)), roll(1.2, 2.0), roll(0.06, 0.14), roll(3.0, 6.0));
                let s = Speck { grav, ..Speck::new(Pic::Soft, at, vel, life, (size, size), (rgba(0.75, 0.68, 0.55, 0.95), rgba(0.6, 0.55, 0.45, 0.0))) };
                let stone = Color::rgb(0.55, 0.5, 0.45);
                self.add(if i % 4 == 0 { Speck { pic: Pic::Rock, color: (stone, stone), spin: roll(-300.0, 300.0), ..s } } else { s });
            }
            for _ in 0..4 { self.smoke(v.at + v2(roll(-v.half.x, v.half.x), v.half.y - roll(0.0, 0.6)), v2(roll(-0.3, 0.3), -0.6), 2.2, (0.8, 2.4), 0.65, 0.35); }
        }
        if chance(dt * 14.0) {
            let c = rgba(0.9, 0.85, 0.75, 0.5);
            self.add(Speck { fade_in: 0.6, ..Speck::new(Pic::Soft, v.at + v2(roll(-7.0, 7.0), roll(-4.0, 4.0)), v2(-lean * 0.35, roll(-0.15, 0.1)), roll(2.0, 3.5), (0.07, 0.07), (c, c.alpha(0.0))) });
        }
        lean
    }
    fn blackout(&mut self, v: &View, dark: bool, t: f32) {
        if let Some(at) = crisis::place().and_then(|p| p.stations.first()).filter(|at| t >= self.next[1] && v.near(**at, 2.0)) {
            self.next[1] = t + roll(0.7, 2.0);
            self.sparks(*at + v2(roll(-0.3, 0.3), roll(0.2, 0.8)), 5 + pick(6), 4.0, Color::rgb(0.75, 0.9, 1.0), 0.32);
            self.add(Speck::new(Pic::Soft, *at + v2(0.0, 0.5), Vector2::ZERO, 0.15, (1.6, 2.0), (rgba(0.8, 0.9, 1.0, 0.8), rgba(0.6, 0.8, 1.0, 0.0))));
        }
        if !dark || !self.flicker.alive() { return; }
        if t >= self.next[0] { self.next[0] = t + roll(2.5, 6.5); self.until = t + roll(0.2, 0.6); }
        let on = t < self.until && !calm::on();
        self.flicker.show(on);
        if on { self.flicker.color(Color::BLACK.alpha(if noise(t * 30.0, 1.7) > 0.45 { 0.92 } else { 0.35 })); }
    }
    fn comms(&mut self, v: &View, t: f32) {
        if let Some(at) = crisis::place().and_then(|p| p.stations.first()).filter(|at| t >= self.next[1] && v.near(**at, 2.0)) {
            self.next[1] = t + roll(1.0, 2.5);
            self.sparks(*at + v2(roll(-0.3, 0.3), roll(0.2, 0.8)), 4 + pick(5), 3.5, Color::rgb(0.55, 1.0, 0.75), 0.32);
        }
        // a bright line runs down the picture, and now and then it is only noise
        if !self.second.alive() { self.second = self.quad("Atlas_VCrisisScanBand", Pic::Band.get()); }
        let y = v.half.y * 1.2 - (t * 1.7).rem_euclid(v.half.y * 2.4);
        self.second.at(v.at + v2(0.0, y)).wide(v2(cover(v, 1.0, 1.0, 1.15).x, 0.12)).color(rgba(0.8, 1.0, 0.9, 0.10 + 0.06 * noise(t * 6.0, 0.2)));
        if t >= self.next[0] {
            self.next[0] = t + roll(2.2, 5.5);
            self.until = t + roll(0.15, 0.45);
            WHOOSH.play(0.18);
            if !self.sheet.alive() {
                let p = screen::picture("fx_vc_noise.png", screen::NOISE);
                if p.alive() {
                    self.sheet = self.quad("Atlas_VCrisisStatic", p);
                    let r = self.sheet.object().get::<SpriteRenderer>();
                    r.set_drawMode(SpriteDrawMode::Tiled);
                    r.set_size(v2(18.0, 11.0));
                }
            }
        }
        if !self.sheet.alive() { return; }
        let on = t < self.until && !calm::on();
        self.sheet.show(on);
        if on { self.sheet.at(v.at + v2(roll(-1.0, 1.0), roll(-1.0, 1.0))).color(Color::WHITE.alpha(roll(0.25, 0.45))); }
    }
}

// ---------------------------------------------------------------------------------------------- before it begins

/// What the crises of this round will need: pictures are drawn on another thread, files are opened one by one, half a second apart.
struct Ready { mask: Cell<u16>, files: RefCell<Vec<(&'static str, f32)>>, at: Cell<f32> }
static R: MainCell<Ready> = MainCell::new(Ready { mask: Cell::new(0), files: RefCell::new(Vec::new()), at: Cell::new(0.0) });
pub fn prepare(mask: u16, t: f32) {
    if R.mask.replace(mask) != mask {
        R.at.set(t + 1.0);
        let (mut pics, mut files) = (Vec::new(), Vec::new());
        for k in KINDS.iter().filter(|k| mask >> k.id & 1 != 0) {
            if let Some(c) = k.start { c.warm(); }
            let smoke = [Pic::Smoke(0), Pic::Smoke(1), Pic::Smoke(2), Pic::Soft];
            match k.fx {
                Fx::Engine => { pics.extend(smoke); pics.push(Pic::Streak); POP.warm(); }
                Fx::Meteor => { pics.extend(smoke); pics.extend([Pic::Streak, Pic::Rock, Pic::Scorch(0), Pic::Scorch(1)]); files.push(("fx_vc_meteor_flash.png", screen::FLASH)); }
                Fx::Blizzard => { pics.extend([Pic::Streak, Pic::Frost]); files.extend([("fx_vc_snow_far.png", screen::FAR), ("fx_vc_snow_near.png", screen::NEAR)]); }
                Fx::Lava => { pics.extend(smoke); pics.extend([Pic::Lava(0), Pic::Lava(1), Pic::Crack(0), Pic::Crack(1), Pic::Crack(2)]); files.push(("fx_vc_heat.png", screen::HEAT)); }
                Fx::Turbulence => { pics.extend(smoke); pics.push(Pic::Rock); CREAK.warm(); }
                Fx::Blackout => pics.extend([Pic::Soft, Pic::Streak, Pic::Night]),
                Fx::Comms => { pics.extend([Pic::Streak, Pic::Band]); WHOOSH.warm(); files.push(("fx_vc_noise.png", screen::NOISE)); }
            }
        }
        paint::ahead(pics);
        *R.files.borrow_mut() = files;
    }
    if t < R.at.get() { return; }
    let Some((file, wide)) = R.files.borrow_mut().pop() else { return };
    R.at.set(t + 0.5);
    screen::picture(file, wide);
}
pub fn gone() { R.mask.set(0); R.files.take(); }
