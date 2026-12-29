//! Engine Failure: ignite when the spark crosses the green, or hold the leaks of the fuel line shut.
use super::*;

const R: f32 = 1.2;
/// Degrees to each side of the green.
const WIDE: f32 = 24.0;
const E: Vector2 = v2(C.x - 0.6, C.y);
const GREEN: Color = rgb(0.4, 1.0, 0.5);
pub struct Spark { blades: Thing, core: Thing, hot: Thing, green: Thing, arc: Cord, glow: Cord, spark: Thing, cylinders: [Thing; 4], rpm: Say, at: f32, green_at: f32, miss: f32, hit: f32, streak: usize }
impl Part for Spark {
    const METER: (&'static str, f32) = ("THRUST", 0.25);
    fn build(k: &Kit, d: &mut Desk) -> Self {
        d.back(rgb(0.17, 0.18, 0.22), rgb(0.07, 0.08, 0.1));
        let f = &d.f;
        pic(f, Disc, E, 3.05, rgb(0.36, 0.39, 0.45), 3);
        for i in 0..12 { pic(f, Disc, E + to(i as f32 * 30.0 + 15.0) * 1.42, 0.09, rgb(0.7, 0.72, 0.76), 4); }
        pic(f, Ring(0.14), E, 2.64, rgb(0.06, 0.07, 0.09), 4);
        pic(f, Disc, E, 2.12, rgb(0.09, 0.1, 0.12), 4);
        let hot = pic(f, Soft, E, 2.3, rgba(1.0, 0.5, 0.1, 0.0), 5);
        let blades = pic(f, Blades, E, 2.02, rgb(0.78, 0.82, 0.88), 6);
        pic(f, Disc, E, 0.52, rgb(0.5, 0.54, 0.6), 7);
        let core = pic(f, Soft, E, 0.6, rgba(1.0, 0.7, 0.25, 0.5), 8);
        let green = Thing::node(f.object(), E);
        let glow = Cord::arc(k, green.object(), NO, R, (-WIDE, WIDE), GREEN.alpha(0.25), 0.32, 8);
        let arc = Cord::arc(k, green.object(), NO, R, (-WIDE, WIDE), GREEN, 0.13, 9);
        let spark = Thing::node(f.object(), E);
        pic(&spark, Soft, v2(R, 0.0), 0.6, rgba(1.0, 0.9, 0.4, 0.8), 11);
        pic(&spark, Disc, v2(R, 0.0), 0.17, Color::WHITE, 12);
        let side = C + v2(1.95, 0.0);
        plate(f, side, (1.05, 2.7, 0.1), (rgb(0.26, 0.28, 0.33), rgb(0.15, 0.16, 0.2)), 4);
        let cylinders = [0, 1, 2, 3].map(|i| { let p = side + v2(0.0, 1.0 - i as f32 * 0.48); pic(f, Disc, p, 0.36, rgb(0.08, 0.09, 0.11), 5); pic(f, Disc, p, 0.27, Color::WHITE, 6) });
        let rpm = Say::new(k.text(f.object(), side - v2(0.0, 0.98), "0", 1.25, rgb(1.0, 0.8, 0.4), 6));
        k.text(f.object(), side - v2(0.0, 1.2), "RPM", 0.8, rgb(0.7, 0.72, 0.78), 6);
        Spark { blades, core, hot, green, arc, glow, spark, cylinders, rpm, at: 200.0, green_at: 90.0, miss: -9.0, hit: -9.0, streak: 0 }
    }
    fn tick(&mut self, _: &Kit, d: &mut Desk, i: Input) -> (bool, &'static str) {
        let (dt, t) = (i.dt, d.t);
        self.at = (self.at - (185.0 + 95.0 * d.value) * dt).rem_euclid(360.0);
        let (tip, right) = (E + to(self.at) * R, kit::turn(self.at, self.green_at).abs() <= WIDE + 4.0);
        let l = &mut d.specks;
        if chance(dt * 45.0) { l.add(bit(Soft, tip, inside() * 0.25, 0.28, (0.13, 0.02), (rgba(1.0, 0.9, 0.5, 0.9), rgba(1.0, 0.5, 0.1, 0.0)), 10)); }
        if i.pressed && right {
            self.hit = t;
            self.streak = (self.streak + 1).min(4);
            l.add(bit(Soft, E, NO, 0.3, (1.2, 2.6), (rgba(1.0, 0.75, 0.3, 0.85), rgba(1.0, 0.4, 0.1, 0.0)), 9));
            l.add(bit(Ring(0.1), tip, NO, 0.3, (0.2, 1.2), (rgba(1.0, 1.0, 0.7, 0.9), rgba(1.0, 0.6, 0.2, 0.0)), 12));
            for _ in 0..9 { let a = roll(0.0, 360.0); l.add(Speck { turn: a - 90.0, ..bit(Flame, E + to(a) * 0.3, to(a) * roll(1.2, 2.4), 0.4, (0.45, 0.1), (Color::WHITE, rgba(1.0, 0.4, 0.1, 0.0)), 9) }); }
            POP.play(0.3);
            self.green_at = (self.green_at - roll(110.0, 250.0)).rem_euclid(360.0);
            d.fill(0.3);
        } else if i.pressed {
            self.miss = t;
            self.streak = 0;
            for n in 0..4 { l.add(bit(Smoke(n % 2), tip + inside() * 0.15, inside() * 0.3 + v2(0.0, 0.3), 0.9, (0.3, 0.9), (rgba(0.25, 0.25, 0.27, 0.75), rgba(0.2, 0.2, 0.22, 0.0)), 12)); }
            CLACK.play(0.3);
            d.shake = 0.2;
            d.fill(-0.35);
        }
        let (hit, v) = (flash(t, self.hit, 0.35), d.value);
        self.spark.turn(self.at);
        self.green.turn(self.green_at);
        self.blades.spin(-(40.0 + 1100.0 * v) * dt);
        self.hot.color(rgba(1.0, 0.5, 0.1, (0.08 + 0.5 * v + 0.4 * hit).min(1.0)));
        self.core.size(0.5 + 0.6 * v + 0.4 * hit + 0.06 * (t * 22.0).sin()).color(rgba(1.0, 0.7 + 0.3 * hit, 0.25 + 0.5 * hit, 0.35 + 0.5 * v));
        let c = if right { rgb(0.85, 1.0, 0.85) } else { GREEN };
        self.arc.color(c);
        self.glow.color(c.alpha(if right { 0.5 } else { 0.22 }));
        for (n, o) in self.cylinders.iter().enumerate() { o.color(if n < self.streak { rgb(0.35, 1.0, 0.5) } else if t - self.miss < 0.6 { rgb(0.9, 0.2, 0.15) } else { rgb(0.2, 0.22, 0.25) }); }
        let rpm = (v * 84.0).round() as i64 * 50;
        self.rpm.number(rpm, || rpm.to_string());
        d.fill(-0.1 * dt);
        (d.high(), if t - self.miss < 1.0 { "MISFIRE" } else if d.high() { "ENGINE FIRING" } else { "CLICK WHEN THE SPARK CROSSES THE GREEN" })
    }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Desk, _: f32) -> (Vector2, bool) { (E, kit::turn(self.at, self.green_at).abs() < 10.0) }
}

struct Leak { at: Vector2, seal: f32, way: f32, crack: Thing, glow: Thing, ring: Cord }
pub struct Leaks { l: Vec<Leak>, hand: Thing, next: f32 }
fn pipe(i: usize) -> f32 { C.y + (1.0 - i as f32) * 0.98 }
impl Leaks {
    fn spawn(&mut self, k: &Kit, d: &mut Desk) {
        let Some(at) = (0..10).map(|_| v2(C.x + roll(0.5 - HW, HW - 0.5), pipe(pick(3)))).find(|p| self.l.iter().all(|o| o.at.distance(*p) >= 0.9)) else { return };
        let f = d.f.object();
        let glow = pic(&d.f, Soft, at, 0.55, rgba(1.0, 0.7, 0.15, 0.55), 6);
        let crack = Thing::of(k.symbol(f, at, 4, 0.26, rgb(0.05, 0.03, 0.02), 7));
        crack.turn(roll(0.0, 90.0));
        let ring = Cord::new(k, f, Color::WHITE, 0.055, 13, 25);
        ring.show(false);
        self.l.push(Leak { at, seal: 0.0, way: 90.0 * sign() + roll(-28.0, 28.0), crack, glow, ring });
        d.specks.burst(8, (0.8, 2.4), Speck { grav: 3.0, ..bit(Soft, at, NO, 0.4, (0.13, 0.03), (rgb(1.0, 0.8, 0.3), rgba(1.0, 0.4, 0.1, 0.0)), 8) });
        POP.play(0.22);
    }
}
impl Part for Leaks {
    const METER: (&'static str, f32) = ("PRESSURE", 0.5);
    const SECOND: bool = true;
    fn build(k: &Kit, d: &mut Desk) -> Self {
        d.value = 0.3;
        d.back(rgb(0.15, 0.16, 0.2), rgb(0.07, 0.07, 0.1));
        for i in 0..3 {
            let (f, y) = (&d.f, pipe(i));
            stretched(f, Soft, v2(C.x, y - 0.3), v2(HW * 2.0, 0.5), Color::BLACK.alpha(0.5), 3);
            beam(f, y, 0.46, (rgb(0.92, 0.6, 0.32), rgb(0.4, 0.2, 0.09)), 4);
            rect(f, v2(C.x, y + 0.11), v2(HW * 2.0, 0.045), Color::WHITE.alpha(0.22), 5);
            for n in 0..4 {
                let p = v2(C.x - 2.0 + n as f32 * 1.33 + (i % 2) as f32 * 0.3, y);
                plate(f, p, (0.22, 0.66, 0.05), (rgb(0.7, 0.73, 0.78), rgb(0.32, 0.34, 0.4)), 5);
                for s in [0.24, -0.24] { pic(f, Disc, p + v2(0.0, s), 0.08, rgb(0.85, 0.87, 0.9), 6); }
            }
        }
        let mut l = Leaks { l: Vec::new(), hand: pic(&d.f, Ring(0.08), C, 0.84, Color::WHITE.alpha(0.35), 14), next: 1.2 };
        l.spawn(k, d);
        l.spawn(k, d);
        l
    }
    fn tick(&mut self, k: &Kit, d: &mut Desk, i: Input) -> (bool, &'static str) {
        let (dt, t) = (i.dt, d.t);
        self.next -= dt;
        if self.next <= 0.0 { if self.l.len() < 3 { self.spawn(k, d); } self.next = roll(1.5, 2.4) * harder(t, 0.8); }
        let (mut any, p) = (false, &mut d.specks);
        self.l.retain_mut(|l| {
            let held = i.down && i.at.distance(l.at) < 0.42;
            any |= held;
            l.seal = (l.seal + if held { dt / 0.85 } else { -dt * 0.4 }).clamp(0.0, 1.0);
            if chance(dt * if held { 12.0 } else { 48.0 }) { p.add(Speck { grav: 3.5, ..bit(Soft, l.at, to(l.way + roll(-22.0, 22.0)) * roll(1.6, 3.2), 0.6, (0.12, 0.03), (rgba(1.0, 0.74, 0.16, 0.95), rgba(0.9, 0.4, 0.05, 0.0)), 8) }); }
            if held && chance(dt * 35.0) { p.add(Speck { grav: 2.0, ..bit(Soft, l.at + inside() * 0.1, inside() * 1.8, 0.25, (0.08, 0.01), (Color::WHITE, rgba(0.6, 0.8, 1.0, 0.0)), 12) }); }
            l.ring.show(l.seal > 0.02);
            if l.seal > 0.02 { l.ring.bend(l.at, 0.3, 90.0, 90.0 - 360.0 * l.seal, 24); }
            l.glow.color(rgba(1.0, 0.7, 0.15, 0.55 * (1.0 - l.seal) * (0.7 + 0.3 * (t * 25.0).sin())));
            if l.seal < 1.0 { return true; }
            l.crack.destroy();
            l.glow.destroy();
            l.ring.destroy();
            // a patch stays there for a while
            p.add(Speck { turn: roll(-14.0, 14.0), ..bit(Plate { w: 0.38, h: 0.32, r: 0.05, top: rgb(0.8, 0.82, 0.86), bottom: rgb(0.45, 0.47, 0.52) }, l.at, NO, 9.0, (1.0, 1.0), (Color::WHITE, Color::WHITE.alpha(0.3)), 7) });
            p.add(bit(Ring(0.1), l.at, NO, 0.3, (0.3, 1.2), (rgba(0.6, 1.0, 0.7, 0.9), rgba(0.6, 1.0, 0.7, 0.0)), 12));
            CLICK.play(0.35);
            false
        });
        self.hand.at(i.at).color(if !within(i.at) { Color::WHITE.alpha(0.0) } else if any { rgba(0.6, 1.0, 0.7, 0.8) } else { Color::WHITE.alpha(if i.down { 0.5 } else { 0.3 }) });
        d.fill(dt * (0.22 - 0.2 * self.l.len() as f32));
        (d.high(), if d.high() { "FUEL PRESSURE STABLE" } else if self.l.is_empty() { "PRESSURE BUILDING" } else { "HOLD THE LEAKS SHUT" })
    }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Desk, _: f32) -> (Vector2, bool) { self.l.first().map_or((C, false), |l| (l.at, true)) }
}
