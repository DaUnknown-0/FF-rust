//! Blizzard (C# WinterBlizzard): now and then a storm comes over the map: streaks of snow race across the screen, everybody alive sees less far
//! and drifts a little with the wind. A warning comes a few seconds before. The host picks when and from where; every client draws it, dims its
//! own view and pushes only itself.
use crate::{art, info, rnd, Frame};
use cc_base::prelude::*;
use common::net;
use season::sdf::{self, Paint};

const STORM: u8 = 37;
const CALM: u8 = 38;
const WARNING: f32 = 4.0;
const RAMP_UP: f32 = 2.0;
const RAMP_DOWN: f32 = 2.5;
const WIND_SPEED: f32 = 0.55;
const EARLIEST_IN: f32 = 25.0;
const LATEST_IN: f32 = 60.0;
const STREAKS: usize = 120;

struct Streak { t: Gc<Transform>, r: Gc<SpriteRenderer>, speed: f32, phase: f32, x: f32, y: f32 }
/// The pictures, and what they show now, so that only the places are written every frame.
struct View { root: Gc<GameObject>, haze: Gc<SpriteRenderer>, streaks: Vec<Streak>, strength: f32, angle: f32, half: (f32, f32) }
#[derive(Default)]
struct State {
    can_move_since: Option<f32>, planned_in: f32, done: bool,
    start: Option<f32>, length: f32, warned: bool,
    view: Option<View>, top_z: Option<(f32, f32)>, started: u32,
}
static S: MainCell<RefCell<Option<State>>> = MainCell::new(RefCell::new(None));
/// How hard it blows, 0 to 1, and where to. The wind and the sight read these.
static STRENGTH: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
static WIND: MainCell<Cell<Vector2>> = MainCell::new(Cell::new(Vector2::ZERO));
static NO_HOST: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut s = S.borrow_mut().take().unwrap_or_default();
    let r = f(&mut s);
    *S.borrow_mut() = Some(s);
    r
}
fn log(text: impl AsRef<str>) { info(format!("blizzard: {}", text.as_ref())) }

pub(crate) fn start() {
    module().on(STORM, |_, r, sender| {
        let (seconds, angle) = (r.ReadSingle(), r.ReadSingle());
        if !net::require_host(sender, "blizzard storm") || !seconds.is_finite() || !angle.is_finite() || !season::place::in_round() || now::meeting() { return; }
        with(|s| storm(s, seconds.clamp(5.0, 60.0), angle));
    });
    module().on(CALM, |_, _r, sender| {
        if net::require_host(sender, "blizzard calm") { with(calm); }
    });
}

pub(crate) fn tick(f: &Frame) {
    with(|s| {
        if !f.round {
            if s.start.is_some() || s.can_move_since.is_some() { calm(s); (s.can_move_since, s.done) = (None, false); }
        } else if f.meeting {
            // a meeting ends the storm everywhere; the next stretch of the round gets a new roll
            if s.start.is_some() { calm(s); }
            (s.can_move_since, s.done) = (None, false);
        } else {
            if f.host && !NO_HOST.get() { host_tick(s, f); }
            step(s, f.now);
        }
        view(s, f);
    });
}
fn host_tick(s: &mut State, f: &Frame) {
    if !(options::BLIZZARD.bool() && SEASON.host_has()) {
        if s.start.is_some() {
            calm(s);
            module().send(CALM, |_| {});
            log("calmed (option off)");
        }
        s.can_move_since = None;
        return;
    }
    if s.can_move_since.is_none() {
        if !f.me.is_some_and(|p| p.CanMove()) { return; }
        s.can_move_since = Some(f.now);
        s.planned_in = rnd(EARLIEST_IN, LATEST_IN);
        s.done = false;
    }
    if s.done || s.start.is_some() || f.now - s.can_move_since.unwrap_or(f.now) < s.planned_in { return; }
    host_storm(s);
}
/// A blizzard starts now (warning first), from a random direction.
fn host_storm(s: &mut State) {
    let seconds = options::BLIZZARD_TIME.num().clamp(5.0, 60.0);
    let angle = rnd(0.0, 360.0);
    s.done = true;
    log(format!("storm for {seconds:.0} s, wind from {angle:.0} deg"));
    storm(s, seconds, angle);
    module().send(STORM, |w| { w.Write_Single(seconds); w.Write_Single(angle); });
}
fn storm(s: &mut State, seconds: f32, angle: f32) {
    (s.start, s.length, s.warned) = (Some(engine::time()), seconds, false);
    let a = angle.to_radians();
    WIND.set(v2(a.cos(), a.sin()));
    s.started += 1;
}
fn calm(s: &mut State) {
    s.start = None;
    STRENGTH.set(0.0);
}
/// Strength from the timeline: warning (0), ramp up, full, ramp down, over.
fn step(s: &mut State, now: f32) {
    let Some(start) = s.start else { return STRENGTH.set(0.0) };
    let t = now - start;
    if !std::mem::replace(&mut s.warned, true) { season::hud::hint(say("Ein Schneesturm zieht auf!", "A blizzard is coming!")); }
    if t < WARNING { STRENGTH.set(0.0); }
    else if t < WARNING + RAMP_UP { STRENGTH.set((t - WARNING) / RAMP_UP); }
    else if t < WARNING + RAMP_UP + s.length { STRENGTH.set(1.0); }
    else if t < WARNING + RAMP_UP + s.length + RAMP_DOWN { STRENGTH.set(1.0 - (t - WARNING - RAMP_UP - s.length) / RAMP_DOWN); }
    else { calm(s); log("over"); }
}

// the own player only
patch! { WIND_PUSH = PlayerPhysics::M_FixedUpdate, (this: PlayerPhysics); while { STRENGTH.get() > 0.0 } postfix @LOW {
    if !this.alive() || !this.AmOwner() { return; }
    let (Some(body), Some(p)) = (this.body().live(), this.myPlayer().live()) else { return };
    if now::data(p).is_none_or(|d| d.IsDead()) || !p.CanMove() || p.inVent() { return; }
    body.set_velocity(body.velocity() + WIND.get() * (WIND_SPEED * STRENGTH.get()));
} }
// everybody alive sees less far
patch! { SIGHT = ShipStatus::M_CalculateLightRadius, (this: ShipStatus, player: NetworkedPlayerInfo) -> (radius: f32); while { STRENGTH.get() > 0.0 } postfix @BELOW {
    if !player.alive() || player.IsDead() { return; }
    radius *= vision_factor();
} }
fn vision_factor() -> f32 { crate::lerp(1.0, options::BLIZZARD_VISION.num().clamp(10.0, 100.0) / 100.0, STRENGTH.get()) }

// ---------------------------------------------------------------------------------------------- the view (everybody alive and dead)

fn view(s: &mut State, f: &Frame) {
    let strength = STRENGTH.get();
    if strength <= 0.001 || f.meeting_hud {
        if let Some(root) = s.view.as_ref().and_then(|v| v.root.live()) { if engine::active_self(root) { root.SetActive(false); } }
        return;
    }
    let Some(cam) = Camera::main().live() else { return };
    let c = cam.transform().position();
    let h = cam.orthographicSize();
    let w = h * cam.aspect();
    let z = top_z(s, f.now) - 0.03;
    if !s.view.as_ref().is_some_and(|v| v.root.alive()) { s.view = Some(build(c, w, h, z)); }
    let Some(v) = s.view.as_mut() else { return };
    let (Some(root), Some(haze)) = (v.root.live(), v.haze.live()) else { return };
    if !engine::active_self(root) { root.SetActive(true); }
    haze.transform().set_position(v3(c.x, c.y, z + 0.01));
    if (w, h) != v.half {
        v.half = (w, h);
        haze.transform().set_localScale(v3(w * 2.0 / 3.2 * 1.08, h * 2.0 / 1.8 * 1.08, 1.0));
    }
    let wind = WIND.get();
    let angle = wind.y.atan2(wind.x).to_degrees();
    let (turn, fade) = (angle != v.angle, strength != v.strength);
    (v.angle, v.strength) = (angle, strength);
    if fade { haze.set_color(Color::new(1.0, 1.0, 1.0, 0.7 * strength)); }
    let tone = Color::new(1.0, 1.0, 1.0, 0.8 * strength);
    for k in &mut v.streaks {
        k.x += wind.x * k.speed * f.dt;
        k.y += wind.y * k.speed * f.dt + (f.now * 3.0 + k.phase).sin() * 0.4 * f.dt;
        if k.x < c.x - w - 0.5 { k.x += 2.0 * w + 1.0; }
        if k.x > c.x + w + 0.5 { k.x -= 2.0 * w + 1.0; }
        if k.y < c.y - h - 0.5 { k.y += 2.0 * h + 1.0; }
        if k.y > c.y + h + 0.5 { k.y -= 2.0 * h + 1.0; }
        let Some(t) = k.t.live() else { continue };
        // the root lies on the origin
        t.set_localPosition(v3(k.x, k.y, z));
        if turn { t.set_localEulerAngles(v3(0.0, 0.0, angle)); }
        if fade { if let Some(r) = k.r.live() { r.set_color(tone); } }
    }
}
fn build(c: Vector3, w: f32, h: f32, z: f32) -> View {
    let root = art::lasting("ColdCase_Blizzard", 8);
    let haze = art::child(root.transform(), "haze", haze_sprite(), Vector3::ZERO);
    haze.set_sortingOrder(30);
    let streaks = (0..STREAKS).map(|_| {
        let r = art::child(root.transform(), "streak", streak_sprite(), Vector3::ZERO);
        r.set_sortingOrder(31);
        let size = rnd(0.7, 1.5);
        r.transform().set_localScale(v3(size, size, 1.0));
        let (x, y) = (c.x + rnd(-w, w), c.y + rnd(-h, h));
        r.transform().set_localPosition(v3(x, y, z));
        Streak { t: Gc::new(r.transform()), r: Gc::new(r), x, y, speed: rnd(6.0, 11.0), phase: rnd(0.0, 6.28) }
    }).collect();
    View { root: Gc::new(root), haze: Gc::new(haze), streaks, strength: f32::NAN, angle: f32::NAN, half: (f32::NAN, f32::NAN) }
}
/// z just in front of the camera's shadow quad: there the view shadow covers nothing.
fn top_z(s: &mut State, now: f32) -> f32 {
    if let Some((z, at)) = s.top_z { if now - at < 5.0 { return z; } }
    let z = UObject::find_all::<ShadowCollab>(false).iter().filter(|c| c.alive()).find_map(|c| c.ShadowQuad().live()).map_or(-1.0, |q| q.transform().position().z - 0.05);
    s.top_z = Some((z, now));
    z
}
fn streak_sprite() -> Sprite {
    art::made("cc_blizzard_streak", || {
        let mut c = Paint::new(0.6, 0.14, 100.0, 0.3, 0.07);
        c.fill(|x, y| sdf::capsule(x, y, (-0.24, 0.0), (0.24, 0.0), 0.014), Color::WHITE, 0.03);
        c.fill(|x, y| sdf::circle(x, y, 0.22, 0.0, 0.03), Color::WHITE, 0.02);
        c.sprite()
    })
}
fn haze_sprite() -> Sprite {
    art::made("cc_blizzard_haze", || {
        let mut c = Paint::new(3.2, 1.8, 40.0, 1.6, 0.9);
        c.fill(|x, y| 0.5 - ((x / 1.6) * (x / 1.6) + (y / 0.9) * (y / 0.9)).sqrt() * 0.62, Color::new(0.92, 0.95, 1.0, 1.0), 0.6);
        c.sprite()
    })
}

il2::on_test! {
    // cxstorm [now | off | host on|off]
    "cxstorm" => |a| {
        match a.first().copied() {
            Some("now") => { NO_HOST.set(true); with(host_storm); }
            Some("off") => { NO_HOST.set(true); with(calm); module().send(CALM, |_| {}); }
            Some("host") => NO_HOST.set(a.get(1).copied() == Some("off")),
            _ => (),
        }
        let (started, planned, streaks) = S.borrow().as_ref().map_or((0, 0.0, 0), |s| (s.started, s.planned_in, s.view.as_ref().map_or(0, |v| v.streaks.len())));
        let light = now::me().and_then(|p| Some((ShipStatus::Instance().live()?, now::data(p)?))).map_or(0.0, |(s, d)| s.CalculateLightRadius(d));
        format!("strength {:.2} started {started} planned in {planned:.0} streaks {streaks} light {light:.2} factor {:.2}", STRENGTH.get(), vision_factor())
    };
}
