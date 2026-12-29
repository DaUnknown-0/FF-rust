//! Unknown's Cold Case: the small winter features (C# WinterExtras and what it ticks). Options and titles are in `cc-base`, the boots in
//! `cc-looks`; map intro, outdoor snow and task kit belong to `cc-maps`. Notes: `NOTES.md`.
mod art;
mod blizzard;
mod footprints;
mod ice;
mod krampus;
mod mistletoe;
mod newyear;
mod snowballs;
mod snowmen;
mod tree;
mod vents;

use cc_base::prelude::*;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::AssertUnwindSafe;
use std::time::{Duration, Instant};

/// A player as this frame sees him.
#[derive(Clone, Copy)]
pub(crate) struct Pl { pub p: PlayerControl, pub id: u8, pub at: Vector2, pub dead: bool, pub alive: bool, pub in_vent: bool }
/// What the features ask in the same frame (C# ColdCaseFrame).
pub(crate) struct Frame {
    pub now: f32,
    pub dt: f32,
    pub me: Option<PlayerControl>,
    /// A round (or Freeplay) with the map and the own player.
    pub round: bool,
    pub lobby: bool,
    /// The host, or Freeplay.
    pub host: bool,
    /// Meeting or exile screen.
    pub meeting: bool,
    /// The meeting itself, without the exile screen.
    pub meeting_hud: bool,
    players: OnceCell<Vec<Pl>>,
}
impl Frame {
    fn read() -> Frame {
        let me = now::me();
        let ship = me.is_some() && now::ship();
        let free = me.is_some() && now::free_play();
        let meeting_hud = me.is_some() && now::meeting();
        Frame {
            now: engine::time(),
            dt: engine::delta_time(),
            me,
            round: ship && (free || now::started()),
            lobby: me.is_some() && !ship && now::lobby(),
            host: me.is_some() && (free || now::am_host()),
            meeting: meeting_hud || me.is_some() && now::exile(),
            meeting_hud,
            players: OnceCell::new(),
        }
    }
    pub fn players(&self) -> &[Pl] {
        self.players.get_or_init(|| timed("players", || now::players().into_iter().map(|p| {
            let data = now::data(p);
            let dead = data.is_none_or(|d| d.IsDead());
            Pl { p, id: p.PlayerId(), at: p.GetTruePosition(), dead, alive: !dead && data.is_some_and(|d| !d.Disconnected()), in_vent: p.inVent() }
        }).collect()))
    }
    pub fn find(&self, id: u8) -> Option<Pl> { self.players().iter().find(|p| p.id == id).copied() }
    pub fn i_am_dead(&self) -> bool { self.me.is_none() || now::i_am_dead() || now::my_data().is_none() }
}

/// UnityEngine.Random.Range for floats and for whole numbers (the upper end left out).
pub(crate) fn rnd(a: f32, b: f32) -> f32 { Random::Range(a, b) }
pub(crate) fn rndi(a: i32, b: i32) -> i32 { Random::Range_Int32_Int32(a, b) }
pub(crate) fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t.clamp(0.0, 1.0) }
pub(crate) fn info(text: impl AsRef<str>) { SEASON.info(format!("[ColdCase/Extras] {}", text.as_ref())) }
/// A line at the lower left, like "x left the game".
pub(crate) fn notice(text: &str) { if let Some(n) = now::hud().and_then(|h| h.Notifier().live()) { n.AddDisconnectMessage(text); } }
pub(crate) fn name(p: PlayerControl) -> String { common::people::name(p) }

/// A wall between the two: walls are edge colliders, so a thin line.
pub(crate) fn crosses(a: Vector2, b: Vector2) -> bool { PhysicsHelpers::AnythingBetween(a, b, season::spots::mask(), false) }
/// Consoles sit on walls: a step out onto free floor the console can be seen from, so the spot lies where people stand.
pub(crate) fn onto_floor(p: Vector2, distances: &[f32]) -> Vector2 {
    for d in distances {
        for i in 0..8 {
            // straight down first: most consoles hang on a top wall
            let a = (270.0 + i as f32 * 45.0f32).to_radians();
            let cand = p + v2(a.cos(), a.sin()) * *d;
            if !season::spots::blocked(cand, 0.3) && !crosses(p, cand) { return cand; }
        }
    }
    p
}
/// A console on an outer wall can be stepped "onto floor" outside the map: from there one way leads into the void without meeting a wall.
pub(crate) fn enclosed(p: Vector2) -> bool { [v2(80.0, 0.0), v2(-80.0, 0.0), v2(0.0, 80.0), v2(0.0, -80.0)].iter().all(|d| crosses(p, p + *d)) }
/// Where the task consoles stand, the unused ones parked far outside left out.
pub(crate) fn consoles() -> Vec<Vector2> {
    let Some(ship) = ShipStatus::Instance().live() else { return Vec::new() };
    ship.AllConsoles().iter().filter(|c| c.alive()).map(|c| c.transform().position().xy()).filter(|p| p.x.abs() <= 200.0 && p.y.abs() <= 200.0).collect()
}

/// Time per step, only while `cxprof on` runs: (total, calls).
static COST: MainCell<RefCell<Option<BTreeMap<&'static str, (Duration, u32)>>>> = MainCell::new(RefCell::new(None));
fn timed<T>(what: &'static str, f: impl FnOnce() -> T) -> T {
    let from = COST.borrow().is_some().then(Instant::now);
    let out = f();
    if let (Some(from), Some(all)) = (from, COST.borrow_mut().as_mut()) { let e = all.entry(what).or_default(); e.0 += from.elapsed(); e.1 += 1; }
    out
}

/// One broken feature must not take the others down, and says so once.
fn step(what: &'static str, f: impl FnOnce()) {
    static LOGGED: MainCell<RefCell<BTreeSet<&'static str>>> = MainCell::new(RefCell::new(BTreeSet::new()));
    if let Err(e) = timed(what, || guard(AssertUnwindSafe(f))) { if LOGGED.borrow_mut().insert(what) { SEASON.error(format!("[ColdCase/Extras] {what} failed: {e}")); } }
}

every_frame! { TICK; {
    let f = timed("frame", Frame::read);
    step("snowmen", || snowmen::tick(&f));
    step("snowballs", || snowballs::tick(&f));
    step("footprints", || footprints::tick(&f));
    step("krampus", || krampus::tick(&f));
    step("mistletoe", || mistletoe::tick(&f));
    step("tree", || tree::tick(&f));
    step("new year", || newyear::tick(&f));
    step("snow vents", || vents::tick(&f));
    step("black ice", || ice::tick(&f));
    step("blizzard", || blizzard::tick(&f));
} }

cc_base::provide! {
    whiten = snowballs::whiten; puff = snowballs::puff; drop_snow = snowballs::drop_snow;
    snowman = snowmen::base_sprite; snowman_scarf = snowmen::scarf_sprite; krampus_hunts = krampus::hunts;
}

il2::on_test! {
    // cxprof on: start counting; cxprof: microseconds per frame and step since then; cxprof off
    "cxprof" => |a| {
        match a.first().map(|v| v.to_string()).as_deref() {
            Some("on") => { *COST.borrow_mut() = Some(BTreeMap::new()); "on".into() }
            Some("off") => { *COST.borrow_mut() = None; "off".into() }
            _ => COST.borrow().as_ref().map_or("off".into(), |all| {
                let frames = all.get("frame").map_or(0, |e| e.1);
                let mut out = format!("frames {frames}");
                for (what, (total, _)) in all { out += &format!(" | {what} {:.1}", total.as_secs_f64() * 1e6 / frames.max(1) as f64); }
                out
            }),
        }
    };
    // cxgo <x> <y>: my own player stands there; cxput <id> <x> <y>: somebody else, on this screen
    "cxgo" => |a| {
        let n = |i: usize| a.get(i).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        if let Some(me) = now::me() { me.NetTransform().RpcSnapTo(v2(n(0), n(1))); }
        now::me().map_or("no player".into(), |p| format!("{:.2} {:.2}", p.GetTruePosition().x, p.GetTruePosition().y))
    };
    "cxput" => |a| {
        let n = |i: usize| a.get(i).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        let Some(p) = a.first().and_then(|v| v.parse().ok()).and_then(now::player) else { return "no player".into() };
        p.transform().set_position(v3(n(1), n(2), n(2) / 1000.0));
        format!("{:.2} {:.2}", p.GetTruePosition().x, p.GetTruePosition().y)
    };
}

pub fn start() {
    snowballs::start();
    krampus::start();
    mistletoe::start();
    vents::start();
    ice::start();
    blizzard::start();
}
