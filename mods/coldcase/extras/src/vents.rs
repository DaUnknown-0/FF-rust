//! Snowed vents (C# WinterSnowVents): now and then snow falls on some vents and buries them. A buried vent cannot be entered or travelled to;
//! whoever can use vents digs it free by standing on it for a moment. The host picks the vents (at the round start and after every meeting);
//! digging is the digger's own client, told to everybody, so every client agrees which vents are free.
use crate::{art, info, name, rndi, Frame};
use cc_base::art::Drawn;
use cc_base::prelude::*;
use common::net;
use season::sdf::{self, Paint};
use std::collections::BTreeMap;
use tor::Helpers;

const SNOW_IN: u8 = 35;
const DUG: u8 = 36;
const REACH: f32 = 0.8;
const FIRST_DELAY: f32 = 2.0;
const PUFF_TIME: f32 = 0.7;

struct Heap { go: Gc<GameObject>, at: Vector2 }
#[derive(Default)]
struct State {
    puffs: Vec<(Gc<GameObject>, f32)>,
    can_move_since: Option<f32>, host_done: bool, was_meeting: bool,
    dig: f32, dig_vent: Option<i32>,
    ring: Gc<GameObject>, ring_pic: Gc<SpriteRenderer>, dug: u32,
}
static S: MainCell<RefCell<Option<State>>> = MainCell::new(RefCell::new(None));
/// The buried vents by id. The patches of the vents read these.
static HEAPS: MainCell<RefCell<BTreeMap<i32, Heap>>> = MainCell::new(RefCell::new(BTreeMap::new()));
/// Self test: the host does not snow by itself.
static NO_HOST: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut s = S.borrow_mut().take().unwrap_or_default();
    let r = f(&mut s);
    *S.borrow_mut() = Some(s);
    r
}
fn log(text: impl AsRef<str>) { info(format!("snow vents: {}", text.as_ref())) }
fn any() -> bool { !HEAPS.borrow().is_empty() }
fn snowed(v: Vent) -> bool { v.alive() && HEAPS.borrow().contains_key(&v.Id()) }
fn heap_at(id: i32) -> Option<Vector2> { HEAPS.borrow().get(&id).map(|h| h.at) }
fn vents() -> Vec<Vent> { ShipStatus::Instance().live().map_or_else(Vec::new, |s| s.AllVents().iter().filter(|v| v.alive()).collect()) }

pub(crate) fn start() {
    module().on(SNOW_IN, |_, r, sender| {
        let n = r.ReadByte();
        let ids: Vec<i32> = (0..n).map(|_| r.ReadPackedInt32()).collect();
        if net::require_host(sender, "snow vents") && season::place::in_round() { with(|s| apply(s, &ids)); }
    });
    module().on(DUG, |_, r, sender| {
        let id = r.ReadPackedInt32();
        if !sender.alive() { return; }
        let Some(data) = now::data(sender).filter(|d| !d.IsDead()) else { return };
        let Some(at) = heap_at(id) else { return };
        if sender.GetTruePosition().distance(at) > REACH + 1.2 { log(format!("dig of vent {id} by {} ignored (too far)", data.PlayerName())); return; }
        with(|s| free(s, id));
    });
}

pub(crate) fn tick(f: &Frame) {
    with(|s| {
        if !f.round {
            if any() || s.can_move_since.is_some() || s.host_done { clear(s); (s.can_move_since, s.host_done) = (None, false); }
            return;
        }
        if f.meeting {
            (s.was_meeting, s.can_move_since, s.dig) = (true, None, 0.0);
            hide_ring(s);
            return;
        }
        // a fresh snowfall after every meeting
        if std::mem::replace(&mut s.was_meeting, false) { s.host_done = false; }
        if !options::SNOW_VENTS.bool() && any() { clear(s); }
        if f.host && !NO_HOST.get() { host_tick(s, f); }
        dig_tick(s, f);
        puff_tick(s, f.now);
    });
}
fn host_tick(s: &mut State, f: &Frame) {
    if s.host_done || !(options::SNOW_VENTS.bool() && SEASON.host_has()) { return; }
    if s.can_move_since.is_none() {
        if !f.me.is_some_and(|p| p.CanMove()) { return; }
        s.can_move_since = Some(f.now);
    }
    if f.now - s.can_move_since.unwrap_or(f.now) < FIRST_DELAY { return; }
    s.host_done = true;
    host_snow(s, None);
}
/// Snow in the option's share of the vents (or exactly these ids) and tell everybody.
fn host_snow(s: &mut State, exactly: Option<Vec<i32>>) {
    let ids = exactly.unwrap_or_else(|| {
        let mut all: Vec<i32> = vents().iter().map(|v| v.Id()).collect();
        let n = (all.len() as f32 * options::SNOW_VENTS_PART.num() / 100.0).round().max(0.0) as usize;
        for i in (1..all.len()).rev() { all.swap(i, rndi(0, i as i32 + 1) as usize); }
        all.truncate(n);
        all
    });
    log(format!("host snows in {} vent(s): {}", ids.len(), ids.iter().map(i32::to_string).collect::<Vec<_>>().join(",")));
    apply(s, &ids);
    module().send(SNOW_IN, |w| {
        w.Write_Byte(ids.len().min(255) as u8);
        for id in ids.iter().take(255) { w.WritePacked(*id); }
    });
}

/// Standing on a heap digs it free. The own client only.
fn dig_tick(s: &mut State, f: &Frame) {
    let mut near: Option<(i32, Vector2)> = None;
    if let Some(me) = f.me {
        if any() && !f.i_am_dead() {
            let at = me.GetTruePosition();
            let mut best = REACH;
            for (id, h) in HEAPS.borrow().iter() {
                let d = at.distance(h.at);
                if d <= best { best = d; near = Some((*id, h.at)); }
            }
            if near.is_some() && !(me.CanMove() && !me.inVent() && Helpers::roleCanUseVents(me)) { near = None; }
        }
    }
    let Some((id, at)) = near else { (s.dig, s.dig_vent) = (0.0, None); hide_ring(s); return };
    if s.dig_vent != Some(id) { (s.dig, s.dig_vent) = (0.0, Some(id)); }
    s.dig += f.dt;
    let need = options::SNOW_VENTS_DIG.num().max(0.5);
    show_ring(s, at, s.dig / need);
    let go = HEAPS.borrow().get(&id).and_then(|h| h.go.live());
    if let Some(go) = go { let t = go.transform(); t.set_localPosition(v3(at.x + (f.now * 40.0).sin() * 0.02, at.y, t.localPosition().z)); }
    if s.dig < need { return; }
    (s.dig, s.dig_vent) = (0.0, None);
    log(format!("{} dug vent {id} free", f.me.map(name).unwrap_or_default()));
    free(s, id);
    module().send(DUG, |w| w.WritePacked(id));
}

fn apply(s: &mut State, ids: &[i32]) {
    clear(s);
    let all = vents();
    for id in ids {
        let Some(v) = all.iter().find(|v| v.Id() == *id) else { continue };
        let at = v.transform().position();
        // on the vent's own layer: a buried vent shows like the vent itself, also outside the light
        let go = GameObject::named("ColdCase_SnowVent");
        go.set_layer(v.gameObject().layer());
        // in front of the vent (vents sit a little behind the floor plane), behind players standing next to it
        go.transform().set_position(v3(at.x, at.y, at.z - 0.001));
        go.add::<SpriteRenderer>().set_sprite(heap_sprite());
        HEAPS.borrow_mut().insert(*id, Heap { go: Gc::new(go), at: at.xy() });
    }
}
fn free(s: &mut State, id: i32) {
    let Some(h) = HEAPS.borrow_mut().remove(&id) else { return };
    s.dug += 1;
    let Some(go) = h.go.live() else { return };
    let p = art::free("ColdCase_SnowPuff", go.layer(), puff_sprite());
    let at = go.transform().position();
    p.transform().set_position(v3(at.x, at.y, at.z - 0.002));
    s.puffs.push((Gc::new(p.gameObject()), engine::time()));
    UObject::Destroy(go);
}
fn puff_tick(s: &mut State, now: f32) {
    s.puffs.retain(|(go, born)| {
        let k = (now - born) / PUFF_TIME;
        let Some(go) = go.live() else { return false };
        if k >= 1.0 { UObject::Destroy(go); return false; }
        go.transform().set_localScale(Vector3::ONE * (0.8 + 0.9 * k));
        if let Some(r) = go.get::<SpriteRenderer>().live() { r.set_color(Color::new(1.0, 1.0, 1.0, 1.0 - k)); }
        true
    });
}
fn clear(s: &mut State) {
    for h in HEAPS.take().into_values() { art::destroy(h.go); }
    (s.dig, s.dig_vent) = (0.0, None);
    hide_ring(s);
}
fn hide_ring(s: &State) { if let Some(r) = s.ring.live() { if engine::active_self(r) { r.SetActive(false); } } }
fn show_ring(s: &mut State, at: Vector2, k: f32) {
    if !s.ring.alive() {
        let ring = art::lasting("ColdCase_DigRing", 5);
        let r = ring.add::<SpriteRenderer>();
        r.set_sprite(ring_sprite());
        if let Some(sh) = Shader::Find("Sprites/Default").live() { r.set_material(Material::new(sh)); }
        (s.ring, s.ring_pic) = (Gc::new(ring), Gc::new(r));
    }
    let (Some(ring), Some(r)) = (s.ring.live(), s.ring_pic.live()) else { return };
    ring.SetActive(true);
    ring.transform().set_position(v3(at.x, at.y + 0.55, -1.0));
    // it grows while the digging goes on
    let k = k.clamp(0.0, 1.0);
    ring.transform().set_localScale(Vector3::ONE * (0.35 + 0.65 * k));
    r.set_color(Color::new(0.7, 0.9, 1.0, 0.9).lerp(Color::WHITE, k));
}

// ---------------------------------------------------------------------------------------------- vent rules

patch! { CAN_USE = Vent::M_CanUse, (this: Vent, who: NetworkedPlayerInfo, can: *mut bool, could: *mut bool) -> (distance: f32); while { any() } postfix {
    if !snowed(this) { return; }
    // climbing out is always fine
    if who.live().and_then(|d| d.Object().live()).is_some_and(|p| p.inVent()) { return; }
    distance = f32::MAX;
    unsafe { *can = false; *could = false; }
} }
patch! { MOVE = Vent::M_TryMoveToVent, (this: Vent, to: Vent, error: *mut Str) -> (moved: bool); while { any() } prefix {
    if !snowed(to) { return Run; }
    moved = false;
    Skip
} }
patch! { ARROWS = Vent::M_SetButtons, (this: Vent, enabled: bool); while { any() } postfix {
    if !enabled || !this.alive() { return; }
    for (button, to) in this.Buttons().iter().zip(this.NearbyVents().iter()) { if button.alive() && snowed(to) { button.gameObject().SetActive(false); } }
} }

// ---------------------------------------------------------------------------------------------- pictures

static HEAP: Drawn = Drawn::new("snow_heap.png", 1.12, (0.5, 0.42), paint_heap);
fn heap_sprite() -> Sprite { HEAP.get() }
fn paint_heap() -> Sprite {
    const SNOW: Color = Color::rgb(0.96, 0.98, 1.0);
    const SHADE: Color = Color::rgb(0.78, 0.86, 0.95);
    const LINE: Color = Color::rgb(0.22, 0.30, 0.42);
    let mut c = Paint::new(1.2, 0.8, 180.0, 0.6, 0.32);
    let heap = |x: f32, y: f32| sdf::ellipse(x, y, 0.0, 0.0, 0.5, 0.26).min(sdf::ellipse(x, y, -0.16, 0.12, 0.26, 0.2))
        .min(sdf::ellipse(x, y, 0.18, 0.1, 0.25, 0.18).min(sdf::ellipse(x, y, 0.02, 0.2, 0.18, 0.15)));
    c.shape(heap, SNOW, LINE, 0.018);
    c.fill(|x, y| (heap(x, y) + 0.02).max(-(y + 0.08)), SHADE, 0.0);
    c.fill(|x, y| sdf::ellipse(x, y, -0.22, -0.02, 0.07, 0.04), SHADE, 0.0);
    c.fill(|x, y| sdf::ellipse(x, y, 0.25, 0.05, 0.06, 0.035), SHADE, 0.0);
    c.fill(|x, y| sdf::ellipse(x, y, -0.05, 0.27, 0.07, 0.035), Color::WHITE, 0.0);
    c.sprite()
}
fn ring_sprite() -> Sprite {
    art::made("cc_dig_ring", || {
        let mut c = Paint::new(0.5, 0.5, 200.0, 0.25, 0.25);
        c.fill(|x, y| sdf::circle(x, y, 0.0, 0.0, 0.19).abs() - 0.035, Color::new(0.2, 0.35, 0.55, 0.8), 0.0);
        c.fill(|x, y| sdf::circle(x, y, 0.0, 0.0, 0.19).abs() - 0.022, Color::WHITE, 0.0);
        // a little shovel
        c.fill(|x, y| sdf::capsule(x, y, (-0.06, 0.07), (0.03, -0.03), 0.012), Color::rgb(0.55, 0.36, 0.2), 0.0);
        c.fill(|x, y| sdf::slab(x, y, 0.06, -0.06, (0.04, 0.05), 0.015), Color::rgb(0.7, 0.76, 0.82), 0.0);
        c.sprite()
    })
}
fn puff_sprite() -> Sprite {
    art::made("cc_dig_puff", || {
        let mut c = Paint::new(1.2, 1.0, 120.0, 0.6, 0.4);
        let mut rng = season::dice::Seeded::new(7);
        for _ in 0..14 {
            let a = rng.unit() as f32 * std::f32::consts::TAU;
            let d = 0.15 + rng.unit() as f32 * 0.3;
            let size = 0.04 + rng.unit() as f32 * 0.06;
            let (px, py) = (a.cos() * d, a.sin() * d * 0.7 + 0.05);
            c.fill(move |x, y| sdf::circle(x, y, px, py, size), Color::new(1.0, 1.0, 1.0, 0.9), 0.02);
        }
        c.sprite()
    })
}

il2::on_test! {
    // cxvents [snow <id>.. | off | host on|off]
    "cxvents" => |a| {
        match a.first().copied() {
            Some("snow") => { NO_HOST.set(true); let ids: Vec<i32> = a[1..].iter().filter_map(|v| v.parse().ok()).collect(); with(|s| host_snow(s, (!ids.is_empty()).then_some(ids))); }
            Some("off") => { NO_HOST.set(true); with(clear); }
            Some("host") => NO_HOST.set(a.get(1).copied() == Some("off")),
            _ => (),
        }
        let dug = S.borrow().as_ref().map_or(0, |s| s.dug);
        let heaps: Vec<(i32, f32, f32)> = HEAPS.borrow().iter().map(|(i, h)| (*i, h.at.x, h.at.y)).collect();
        format!("snowed {heaps:?} dug {dug}")
    };
}
