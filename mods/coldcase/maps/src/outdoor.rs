//! What the outdoor places of the winter maps share (C# WinterOutdoor): snowflakes around the camera, invisible over a roof, and the
//! breath of everybody who stands in the cold.
use atlas_base::art;
use atlas_base::prelude::*;
use cc_base::SEASON;

/// `x0, y0, x1, y1` in metres of the world.
pub struct Box4(pub f32, pub f32, pub f32, pub f32);
pub fn any(boxes: &[Box4], x: f32, y: f32) -> bool { boxes.iter().any(|b| x >= b.0 && x < b.2 && y >= b.1 && y < b.3) }

/// `Random.Range`.
pub fn range(a: f32, b: f32) -> f32 { Random::Range(a, b) }

/// The soft dot of a flake and of a puff of breath: 32 pixels, 0.32 units.
pub fn dot() -> Sprite {
    SEASON.made("cc_winter_dot", || {
        let t = common::ui::paint_colors(32, 32, |x, y| {
            let (dx, dy) = (x / 32.0 * 2.0 - 1.0, y / 32.0 * 2.0 - 1.0);
            let a = (1.0 - dx.hypot(dy)).clamp(0.0, 1.0);
            Color::WHITE.alpha(a * a)
        });
        Some(art::cut(t, art::whole(t), v2(0.5, 0.5), 100.0))
    })
}

pub const Z: f32 = -5.0;
pub struct Flake { pub t: Gc<Transform>, r: Gc<SpriteRenderer>, pub at: Vector2, pub fall: f32, pub drift: f32, pub phase: f32, pub size: f32, shown: bool }
impl Flake {
    /// Where it is now; over a roof it is not to be seen.
    pub fn show(&mut self, indoor: &[Box4]) {
        let show = !any(indoor, self.at.x, self.at.y);
        if show && self.t.alive() { self.t.set_position(v3(self.at.x, self.at.y, Z)); }
        if show != self.shown && self.r.alive() { self.shown = show; self.r.set_enabled(show); }
    }
}
/// How many flakes, the biggest one, their colour, and the ranges of how strong, how fast down and sideways.
pub struct Snow { pub count: usize, pub max_size: f32, pub tint: Color, pub alpha: (f32, f32), pub fall: (f32, f32), pub drift: (f32, f32) }
pub fn flakes(root: GameObject, s: &Snow) -> Vec<Flake> {
    let (dot, cam) = (dot(), camera().map_or(Vector2::ZERO, |c| c.0));
    (0..s.count).map(|_| {
        let go = place::child(root, "flake", place::EFFECTS);
        let r = go.add::<SpriteRenderer>();
        r.set_sprite(dot);
        let size = range(0.05, s.max_size) / 0.32;
        let t = go.transform();
        t.set_localScale(v3(size, size, 1.0));
        let at = cam + v2(range(-9.0, 9.0), range(-6.0, 6.0));
        t.set_position(v3(at.x, at.y, Z));
        r.set_color(s.tint.alpha(range(s.alpha.0, s.alpha.1)));
        Flake { t: Gc::new(t), r: Gc::new(r), at, fall: range(s.fall.0, s.fall.1), drift: range(s.drift.0, s.drift.1), phase: range(0.0, 6.28), size, shown: true }
    }).collect()
}
/// Where the camera is and half of what it shows, a margin of 0.6 around it.
pub fn camera() -> Option<(Vector2, f32, f32)> {
    let c = Camera::main().live()?;
    let h = c.orthographicSize() + 0.6;
    Some((c.transform().position().xy(), h * c.aspect() + 0.6, h))
}

struct Puff { t: Gc<Transform>, r: Gc<SpriteRenderer>, born: f32, at: Vector3, go: Vector2 }
/// Every living player outdoors breathes a little cloud about every 1.6 seconds, the way he looks.
#[derive(Default)]
pub struct Breath { puffs: Vec<Puff>, free: Vec<(Gc<Transform>, Gc<SpriteRenderer>)>, next: Vec<(u8, f32)> }
impl Breath {
    /// `drift`: more speed sideways (the wind of the ride).
    pub fn tick(&mut self, root: GameObject, indoor: &[Box4], t: f32, dt: f32, drift: f32) {
        for p in frame::all().iter() {
            if p.dead || p.in_vent || any(indoor, p.at.x, p.at.y) { continue; }
            let Some(due) = self.next.iter_mut().find(|n| n.0 == p.id) else { self.next.push((p.id, t + range(0.2, 1.6))); continue };
            if t < due.1 { continue; }
            due.1 = t + range(1.4, 1.9);
            let left = p.who.cosmetics().live().is_some_and(|c| c.FlipX());
            let at = p.who.transform().position();
            let (tr, r) = self.take(root);
            self.puffs.push(Puff { t: tr, r, born: t, at: v3(at.x + if left { -0.32 } else { 0.32 }, at.y + 0.28, at.z - 0.02), go: v2(if left { -0.22 } else { 0.22 } + drift, 0.12) });
        }
        let free = &mut self.free;
        self.puffs.retain_mut(|f| {
            let age = t - f.born;
            if !f.t.alive() || !f.r.alive() { return false; }
            if age > 1.1 { f.r.set_enabled(false); free.push((Gc::new(f.t.get()), Gc::new(f.r.get()))); return false; }
            f.at = v3(f.at.x + f.go.x * dt, f.at.y + f.go.y * dt, f.at.z);
            f.t.set_position(f.at);
            let k = age / 1.1;
            f.t.set_localScale(Vector3::ONE * (0.35 + 0.9 * k));
            f.r.set_color(Color::new(0.92, 0.95, 1.0, 0.55 * (core::f32::consts::PI * (k * 1.2).min(1.0)).sin()));
            true
        });
    }
    fn take(&mut self, root: GameObject) -> (Gc<Transform>, Gc<SpriteRenderer>) {
        while let Some((t, r)) = self.free.pop() { if t.alive() && r.alive() { r.set_enabled(true); return (t, r); } }
        let go = place::child(root, "breath", place::EFFECTS);
        let r = go.add::<SpriteRenderer>();
        r.set_sprite(dot());
        (Gc::new(go.transform()), Gc::new(r))
    }
}
