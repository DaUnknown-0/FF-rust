//! The Christmas Eve ride of the Polaris Express (C# PolarWinterWorld): the train itself is the one of Atlas (the map is of its world,
//! `maps::express`); added here are snow that drifts with the ride and breath on the open platforms.
use crate::outdoor::{self, Box4, Breath, Flake, Snow};
use atlas_base::prelude::*;

/// Indoors: the cars of the main level without platform and running board, and the picture of the upper deck.
const INDOOR: [Box4; 2] = [Box4(-26.6, 1.0, 24.7, 5.55), Box4(-22.4, -8.4, 7.8, -0.65)];
/// Under the roof of a car (the extras ask: footprints, New Year rockets).
pub(crate) fn indoor(p: Vector2) -> bool { outdoor::any(&INDOOR, p.x, p.y) }
const SNOW: Snow = Snow { count: 260, max_size: 0.12, tint: Color::new(0.9, 0.94, 1.0, 1.0), alpha: (0.5, 0.85), fall: (0.35, 0.9), drift: (0.8, 1.25) };

#[derive(Default)]
struct World { root: Gc<GameObject>, flakes: Vec<Flake>, breath: Breath, stretch: f32, hidden: bool }
static S: MainCell<RefCell<Option<World>>> = MainCell::new(RefCell::new(None));

static F: Feature = Feature::new("christmas eve", |d| d.key == crate::maps::EXPRESS, built, gone);
pub fn start() { place::add(&F) }

fn built() {
    let root = place::child(place::world(), "ColdCase_PolarWinter", place::EFFECTS);
    *S.borrow_mut() = Some(World { root: Gc::new(root), flakes: outdoor::flakes(root, &SNOW), stretch: 1.0, ..Default::default() });
    info!("[ColdCase/Polar] Christmas Eve world built: {} snowflakes", SNOW.count);
}
fn gone() { if let Some(w) = S.take() { if w.root.alive() { UObject::Destroy(w.root.get()); } } }

every_frame! { TICK; while { F.live() } {
    let Some(mut w) = S.take() else { return };
    tick(&mut w, engine::delta_time());
    if F.live() { *S.borrow_mut() = Some(w); }
} }
fn tick(w: &mut World, dt: f32) {
    if !w.root.alive() { return; }
    let Some((c, half_w, half_h)) = outdoor::camera() else { return };
    let cutscene = frame::meeting();
    if w.hidden != cutscene { w.hidden = cutscene; w.root.SetActive(!cutscene); }
    if cutscene { return; }
    // the snow falls to the south and drifts west with the wind of the ride
    let t = engine::time();
    let wind = 0.35 + atlas_worlds::train_speed() * 0.55;
    // stretched in the wind: changes only while starting and braking, written from a hundredth on
    let stretch = 1.0 + (wind / 4.0).clamp(0.0, 1.0) * 1.4;
    let scale = (stretch - w.stretch).abs() > 0.01;
    if scale { w.stretch = stretch; }
    for f in &mut w.flakes {
        f.at.y -= (f.fall + (t * 1.1 + f.phase).sin() * 0.15) * dt;
        f.at.x -= wind * f.drift * dt;
        if f.at.x < c.x - half_w { f.at = v2(c.x + half_w, c.y + outdoor::range(-half_h, half_h)); } else if f.at.x > c.x + half_w { f.at.x -= 2.0 * half_w; }
        if f.at.y < c.y - half_h { f.at.y += 2.0 * half_h; } else if f.at.y > c.y + half_h { f.at.y -= 2.0 * half_h; }
        if scale && f.t.alive() { f.t.set_localScale(v3(f.size * stretch, f.size, 1.0)); }
        f.show(&INDOOR);
    }
    w.breath.tick(w.root.get(), &INDOOR, t, dt, -wind * 0.25);
}
