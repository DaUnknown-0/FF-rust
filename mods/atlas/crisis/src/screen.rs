//! What lies over the screen while a crisis runs: snow, heat, the flash of a meteor, the night with the torch, and what fails with the communications.
use crate::kinds::{Fx, Kind};
use crate::{crisis, paint::{Pic, NIGHT}, tools::*, world};
use atlas_base::prelude::*;

pub const FAR: f32 = 2.4;
pub const NEAR: f32 = 3.2;
pub const HEAT: f32 = 9.0;
pub const FLASH: f32 = 5.5;
pub const NOISE: f32 = 2.5;
/// Pictures of the asset folder. NULL while the download runs: whoever needs one asks again.
pub fn picture(file: &str, width: f32) -> Sprite { art::own(file, width, art::Look { repeat: true, white: file.starts_with("fx_vc_snow"), ..Default::default() }) }

/// An arrow of a task that points somewhere else.
struct Lie { task: Gc<NormalPlayerTask>, arrow: Gc<ArrowBehaviour>, to: Vector3 }
#[derive(Default)]
struct State {
    tint: Thing, flash: Thing, heat: Thing, snow: [Thing; 2], dark: Thing, noise: Thing, hidden: bool, lies: Vec<Lie>, lie_at: f32, look: Vector2, impact: Option<(f32, Vector2)>,
    /// What only has to be looked at now and then, and at which frame.
    outside: (i32, bool), eyes: (i32, bool), try_at: f32,
}
static S: MainCell<RefCell<Option<State>>> = MainCell::new(RefCell::new(None));

/// A copy of the picture the game covers its whole screen with, with a picture of ours or as it is.
fn veil(name: &str, s: Sprite, tiled: bool) -> Thing {
    let Some(f) = now::hud().and_then(|h| h.FullScreen().live()) else { return Thing::default() };
    let r = instantiate(f, f.transform().parent());
    let o = r.gameObject();
    o.set_name(name);
    if s.alive() {
        r.set_sprite(s);
        r.set_drawMode(if tiled { SpriteDrawMode::Tiled } else { SpriteDrawMode::Simple });
        if tiled { r.set_size(v2(40.0, 24.0)); }
        o.transform().set_localScale(Vector3::ONE);
    }
    r.set_enabled(true);
    o.SetActive(true);
    Thing::of(r)
}
pub fn begin(k: &'static Kind) { *S.borrow_mut() = Some(State { look: v2(1.0, 0.0), outside: (-9, false), eyes: (-9, true), ..Default::default() }); if k.fx == Fx::Comms { LYING.wake(); } }
/// A meteor hit there, seen from the middle of the camera.
pub fn impact(at: Vector2) { if let Some(s) = &mut *S.borrow_mut() { s.impact = Some((engine::time() + 0.35, at)); } }

/// Not in a room of the map.
fn read_outside() -> bool {
    let (Some(me), Some(ship)) = (now::me(), ShipStatus::Instance().live()) else { return false };
    let at = me.GetTruePosition();
    !ship.AllRooms().iter().any(|r| r.alive() && r.RoomId() != SystemTypes::Outside && r.roomArea().live().is_some_and(|a| a.OverlapPoint(at)))
}
/// Is the local player in the storm? Six frames old at most.
pub fn outside() -> bool {
    let n = engine::frame_count();
    let known = S.borrow().as_ref().map(|s| s.outside);
    match known { Some((at, v)) if (0..6).contains(&(n - at)) => v, _ => { let v = read_outside(); if let Some(s) = &mut *S.borrow_mut() { s.outside = (n, v); } v } }
}
/// Impostors, and whoever sees like one.
fn sharp_eyes(d: NetworkedPlayerInfo) -> bool { d.alive() && if options::there() { tor::Helpers::hasImpVision(d) } else { d.Role().live().is_some_and(|r| r.IsImpostor()) } }
fn my_eyes() -> bool {
    let n = engine::frame_count();
    let known = S.borrow().as_ref().map(|s| s.eyes);
    match known { Some((at, v)) if (0..10).contains(&(n - at)) => v, _ => { let v = now::me().is_some_and(|m| sharp_eyes(m.Data())); if let Some(s) = &mut *S.borrow_mut() { s.eyes = (n, v); } v } }
}
patch! { SIGHT = ShipStatus::M_CalculateLightRadius, (this: ShipStatus, player: NetworkedPlayerInfo) -> (radius: f32); while { crisis::running().is_some_and(|k| k.fx == Fx::Blizzard) } postfix {
    if player.is_null() || player.Role().is_null() || !now::my_data().is_some_and(|d| d.same(player)) || my_eyes() { return; }
    if outside() { radius *= 0.55; }
} }

pub fn tick(k: &'static Kind, t: f32, meeting: bool) {
    // both ask for the state themselves
    let (out, eyes) = (k.fx == Fx::Blizzard && outside(), k.fx == Fx::Blackout && my_eyes());
    let mut all = S.borrow_mut();
    let Some(s) = &mut *all else { return };
    // files that are still on their way: not in every frame
    let look = t >= s.try_at;
    if look { s.try_at = t + 0.5; }
    let tint = |s: &mut State, c: Color| {
        if !s.tint.alive() { s.tint = veil("Atlas_VCrisisTint", Sprite::NULL, false); }
        if !s.tint.alive() { return; }
        s.tint.show(c.a > 0.001);
        if c.a > 0.001 { s.tint.color(c); }
    };
    match k.fx {
        Fx::Meteor => {
            if look && !s.flash.alive() { let p = picture("fx_vc_meteor_flash.png", FLASH); if p.alive() { s.flash = veil("Atlas_VCrisisBurst", p, false); } }
            let own = s.flash.alive();
            let (left, at) = s.impact.map_or((0.0, Vector2::ZERO), |(until, at)| (if meeting { 0.0 } else { ((until - t) / 0.35).max(0.0) }, at));
            tint(s, Color::new(1.0, 0.95, 0.85, if calm::on() { 0.0 } else { (if own { 0.22 } else { 0.45 }) * (left * 2.0 - 1.0).clamp(0.0, 1.0) }));
            if own {
                s.flash.show(left > 0.001);
                if left > 0.001 { s.flash.at(at).size(lerp(1.5, 0.7, left)).color(Color::WHITE.alpha(if calm::on() { 0.3 * left } else { (left * 1.6).min(1.0) })); }
            }
        }
        Fx::Lava => {
            if look && !s.heat.alive() { let p = picture("fx_vc_heat.png", HEAT); if p.alive() { s.heat = veil("Atlas_VCrisisHeat", p, true); } }
            let (own, pulse, strong) = (s.heat.alive(), 0.08 + 0.06 * (t * 2.2).sin(), if meeting { 0.0 } else { 0.6 + crisis::level() * 100.0 / 150.0 });
            tint(s, Color::new(1.0, 0.42, 0.08, pulse * strong * if own { 0.55 } else { 1.0 }));
            if own {
                s.heat.show(!meeting);
                if !meeting { s.heat.at(v2(0.35 * (t * 0.9).sin(), (t * 0.45).rem_euclid(HEAT) - HEAT / 2.0)).color(Color::WHITE.alpha(((0.75 + 2.0 * (pulse - 0.08)) * strong).clamp(0.0, 1.0))); }
            }
        }
        Fx::Blizzard => {
            let strong = if meeting { 0.0 } else if out { 1.0 } else { 0.25 };
            for (i, (name, file, tile, speed, phase)) in [("Atlas_VCrisisSnowA", "fx_vc_snow_far.png", FAR, 1.6, 0.0), ("Atlas_VCrisisSnowB", "fx_vc_snow_near.png", NEAR, 2.7, 5.0)].into_iter().enumerate() {
                if look && !s.snow[i].alive() { let p = picture(file, tile); if p.alive() { s.snow[i] = veil(name, p, true); } }
                let l = &s.snow[i];
                if !l.alive() { continue; }
                l.show(!meeting);
                if !meeting { l.at(v2((t * speed * 0.6 + phase).rem_euclid(tile) - tile / 2.0, tile / 2.0 - (t * speed + phase).rem_euclid(tile))).color(Color::WHITE.alpha(0.85 * strong)); }
            }
            tint(s, Color::new(0.85, 0.92, 1.0, 0.22 * strong));
        }
        Fx::Blackout => night(s, eyes, meeting),
        Fx::Comms => comms(s, t, meeting),
        Fx::Engine | Fx::Turbulence => (),
    }
}

// ---------------------------------------------------------------------------------------------- Blackout

/// The living without the eyes of an impostor see a small circle and what their torch shows: where they walk.
fn night(s: &mut State, sharp: bool, meeting: bool) {
    let me = now::me().filter(|m| !meeting && !sharp && m.Data().live().is_some_and(|d| !d.IsDead()));
    if s.dark.alive() { s.dark.show(me.is_some()); }
    let Some(me) = me else { return };
    if !s.dark.alive() {
        let o = GameObject::new_String("Atlas_VCrisisDark");
        o.set_layer(me.gameObject().layer());
        o.transform().set_position(v3(0.0, 0.0, -1.0));
        let r = o.add::<SpriteRenderer>();
        r.set_sprite(Pic::Night.get());
        s.dark = Thing::of(r);
        world::flicker_on(o, NIGHT);
    }
    if let Some(b) = me.MyPhysics().live().and_then(|p| p.body().live()) {
        let v = b.velocity();
        if v.sqr_magnitude() > 0.02 {
            let l = mix(s.look, v * (1.0 / v.magnitude()), 1.0 - 0.8f32.powf(engine::delta_time() * 60.0));
            s.look = if l.sqr_magnitude() > 1e-4 { l * (1.0 / l.magnitude()) } else { v2(-l.y, l.x + 1.0) };
        }
    }
    s.dark.at(me.transform().position().xy()).turn(angle(s.look));
}
/// Is the night on the screen?
pub fn is_dark() -> bool { S.borrow().as_ref().is_some_and(|s| s.dark.alive() && s.dark.shown()) }

// ---------------------------------------------------------------------------------------------- Comms Chaos

fn my_tasks() -> Vec<NormalPlayerTask> { now::me().map(|m| m.myTasks()).filter(|l| !l.is_null()).map(|l| l.iter().filter(|t| t.alive()).filter_map(|t| t.cast::<NormalPlayerTask>().some()).collect()).unwrap_or_default() }
fn comms(s: &mut State, t: f32, meeting: bool) {
    // every eight seconds the arrows of the tasks point somewhere else
    if t >= s.lie_at {
        if let Some(me) = now::me() {
            s.lie_at = t + 8.0;
            let at = me.transform().position().xy();
            s.lies = my_tasks().into_iter().filter_map(|t| { let arrow = Gc::new(t.Arrow().live()?); Some(Lie { task: Gc::new(t), arrow, to: (at + way() * roll(6.0, 16.0)).xy0() }) }).collect();
        }
    }
    let open = MapBehaviour::Instance().live().filter(|m| !meeting && m.IsOpen());
    let Some(map) = open else { s.hidden = false; if s.noise.alive() { s.noise.show(false); } return };
    if let Some(o) = map.taskOverlay().live().map(|o| o.gameObject()) { if o.activeSelf() { o.SetActive(false); s.hidden = true; } }
    if !s.noise.alive() || !s.noise.object().transform().parent().same(map.transform()) {
        s.noise.destroy();
        s.noise = Thing::default();
        let p = picture("fx_vc_noise.png", NOISE);
        if !p.alive() { return; }
        let o = place::child(map.gameObject(), "Atlas_VCrisisNoise", map.gameObject().layer());
        o.transform().set_localPosition(v3(0.0, 0.0, -20.0));
        let r = o.add::<SpriteRenderer>();
        r.set_sprite(p);
        r.set_drawMode(SpriteDrawMode::Tiled);
        r.set_size(v2(14.0, 9.0));
        r.set_sortingOrder(50);
        s.noise = Thing::of(r);
    }
    s.noise.show(true);
    if calm::on() { s.noise.color(Color::WHITE.alpha(0.8)); return; }
    let half = NOISE / 2.0;
    s.noise.color(Color::WHITE.alpha(0.6 + 0.3 * noise(t * 9.0, 0.3))).at(v2(roll(-half, half), roll(-half, half)));
}
// the task sets its arrow whenever it likes
every_frame! { LYING; while { crisis::running().is_some_and(|k| k.fx == Fx::Comms) } { stay(); if let Some(s) = &*S.borrow() { for l in &s.lies { if l.arrow.alive() { l.arrow.set_target(l.to); } } } } }

pub fn end() {
    let Some(s) = S.take() else { return };
    for t in [&s.tint, &s.flash, &s.heat, &s.snow[0], &s.snow[1], &s.dark, &s.noise] { t.destroy(); }
    if s.hidden { if let Some(o) = MapBehaviour::Instance().live().filter(|m| m.IsOpen()).and_then(|m| m.taskOverlay().live()) { o.gameObject().SetActive(true); } }
    for l in &s.lies { if l.task.alive() && l.arrow.alive() { let _ = guard(|| l.task.UpdateArrowAndLocation()); } }
}
