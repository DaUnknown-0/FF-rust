//! Blackout: set the tripped breakers by the light of a torch. Comms Chaos: two sliders, until both waves are the same.
use super::*;

const COLS: usize = 4;
const LAMP: f32 = 1.1;
const LEVER: (Color, Color) = (rgb(1.0, 0.5, 0.22), rgb(0.9, 0.92, 0.95));
const LED: Color = rgb(0.3, 1.0, 0.5);
const TRIPPED: [&str; 13] = ["", "", "2 BREAKERS TRIPPED", "3 BREAKERS TRIPPED", "4 BREAKERS TRIPPED", "5 BREAKERS TRIPPED", "6 BREAKERS TRIPPED", "7 BREAKERS TRIPPED", "8 BREAKERS TRIPPED", "9 BREAKERS TRIPPED", "10 BREAKERS TRIPPED", "11 BREAKERS TRIPPED", "12 BREAKERS TRIPPED"];
/// `pos`: 0 off, 1 on.
struct Breaker { at: Vector2, tripped: bool, pos: f32, lever: Thing, led: Thing, glow: Thing }
pub struct Fuses { l: Vec<Breaker>, /** where it sparks, until when */ sparks: Vec<(Vector2, f32)>, sheet: Sheet, lamp: Thing, next: f32, wrong: f32, #[cfg(feature = "play")] clock: f32 }
impl Fuses {
    fn trip(&mut self, d: &mut Desk, n: usize) {
        let b = &mut self.l[n];
        b.tripped = true;
        self.sparks.push((b.at, d.t + 0.45));
        d.specks.burst(9, (0.6, 2.2), Speck { grav: 2.5, ..bit(Soft, b.at, NO, 0.4, (0.13, 0.02), (rgb(1.0, 0.95, 0.6), rgba(1.0, 0.5, 0.1, 0.0)), 13) });
        d.specks.add(bit(Soft, b.at, NO, 0.15, (0.5, 0.9), (rgba(1.0, 1.0, 0.85, 0.9), rgba(1.0, 0.8, 0.4, 0.0)), 13));
        CLACK.play(0.3);
    }
    fn one_that_is_on(&self) -> Option<usize> { let on: Vec<usize> = (0..self.l.len()).filter(|n| !self.l[*n].tripped).collect(); if on.is_empty() { None } else { Some(on[pick(on.len())]) } }
}
impl Part for Fuses {
    const METER: (&'static str, f32) = ("POWER", 0.8);
    fn build(k: &Kit, d: &mut Desk) -> Self {
        d.back(rgb(0.3, 0.32, 0.36), rgb(0.2, 0.21, 0.25));
        let f = &d.f;
        for r in 0..3 { plate(f, v2(C.x, C.y + (1.0 - r as f32) * 0.98 - 0.43), (HW * 2.0 - 0.3, 0.12, 0.03), (rgb(0.14, 0.15, 0.18), rgb(0.08, 0.09, 0.11)), 3); }
        for i in 0..14 { rect(f, v2(C.x - HW + 0.2 + i as f32 * 0.38, C.y - HH + 0.07), v2(0.19, 0.1), rgb(0.95, 0.78, 0.15), 3); }
        let l = (0..COLS * 3).map(|i| {
            let p = C + v2(((i % COLS) as f32 - 1.5) * 1.25, (1.0 - (i / COLS) as f32) * 0.98 + 0.06);
            plate(f, p, (0.9, 0.8, 0.08), (rgb(0.5, 0.53, 0.58), rgb(0.3, 0.32, 0.37)), 4);
            plate(f, p - v2(0.12, 0.0), (0.24, 0.54, 0.05), (rgb(0.03, 0.03, 0.04), rgb(0.09, 0.09, 0.11)), 5);
            let lever = plate(f, p, (0.34, 0.22, 0.05), (Color::WHITE, rgb(0.62, 0.62, 0.66)), 7);
            let glow = pic(f, Soft, p + v2(0.24, 0.2), 0.42, LED, 6);
            pic(f, Disc, p + v2(0.24, 0.2), 0.19, rgb(0.1, 0.1, 0.12), 6);
            let led = pic(f, Disc, p + v2(0.24, 0.2), 0.14, LED, 7);
            for s in [-1.0, 1.0] { pic(f, Disc, p + v2(0.37, -0.31) * s, 0.07, rgb(0.6, 0.62, 0.66), 6); }
            k.text(f.object(), p + v2(0.24, -0.16), &(i + 1).to_string(), 1.0, rgb(0.88, 0.9, 0.93), 7);
            Breaker { at: p, tripped: false, pos: 1.0, lever, led, glow }
        }).collect();
        let lamp = pic(f, Soft, C, LAMP * 2.2, rgba(1.0, 0.85, 0.55, 0.16), 10);
        let mut s = Fuses { l, sparks: Vec::new(), sheet: Sheet::new(d, 12), lamp, next: 2.2, wrong: -9.0, #[cfg(feature = "play")] clock: 0.0 };
        for _ in 0..4 { if let Some(n) = s.one_that_is_on() { s.l[n].tripped = true; s.l[n].pos = 0.0; } }
        s
    }
    fn tick(&mut self, _: &Kit, d: &mut Desk, i: Input) -> (bool, &'static str) {
        let (dt, t, lit) = (i.dt, d.t, within(i.at));
        let count = |l: &[Breaker]| l.iter().filter(|b| b.tripped).count();
        self.next -= dt;
        if self.next <= 0.0 { self.next = roll(1.7, 2.7); if count(&self.l) < 6 { if let Some(n) = self.one_that_is_on() { self.trip(d, n); } } }
        if let Some(n) = (0..self.l.len()).find(|n| kit::within(i.at, self.l[*n].at, v2(0.45, 0.4))).filter(|_| i.pressed && lit) {
            if self.l[n].tripped {
                self.l[n].tripped = false;
                CLICK.play(0.35);
                d.specks.add(bit(Soft, self.l[n].at + v2(0.24, 0.2), NO, 0.3, (0.3, 1.0), (rgba(0.4, 1.0, 0.55, 0.8), rgba(0.4, 1.0, 0.55, 0.0)), 11));
            } else { self.trip(d, n); self.wrong = t; }
        }
        self.sparks.retain(|s| s.1 > t);
        let mut flick = 0.9 + 0.1 * noise(t * 9.0, 0.3);
        if noise(t * 1.7, 4.2) > 0.78 { flick *= 0.55 + 0.45 * noise(t * 40.0, 1.1); }
        // dark everywhere but around the lamp, and for a moment where it sparks
        let (r, sparks) = (LAMP * flick, &self.sparks);
        self.sheet.paint(|x, y| {
            let p = Sheet::place(x, y);
            let light = sparks.iter().fold(if lit { smooth(r, r * 0.3, p.distance(i.at)) } else { 0.0 }, |l, (at, until)| l.max(0.8 * ((until - t) / 0.45).clamp(0.0, 1.0) * smooth(0.7, 0.1, p.distance(*at))));
            [3, 5, 10, (255.0 * 0.975 * (1.0 - light)) as u8]
        });
        self.lamp.at(i.at).color(rgba(1.0, 0.85, 0.55, if lit { 0.16 * flick } else { 0.0 }));
        for b in &mut self.l {
            b.pos = towards(b.pos, if b.tripped { 0.0 } else { 1.0 }, dt * 9.0);
            b.lever.at(b.at + v2(-0.12, lerp(-0.14, 0.14, b.pos))).color(LEVER.0.lerp(LEVER.1, b.pos));
            b.led.color(if b.tripped { rgb(0.55, 0.1, 0.1) } else { LED });
            b.glow.color(if b.tripped { rgba(1.0, 0.2, 0.1, 0.25) } else { LED.alpha(0.5) });
        }
        let n = count(&self.l);
        d.value = towards(d.value, (1.0 - n as f32 / 6.0).max(0.0), dt * 1.5);
        (n <= 1, if t - self.wrong < 1.2 { "THAT ONE WAS FINE" } else if n <= 1 { "POWER HOLDING" } else if !lit { "MOVE THE FLASHLIGHT OVER THE PANEL" } else { TRIPPED[n] })
    }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Desk, dt: f32) -> (Vector2, bool) { self.clock += dt; self.l.iter().find(|b| b.tripped).map_or((C, false), |b| (b.at, self.clock % 0.5 < 0.12)) }
}

const POINTS: i32 = 72;
const SW: f32 = 4.3;
const SH: f32 = 2.15;
/// Both this close: locked.
const LOCK: f32 = 0.09;
const S: Vector2 = v2(C.x + 0.32, C.y + 0.3);
/// The rails of the two sliders: `amp` upright on the left, `freq` flat below.
const RAILS: [(Vector2, Vector2); 2] = [(v2(C.x - 2.3, S.y - 0.95), v2(C.x - 2.3, S.y + 0.8)), (v2(S.x - 2.0, C.y - 1.28), v2(S.x + 2.0, C.y - 1.28))];
const PHOSPHOR: Color = rgb(0.6, 1.0, 0.75);
/// Everything in pairs: height and pace of the wave.
pub struct Wave { mine: [f32; 2], goal: [f32; 2], drift: [f32; 2], wait: f32, ding: f32, grab: Option<usize>, ever: bool, locked: bool, target: Cord, line: Cord, glow: Cord, dots: Vec<Thing>, lamp: Thing, knobs: [Thing; 2], #[cfg(feature = "play")] hold: Option<usize> }
/// Where the wave is at `k` of its way, without noise.
fn wave([a, f]: [f32; 2], k: f32, t: f32) -> f32 { (0.16 + 0.74 * a) * (SH / 2.0 - 0.12) * (core::f32::consts::TAU * (1.5 + 4.0 * f) * (k - 0.5) + t * 2.5).sin() }
fn draw(l: &[&Cord], w: [f32; 2], t: f32, rough: f32) {
    for i in 0..POINTS {
        let k = i as f32 / (POINTS - 1) as f32;
        let mut y = wave(w, k, t);
        if rough > 0.0 { y = (y + roll(-rough, rough)).clamp(0.08 - SH / 2.0, SH / 2.0 - 0.08); }
        for l in l { l.point(i, S + v2(0.1 - SW / 2.0 + k * (SW - 0.2), y)); }
    }
}
impl Part for Wave {
    const METER: (&'static str, f32) = ("SIGNAL", 0.6);
    fn build(k: &Kit, d: &mut Desk) -> Self {
        d.back(rgb(0.2, 0.22, 0.25), rgb(0.1, 0.11, 0.13));
        let f = &d.f;
        plate(f, S, (SW + 0.2, SH + 0.2, 0.12), (rgb(0.42, 0.45, 0.5), rgb(0.22, 0.24, 0.28)), 3);
        plate(f, S, (SW, SH, 0.08), (rgb(0.02, 0.11, 0.08), rgb(0.01, 0.05, 0.04)), 4);
        let grid = |main: bool| rgba(0.4, 1.0, 0.6, if main { 0.3 } else { 0.13 });
        for i in 1..10 { rect(f, S + v2(SW * (i as f32 / 10.0 - 0.5), 0.0), v2(0.012, SH - 0.1), grid(i == 5), 5); }
        for i in 1..6 { rect(f, S + v2(0.0, SH * (i as f32 / 6.0 - 0.5)), v2(SW - 0.1, 0.012), grid(i == 3), 5); }
        let target = Cord::new(k, f.object(), rgba(1.0, 0.85, 0.35, 0.55), 0.05, 6, POINTS);
        let glow = Cord::new(k, f.object(), rgba(0.4, 1.0, 0.6, 0.18), 0.18, 7, POINTS);
        let line = Cord::new(k, f.object(), rgb(0.7, 1.0, 0.8), 0.055, 8, POINTS);
        let dots = (0..28).map(|_| pic(f, Soft, S, 0.08, Color::WHITE.alpha(0.0), 9)).collect();
        let lamp = pic(f, Disc, S + v2(SW / 2.0 - 0.2, SH / 2.0 - 0.2), 0.16, Color::RED, 9);
        for (n, (a, b)) in RAILS.into_iter().enumerate() {
            let long = a.distance(b) + 0.3;
            plate(f, mix(a, b, 0.5), if n == 0 { (0.18, long, 0.08) } else { (long, 0.18, 0.08) }, (rgb(0.04, 0.05, 0.06), rgb(0.09, 0.1, 0.12)), 4);
            for i in 0..=8 { let p = mix(a, b, i as f32 / 8.0); let (at, size) = if n == 0 { (p + v2(0.2, 0.0), v2(0.1, 0.015)) } else { (p + v2(0.0, 0.2), v2(0.015, 0.1)) }; rect(f, at, size, Color::WHITE.alpha(0.4), 5); }
        }
        for (at, word) in [(RAILS[0].1 + v2(0.0, 0.32), "AMP"), (RAILS[1].0 - v2(0.5, 0.0), "FREQ")] { k.text(f.object(), at, word, 0.85, rgb(0.8, 0.82, 0.86), 6); }
        let knobs = [0, 1].map(|_| {
            let n = Thing::node(f.object(), NO);
            pic(&n, Soft, v2(0.03, -0.04), 0.6, Color::BLACK.alpha(0.5), 9);
            pic(&n, Disc, NO, 0.42, rgb(1.0, 0.78, 0.3), 10);
            pic(&n, Disc, NO, 0.16, rgb(0.25, 0.2, 0.12), 11);
            n
        });
        let goal = [0, 1].map(|_| if chance(0.5) { roll(0.08, 0.25) } else { roll(0.75, 0.92) });
        Wave { mine: [0.5; 2], goal, drift: goal, wait: 3.0, ding: -9.0, grab: None, ever: false, locked: false, target, line, glow, dots, lamp, knobs, #[cfg(feature = "play")] hold: None }
    }
    fn tick(&mut self, _: &Kit, d: &mut Desk, i: Input) -> (bool, &'static str) {
        let (dt, t, m) = (i.dt, d.t, i.at);
        self.wait -= dt;
        if self.wait <= 0.0 { self.drift = [roll(0.08, 0.92), roll(0.08, 0.92)]; self.wait = roll(2.5, 4.5); }
        for n in 0..2 { self.goal[n] = towards(self.goal[n], self.drift[n], 0.07 * harder(t, 1.3) * dt); }
        if i.pressed {
            let [(a0, a1), (f0, f1)] = RAILS;
            self.grab = if (m.x - a0.x).abs() < 0.4 && m.y > a0.y - 0.3 && m.y < a1.y + 0.3 { Some(0) } else if (m.y - f0.y).abs() < 0.35 && m.x > f0.x - 0.3 && m.x < f1.x + 0.3 { Some(1) } else { None };
            if self.grab.is_some() { self.ever = true; CLICK.play(0.2); }
        }
        if !i.down { self.grab = None; }
        match self.grab { Some(0) => self.mine[0] = part(m.y, RAILS[0].0.y, RAILS[0].1.y), Some(_) => self.mine[1] = part(m.x, RAILS[1].0.x, RAILS[1].1.x), None => () }
        let off = [0, 1].map(|n| (self.mine[n] - self.goal[n]).abs());
        let locked = off.iter().all(|o| *o < LOCK);
        let rough = ((off[0] + off[1]) / 0.44).min(1.0);
        if locked && !self.locked && t - self.ding > 2.0 { DING.play(0.25); self.ding = t; }
        self.locked = locked;
        draw(&[&self.target], self.goal, t, 0.0);
        draw(&[&self.line, &self.glow], self.mine, t, rough * 0.22);
        let c = if locked { PHOSPHOR } else { PHOSPHOR.lerp(rgb(1.0, 0.55, 0.35), rough) };
        self.line.color(c);
        self.glow.color(c.alpha(if locked { 0.3 } else { 0.14 }));
        for o in &self.dots { o.at(S + v2(roll(0.1 - SW / 2.0, SW / 2.0 - 0.1), roll(0.1 - SH / 2.0, SH / 2.0 - 0.1))).color(rgba(0.8, 1.0, 0.85, rough * roll(0.2, 0.7))); }
        self.lamp.color(if locked { LED } else { rgba(1.0, 0.25, 0.2, 0.5 + 0.5 * (t * 6.0).sin().abs()) });
        for (n, o) in self.knobs.iter().enumerate() { o.at(mix(RAILS[n].0, RAILS[n].1, self.mine[n])).size(if self.grab == Some(n) { 1.15 } else { 1.0 }); }
        d.value = towards(d.value, 1.0 - rough, dt * 2.0);
        (locked, if locked { "SIGNAL LOCKED" } else if !self.ever { "DRAG THE SLIDERS UNTIL THE WAVES MATCH" } else if off[0] > off[1] { "ADJUST AMP" } else { "ADJUST FREQ" })
    }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Desk, _: f32) -> (Vector2, bool) {
        let (off, at) = ([0, 1].map(|n| (self.mine[n] - self.goal[n]).abs()), |n: usize, v: f32| mix(RAILS[n].0, RAILS[n].1, v));
        let Some(n) = self.hold else {
            if off[0].max(off[1]) < 0.03 { return (C, false); }
            let n = if off[0] > off[1] { 0 } else { 1 };
            self.hold = Some(n);
            return (at(n, self.mine[n]), true);
        };
        let down = off[n] > 0.01;
        if !down { self.hold = None; }
        (at(n, self.goal[n]), down)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_wave_stays_on_the_screen() {
        for i in 0..300 { let v = i as f32 / 299.0; for w in [[0.0, 0.0], [1.0, 0.3], [1.0, 1.0]] { assert!(wave(w, v, 1.3).abs() <= SH / 2.0 - 0.08); } }
    }
}
