//! Footprints in the snow (C# WinterFootprints), on the winter maps with snow on the ground. Nothing goes over the network: every client knows
//! where the others stand and draws the prints itself, all neutral grey, on the layer of the players so that only the own light shows them.
use crate::{art, Frame};
use cc_base::prelude::*;
use season::sdf::{self, Paint};
use std::collections::{BTreeMap, VecDeque};

const STEP: f32 = 0.44;
/// Left and right foot, off the walking line.
const SIDE: f32 = 0.075;
const MOST: usize = 900;
const TONE: Color = Color::rgb(0.34, 0.42, 0.54);

struct Walker { last: Vector2, left: bool }
struct Print { go: Gc<GameObject>, r: Gc<SpriteRenderer>, born: f32, shown: f32, at: Vector2 }
#[derive(Default)]
struct State { walkers: BTreeMap<u8, Walker>, prints: VecDeque<Print>, pool: Vec<Print>, key: String, next_key: f32, made: u32, any_map: bool }
static S: MainCell<RefCell<Option<State>>> = MainCell::new(RefCell::new(None));
fn with<R>(f: impl FnOnce(&mut State) -> R) -> R { f(S.borrow_mut().get_or_insert_default()) }

/// The Atlas map that stands, asked once a second.
fn map_key(now: f32) -> String {
    if with(|s| now >= s.next_key || now < s.next_key - 1.0) {
        let k = common::maps::atlas().unwrap_or_default().to_lowercase();
        with(|s| { s.next_key = now + 1.0; s.key = k; });
    }
    with(|s| s.key.clone())
}

pub(crate) fn tick(f: &Frame) {
    let mut on = options::FOOTPRINTS.bool() && f.round && !f.meeting;
    let mut manor = false;
    let any = with(|s| s.any_map);
    if on {
        let key = map_key(f.now);
        manor = key == "wintermanor";
        on = any || (matches!(key.as_str(), "glacier" | "krampusmarket") || manor) && SEASON.host_has();
    }
    if !on {
        if with(|s| !s.prints.is_empty() || !s.walkers.is_empty()) { clear(); }
        return;
    }
    let life = options::FOOTPRINT_TIME.num().max(0.1);
    for p in f.players() {
        if !p.alive || p.in_vent { with(|s| s.walkers.remove(&p.id)); continue; }
        let feet = p.at;
        let Some((last, left)) = with(|s| s.walkers.get(&p.id).map(|w| (w.last, w.left))) else {
            if !carried(p.p) { with(|s| s.walkers.insert(p.id, Walker { last: feet, left: false })); }
            continue;
        };
        let d = feet - last;
        let dist = d.magnitude();
        if dist < STEP { continue; }
        if carried(p.p) { with(|s| s.walkers.remove(&p.id)); continue; }
        with(|s| if let Some(w) = s.walkers.get_mut(&p.id) { w.last = feet });
        // a jump (teleport, vent exit, spawn) leaves no track across the map
        if dist > 2.0 { continue; }
        // no snow inside the house
        if manor && ports::manor_indoor(feet) { continue; }
        with(|s| if let Some(w) = s.walkers.get_mut(&p.id) { w.left = !left });
        let (dx, dy) = (d.x / dist, d.y / dist);
        let side = if !left { SIDE } else { -SIDE };
        make(v2(feet.x - dy * side, feet.y + dx * side), dy.atan2(dx).to_degrees() - 90.0, f.now);
    }
    fade(f.now, life);
}
fn carried(p: PlayerControl) -> bool { p.inMovingPlat() || p.onLadder() }

fn fade(now: f32, life: f32) {
    let eye = Camera::main().live().map(|c| (c.transform().position().xy(), c.orthographicSize(), c.orthographicSize() * c.aspect()));
    let mut s = S.borrow_mut();
    let Some(s) = s.as_mut() else { return };
    // the oldest lie in front
    while s.prints.front().is_some_and(|p| now - p.born >= life || !p.go.alive()) {
        let Some(p) = s.prints.pop_front() else { break };
        if let Some(go) = p.go.live() { go.SetActive(false); s.pool.push(p); }
    }
    for p in s.prints.iter_mut() {
        let k = ((now - p.born) / life).clamp(0.0, 1.0);
        let a = 0.6 * (1.0 - k * k);
        // one step of the 8 bit alpha at a time; off the picture (only a security camera sees it) coarser ones
        let seen = eye.is_none_or(|(c, h, w)| (p.at.x - c.x).abs() <= w + 0.5 && (p.at.y - c.y).abs() <= h + 0.5);
        if p.shown - a < if seen { 1.0 / 255.0 } else { 0.04 } { continue; }
        p.shown = a;
        if let Some(r) = p.r.live() { r.set_color(TONE.alpha(a)); }
    }
}
fn make(at: Vector2, angle: f32, now: f32) {
    if with(|s| s.prints.len() >= MOST) { return; }
    let old = with(|s| { while let Some(p) = s.pool.pop() { if p.go.alive() { return Some(p); } } None });
    let mut p = old.unwrap_or_else(|| {
        let r = art::free("ColdCase_Footprint", 8, sprite());
        Print { go: Gc::new(r.gameObject()), r: Gc::new(r), born: 0.0, shown: 0.0, at }
    });
    (p.born, p.at, p.shown) = (now, at, 0.6);
    let Some(go) = p.go.live() else { return };
    go.transform().set_position(v3(at.x, at.y, at.y / 1000.0 + 0.001));
    go.transform().set_localEulerAngles(v3(0.0, 0.0, angle));
    if let Some(r) = p.r.live() { r.set_color(TONE.alpha(0.6)); }
    go.SetActive(true);
    with(|s| { s.prints.push_back(p); s.made += 1; });
}
fn clear() {
    let Some(s) = S.borrow_mut().as_mut().map(|s| (std::mem::take(&mut s.prints), std::mem::take(&mut s.pool), std::mem::take(&mut s.walkers))) else { return };
    for p in s.0.into_iter().chain(s.1) { art::destroy(p.go); }
}
/// One boot print, toe up: sole and heel.
fn sprite() -> Sprite {
    art::made("cc_footprint", || {
        let mut c = Paint::new(0.16, 0.26, 400.0, 0.08, 0.13);
        c.fill(|x, y| sdf::ellipse(x, y, 0.0, 0.04, 0.048, 0.07), Color::WHITE, 0.012);
        c.fill(|x, y| sdf::ellipse(x, y, 0.0, -0.075, 0.036, 0.034), Color::WHITE, 0.012);
        c.sprite()
    })
}

il2::on_test! {
    // cxprints [any|off]: footprints; `any` draws them on every map
    "cxprints" => |a| {
        match a.first().copied() { Some("any") => with(|s| s.any_map = true), Some("off") => with(|s| s.any_map = false), _ => () }
        with(|s| format!("made {} live {} walkers {} map '{}' any {}", s.made, s.prints.len(), s.walkers.len(), s.key, s.any_map))
    };
}
