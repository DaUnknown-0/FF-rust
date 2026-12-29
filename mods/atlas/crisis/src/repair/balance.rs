//! Turbulence: shift the ballast until the ship lies level, or keep the tension of the cable in the green.
use super::*;

const RAIL: f32 = 1.9;
/// So far off level it still counts.
const FLAT: f32 = 0.2;
const GLASS: Vector2 = v2(C.x, C.y + 1.05);
const PIVOT: Vector2 = v2(C.x, C.y - 0.5);
const BRASS: (Color, Color) = (rgb(0.85, 0.7, 0.3), rgb(0.5, 0.36, 0.12));
/// `lean`: how far it leans, its speed, where the crate is (-1 to 1), what the air does.
pub struct Level { deck: Thing, crate_: Thing, bubble: Thing, liquid: Thing, lean: f32, speed: f32, at: f32, air: f32, bump: f32, grabbed: bool }
impl Part for Level {
    const METER: (&'static str, f32) = ("BALANCE", 0.4);
    fn build(k: &Kit, d: &mut Desk) -> Self {
        d.back(rgb(0.36, 0.52, 0.76), rgb(0.8, 0.84, 0.88));
        let f = &d.f;
        plate(f, GLASS, (3.8, 0.56, 0.24), BRASS, 5);
        let liquid = plate(f, GLASS, (3.5, 0.34, 0.17), (rgb(0.8, 1.0, 0.45), rgb(0.45, 0.7, 0.2)), 6);
        for s in [-0.34, 0.34] { rect(f, GLASS + v2(s, 0.0), v2(0.035, 0.34), rgba(0.1, 0.2, 0.05, 0.9), 7); }
        let bubble = pic(f, Disc, GLASS, 0.3, Color::WHITE, 8);
        rect(f, GLASS + v2(0.0, 0.1), v2(3.3, 0.04), Color::WHITE.alpha(0.3), 9);
        k.symbol(f.object(), PIVOT - v2(0.0, 0.42), 0, 0.75, rgb(0.3, 0.33, 0.4), 5);
        beam(f, C.y - HH + 0.12, 0.4, (rgb(0.35, 0.38, 0.45), rgb(0.18, 0.2, 0.25)), 4);
        let deck = Thing::node(f.object(), PIVOT);
        plate(&deck, NO, (4.7, 0.22, 0.06), (rgb(0.72, 0.52, 0.3), rgb(0.4, 0.26, 0.13)), 6);
        for s in [-2.25, 2.25] { plate(&deck, v2(s, 0.3), (0.12, 0.5, 0.04), STEEL, 7); }
        rect(&deck, v2(0.0, 0.15), v2(4.4, 0.04), rgb(0.15, 0.16, 0.2), 7);
        let crate_ = pic(&deck, Crate, v2(0.0, 0.46), 0.66, Color::WHITE, 8);
        pic(f, Disc, PIVOT, 0.2, rgb(0.8, 0.83, 0.88), 9);
        Level { deck, crate_, bubble, liquid, lean: 0.5, speed: 0.0, at: 0.0, air: 0.0, bump: 3.0, grabbed: false }
    }
    fn tick(&mut self, _: &Kit, d: &mut Desk, i: Input) -> (bool, &'static str) {
        let dt = i.dt;
        self.air = ((noise(d.t * 0.45, 3.1) - 0.5) * 3.4).clamp(-1.0, 1.0);
        self.bump -= dt;
        if self.bump <= 0.0 { self.speed += sign() * roll(0.9, 1.5); self.bump = roll(3.0, 5.0); d.shake = 0.25; CREAK.play(0.3); }
        // let go, the crate slides downhill
        self.at = if i.down { self.grabbed = true; towards(self.at, ((i.at.x - C.x) / RAIL).clamp(-1.0, 1.0), 2.8 * dt) } else { (self.at + self.lean * 0.6 * dt).clamp(-1.0, 1.0) };
        self.speed += (2.2 * self.air + 3.0 * self.at - 1.2 * self.speed - 0.6 * self.lean) * dt;
        self.lean += self.speed * dt;
        if self.lean.abs() > 1.3 { self.lean = 1.3 * self.lean.signum(); self.speed = 0.0; }
        let level = self.lean.abs() < FLAT;
        self.deck.turn(self.lean * -13.0);
        self.crate_.at(v2(self.at * RAIL, 0.46));
        self.bubble.at(GLASS - v2(self.lean.clamp(-1.0, 1.0) * 1.55, 0.0)).color(if level { rgb(0.95, 1.0, 0.9) } else { rgb(1.0, 0.75, 0.4) });
        self.liquid.color(if level { Color::WHITE } else { rgb(1.0, 0.85, 0.7) });
        if chance(dt * 3.5) { d.specks.add(bit(Smoke(pick(2) as u8), C + v2(HW - 0.5, roll(-0.9, 0.6)), v2(-roll(1.3, 1.9), 0.0), 2.6, (roll(0.5, 0.9), 1.0), (Color::WHITE.alpha(0.4), Color::WHITE.alpha(0.0)), 3)); }
        d.fill(if level { 0.25 } else { -0.3 } * dt);
        (d.high(), if !self.grabbed { "HOLD AND DRAG THE CRATE AGAINST THE TILT" } else if d.high() { "LEVEL" } else if level { "HOLD IT THERE" } else if self.lean > 0.0 { "LISTING RIGHT" } else { "LISTING LEFT" })
    }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Desk, _: f32) -> (Vector2, bool) { (v2(C.x + (-(2.2 * self.air + 1.5 * self.lean + 0.8 * self.speed) / 3.0).clamp(-1.0, 1.0) * RAIL, PIVOT.y + 0.4), true) }
}

/// Half the height of the green on the gauge.
const BAND: f32 = 0.125;
const GAUGE: f32 = 2.6;
const GX: f32 = C.x - 2.15;
const G0: f32 = C.y - GAUGE / 2.0;
const DRUM: Vector2 = v2(C.x - 0.75, C.y - 0.9);
const PULLEY: Vector2 = v2(C.x + 1.25, C.y + 1.22);
const HEMP: Color = rgb(0.85, 0.72, 0.5);
pub struct Rope { band: Thing, marker: Thing, drum: Thing, load: Thing, up: Cord, down: Cord, pull: f32, green: f32, to: f32, wait: f32, jolt: f32, swing: f32, snap: f32, held: bool }
impl Part for Rope {
    const METER: (&'static str, f32) = ("GRIP", 0.4);
    const SECOND: bool = true;
    fn build(k: &Kit, d: &mut Desk) -> Self {
        d.back(rgb(0.24, 0.22, 0.24), rgb(0.1, 0.09, 0.11));
        let f = &d.f;
        plate(f, v2(GX, C.y), (0.56, GAUGE + 0.2, 0.1), (rgb(0.3, 0.32, 0.37), rgb(0.15, 0.16, 0.2)), 4);
        rect(f, v2(GX, C.y), v2(0.36, GAUGE), rgb(0.03, 0.04, 0.06), 5);
        rect(f, v2(GX, G0 + GAUGE - 0.06), v2(0.36, 0.12), rgb(0.95, 0.25, 0.2), 6);
        let band = rect(f, v2(GX, C.y), v2(0.36, GAUGE * BAND * 2.0), rgb(0.36, 0.85, 0.46), 6);
        let marker = Thing::node(f.object(), v2(GX, C.y));
        rect(&marker, NO, v2(0.52, 0.06), Color::WHITE, 8);
        k.symbol(marker.object(), v2(0.36, 0.0), 2, 0.14, Color::WHITE, 8);
        k.text(f.object(), v2(GX, G0 - 0.22), "TENSION", 0.8, rgb(0.8, 0.8, 0.85), 8);
        beam(f, C.y - HH + 0.12, 0.4, (rgb(0.35, 0.33, 0.36), rgb(0.17, 0.16, 0.19)), 4);
        plate(f, DRUM - v2(0.0, 0.42), (1.2, 0.5, 0.06), STEEL, 5);
        pic(f, Disc, DRUM, 0.86, rgb(0.5, 0.36, 0.2), 6);
        let drum = pic(f, Wheel, DRUM, 0.98, rgb(0.8, 0.83, 0.88), 7);
        plate(f, PULLEY + v2(0.0, 0.2), (0.14, 0.4, 0.03), STEEL, 5);
        let (up, down) = (Cord::new(k, f.object(), HEMP, 0.055, 8, 14), Cord::new(k, f.object(), HEMP, 0.055, 8, 2));
        pic(f, Disc, PULLEY, 0.34, rgb(0.75, 0.78, 0.84), 9);
        let load = Thing::node(f.object(), PULLEY);
        pic(&load, Crate, v2(0.0, -0.4), 0.8, Color::WHITE, 9);
        rect(&load, v2(0.0, 0.02), v2(0.5, 0.05), rgb(0.2, 0.2, 0.22), 10);
        Rope { band, marker, drum, load, up, down, pull: 0.2, green: 0.5, to: 0.5, wait: 2.0, jolt: 3.0, swing: 20.0, snap: -9.0, held: false }
    }
    fn tick(&mut self, _: &Kit, d: &mut Desk, i: Input) -> (bool, &'static str) {
        let (dt, t) = (i.dt, d.t);
        self.held |= i.down;
        self.wait -= dt;
        if self.wait <= 0.0 { self.to = roll(0.25, 0.72); self.wait = roll(1.6, 3.0); }
        self.green = towards(self.green, self.to, 0.22 * harder(t, 1.3) * dt);
        self.pull += if i.down { 0.7 } else { -0.5 } * dt;
        self.jolt -= dt;
        if self.jolt <= 0.0 { self.pull += sign() * roll(0.12, 0.2); self.jolt = roll(2.5, 4.0); d.shake = 0.25; CREAK.play(0.3); }
        if self.pull >= 1.0 {
            self.pull = 0.3;
            self.snap = t;
            d.shake = 0.35;
            d.value = 0.0;
            d.specks.burst(12, (0.8, 2.6), Speck { grav: 3.0, ..bit(Soft, DRUM + v2(0.0, 0.45), NO, 0.45, (0.14, 0.02), (rgb(1.0, 0.9, 0.5), rgba(1.0, 0.4, 0.1, 0.0)), 12) });
            CLACK.play(0.35);
        }
        self.pull = self.pull.max(0.0);
        let (right, tight) = ((self.pull - self.green).abs() <= BAND, self.pull > self.green + BAND);
        self.swing = towards(self.swing, if right { 3.0 } else { 28.0 }, if right { 18.0 } else { 12.0 } * dt);
        let lean = self.swing * (t * 2.6).sin();
        if self.pull > 0.01 { self.drum.spin(if i.down { -220.0 } else { 150.0 } * dt); }
        self.band.at(v2(GX, G0 + self.green * GAUGE)).color(if right { rgb(0.5, 1.0, 0.6) } else { rgb(0.3, 0.7, 0.4) });
        self.marker.at(v2(GX, G0 + self.pull * GAUGE));
        // a slack rope hangs, a tight one hums
        let (a, b) = (DRUM + v2(0.0, 0.43), PULLEY + v2(-0.12, 0.1));
        let (way, sag, hum) = ((b - a).normalized(), (self.green - BAND - self.pull).max(0.0) * 1.6, if tight { 0.025 * (t * 70.0).sin() } else { 0.0 });
        for n in 0..14 {
            let k = n as f32 / 13.0;
            self.up.point(n, mix(a, b, k) - v2(0.0, sag * 4.0 * k * (1.0 - k)) + v2(-way.y, way.x) * (hum * (k * core::f32::consts::PI * 3.0).sin()));
        }
        let c = if tight { HEMP.lerp(rgb(1.0, 0.3, 0.2), ((self.pull - self.green - BAND) / 0.2 + 0.4).min(1.0)) } else { HEMP };
        self.up.color(c);
        self.down.color(c);
        let from = PULLEY + v2(0.12, 0.0);
        let load = from + to(lean - 90.0) * (0.75 - 0.3 * self.pull);
        self.load.at(load).turn(lean);
        self.down.point(0, from);
        self.down.point(1, load);
        d.fill(if right { 0.3 } else { -0.35 } * dt);
        (d.high(), if t - self.snap < 1.2 { "CABLE SLIPPED" } else if !self.held { "HOLD TO WINCH, RELEASE TO SLACKEN" } else if right { if d.high() { "TENSION GOOD" } else { "HOLD IT THERE" } } else if tight { "TOO TIGHT: RELEASE" } else { "TOO SLACK: HOLD" })
    }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Desk, _: f32) -> (Vector2, bool) { (C, self.pull < self.green) }
}
