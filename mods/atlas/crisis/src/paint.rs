//! Every picture of the crises that is drawn and in no file. A picture is a value; whoever wants it asks `Pic::Soft.get()`. The big ones are drawn
//! ahead on another thread (`ahead`).
use crate::tools::*;
use atlas_base::prelude::*;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pic {
    Soft, Smoke(u8), Streak, Rock, Scorch(u8), Lava(u8), Crack(u8), /** ice at the edges of the screen */ Frost, Band, Solid, /** night with the light of a torch cut out */ Night, MapDot,
    // of the repair windows, in their size
    Plate { w: f32, h: f32, r: f32, top: Color, bottom: Color }, Frame { w: f32, h: f32, t: f32 }, Scan(f32), Disc, Ring(f32), Stars(f32), Flame, Blades, Wheel, Vane, Crate,
}
use Pic::*;
/// Pixels per unit of the plates.
const PPU: f32 = 64.0;
/// How wide the night is that hangs on the player.
pub const NIGHT: f32 = 30.0;
/// Distance to a rounded rectangle, negative inside.
fn rounded(x: f32, y: f32, hw: f32, hh: f32, r: f32) -> f32 { let (qx, qy) = (x.abs() - hw + r, y.abs() - hh + r); qx.max(qy).min(0.0) + qx.max(0.0).hypot(qy.max(0.0)) - r }
fn grey(v: f32, a: f32) -> Color { Color::new(v, v, v, a) }
/// Unity's `Color.Lerp` with the opacity.
fn blend(a: Color, b: Color, t: f32) -> Color { a.lerp(b, t) }
fn one(v: f32) -> f32 { v.clamp(0.0, 1.0) }

impl Pic {
    /// Pixels, and how many units wide the sprite is.
    fn size(self) -> (usize, usize, f32) {
        let px = |v: f32| (v * PPU).round().max(8.0) as usize;
        match self {
            Soft | Rock | Crate => (64, 64, 1.0),
            Smoke(_) => (96, 96, 1.0),
            Streak => (128, 24, 1.0),
            Scorch(_) | Lava(_) | Crack(_) | Ring(_) | Wheel => (128, 128, 1.0),
            Frost => (256, 144, 16.0),
            Band => (8, 64, 1.0),
            Solid => (4, 4, 1.0),
            Night => (512, 512, NIGHT),
            MapDot => (48, 48, 0.3),
            Plate { w, h, .. } => (px(w), px(h), w),
            Frame { w, h, t } => (px(w + 2.0 * t), px(h + 2.0 * t), w + 2.0 * t),
            Scan(h) => (8, px(h), 8.0 / PPU),
            Disc => (64, 64, 1.0),
            Stars(w) => (224, 140, w),
            Flame => (48, 80, 0.6),
            Blades => (160, 160, 1.0),
            Vane => (56, 246, 0.5),
        }
    }
    /// The colour at a place, 0 to 1 from the left and from the bottom.
    fn shade(self, u: f32, v: f32) -> Color {
        let (dx, dy) = (u - 0.5, v - 0.5);
        let (x, y) = (dx * 2.0, dy * 2.0);
        let r = x.hypot(y);
        match self {
            Soft => grey(1.0, one(1.0 - r).powf(1.8)),
            Smoke(i) => {
                let i = i as f32;
                let n = cloud(u * 3.2 + i * 7.1, v * 3.2 + i * 3.3, 4);
                grey(0.8 + 0.2 * n, smooth(1.0, 0.35, r + (n - 0.5) * 0.6) * (0.65 + 0.35 * n))
            }
            Streak => { let half = 0.08 + 0.42 * u * u; grey(1.0, u.powf(1.6) * smooth(1.0, 0.2, dy.abs() / half.max(0.01)) * smooth(1.0, 0.9, u)) }
            Rock => {
                let a = dy.atan2(dx);
                let edge = 0.72 + 0.12 * noise(a.cos() * 1.6 + 3.0, a.sin() * 1.6 + 3.0) * 2.0 - 0.12;
                if r >= edge { return Color::new(1.0, 0.5, 0.1, smooth(1.0, edge, r) * 0.8); }
                let lit = one(0.45 + (dx + dy) * 0.9) * (0.6 + 0.5 * cloud(u * 6.0, v * 6.0, 3));
                blend(Color::rgb(0.28 + 0.25 * lit, 0.22 + 0.18 * lit, 0.2 + 0.14 * lit), Color::rgb(1.0, 0.55, 0.15), smooth(edge - 0.18, edge, r) * 0.7)
            }
            Scorch(i) => {
                let (i, r) = (i as f32, dx.hypot(dy * 1.25) * 2.0);
                let body = smooth(1.0, 0.55, r + (cloud(u * 4.0 + i * 9.0, v * 4.0 + i * 4.0, 4) - 0.5) * 0.5);
                let crack = smooth(0.035, 0.0, (cloud(u * 7.0 + i * 2.0, v * 7.0, 3) - 0.5).abs()) * smooth(0.75, 0.2, r);
                let c = Color::new(0.07, 0.05, 0.045, body * 0.88);
                blend(c, Color::new(1.0, 0.5 + 0.3 * smooth(0.5, 0.0, r), 0.1, c.a.max(crack)), crack)
            }
            Lava(i) => {
                let i = i as f32;
                let r = dx.hypot(dy * 1.35) * 2.0 + (cloud(u * 3.0 + i * 11.0, v * 3.0 + i * 5.0, 4) - 0.5) * 0.55;
                let hot = smooth(0.12, 0.02, (cloud(u * 9.0 + i, v * 9.0, 3) - 0.5).abs());
                blend(blend(Color::rgb(1.0, 0.42, 0.05), Color::rgb(1.0, 0.92, 0.45), hot), Color::rgb(0.25, 0.06, 0.03), smooth(0.6, 0.9, r) * 0.85).alpha(smooth(1.0, 0.88, r))
            }
            // needs to know its cracks: see `draw`
            Crack(_) => Color::CLEAR,
            Frost => { let n = cloud(u * 14.0, v * 8.0, 4); grey(1.0, smooth(0.72, 1.25, (x * x * 0.8 + y * y * 1.1).sqrt() + (n - 0.5) * 0.35) * (0.75 + 0.25 * n)) }
            Band => grey(1.0, smooth(1.0, 0.0, y.abs()) * (0.6 + 0.4 * (v * 32.0 * core::f32::consts::PI).sin())),
            Solid => Color::WHITE,
            Night => {
                let (wx, r) = (dx * NIGHT, dx.hypot(dy) * NIGHT);
                let circle = one((0.9 - r) / 0.25);
                let cone = if wx > 0.0 { one((30.0 - (dy * NIGHT).atan2(wx).abs().to_degrees()) / 6.0) * one((4.2 - r) / 1.2) } else { 0.0 };
                Color::new(0.0, 0.0, 0.0, 250.0 / 255.0 * (1.0 - circle.max(cone)))
            }
            MapDot => { let ink = smooth(0.68, 0.76, r); Color::new(1.0 - 0.92 * ink, 1.0 - 0.92 * ink, 1.0 - 0.9 * ink, smooth(1.0, 0.92, r)) }
            Plate { w, h, r, top, bottom } => {
                let (d, px) = (rounded(dx * w, dy * h, w / 2.0, h / 2.0, r), 1.0 / PPU);
                let edge = one(1.0 + d / 0.06);
                let (light, dark) = (edge * edge * y * 0.22, if d > -px * 1.6 { 0.4 } else { 1.0 });
                let c = blend(bottom, top, v);
                Color::new((c.r + light) * dark, (c.g + light) * dark, (c.b + light) * dark, c.a * one(0.5 - d / px))
            }
            Frame { w, h, t } => {
                let (x, y, px) = (dx * (w + 2.0 * t), dy * (h + 2.0 * t), 1.0 / PPU);
                let (out, inn) = (rounded(x, y, w / 2.0 + t, h / 2.0 + t, 0.12), rounded(x, y, w / 2.0, h / 2.0, 0.05));
                if inn < 0.0 { let s = one(1.0 + inn / 0.32); return Color::new(0.0, 0.0, 0.0, s * s * 0.6); }
                let mut s = 0.27 + 0.2 * (one(inn / t) * core::f32::consts::PI).sin() + dy * 0.1;
                if inn < px * 1.6 || out > -px * 1.6 { s *= 0.35; }
                Color::new(s * 0.86, s * 0.95, s * 1.1, one(0.5 - out / px))
            }
            Scan(h) => Color::BLACK.alpha(if (v * (h * PPU).round()) as i32 % 4 == 0 { 0.16 } else { 0.0 }),
            Disc => {
                let light = one(0.66 + 0.34 * (-x * 0.5 + y * 0.75));
                let spec = one(1.0 - (x + 0.35).hypot(y - 0.4) / 0.5).powi(2) * 0.4;
                grey(light * (if r > 0.86 { 0.5 } else { 1.0 }) + spec, one((1.0 - r) * 32.0))
            }
            Ring(t) => grey(1.0, one((1.0 - r) * 40.0) * one((r - (1.0 - t)) * 40.0)),
            Stars(_) => {
                let (a, b) = (smooth(0.42, 0.8, cloud(u * 3.0 + 1.7, v * 2.0 + 5.2, 3)), smooth(0.5, 0.85, cloud(u * 2.0 + 9.0, v * 3.0 + 2.0, 3)));
                Color::rgb(0.015 + 0.11 * a + 0.01 * b, 0.02 + 0.03 * a + 0.09 * b, 0.06 + 0.16 * a + 0.12 * b)
            }
            Flame => {
                let k = (0.32 - v) / 0.32;
                let w = if v < 0.32 { (1.0 - k * k).max(0.0).sqrt() } else { (1.0 - (v - 0.32) / 0.68).max(0.0).powf(0.8) };
                let e = x.abs() / (w * 0.85).max(0.02);
                let core = smooth(0.75, 0.0, e) * (1.0 - v * 0.55);
                Color::new(1.0, 0.5 + 0.5 * core, 0.12 + 0.8 * core, smooth(1.0, 0.5, e))
            }
            Blades => {
                if !(0.15..=0.99).contains(&r) { return Color::WHITE.alpha(0.0); }
                let f = (y.atan2(x) / core::f32::consts::TAU * 11.0 + r * 0.9).rem_euclid(1.0);
                let s = 0.4 + 0.6 * f;
                Color::new(s, s, s * 1.05, smooth(0.0, 0.07, f) * smooth(0.66, 0.56, f) * one((0.99 - r) * 30.0) * one((r - 0.15) * 30.0))
            }
            Wheel => {
                let ring = one((1.0 - r) * 30.0) * one((r - 0.74) * 30.0);
                let spoke = if r < 0.8 { one((0.09 - x.abs()) * 30.0).max(one((0.09 - y.abs()) * 30.0)) } else { 0.0 };
                let hub = one((0.27 - r) * 30.0);
                grey(0.72 + 0.28 * (-x * 0.5 + y * 0.7) + 0.12 * hub, ring.max(spoke).max(hub))
            }
            Vane => {
                let w = if v > 0.78 { (1.0 - v) / 0.22 } else if v < 0.2 { 0.22 + (0.2 - v) / 0.2 * 0.7 } else { 0.17 };
                grey(if u < 0.5 { 1.0 } else { 0.72 }, one((w - x.abs()) * 14.0))
            }
            Crate => {
                let e = u.min(1.0 - u).min(v.min(1.0 - v));
                let beam = e < 0.14 || (u - v).abs() < 0.07 || (u + v - 1.0).abs() < 0.07;
                let n = (0.9 + 0.1 * (v * 40.0).sin() + dy * 0.15) * if e < 0.035 { 0.45 } else { 1.0 };
                let c = if beam { [0.66, 0.45, 0.24] } else { [0.5, 0.33, 0.17] };
                Color::rgb(c[0] * n, c[1] * n, c[2] * n)
            }
        }
    }
    /// Row by row from the bottom, as the graphics card wants it.
    fn draw(self) -> Vec<u8> {
        let (w, h, _) = self.size();
        let mut out = Vec::with_capacity(w * h * 4);
        let mut put = |c: Color| out.extend([c.r, c.g, c.b, c.a].map(|v| (one(v) * 255.0) as u8));
        if let Crack(i) = self {
            for d in cracks(w, 77 + i as u32) {
                let c = blend(Color::new(0.08, 0.04, 0.03, smooth(6.0, 1.5, d) * 0.75), Color::rgb(1.0, 0.75, 0.25), smooth(1.8, 0.4, d));
                put(c);
            }
            return out;
        }
        for y in 0..h { for x in 0..w { put(self.shade((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32)); } }
        out
    }
    pub fn get(self) -> Sprite {
        if let Some(s) = S.made.borrow().iter().find(|m| m.0 == self).and_then(|m| m.1.get().live()) { return s; }
        let ready = { let mut l = AHEAD.lock().unwrap_or_else(|e| e.into_inner()); l.iter().position(|m| m.0 == self).map(|i| l.swap_remove(i).1) };
        let (dots, (w, h, wide)) = (ready.unwrap_or_else(|| self.draw()), self.size());
        let t = Texture2D::new_Int32_Int32_TextureFormat_Int32_Boolean(w as i32, h as i32, TextureFormat::RGBA32, 1, false);
        t.LoadRawTextureData_IntPtr_Int32(dots.as_ptr() as usize, dots.len() as i32);
        t.set_wrapMode(TextureWrapMode::Clamp);
        t.set_filterMode(FilterMode::Bilinear);
        t.Apply_Boolean_Boolean(false, true);
        let s = art::cut(t, art::whole(t), v2(0.5, 0.5), w as f32 / wide);
        keep(t);
        keep(s);
        let mut made = S.made.borrow_mut();
        made.retain(|m| m.0 != self);
        made.push((self, Gc::new(s)));
        s
    }
}
type Dots = (Pic, Vec<u8>);
static AHEAD: std::sync::LazyLock<Arc<Mutex<Vec<Dots>>>> = std::sync::LazyLock::new(Default::default);
struct State { made: RefCell<Vec<(Pic, Gc<Sprite>)>> }
static S: MainCell<State> = MainCell::new(State { made: RefCell::new(Vec::new()) });
/// Draws these on another thread. Whoever wants one before it is ready draws it himself.
pub fn ahead(mut l: Vec<Pic>) {
    l.retain(|p| !S.made.borrow().iter().any(|m| m.0 == *p));
    if l.is_empty() { return; }
    info!("[Atlas/VanillaCrisis] fx: {} picture(s) in the background", l.len());
    std::thread::spawn(move || for p in l {
        let dots = p.draw();
        let mut all = AHEAD.lock().unwrap_or_else(|e| e.into_inner());
        if !all.iter().any(|m| m.0 == p) { all.push((p, dots)); }
    });
}
/// Four cracks that run from the middle outwards: how far every dot is from the next one.
fn cracks(n: usize, seed: u32) -> Vec<f32> {
    struct Walk { near: Vec<f32>, n: i32, seed: u32 }
    impl Walk {
        fn unit(&mut self) -> f32 { self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223); (self.seed >> 8) as f32 / (1 << 24) as f32 }
        fn go(&mut self, mut p: Vector2, mut a: f32, steps: i32, depth: i32) {
            for _ in 0..steps {
                a += (self.unit() - 0.5) * 0.9;
                p = p + v2(a.cos(), a.sin()) * 2.2;
                for y in -6..=6 { for x in -6..=6 {
                    let (px, py) = (p.x as i32 + x, p.y as i32 + y);
                    if px < 0 || py < 0 || px >= self.n || py >= self.n { continue; }
                    let d = &mut self.near[(py * self.n + px) as usize];
                    *d = d.min((x as f32).hypot(y as f32));
                } }
                if depth < 2 && self.unit() < 0.08 { let side = if self.unit() < 0.5 { 0.9 } else { -0.9 }; self.go(p, a + side, steps / 2, depth + 1); }
            }
        }
    }
    let mut w = Walk { near: vec![99.0; n * n], n: n as i32, seed };
    for b in 0..4 { let a = b as f32 * core::f32::consts::FRAC_PI_2 + w.unit(); w.go(v2(n as f32 / 2.0, n as f32 / 2.0), a, 22, 0); }
    w.near
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: [Pic; 24] = [Soft, Smoke(0), Smoke(2), Streak, Rock, Scorch(0), Scorch(1), Lava(0), Lava(1), Crack(0), Crack(2), Frost, Band, Solid, Night, MapDot, Frame { w: 5.3, h: 3.2, t: 0.17 }, Scan(3.2), Disc, Ring(0.1), Stars(5.48), Flame, Blades, Vane];
    #[test]
    fn every_picture_has_its_size_and_is_not_empty() {
        for p in ALL {
            let ((w, h, wide), d) = (p.size(), p.draw());
            assert!(d.len() == w * h * 4 && wide > 0.0, "{p:?}");
            assert!(d.chunks(4).any(|c| c[3] > 30), "{p:?} is empty");
        }
    }
    #[test]
    fn round_things_end_before_the_edge() {
        for p in [Soft, Smoke(1), Rock, Scorch(1), Lava(0), Disc, Ring(0.12), Wheel, Crack(1)] {
            let ((w, _, _), d) = (p.size(), p.draw());
            for corner in [0, w - 1] { assert!(d[corner * 4 + 3] < 4, "{p:?}"); }
        }
    }
    #[test]
    fn the_torch_lights_forward() {
        let at = |x: f32, y: f32| Night.shade(0.5 + x / NIGHT, 0.5 + y / NIGHT).a;
        assert!(at(0.3, 0.0) < 0.1 && at(2.5, 0.0) < 0.1 && at(-2.5, 0.0) > 0.9 && at(0.0, 2.5) > 0.9 && at(5.0, 0.0) > 0.9);
    }
}
