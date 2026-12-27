//! The spawn area is safe: nobody kills or is killed (or recruited) before both have left it once. The host notes the room
//! in which everybody stands after the intro and watches who leaves it; every meeting ends the protection for the whole
//! round. Module 241, the refusals are in kill_gate.rs.
use crate::shield::{Ids, Shield, Start};
use crate::{chase_mode, living, round};
use ff_base::prelude::*;
use std::collections::BTreeMap;

const MODULE: u8 = 241;
pub const COLOR: Color = Color::rgb(80.0 / 255.0, 240.0 / 255.0, 100.0 / 255.0);
pub static LIST: Shield = Shield::new(MODULE, 2);
pub static START: Start = Start::new();
static ON: Opt = Opt::new();
static ALSO: Opt = Opt::new();
static SECONDS: Opt = Opt::new();
static FIXES: Opt = Opt::new();
pub fn create_options() {
    ON.on_off(1390, Kind::General, "Anti Start Kill (Spawn Is A Safe Zone)", false, With::HEADER);
    ALSO.choice(1392, Kind::General, "Protection Also Ends After", &["Nothing Extra", "A Time Limit", "Sabotage Fixes"], With { parent: Some(ON.opt()), ..With::NONE });
    let under = With { parent: Some(ALSO.opt()), ..With::NONE };
    SECONDS.number(1393, Kind::General, "Protection Time Limit", 30.0, 10.0, 120.0, 5.0, under);
    FIXES.number(1394, Kind::General, "Fixed Sabotages Until Protection Ends", 1.0, 1.0, 5.0, 1.0, under);
    ON.title("uts.antistartkill.option_name");
    ALSO.title("uts.antistartkill.option_endmode");
    SECONDS.title("uts.antistartkill.option_endseconds");
    FIXES.title("uts.antistartkill.option_endfixes");
}

/// Where a player started and stood at the last look. Only the host knows it.
#[derive(Clone, Copy)]
struct Spawn { room: Option<SystemTypes>, last: Vector2 }
struct State {
    spawns: RefCell<BTreeMap<u8, Spawn>>, middle: Cell<Vector2>,
    /// when the protection began
    at: Cell<f32>,
    /// Protection was handed out in this round. Every client knows it: whoever becomes host must not do it again.
    given: Cell<bool>,
    meeting: Cell<bool>, sabotage: Cell<bool>, fixed: Cell<i32>, next: Cell<f32>,
}
static S: MainCell<State> = MainCell::new(State { spawns: RefCell::new(BTreeMap::new()), middle: Cell::new(Vector2::ZERO), at: Cell::new(0.0), given: Cell::new(false), meeting: Cell::new(false), sabotage: Cell::new(false), fixed: Cell::new(0), next: Cell::new(0.0) });
pub fn reset() {
    LIST.set(Ids::NONE);
    START.reset();
    S.spawns.borrow_mut().clear();
    S.middle.set(Vector2::ZERO);
    for f in [&S.given, &S.meeting, &S.sabotage] { f.set(false); }
    S.fixed.set(0);
}

on_load! { rpc::register(MODULE, receive); }
fn receive(r: MessageReader, sender: PlayerControl) {
    match r.ReadByte() {
        0 => { let ids = Ids::read(r); if net::require_host(sender, "AntiStartKill.SetProtected") { apply(ids); } }
        1 => { let id = r.ReadByte(); if net::require_host(sender, "AntiStartKill.Left") { left(id); } }
        2 => if net::require_host(sender, "AntiStartKill.Clear") { LIST.set(Ids::NONE); },
        _ => {}
    }
}
fn apply(ids: Ids) {
    S.given.set(true);
    LIST.set(ids);
    if !ids.is_empty() { info!("[AntiStartKill] {} player(s) protected until they leave the spawn area.", ids.len()); }
}
fn left(id: u8) { let mut l = LIST.ids(); l.remove(id); LIST.set(l); }
fn end() { if LIST.active() { if now::am_host() { LIST.send_clear(); } LIST.set(Ids::NONE); } }
pub fn meeting_starts() { S.meeting.set(true); end(); }

every_frame! { TICK @4; {
    let t = engine::real_time();
    if t < S.next.get() { return; }
    S.next.set(t + 0.2);
    if !now::in_round() { return; }
    let age = START.age();
    if now::meeting() { S.meeting.set(true); end(); return; }
    // Late means a new host or a stuck start: the players are no longer where they began.
    if START.due(|| !S.given.get() && !S.meeting.get() && age <= 40.0 && !chase_mode() && ON.bool()) { assign(); return; }
    if !START.done() || !LIST.active() || !now::am_host() { return; }
    if S.spawns.borrow().is_empty() { info!("[AntiStartKill] host changed mid-round - spawn snapshot lost, protection ends."); end(); return; }
    limits(t);
    watch(t);
} }

fn assign() {
    let mut rooms: Vec<(Option<SystemTypes>, usize)> = Vec::new();
    let (mut ids, mut sum) = (Ids::NONE, Vector2::ZERO);
    let mut spawns = BTreeMap::new();
    for p in now::players() {
        if !living(p) { continue; }
        let at = p.GetTruePosition();
        let room = room_at(at);
        spawns.insert(p.PlayerId(), Spawn { room, last: at });
        ids.add(p.PlayerId());
        sum = sum + at;
        match rooms.iter_mut().find(|r| r.0 == room) { Some(r) => r.1 += 1, None => rooms.push((room, 1)) }
    }
    if !ids.is_empty() { S.middle.set(sum / ids.len() as f32); }
    *S.spawns.borrow_mut() = spawns;
    S.at.set(engine::real_time());
    let rooms: Vec<_> = rooms.into_iter().map(|(r, n)| format!("{n}x {}", show(r))).collect();
    rlog!("[AntiStartKill] round start: {} player(s) protected in the spawn area ({}).", ids.len(), rooms.join(", "));
    if !ids.is_empty() { LIST.send(ids); apply(ids); }
}

/// The host may let the protection end for all after a time or after some repaired sabotages.
fn limits(t: f32) {
    match ALSO.sel() {
        1 if t - S.at.get() >= SECONDS.num() => { info!("[AntiStartKill] time limit reached - protection ends for everyone."); end(); }
        2 => {
            let now = guard(tor::Helpers::sabotageActive).unwrap_or(false);
            if S.sabotage.replace(now) && !now {
                S.fixed.set(S.fixed.get() + 1);
                let limit = round(FIXES.num());
                info!("[AntiStartKill] sabotage fixed ({}/{limit}).", S.fixed.get());
                if S.fixed.get() >= limit { info!("[AntiStartKill] sabotage-fix limit reached - protection ends for everyone."); end(); }
            }
        }
        _ => {}
    }
}

/// The zone is the room itself plus a margin (the steps of the dropship on Polus). Without a room (the beach of The Fungle) it
/// is a circle around the middle of all players.
const MARGIN: f32 = 2.0;
const CIRCLE: f32 = 5.0;
/// In the first seconds a jump is an arrival (spawn choice on Airship, a vent), not a walk out of the zone.
const JUMP: f32 = 3.0;
const JUMP_SECONDS: f32 = 20.0;
fn watch(t: f32) {
    for id in LIST.ids().iter() {
        let spawn = S.spawns.borrow().get(&id).copied();
        let cause = match (now::player(id).filter(|p| living(*p)), spawn) {
            (Some(p), Some(spawn)) => {
                let at = p.GetTruePosition();
                let (away, limit) = match spawn.room { Some(r) => (to_edge(r, at), MARGIN), None => ((at - S.middle.get()).magnitude(), CIRCLE) };
                let out = away > limit;
                let arrived = out && t - S.at.get() < JUMP_SECONDS && (at - spawn.last).magnitude() > JUMP;
                if !out || arrived { S.spawns.borrow_mut().insert(id, Spawn { room: if arrived { room_at(at) } else { spawn.room }, last: at }); continue; }
                format!("{} -> {}, {away:.1}u {}", show(spawn.room), show(room_at(at)), if spawn.room.is_some() { "past the room edge" } else { "from the spawn zone center" })
            }
            _ => "dead/gone".into(),
        };
        rpc::send(MODULE, |w| { w.Write_Byte(1); w.Write_Byte(id); });
        left(id);
        rlog!("[AntiStartKill] player {id} left the spawn area ({cause}) - no longer protected ({} remaining).", LIST.ids().len());
    }
}

fn show(room: Option<SystemTypes>) -> String { room.map_or("none".into(), |r| r.to_string()) }
static ROOM: il2::meta::ClassRef = il2::meta::ClassRef::new("Assembly-CSharp.dll\0", "\0", "PlainShipRoom\0");
static AREA: il2::meta::Field = il2::meta::Field::new(&ROOM, "roomArea\0");
icall! { fn closest_point(at: *mut Vector2, c: Collider2D, out: *mut Vector2) = "UnityEngine.Physics2D::ClosestPoint_Collider_Injected" }
/// The rooms of the map with their areas.
fn rooms() -> impl Iterator<Item = (SystemTypes, Collider2D)> {
    let rooms: Vec<_> = ShipStatus::Instance().live().map(|s| s.FastRooms().iter().collect()).unwrap_or_default();
    rooms.into_iter().filter(|r| UObject(r.1.ptr()).alive()).map(|(id, r)| (id, il2::obj::read::<Collider2D>(r.ptr(), AREA.offset(), "PlainShipRoom.roomArea"))).filter(|r| r.1.alive())
}
fn room_at(at: Vector2) -> Option<SystemTypes> { rooms().find(|r| r.1.OverlapPoint(at)).map(|r| r.0) }
/// How far outside of the room, 0 inside. A room that is gone counts as left.
fn to_edge(room: SystemTypes, mut at: Vector2) -> f32 {
    let Some((_, area)) = rooms().find(|r| r.0 == room) else { return f32::MAX };
    let mut edge = at;
    closest_point(&mut at, area, &mut edge);
    edge.distance(at)
}

// Recruiting is no kill, so it is refused where it happens, on the sending and on the receiving side.
patch_tor! { RECRUIT = tor::RPCProcedure::M_jackalCreatesSidekick, (target: u8); prefix {
    if !LIST.active() || !(LIST.has(target) || tor::Jackal::jackal().live().is_some_and(|j| LIST.has(j.PlayerId()))) { return Run; }
    rlog!("[AntiStartKill] blocked a sidekick creation (spawn protection).");
    Skip
} }
