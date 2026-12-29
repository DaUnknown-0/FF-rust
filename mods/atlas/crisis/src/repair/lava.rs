//! Lava Flood: keep three pipes below the red line, or spray water on the embers.
use super::*;

const TUBE: f32 = 1.9;
const RED: f32 = 0.8;
const BASE: f32 = C.y - 0.55;
const X: [f32; 3] = [C.x - 1.7, C.x, C.x + 1.7];
const STEAM: (Color, Color) = (rgba(1.0, 1.0, 1.0, 0.6), rgba(1.0, 1.0, 1.0, 0.0));
struct Pipe { p: f32, rate: f32, fluid: Thing, top: Thing, warn: Thing, wheel: Thing }
pub struct Valves { l: [Pipe; 3], swap: f32, burst: f32, held: Option<usize> }
fn wheel(i: usize) -> Vector2 { v2(X[i], C.y - 1.15) }
impl Part for Valves {
    const METER: (&'static str, f32) = ("SAFE", 0.3);
    fn build(_: &Kit, d: &mut Desk) -> Self {
        d.back(rgb(0.22, 0.17, 0.16), rgb(0.1, 0.07, 0.08));
        let f = &d.f;
        beam(f, C.y - 1.15, 0.24, STEEL, 3);
        let l = [0, 1, 2].map(|i| {
            let (x, middle) = (X[i], BASE + TUBE / 2.0);
            plate(f, v2(x, BASE - 0.3), (0.22, 0.5, 0.02), STEEL, 3);
            let warn = stretched(f, Soft, v2(x, middle), v2(1.6, TUBE + 0.9), rgba(1.0, 0.2, 0.1, 0.0), 3);
            plate(f, v2(x, middle), (0.6, TUBE + 0.1, 0.14), (rgb(0.1, 0.11, 0.14), rgb(0.04, 0.04, 0.06)), 4);
            let fluid = rect(f, v2(x, BASE), v2(0.44, 0.01), Color::WHITE, 5);
            let top = pic(f, Soft, v2(x, BASE), 0.7, rgba(1.0, 0.9, 0.5, 0.55), 6);
            rect(f, v2(x - 0.14, middle), v2(0.07, TUBE - 0.15), Color::WHITE.alpha(0.14), 7);
            rect(f, v2(x, BASE + TUBE * RED), v2(0.72, 0.035), rgb(1.0, 0.25, 0.2), 8);
            for y in [BASE + TUBE + 0.05, BASE - 0.05] { plate(f, v2(x, y), (0.82, 0.2, 0.07), STEEL, 8); }
            pic(f, Disc, wheel(i), 0.3, rgb(0.2, 0.21, 0.25), 8);
            Pipe { p: [0.9, 0.75, 0.6][i], rate: [0.12, 0.17, 0.23][i], fluid, top, warn, wheel: pic(f, Wheel, wheel(i), 0.78, rgb(0.95, 0.3, 0.24), 9) }
        });
        Valves { l, swap: 5.0, burst: -9.0, held: None }
    }
    fn tick(&mut self, _: &Kit, d: &mut Desk, i: Input) -> (bool, &'static str) {
        let (dt, t) = (i.dt, d.t);
        self.swap -= dt;
        // now and then another pipe is the quick one
        if self.swap <= 0.0 { self.swap = 6.0; for n in [2, 1] { let k = pick(n + 1); let r = self.l[n].rate; self.l[n].rate = self.l[k].rate; self.l[k].rate = r; } }
        let held = X.iter().rposition(|x| (i.at.x - x).abs() < 0.6).filter(|_| i.down && within(i.at));
        if held.is_some() && held != self.held { WHOOSH.play(0.14); }
        self.held = held;
        let quick = harder(t, 1.25);
        for (n, p) in self.l.iter_mut().enumerate() {
            let top = v2(X[n], BASE + TUBE + 0.2);
            if held == Some(n) {
                p.p = (p.p - 0.75 * dt).max(0.04);
                p.wheel.spin(-320.0 * dt);
                if chance(dt * 28.0) { d.specks.add(bit(Smoke(pick(2) as u8), top + v2(roll(-0.1, 0.1), 0.0), v2(roll(-0.3, 0.3), roll(0.9, 1.6)), 0.55, (0.25, 0.7), STEAM, 10)); }
            } else { p.p += p.rate * quick * dt; }
            if p.p >= 1.0 {
                p.p = 0.45;
                self.burst = t;
                d.shake = 0.35;
                d.value = 0.0;
                for k in 0..10 { d.specks.add(bit(Smoke(k % 2), top, inside() * 1.6 + v2(0.0, 0.6), 0.9, (0.4, 1.3), (Color::WHITE.alpha(0.7), STEAM.1), 12)); }
                d.specks.burst(12, (0.8, 2.6), Speck { grav: 3.0, ..bit(Soft, top, NO, 0.5, (0.15, 0.03), (rgb(1.0, 0.8, 0.3), rgba(1.0, 0.3, 0.1, 0.0)), 12) });
                BOOM.play(0.35);
            }
            let (h, hot, v) = ((TUBE * p.p).max(0.01), p.p >= RED, p.p.clamp(0.0, 1.0));
            let c = rgb(1.0, 0.85, 0.25).lerp(rgb(1.0, 0.25, 0.08), v);
            p.fluid.wide(v2(0.44, h)).at(v2(X[n], BASE + h / 2.0)).color(if hot { c.lerp(Color::WHITE, 0.3 * (t * 12.0).sin().abs()) } else { c });
            p.top.at(v2(X[n], BASE + h));
            p.warn.color(rgba(1.0, 0.2, 0.1, if hot { 0.2 + 0.2 * (t * 8.0).sin().abs() } else { 0.0 }));
        }
        let safe = self.l.iter().all(|p| p.p < RED);
        d.fill(if safe { 0.22 } else { -0.3 } * dt);
        (d.high(), if t - self.burst < 1.2 { "PIPE BURST" } else if d.high() { "PRESSURE STABLE" } else if !safe { "VENT THE RED ONE" } else { "HOLD A VALVE TO VENT" })
    }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Desk, _: f32) -> (Vector2, bool) { (wheel((0..3).max_by(|a, b| self.l[*a].p.total_cmp(&self.l[*b].p)).unwrap_or(0)), true) }
}

const NOZZLE: Vector2 = v2(C.x, C.y - HH + 0.2);
struct Glowing { at: Vector2, heat: f32, body: Thing, glow: Thing, core: Thing }
pub struct Hose { l: Vec<Glowing>, gun: Thing, jet: [Cord; 2], next: f32, flare: f32, sprayed: bool }
impl Hose {
    fn spawn(&mut self, d: &Desk, heat: f32) {
        let Some(at) = (0..10).map(|_| v2(C.x + roll(0.55 - HW, HW - 0.55), roll(NOZZLE.y + 0.85, C.y + HH - 0.5))).find(|p| self.l.iter().all(|o| o.at.distance(*p) >= 0.95)) else { return };
        let glow = pic(&d.f, Soft, at, 1.0, rgba(1.0, 0.4, 0.1, 0.4), 4);
        let body = pic(&d.f, Lava(pick(3) as u8), at, 0.4, Color::WHITE, 5);
        body.turn(roll(0.0, 360.0));
        self.l.push(Glowing { at, heat, body, glow, core: pic(&d.f, Soft, at, 0.4, rgba(1.0, 0.6, 0.2, 0.3), 6) });
    }
}
impl Part for Hose {
    const METER: (&'static str, f32) = ("COOLING", 0.25);
    const SECOND: bool = true;
    fn build(k: &Kit, d: &mut Desk) -> Self {
        d.back(rgb(0.24, 0.19, 0.17), rgb(0.11, 0.09, 0.09));
        let f = &d.f;
        for i in 0..7 { pic(f, Scorch(i % 3), C + v2(roll(-2.2, 2.2), roll(-1.1, 1.2)), roll(0.8, 1.5), rgba(0.3, 0.3, 0.32, 0.4), 3).turn(roll(0.0, 360.0)); }
        let jet = [(rgba(0.5, 0.78, 1.0, 0.85), 0.11, 9), (rgb(0.92, 0.98, 1.0), 0.035, 10)].map(|(c, w, o)| { let l = Cord::new(k, f.object(), c, w, o, 14); l.show(false); l });
        let gun = Thing::node(f.object(), NOZZLE);
        plate(&gun, v2(0.24, 0.0), (0.56, 0.18, 0.06), (rgb(0.85, 0.7, 0.3), rgb(0.5, 0.36, 0.12)), 11);
        pic(f, Disc, NOZZLE, 0.5, rgb(0.45, 0.48, 0.55), 12);
        let mut h = Hose { l: Vec::new(), gun, jet, next: 1.5, flare: -9.0, sprayed: false };
        for _ in 0..2 { h.spawn(d, 0.45); }
        h
    }
    fn tick(&mut self, _: &Kit, d: &mut Desk, i: Input) -> (bool, &'static str) {
        let (dt, t, quick) = (i.dt, d.t, harder(d.t, 1.3));
        let to_ = v2(i.at.x.clamp(C.x - HW + 0.15, C.x + HW - 0.15), i.at.y.clamp(NOZZLE.y + 0.3, C.y + HH - 0.15));
        let aim = (to_ - NOZZLE).normalized();
        self.sprayed |= i.down;
        self.gun.turn(angle(aim));
        for l in &self.jet { l.show(i.down); }
        if i.down {
            let (from, side) = (NOZZLE + aim * 0.5, v2(-aim.y, aim.x));
            let long = from.distance(to_);
            for n in 0..14 {
                let k = n as f32 / 13.0;
                let p = mix(from, to_, k) + side * ((k * 9.0 - t * 22.0).sin() * 0.025 * k) + v2(0.0, (k * core::f32::consts::PI).sin() * long * 0.06);
                for l in &self.jet { l.point(n, p); }
            }
            if chance(dt * 55.0) { d.specks.add(Speck { grav: 2.5, ..bit(Soft, to_, inside() * 1.5 + aim * 0.6, 0.35, (0.13, 0.03), (rgba(0.75, 0.9, 1.0, 0.9), rgba(0.6, 0.8, 1.0, 0.0)), 11) }); }
        }
        self.next -= dt;
        if self.next <= 0.0 { if self.l.len() < 5 { self.spawn(d, 0.3); } self.next = roll(1.4, 2.1) / quick; }
        let (mut out, mut flare, mut n) = (0, false, 0.0);
        let p = &mut d.specks;
        self.l.retain_mut(|e| {
            n += 1.0;
            let size = 0.38 + 0.8 * e.heat;
            let wet = i.down && to_.distance(e.at) < 0.28 + 0.36 * size;
            e.heat += if wet { -1.0 } else { 0.15 * quick } * dt;
            if wet && chance(dt * 26.0) { p.add(bit(Smoke(pick(2) as u8), e.at + inside() * (size * 0.3), v2(roll(-0.2, 0.2), roll(0.6, 1.2)), 0.7, (0.25, 0.8), STEAM, 12)); }
            if e.heat <= 0.0 {
                out += 1;
                p.add(bit(Rock, e.at, NO, 6.0, (0.42, 0.42), (rgb(0.34, 0.32, 0.33), rgba(0.34, 0.32, 0.33, 0.0)), 4));
                for k in 0..5 { p.add(bit(Smoke(k % 2), e.at, inside() * 0.5 + v2(0.0, 0.7), 1.0, (0.3, 1.0), (Color::WHITE.alpha(0.65), STEAM.1), 12)); }
                for o in [&e.body, &e.glow, &e.core] { o.destroy(); }
                return false;
            }
            if e.heat >= 1.0 {
                e.heat = 0.5;
                flare = true;
                p.add(bit(Soft, e.at, NO, 0.25, (1.0, 2.6), (rgba(1.0, 0.9, 0.6, 0.9), rgba(1.0, 0.4, 0.1, 0.0)), 12));
                p.add(bit(Ring(0.12), e.at, NO, 0.4, (0.4, 2.8), (rgba(1.0, 0.7, 0.3, 0.9), rgba(1.0, 0.3, 0.1, 0.0)), 12));
                for _ in 0..10 { let a = roll(0.0, 360.0); p.add(Speck { turn: a - 90.0, ..bit(Flame, e.at + to(a) * 0.2, to(a) * roll(1.0, 2.2), 0.5, (0.5, 0.1), (Color::WHITE, rgba(1.0, 0.4, 0.1, 0.0)), 12) }); }
            }
            let pulse = 1.0 + 0.05 * (t * 6.0 + n * 2.0).sin();
            e.body.size(size * pulse).color(if wet { rgb(0.75, 0.7, 0.75) } else { Color::WHITE });
            e.glow.size(size * 2.1).color(rgba(1.0, 0.4, 0.1, (0.25 + 0.45 * e.heat) * if wet { 0.4 } else { 1.0 }));
            e.core.size(size * 1.15 * pulse).color(rgba(1.0, 0.55 + 0.3 * e.heat, 0.15 + 0.3 * e.heat, (0.3 + 0.5 * e.heat) * if wet { 0.35 } else { 1.0 }));
            if e.heat > 0.75 && chance(dt * 20.0) { p.add(bit(Soft, e.at + inside() * (size * 0.4), v2(roll(-0.4, 0.4), roll(0.6, 1.4)), 0.6, (0.09, 0.02), (rgb(1.0, 0.85, 0.4), rgba(1.0, 0.3, 0.1, 0.0)), 8)); }
            true
        });
        if out > 0 { SPLASH.play(0.25); d.fill(0.3 * out as f32); }
        if flare { self.flare = t; BOOM.play(0.35); d.shake = 0.3; d.value = 0.0; }
        d.fill(-0.09 * dt);
        (d.high(), if t - self.flare < 1.2 { "FLARE-UP" } else if d.high() { "COOLING" } else if !self.sprayed { "HOLD TO SPRAY THE EMBERS" } else { "PUT OUT THE NEXT ONE" })
    }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Desk, _: f32) -> (Vector2, bool) { self.l.iter().max_by(|a, b| a.heat.total_cmp(&b.heat)).map_or((C, false), |e| (e.at, true)) }
}
