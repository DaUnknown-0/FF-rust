//! Meteor Shower: shoot them down with the two guns, or turn the shield into where they hit.
use super::*;

const TOP: f32 = C.y + HH;
const HULL: f32 = C.y - HH + 0.32;
const GUNS: [Vector2; 2] = [v2(C.x - HW + 0.5, HULL + 0.05), v2(C.x + HW - 0.5, HULL + 0.05)];
const HOT: (Color, Color) = (rgb(1.0, 0.85, 0.4), rgba(1.0, 0.4, 0.1, 0.0));
const GONE: (Color, Color) = (Color::WHITE, rgba(1.0, 1.0, 1.0, 0.0));

/// A rock with its glow and its tail.
struct Meteor { node: Thing, body: Thing, tail: Thing, glow: Thing }
impl Meteor {
    fn new(d: &Desk, at: Vector2, toward: f32, size: f32) -> Meteor {
        let node = Thing::node(d.f.object(), at);
        node.turn(toward);
        let glow = pic(&node, Soft, NO, size * 2.2, rgba(1.0, 0.45, 0.1, 0.0), 7);
        let tail = pic(&node, Soft, NO, 1.0, rgba(1.0, 0.55, 0.15, 0.0), 8);
        Meteor { body: pic(&node, Rock, NO, size, Color::WHITE.alpha(0.0), 9), tail, glow, node }
    }
    /// `long`: the tail, `seen`: 0 to 1.
    fn show(&self, at: Vector2, size: f32, long: f32, seen: f32, green: f32, spin: f32) {
        self.node.at(at);
        self.body.size(size).spin(spin).color(Color::WHITE.alpha(seen));
        self.tail.wide(v2(long * 1.6 + size, size * 1.15)).at(v2(long * -0.6, 0.0)).color(rgba(1.0, green, 0.15, 0.85 * seen));
        self.glow.color(rgba(1.0, 0.45, 0.1, 0.3 * seen));
    }
}
struct Falling { m: Meteor, at: Vector2, vel: Vector2, size: f32, spin: f32, age: f32, way: f32, hits: u8 }
struct Gun { node: Thing, barrel: Thing, muzzle: Thing, beam: Cord, glow: Cord }
pub struct Turret { rocks: Vec<Falling>, guns: [Gun; 2], cross: Thing, marks: Vec<Cord>, hull: Thing, lamps: Vec<Thing>, next: f32, cool: f32, beam: f32, hit: f32, shot_one: bool, #[cfg(feature = "play")] clock: f32 }
fn explode(d: &mut Desk, at: Vector2, size: f32, breach: bool) {
    let l = &mut d.specks;
    l.add(bit(Soft, at, NO, 0.16, (size * 1.6, size * 3.0), (rgba(1.0, 0.95, 0.8, 0.9), rgba(1.0, 0.6, 0.2, 0.0)), 12));
    l.add(bit(Ring(0.12), at, NO, 0.3, (size * 0.6, size * 3.2), (rgba(1.0, 0.8, 0.5, 0.8), rgba(1.0, 0.5, 0.2, 0.0)), 12));
    l.burst(if breach { 14 } else { 9 }, (0.9, 2.6), bit(Soft, at, NO, 0.4, (0.16, 0.02), HOT, 12));
    l.burst(4, (0.5, 1.3), Speck { grav: 1.6, ..bit(Rock, at, NO, 0.65, (size * 0.38, size * 0.2), GONE, 11) });
    l.add(bit(Smoke(0), at, v2(0.0, 0.15), 0.8, (size * 0.8, size * 2.2), (rgba(0.5, 0.5, 0.55, 0.55), rgba(0.4, 0.4, 0.45, 0.0)), 10));
    if breach { l.add(bit(Soft, v2(at.x, HULL - 0.08), NO, 7.0, (0.7, 0.75), (Color::BLACK.alpha(0.75), Color::CLEAR), 6)); }
}
impl Turret {
    fn spawn(&mut self, d: &Desk) {
        let big = chance(0.22);
        let size = if big { 0.62 } else { roll(0.3, 0.42) };
        let at = v2(C.x + roll(0.5 - HW, HW - 0.5), TOP - size * 0.5 - 0.05);
        let to = v2(C.x + roll(0.5 - HW, HW - 0.5), HULL);
        let vel = (to - at).normalized() * ((if big { 0.7 } else { roll(0.85, 1.25) }) * harder(d.t, 1.35));
        self.rocks.push(Falling { m: Meteor::new(d, at, angle(vel), size), at, vel, size, spin: roll(-200.0, 200.0), age: 0.0, way: 0.0, hits: if big { 2 } else { 1 } });
    }
}
impl Part for Turret {
    const METER: (&'static str, f32) = ("LOCK", 0.25);
    fn build(k: &Kit, d: &mut Desk) -> Self {
        d.space(k);
        let f = &d.f;
        let hull = beam(f, HULL - 0.2, 0.4, (rgb(0.5, 0.55, 0.63), rgb(0.22, 0.25, 0.31)), 5);
        let mut lamps = Vec::new();
        for i in 0..10 {
            let x = C.x - HW + 0.28 + i as f32 * 0.53;
            rect(f, v2(x, HULL - 0.19), v2(0.025, 0.3), rgba(0.12, 0.14, 0.18, 0.8), 6);
            if i % 2 == 1 { lamps.push(pic(f, Soft, v2(x + 0.26, HULL - 0.1), 0.16, Color::GREEN, 6)); }
        }
        let guns = GUNS.map(|at| {
            let node = Thing::node(f.object(), at);
            let barrel = plate(&node, v2(0.3, 0.0), (0.66, 0.18, 0.06), (rgb(0.78, 0.82, 0.88), rgb(0.36, 0.4, 0.47)), 9);
            let muzzle = pic(&node, Soft, v2(0.72, 0.0), 0.5, rgba(0.6, 1.0, 1.0, 0.0), 12);
            let glow = Cord::new(k, f.object(), rgba(0.45, 0.95, 1.0, 0.3), 0.16, 11, 2);
            let beam = Cord::new(k, f.object(), rgb(0.85, 1.0, 1.0), 0.045, 12, 2);
            pic(f, Disc, at, 0.56, rgb(0.42, 0.47, 0.56), 10);
            pic(f, Soft, at, 0.5, rgba(0.45, 0.95, 1.0, 0.45), 11);
            pic(f, Disc, at, 0.2, rgb(0.5, 1.0, 1.0), 11);
            Gun { node, barrel, muzzle, beam, glow }
        });
        let cross = Thing::node(f.object(), C);
        let mut marks = vec![Cord::arc(k, cross.object(), NO, 0.2, (0.0, 360.0), Color::WHITE, 0.035, 14)];
        for way in [v2(1.0, 0.0), v2(-1.0, 0.0), v2(0.0, 1.0), v2(0.0, -1.0)] {
            let l = Cord::new(k, cross.object(), Color::WHITE, 0.035, 14, 2);
            l.point(0, way * 0.12);
            l.point(1, way * 0.32);
            marks.push(l);
        }
        pic(&cross, Disc, NO, 0.05, Color::WHITE, 14);
        Turret { rocks: Vec::new(), guns, cross, marks, hull, lamps, next: 0.3, cool: 0.0, beam: 0.0, hit: -9.0, shot_one: false, #[cfg(feature = "play")] clock: 0.0 }
    }
    fn tick(&mut self, _: &Kit, d: &mut Desk, i: Input) -> (bool, &'static str) {
        let (dt, t) = (i.dt, d.t);
        self.cool -= dt;
        self.beam -= dt;
        self.next -= dt;
        let aim = v2(i.at.x.clamp(C.x - HW + 0.1, C.x + HW - 0.1), i.at.y.clamp(HULL + 0.25, TOP - 0.1));
        if self.next <= 0.0 && self.rocks.len() < 7 { self.spawn(d); self.next = lerp(1.15, 0.7, t / 25.0) * roll(0.8, 1.2); }
        let far = |r: &Falling| r.at.distance(aim) - r.size * 0.5;
        let mut over = (0..self.rocks.len()).filter(|n| far(&self.rocks[*n]) < 0.2).min_by(|a, b| far(&self.rocks[*a]).total_cmp(&far(&self.rocks[*b])));
        if i.pressed && self.cool <= 0.0 {
            self.cool = 0.16;
            self.beam = 0.09;
            ZAP.play(0.16);
            if let Some(n) = over {
                let r = &mut self.rocks[n];
                r.hits -= 1;
                if r.hits == 0 {
                    let r = self.rocks.remove(n);
                    r.m.node.destroy();
                    explode(d, r.at, r.size, false);
                    POP.play(0.3);
                    over = None;
                    self.shot_one = true;
                    d.fill(0.3);
                } else {
                    // the big ones break first
                    r.size *= 0.72;
                    r.vel = r.vel * 1.15;
                    d.specks.burst(6, (0.8, 2.0), bit(Soft, r.at, NO, 0.3, (0.14, 0.02), HOT, 12));
                    d.specks.burst(2, (0.5, 1.2), Speck { grav: 1.6, ..bit(Rock, r.at, NO, 0.5, (r.size * 0.3, r.size * 0.15), GONE, 11) });
                }
            } else { d.specks.add(bit(Soft, aim, NO, 0.12, (0.2, 0.4), (rgba(0.6, 1.0, 1.0, 0.8), rgba(0.6, 1.0, 1.0, 0.0)), 12)); }
        }
        let (mut n, mut struck) = (0.0, false);
        self.rocks.retain_mut(|r| {
            n += 1.0;
            r.age += dt;
            r.at = r.at + r.vel * dt;
            r.way += r.vel.magnitude() * dt;
            if r.at.y <= HULL + r.size * 0.25 {
                explode(d, r.at, r.size, true);
                r.m.node.destroy();
                struck = true;
                return false;
            }
            r.m.show(r.at, r.size, r.way.min(0.95), (r.age / 0.3).min(1.0), 0.5 + 0.15 * (t * 30.0 + n).sin(), r.spin * dt);
            if chance(dt * 14.0) { d.specks.add(bit(Soft, r.at - r.vel.normalized() * (r.size * 0.4) + inside() * (r.size * 0.2), r.vel * -0.2, 0.4, (0.12, 0.02), (rgba(1.0, 0.8, 0.3, 0.9), rgba(1.0, 0.3, 0.1, 0.0)), 8)); }
            true
        });
        if struck { BOOM.play(0.35); self.hit = t; d.shake = 0.3; d.value = 0.0; }
        let kick = (self.beam / 0.09).clamp(0.0, 1.0);
        for (g, at) in self.guns.iter().zip(GUNS) {
            let way = (aim - at).normalized();
            g.node.turn(angle(way));
            g.barrel.at(v2(0.3 - 0.1 * kick, 0.0));
            g.muzzle.color(rgba(0.6, 1.0, 1.0, 0.9 * kick));
            for l in [&g.beam, &g.glow] { l.show(self.beam > 0.0); if self.beam > 0.0 { l.point(0, at + way * 0.64); l.point(1, aim); } }
        }
        self.cross.at(aim).size(if over.is_some() { 1.15 } else { 1.0 });
        for l in &self.marks { l.color(if self.beam > 0.0 { rgb(1.0, 0.5, 0.4) } else if over.is_some() { rgb(0.5, 1.0, 0.6) } else { Color::WHITE }); }
        self.hull.color(Color::WHITE.lerp(rgb(1.0, 0.4, 0.3), flash(t, self.hit, 0.6)));
        for (n, l) in self.lamps.iter().enumerate() { l.color(if t - self.hit < 2.0 { rgba(1.0, 0.2, 0.15, 0.4 + 0.6 * (t * 9.0).sin().abs()) } else { rgba(0.3, 1.0, 0.5, 0.45 + 0.35 * (t * 2.0 + n as f32).sin()) }); }
        d.fill(-0.09 * dt);
        (d.high(), if t - self.hit < 1.2 { "HULL HIT" } else if d.high() { "ON TARGET" } else if !self.shot_one { "SHOOT THE METEORS" } else { "KEEP FIRING" })
    }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Desk, dt: f32) -> (Vector2, bool) {
        self.clock += dt;
        self.rocks.iter().filter(|r| r.age > 0.35).min_by(|a, b| a.at.y.total_cmp(&b.at.y)).map_or((C, false), |r| (r.at + r.vel * 0.03, self.clock % 0.24 < 0.1))
    }
}

/// How far the shield is from the middle, how many degrees it covers to each side, seconds of a flight.
const FAR: f32 = 0.82;
const HALF: f32 = 52.0;
const FLIGHT: f32 = 1.6;
const CYAN: Color = rgb(0.45, 0.9, 1.0);
const CORE: Color = rgb(0.42, 0.52, 0.7);
struct Coming { m: Meteor, warn: Thing, from: f32, start: f32, size: f32, spin: f32, k: f32 }
pub struct Shield { l: Vec<Coming>, ring: Thing, spin: Thing, arc: Cord, glow: Cord, core: Thing, light: Thing, angle: f32, last: f32, next: f32, block: f32, hit: f32, grabbed: bool }
impl Shield {
    fn spawn(&mut self, k: &Kit, d: &Desk) {
        self.last = (self.last + roll(55.0, 160.0) * sign()).rem_euclid(360.0);
        let (way, size) = (to(self.last), roll(0.28, 0.4));
        let start = ((HW - 0.25) / way.x.abs().max(0.001)).min((HH - 0.25) / way.y.abs().max(0.001));
        let warn = Thing::of(k.symbol(d.f.object(), C + way * (FAR - 0.2), 0, 0.16, rgb(1.0, 0.3, 0.25), 10));
        warn.turn(self.last + 90.0);
        self.l.push(Coming { m: Meteor::new(d, C + way * start, self.last + 180.0, size), warn, from: self.last, start, size, spin: roll(-200.0, 200.0), k: 0.0 });
    }
}
impl Part for Shield {
    const METER: (&'static str, f32) = ("CHARGE", 0.25);
    const SECOND: bool = true;
    fn build(k: &Kit, d: &mut Desk) -> Self {
        d.space(k);
        let f = &d.f;
        pic(f, Soft, C, 3.2, rgba(0.2, 0.5, 0.8, 0.14), 4);
        pic(f, Ring(0.03), C, FAR * 2.0, rgba(0.45, 0.75, 1.0, 0.3), 4);
        let spin = Thing::node(f.object(), C);
        for i in 0..6 { let a = i as f32 * 60.0; Cord::arc(k, spin.object(), NO, 0.44, (a + 8.0, a + 52.0), rgba(0.6, 0.8, 1.0, 0.7), 0.05, 6); }
        pic(f, Disc, C, 0.72, rgb(0.16, 0.19, 0.26), 5);
        let core = pic(f, Disc, C, 0.56, CORE, 6);
        let light = pic(f, Soft, C, 0.7, CYAN, 7);
        let ring = Thing::node(f.object(), C);
        let glow = Cord::arc(k, ring.object(), NO, FAR, (-HALF, HALF), CYAN.alpha(0.22), 0.3, 8);
        let arc = Cord::arc(k, ring.object(), NO, FAR, (-HALF, HALF), CYAN, 0.09, 9);
        Cord::arc(k, ring.object(), NO, FAR, (3.0 - HALF, HALF - 3.0), Color::WHITE.alpha(0.8), 0.025, 10);
        pic(&ring, Disc, v2(FAR, 0.0), 0.2, Color::WHITE, 10);
        for s in [-HALF, HALF] { pic(&ring, Disc, to(s) * FAR, 0.14, rgb(0.8, 0.95, 1.0), 10); }
        Shield { l: Vec::new(), ring, spin, arc, glow, core, light, angle: 90.0, last: 90.0, next: 0.5, block: -9.0, hit: -9.0, grabbed: false }
    }
    fn tick(&mut self, k: &Kit, d: &mut Desk, i: Input) -> (bool, &'static str) {
        let (dt, t, m) = (i.dt, d.t, i.at - C);
        if i.down && m.sqr_magnitude() > 0.01 { self.grabbed = true; self.angle = turn_to(self.angle, angle(m), 480.0 * dt); }
        self.ring.turn(self.angle);
        self.spin.spin((20.0 + 90.0 * d.value) * dt);
        self.next -= dt;
        if self.next <= 0.0 && self.l.len() < 4 { self.spawn(k, d); self.next = lerp(1.3, 0.85, t / 25.0) * roll(0.85, 1.15); }
        let shield = self.angle;
        let (mut block, mut hit) = (false, false);
        self.l.retain_mut(|n| {
            n.k += dt / FLIGHT;
            let (way, off) = (to(n.from), kit::turn(shield, n.from).abs());
            if n.k >= 1.0 {
                let at = C + way * FAR;
                let l = &mut d.specks;
                if off <= HALF + 6.0 {
                    block = true;
                    l.burst(10, (0.6, 2.2), bit(Soft, at, NO, 0.35, (0.15, 0.02), (Color::WHITE, CYAN.alpha(0.0)), 12));
                    l.add(bit(Soft, at, NO, 0.2, (0.5, 1.3), (CYAN.alpha(0.8), CYAN.alpha(0.0)), 12));
                    l.add(bit(Ring(0.1), at, NO, 0.35, (0.2, 1.5), (rgba(0.8, 1.0, 1.0, 0.9), CYAN.alpha(0.0)), 12));
                    l.burst(3, (0.5, 1.2), bit(Rock, at, NO, 0.5, (n.size * 0.35, n.size * 0.15), GONE, 11));
                } else {
                    hit = true;
                    l.add(bit(Soft, C, NO, 0.2, (0.8, 2.0), (rgba(1.0, 0.9, 0.7, 0.9), rgba(1.0, 0.4, 0.1, 0.0)), 12));
                    l.add(bit(Ring(0.12), C, NO, 0.4, (0.4, 2.6), (rgba(1.0, 0.7, 0.4, 0.9), rgba(1.0, 0.3, 0.1, 0.0)), 12));
                    l.burst(14, (0.8, 2.4), bit(Soft, C, NO, 0.45, (0.17, 0.02), HOT, 12));
                    l.add(bit(Smoke(1), C, v2(0.0, 0.2), 0.9, (0.5, 1.3), (rgba(0.5, 0.5, 0.55, 0.6), rgba(0.4, 0.4, 0.45, 0.0)), 10));
                }
                n.m.node.destroy();
                n.warn.destroy();
                return false;
            }
            let far = lerp(n.start, FAR, n.k);
            n.m.show(C + way * far, n.size, (n.start - far).min(0.7), (n.k / 0.15).min(1.0), 0.55, n.spin * dt);
            n.warn.color(if off <= HALF { rgba(0.5, 1.0, 0.6, 0.9) } else { rgba(1.0, 0.3, 0.25, 0.45 + 0.55 * (t * (6.0 + 10.0 * n.k)).sin().abs()) });
            true
        });
        if block { self.block = t; ZAP.play(0.22); d.fill(0.34); }
        if hit { self.hit = t; d.shake = 0.3; BOOM.play(0.35); d.value = 0.0; }
        let (block, hit, shine) = (flash(t, self.block, 0.25), flash(t, self.hit, 0.6), 0.85 + 0.15 * (t * 7.0).sin());
        self.arc.color(rgb(CYAN.r * shine, CYAN.g * shine, CYAN.b).lerp(Color::WHITE, block));
        self.glow.color(CYAN.alpha(0.22 + 0.45 * block));
        self.core.color(CORE.lerp(rgb(1.0, 0.3, 0.2), hit));
        self.light.color(CYAN.alpha((0.45 + 0.15 * (t * 4.0).sin()) * (0.35 + 0.65 * d.value)).lerp(rgba(1.0, 0.4, 0.2, 0.9), hit));
        d.fill(-0.1 * dt);
        (d.high(), if t - self.hit < 1.2 { "GENERATOR HIT" } else if d.high() { "SHIELD HOLDING" } else if !self.grabbed { "DRAG THE SHIELD INTO THE IMPACTS" } else { "BLOCK THE NEXT ONE" })
    }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Desk, _: f32) -> (Vector2, bool) { (C + to(self.l.iter().max_by(|a, b| a.k.total_cmp(&b.k)).map_or(self.angle, |n| n.from)), true) }
}
