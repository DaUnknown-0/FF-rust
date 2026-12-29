//! Blizzard: hold the weather vane against the wind, or rub the ice off the heater.
use super::*;

/// Degrees to each side of north that count, and how strong one pulls.
const NORTH: f32 = 16.0;
const PULL: f32 = 9.0;
pub struct Vane { vane: Thing, arc: Cord, glow: Cord, angle: f32, speed: f32, gust: f32, to: f32, wait: f32, wind: f32, grabbed: bool }
impl Part for Vane {
    const METER: (&'static str, f32) = ("COURSE", 0.4);
    fn build(k: &Kit, d: &mut Desk) -> Self {
        d.back(rgb(0.5, 0.62, 0.76), rgb(0.24, 0.33, 0.48));
        let f = &d.f;
        pic(f, Soft, C, 3.6, Color::WHITE.alpha(0.22), 3);
        pic(f, Disc, C, 2.96, rgb(0.24, 0.3, 0.42), 4);
        pic(f, Disc, C, 2.72, rgb(0.14, 0.18, 0.27), 4);
        pic(f, Ring(0.03), C, 2.5, rgba(0.8, 0.9, 1.0, 0.6), 5);
        for i in 0..24 {
            let (big, a) = (i % 6 == 0, i as f32 * 15.0);
            rect(f, C + to(a + 90.0) * 1.14, if big { v2(0.045, 0.2) } else { v2(0.025, 0.1) }, rgba(0.85, 0.92, 1.0, if big { 0.9 } else { 0.55 }), 5).turn(a);
        }
        for (i, name) in ["E", "N", "W", "S"].into_iter().enumerate() { k.text(f.object(), C + to(i as f32 * 90.0) * 0.86, name, 1.3, if i == 1 { rgb(0.5, 1.0, 0.6) } else { rgb(0.75, 0.83, 0.95) }, 6); }
        let green = rgb(0.4, 1.0, 0.5);
        let glow = Cord::arc(k, f.object(), C, 1.3, (90.0 - NORTH, 90.0 + NORTH), green.alpha(0.25), 0.3, 6);
        let arc = Cord::arc(k, f.object(), C, 1.3, (90.0 - NORTH, 90.0 + NORTH), green, 0.12, 7);
        let vane = Thing::node(f.object(), C);
        pic(&vane, Pic::Vane, v2(0.05, -0.05), 1.0, Color::BLACK.alpha(0.4), 7);
        pic(&vane, Pic::Vane, NO, 1.0, rgb(1.0, 0.36, 0.28), 8);
        pic(f, Disc, C, 0.34, rgb(0.8, 0.83, 0.88), 9);
        Vane { vane, arc, glow, angle: 40.0, speed: 0.0, gust: 0.0, to: 0.0, wait: 1.2, wind: 0.0, grabbed: false }
    }
    fn tick(&mut self, _: &Kit, d: &mut Desk, i: Input) -> (bool, &'static str) {
        let (dt, t, m) = (i.dt, d.t, i.at - C);
        self.wait -= dt;
        if self.wait <= 0.0 {
            if self.to != 0.0 { self.to = 0.0; self.wait = roll(0.5, 1.1); } else { self.to = sign() * roll(150.0, 270.0) * harder(t, 1.3); self.wait = roll(1.3, 2.2); WHOOSH.play(0.25); }
        }
        self.gust = towards(self.gust, self.to, 600.0 * dt);
        self.wind = self.gust + 30.0 * (t * 3.1).sin();
        let mut pull = 0.0;
        if i.down && m.sqr_magnitude() > 0.02 { self.grabbed = true; pull = PULL * kit::turn(self.angle, angle(m) - 90.0); }
        self.speed += (self.wind + pull - 3.2 * self.speed) * dt;
        self.angle += self.speed * dt;
        if self.angle.abs() > 175.0 { self.angle = 175.0 * self.angle.signum(); self.speed = 0.0; }
        self.vane.turn(self.angle);
        let strong = self.wind.abs();
        if strong > 45.0 && chance(dt * (15.0 + strong * 0.5)) {
            let (way, speed) = (-self.wind.signum(), 2.5 + strong / 55.0);
            d.specks.add(Speck { turn: if way < 0.0 { 180.0 } else { 0.0 }, ..bit(Streak, v2(C.x - way * (HW - 0.3), C.y + roll(0.2 - HH, HH - 0.2)), v2(way * speed, roll(-0.4, 0.1)), (HW * 2.0 - 0.8) / speed, (roll(0.4, 0.75), 0.3), (Color::WHITE.alpha(0.75), Color::WHITE.alpha(0.0)), 10) });
        }
        if chance(dt * 9.0) { d.specks.add(bit(Soft, C + v2(roll(0.2 - HW, HW - 0.2), HH - 0.25), v2(self.wind / -200.0, -0.9), 3.0, (0.09, 0.06), (Color::WHITE.alpha(0.8), Color::WHITE.alpha(0.0)), 10)); }
        let right = self.angle.abs() <= NORTH;
        self.arc.color(if right { rgb(0.8, 1.0, 0.85) } else { rgb(0.4, 1.0, 0.5) });
        self.glow.color(rgba(0.4, 1.0, 0.5, if right { 0.5 } else { 0.2 }));
        d.fill(if right { 0.28 } else { -0.3 } * dt);
        (d.high(), if !self.grabbed { "HOLD AND PULL THE VANE BACK TO N" } else if d.high() { "HOLDING COURSE" } else if self.gust.abs() > 60.0 { "GUST! PULL AGAINST IT" } else { "POINT IT NORTH" })
    }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Desk, _: f32) -> (Vector2, bool) { (C + to(90.0 + (-self.wind / PULL - 0.3 * self.speed).clamp(-150.0, 150.0)), true) }
}

/// The hand, and how fast the ice under it goes. With 0.44 and 7, as in the other version, it grows faster than anybody can rub.
const BRUSH: f32 = 0.6;
const RUB: f32 = 9.0;
const DOTS: usize = Sheet::W * Sheet::H;
/// How thick it is, how uneven, and how close to the edge, where it grows faster.
#[derive(Clone, Copy, Default)]
struct Ice { v: f32, rough: f32, edge: f32 }
pub struct Heater { ice: Vec<Ice>, sheet: Sheet, coils: Vec<(Thing, Thing)>, hand: Thing, rubbed: bool, #[cfg(feature = "play")] clock: f32 }
/// One dot of ice after `dt` seconds; `rub`: 0 to 1, how much the hand is on it.
fn freeze(i: Ice, dt: f32, grow: f32, rub: f32) -> f32 { (i.v + (grow * (0.6 + 1.4 * i.edge + 0.8 * i.rough) - RUB * rub) * dt).clamp(0.0, 1.15) }
impl Heater {
    /// Says how much of the field is covered.
    fn freeze(&mut self, dt: f32, t: f32, hand: Option<Vector2>) -> f32 {
        let (grow, mut covered) = (0.05 + 0.02 * (t / 30.0).min(1.0), 0);
        let ice = &mut self.ice;
        self.sheet.paint(|x, y| {
            let i = &mut ice[y * Sheet::W + x];
            i.v = freeze(*i, dt, grow, hand.map_or(0.0, |h| (1.0 - Sheet::place(x, y).distance(h) / BRUSH).max(0.0)));
            covered += (i.v > 0.35) as usize;
            let s = 0.78 + 0.22 * i.rough;
            [(215.0 * s + 30.0) as u8, (235.0 * s + 15.0) as u8, 255, (245.0 * smooth(0.08, 0.7, i.v)) as u8]
        });
        covered as f32 / DOTS as f32
    }
}
impl Part for Heater {
    const METER: (&'static str, f32) = ("HEAT", 0.55);
    const SECOND: bool = true;
    fn build(_: &Kit, d: &mut Desk) -> Self {
        d.back(rgb(0.2, 0.13, 0.11), rgb(0.09, 0.06, 0.06));
        let f = &d.f;
        let coils = (0..6).map(|i| {
            let p = v2(C.x, C.y - 1.12 + i as f32 * 0.45);
            (stretched(f, Soft, p, v2(HW * 2.0, 0.75), rgba(1.0, 0.45, 0.1, 0.4), 3), plate(f, p, (HW * 2.0 - 0.7, 0.17, 0.08), (rgb(1.0, 0.8, 0.45), rgb(0.95, 0.35, 0.1)), 4))
        }).collect();
        for s in [-1.0, 0.0, 1.0] { plate(f, v2(C.x + s * (HW - 0.32), C.y), (0.2, HH * 2.0 - 0.3, 0.05), (rgb(0.5, 0.52, 0.57), rgb(0.25, 0.26, 0.3)), 5); }
        let ice = (0..DOTS).map(|i| {
            let (x, y) = (i % Sheet::W, i / Sheet::W);
            let (fx, fy) = (x as f32, y as f32);
            let rough = 0.6 * noise(fx * 0.16 + 3.0, fy * 0.16 + 7.0) + 0.4 * noise(fx * 0.7, fy * 0.7 + 2.0);
            let from_edge = x.min(Sheet::W - 1 - x).min(y).min(Sheet::H - 1 - y) as f32 / Sheet::W as f32;
            Ice { v: 0.8 + 0.2 * rough, rough, edge: smooth(0.2, 0.0, from_edge) }
        }).collect();
        Heater { ice, sheet: Sheet::new(d, 11), coils, hand: pic(f, Ring(0.07), C, BRUSH * 2.0, Color::WHITE.alpha(0.4), 14), rubbed: false, #[cfg(feature = "play")] clock: 0.0 }
    }
    fn tick(&mut self, _: &Kit, d: &mut Desk, i: Input) -> (bool, &'static str) {
        let (dt, t, inside_field) = (i.dt, d.t, within(i.at));
        let rub = i.down && inside_field;
        self.rubbed |= rub;
        let covered = self.freeze(dt, t, rub.then_some(i.at));
        if rub && chance(dt * 40.0) {
            let p = i.at - (C - v2(HW, HH));
            let here = ((p.y / Sheet::STEP) as usize).min(Sheet::H - 1) * Sheet::W + ((p.x / Sheet::STEP) as usize).min(Sheet::W - 1);
            if self.ice[here].v > 0.2 { d.specks.add(Speck { grav: 3.0, ..bit(Soft, i.at + inside() * 0.3, inside() * 1.4, 0.5, (0.1, 0.03), (Color::WHITE.alpha(0.95), rgba(0.8, 0.9, 1.0, 0.0)), 13) }); }
        }
        let heat = 1.0 - covered;
        if chance(dt * 6.0 * heat) { d.specks.add(bit(Smoke(0), C + v2(roll(-2.0, 2.0), -0.6), v2(0.0, 0.5), 1.6, (0.4, 1.1), (rgba(1.0, 0.8, 0.6, 0.16), rgba(1.0, 0.8, 0.6, 0.0)), 6)); }
        for (n, (glow, coil)) in self.coils.iter().enumerate() {
            let k = (heat * 1.2).min(1.0) * (0.9 + 0.1 * (t * 6.0 + n as f32).sin());
            coil.color(rgb(0.3, 0.2, 0.2).lerp(Color::WHITE, k));
            glow.color(rgba(1.0, 0.45, 0.1, 0.55 * k));
        }
        self.hand.at(i.at).color(Color::WHITE.alpha(if !inside_field { 0.0 } else if rub { 0.75 } else { 0.35 }));
        let on = covered < 0.45;
        d.value = towards(d.value, heat, dt * 2.0);
        (on, if on { "HEAT FLOWING" } else if !self.rubbed { "HOLD AND RUB THE ICE AWAY" } else { "KEEP RUBBING" })
    }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Desk, dt: f32) -> (Vector2, bool) { self.clock += dt; (C + v2((HW - 0.4) * (self.clock * 2.3).sin(), (HH - 0.35) * (self.clock * 7.1).sin()), true) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn somebody_who_rubs_in_rows_gets_it_warm() {
        let mut ice: Vec<Ice> = (0..DOTS).map(|i| { let (x, y) = (i % Sheet::W, i / Sheet::W); let e = x.min(Sheet::W - 1 - x).min(y).min(Sheet::H - 1 - y) as f32 / Sheet::W as f32; Ice { v: 0.9, rough: 0.5, edge: smooth(0.2, 0.0, e) } }).collect();
        let warm = (0..600).find(|n| {
            let way = *n as f32 / 60.0 * 4.0;
            let (row, x) = ((way / 4.4) as usize, way % 4.4 - 2.2);
            let hand = C + v2(if row % 2 == 0 { x } else { -x }, [-0.95, -0.32, 0.32, 0.95, 0.32, -0.32][row % 6]);
            for (n, i) in ice.iter_mut().enumerate() { i.v = freeze(*i, 1.0 / 60.0, 0.05, (1.0 - Sheet::place(n % Sheet::W, n / Sheet::W).distance(hand) / BRUSH).max(0.0)); }
            ice.iter().filter(|i| i.v > 0.35).count() < DOTS * 45 / 100
        });
        assert!(warm.is_some_and(|n| n > 120), "{warm:?}");
    }
    #[test]
    fn ice_comes_back_and_goes_where_one_rubs() {
        let i = Ice { v: 0.5, rough: 0.5, edge: 0.0 };
        assert!(freeze(i, 1.0, 0.05, 0.0) > 0.5 && freeze(i, 0.1, 0.05, 1.0) < 0.0001);
        assert!(freeze(Ice { edge: 1.0, ..i }, 1.0, 0.05, 0.0) > freeze(i, 1.0, 0.05, 0.0));
        assert_eq!(freeze(Ice { v: 1.15, ..i }, 9.0, 0.05, 0.0), 1.15);
    }
}
