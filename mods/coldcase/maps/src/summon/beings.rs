//! The four winter spirits (C# WinterSummonBeings.cs). The host picks the way, the target and the victims and sends moves (sub 31) and
//! events (sub 32); everybody else only shows them. Nobody dies in the first 20 seconds of a round, in a meeting or in a vent.
use super::{alive, host, kills_allowed, name, path, player, setup, tasks, toast, view, EV_GONE, EV_HOWL, EV_SPARED, EV_TAKEN, SUB_EVENT, SUB_MOVE};
use cc_base::prelude::*;
use tor::Helpers;

pub const KRAMPUS: u8 = 0;
pub const PERCHTA: u8 = 1;
pub const WENDIGO: u8 = 2;
pub const CAT: u8 = 3;
pub const NAMES: [&str; 4] = ["the Krampus", "Frau Perchta", "the Wendigo", "the Yule Cat"];
pub const DEATHS: [&str; 4] = ["taken in the Krampus' sack", "taken by Frau Perchta", "taken by the Wendigo", "eaten by the Yule Cat"];
pub const BLIZZARD_VISION: f32 = 0.35;
pub const RISE: f32 = 1.2;
pub const FADE: f32 = 0.8;
pub const ACT: f32 = 0.9;
const KRAMPUS_SECS: f32 = 25.0;
const KRAMPUS_SPEED: f32 = 0.85;
const KRAMPUS_REACH: f32 = 0.75;
const FAIR_SECS: f32 = 6.0;
const UGLY_SECS: f32 = 20.0;
const PERCHTA_NEAR: f32 = 9.0;
const PERCHTA_REACH: f32 = 0.8;
const WENDIGO_SECS: f32 = 20.0;
const LONE_DIST: f32 = 3.0;
const LONE_BEFORE: f32 = 1.0;
pub const GRACE: f32 = 4.0;
/// A lap takes about 49 seconds, the rest is spare.
const CAT_SECS: f32 = 60.0;
const CAT_SPEED: f32 = 0.85;
const CAT_REACH: f32 = 1.4;
/// A new host leads the being on only when the old one was heard this recently.
const TAKEOVER_MAX: f32 = 2.5;
/// The lap of the Yule Cat: parlour, hall, long library, lower hall, east corridor, fireplace room, observatory, back.
const CAT_ROUTE: [Vector2; 8] = [v2(0.0, 8.8), v2(0.0, 1.5), v2(-10.5, -2.0), v2(-1.0, -6.5), v2(7.8, -2.0), v2(13.0, -1.5), v2(12.0, 9.5), v2(2.5, 9.0)];

struct Walk {
    being: Cell<u8>, variant: Cell<u8>, summoner: Cell<u8>,
    start: Cell<f32>, end: Cell<f32>, leave_at: Cell<f32>, heard: Cell<f32>, act_until: Cell<f32>,
    pos: Cell<Vector2>, net_pos: Cell<Vector2>, taken: Cell<u32>, blizzard: Cell<f32>,
    target: Cell<u8>, marked: Cell<u8>, marked_at: Cell<f32>, mark_cooldown: Cell<f32>,
    next_target: Cell<f32>, next_send: Cell<f32>, next_scan: Cell<f32>, waypoint: Cell<usize>,
    alone: RefCell<Vec<(u8, f32)>>, last_sent: Cell<Vector2>, last_sent_at: Cell<f32>, host_before: Cell<bool>,
}
static W: MainCell<Walk> = MainCell::new(Walk {
    being: Cell::new(0), variant: Cell::new(0), summoner: Cell::new(255),
    start: Cell::new(-1.0), end: Cell::new(0.0), leave_at: Cell::new(-1.0), heard: Cell::new(0.0), act_until: Cell::new(0.0),
    pos: Cell::new(Vector2::ZERO), net_pos: Cell::new(Vector2::ZERO), taken: Cell::new(0), blizzard: Cell::new(0.0),
    target: Cell::new(255), marked: Cell::new(255), marked_at: Cell::new(0.0), mark_cooldown: Cell::new(0.0),
    next_target: Cell::new(0.0), next_send: Cell::new(0.0), next_scan: Cell::new(0.0), waypoint: Cell::new(0),
    alone: RefCell::new(Vec::new()), last_sent: Cell::new(Vector2::ZERO), last_sent_at: Cell::new(0.0), host_before: Cell::new(false),
});

pub fn active() -> bool { W.start.get() >= 0.0 }
pub fn blizzard() -> f32 { W.blizzard.get() }
pub fn being() -> u8 { W.being.get() }
pub fn variant() -> u8 { W.variant.get() }
pub fn start() -> f32 { W.start.get() }
pub fn leave_at() -> f32 { W.leave_at.get() }
pub fn act_until() -> f32 { W.act_until.get() }
pub fn marked() -> u8 { W.marked.get() }
pub fn marked_at() -> f32 { W.marked_at.get() }
pub fn position() -> Vector2 { W.pos.get() }
pub fn net_position() -> Vector2 { W.net_pos.get() }
pub fn state() -> String {
    if !active() { return "none".into(); }
    format!("{} at {:.1},{:.1} taken {} target {} marked {}{}", NAMES[being() as usize], W.pos.get().x, W.pos.get().y, W.taken.get(), W.target.get(), marked(), if leave_at() >= 0.0 { " leaving" } else { "" })
}

pub fn begin(b: u8, summoner: u8, variant: u8, at: Vector2) {
    end(true);
    let now = engine::time();
    W.being.set(b); W.summoner.set(summoner); W.variant.set(variant);
    W.start.set(now); W.heard.set(now); W.leave_at.set(-1.0); W.act_until.set(0.0);
    W.pos.set(at); W.net_pos.set(at); W.taken.set(0);
    W.end.set(now + RISE + match b { KRAMPUS => KRAMPUS_SECS, PERCHTA if variant == 0 => FAIR_SECS, PERCHTA => UGLY_SECS, WENDIGO => WENDIGO_SECS, _ => CAT_SECS });
    W.target.set(255); W.marked.set(255); W.next_target.set(0.0); W.next_send.set(0.0); W.mark_cooldown.set(0.0); W.waypoint.set(0);
    W.last_sent_at.set(0.0); W.next_scan.set(0.0);
    W.host_before.set(host());
    W.alone.borrow_mut().clear();
    view::being_start(b, at);
}

/// Gone: at once (meeting, taking down) or fading.
pub fn end(now: bool) {
    if !active() { if now { W.blizzard.set(0.0); } return; }
    if now {
        W.start.set(-1.0); W.leave_at.set(-1.0); W.marked.set(255); W.blizzard.set(0.0);
        view::being_end();
    } else if leave_at() < 0.0 {
        W.leave_at.set(engine::time());
    }
}

pub fn tick(dt: f32, now: f32, meeting: bool) {
    let storm = active() && being() == WENDIGO && leave_at() < 0.0 && !meeting;
    let goal = f32::from(u8::from(storm));
    let step = dt / if storm { 1.5 } else { 1.0 };
    let was = W.blizzard.get();
    W.blizzard.set(if (goal - was).abs() <= step { goal } else { was + step.copysign(goal - was) });
    view::storm(now, dt, W.blizzard.get(), meeting);
    if !active() { return; }
    if meeting { end(true); return; }
    let is_host = host();
    if is_host && !W.host_before.get() && leave_at() < 0.0 {
        let silent = now - W.heard.get();
        if moves() && silent > TAKEOVER_MAX {
            info!("[ColdCase/Summon] new host: {} was silent for {silent:.1} s, it leaves", NAMES[being() as usize]);
            host_gone();
        } else {
            info!("[ColdCase/Summon] new host: {} goes on at {:.1},{:.1} ({} taken, silent for {silent:.1} s)", NAMES[being() as usize], position().x, position().y, W.taken.get());
        }
    }
    W.host_before.set(is_host);
    if is_host && leave_at() < 0.0 { host_tick(dt, now); }
    else if !is_host && leave_at() < 0.0 && moves() && now - W.heard.get() > 4.0 { end(false); }
    if leave_at() >= 0.0 && now - leave_at() > FADE { end(true); return; }
    if active() { view::being_tick(dt, now, is_host); }
}

/// Like Vector2.MoveTowards.
pub fn toward(from: Vector2, to: Vector2, max: f32) -> Vector2 {
    let d = to - from;
    let sq = d.sqr_magnitude();
    if sq == 0.0 || max >= 0.0 && sq <= max * max { return to; }
    from + d * (max / sq.sqrt())
}
fn moves() -> bool { !(being() == PERCHTA && variant() == 0) }

// ---------------------------------------------------------------------------------------------- the host

pub fn host_start() { if being() == PERCHTA && variant() == 1 { W.target.set(perchta_target(super::CENTER)); } }

fn max_taken() -> u32 {
    let n = match being() { PERCHTA if variant() == 0 => 0, PERCHTA => 1, _ => 2 };
    // the self test has few dummies for four beings
    if setup::testing() && n > 1 { 1 } else { n }
}
pub fn walk_speed() -> f32 {
    now::me().and_then(|m| m.MyPhysics().live()).map(|p| p.TrueSpeed()).filter(|s| *s > 0.5 && *s < 12.0).unwrap_or(2.5)
}
/// Can be taken: alive, not in a vent, on a ladder or a platform, and not spared by the self test.
fn valid(p: PlayerControl) -> bool { alive(p) && !p.inVent() && !p.onLadder() && !p.inMovingPlat() && !setup::spared(p.PlayerId()) }

fn host_tick(dt: f32, now: f32) {
    if now - start() < RISE { return; }
    if now >= W.end.get() || W.taken.get() >= max_taken() && being() != PERCHTA || being() == PERCHTA && variant() == 1 && W.taken.get() >= 1 { host_gone(); return; }
    if now < act_until() { return; }
    let kills = kills_allowed(now);
    let speed = walk_speed();
    let nearest_within = |reach: f32, hatless: bool| now::players().into_iter().find(|&p| valid(p) && (!hatless || !wears_hat(p)) && (p.GetTruePosition() - position()).magnitude() <= reach);
    match being() {
        KRAMPUS => {
            if now >= W.next_target.get() { W.target.set(krampus_target()); W.next_target.set(now + 1.0); }
            if let Some(t) = player(W.target.get()).filter(|&t| valid(t)) { W.pos.set(path::step(position(), t.GetTruePosition(), KRAMPUS_SPEED * speed * dt)); }
            if kills { if let Some(p) = nearest_within(KRAMPUS_REACH, false) { host_take(p); } }
        }
        PERCHTA => {
            if variant() != 0 {
                let mut t = player(W.target.get());
                if !t.is_some_and(valid) { W.target.set(perchta_target(position())); t = player(W.target.get()); }
                if let Some(t) = t {
                    let to = t.GetTruePosition();
                    W.pos.set(toward(position(), to, speed * dt));
                    if kills && (position() - to).magnitude() <= PERCHTA_REACH { host_take(t); }
                }
            }
        }
        WENDIGO => host_wendigo(dt, now, kills),
        _ => {
            let Some(&wp) = CAT_ROUTE.get(W.waypoint.get()) else { host_gone(); return };
            W.pos.set(path::step(position(), wp, CAT_SPEED * speed * dt));
            if (position() - wp).magnitude() < 0.3 { W.waypoint.set(W.waypoint.get() + 1); }
            if kills { if let Some(p) = nearest_within(CAT_REACH, true) { host_take(p); } }
        }
    }
    // a heartbeat: a standing being also reports once a second, or the clients fade it out after 4 s of silence
    if active() && leave_at() < 0.0 && now >= W.next_send.get() && ((position() - W.last_sent.get()).sqr_magnitude() > 1e-6 || now - W.last_sent_at.get() >= 1.0) {
        W.next_send.set(now + 0.2);
        W.last_sent.set(position());
        W.last_sent_at.set(now);
        let p = position();
        module().send(SUB_MOVE, |w| { w.Write_Single(p.x); w.Write_Single(p.y); });
    }
}

fn event(kind: u8, pid: u8, at: Vector2) {
    module().send(SUB_EVENT, |w| { w.Write_Byte(kind); w.Write_Byte(pid); w.Write_Single(at.x); w.Write_Single(at.y); });
    on_event(kind, pid, at);
}
fn lone(p: PlayerControl) -> bool {
    let at = p.GetTruePosition();
    !now::players().into_iter().any(|o| !o.same(p) && alive(o) && !o.inVent() && (o.GetTruePosition() - at).magnitude() <= LONE_DIST)
}
fn host_wendigo(dt: f32, now: f32, kills: bool) {
    // ten times a second are enough for the times alone
    if now >= W.next_scan.get() {
        W.next_scan.set(now + 0.1);
        for p in now::players() {
            let id = p.PlayerId();
            let alone = valid(p) && lone(p);
            let mut l = W.alone.borrow_mut();
            if !alone { l.retain(|a| a.0 != id); } else if !l.iter().any(|a| a.0 == id) { l.push((id, now)); }
        }
    }
    if marked() == 255 {
        if !kills || now < W.mark_cooldown.get() { return; }
        let pick = W.alone.borrow().iter().filter(|a| now - a.1 >= LONE_BEFORE && !setup::spared(a.0)).min_by(|a, b| a.1.total_cmp(&b.1)).map(|a| a.0);
        let Some((pick, t)) = pick.and_then(|p| player(p).map(|t| (p, t))) else { return };
        W.marked.set(pick);
        W.marked_at.set(now);
        // it appears 3 m behind the victim in the snow
        let a = Random::value() * std::f32::consts::TAU;
        W.pos.set(t.GetTruePosition() + v2(a.cos(), a.sin()) * 3.0);
        event(EV_HOWL, pick, position());
        info!("[ColdCase/Summon] wendigo scents {} (alone)", name(t));
        return;
    }
    let m = player(marked());
    if !m.is_some_and(|m| valid(m) && lone(m)) {
        let pid = marked();
        W.marked.set(255);
        W.mark_cooldown.set(now + 2.0);
        event(EV_SPARED, pid, position());
        info!("[ColdCase/Summon] wendigo lost its prey ({})", if m.is_some_and(valid) { "found company" } else { "gone" });
        return;
    }
    let Some(m) = m else { return };
    let to = m.GetTruePosition();
    let left = (GRACE - (now - marked_at())).max(0.05);
    let d = (position() - to).magnitude();
    W.pos.set(toward(position(), to, (d - 0.5).max(0.0) / left * dt));
    if now - marked_at() >= GRACE {
        W.pos.set(to);
        W.marked.set(255);
        W.mark_cooldown.set(now + 2.5);
        if kills { host_take(m); }
    }
}
/// A death through the game, victim and killer the same: end check, ghost, lovers and the round export work as for every death.
fn host_take(p: PlayerControl) {
    if !valid(p) { return; }
    let (pid, at) = (p.PlayerId(), p.GetTruePosition());
    W.act_until.set(engine::time() + ACT);
    event(EV_TAKEN, pid, at);
    if now::free_play() {
        if let Err(e) = guard(|| tor::KillAnimationCoPerformKillPatch::set_hideNextAnimation(true)) { warning!("[ColdCase/Summon] hideNextAnimation: {e}"); }
        p.MurderPlayer(p, MurderResultFlags::Succeeded);
    } else {
        Helpers::MurderPlayer_PlayerControl_PlayerControl_Boolean(p, p, false);
    }
    info!("[ColdCase/Summon] {} took {} ({}/{})", NAMES[being() as usize], name(p), W.taken.get(), max_taken());
}
fn host_gone() {
    if leave_at() >= 0.0 { return; }
    event(EV_GONE, 255, position());
    info!("[ColdCase/Summon] {} is gone ({} taken)", NAMES[being() as usize], W.taken.get());
}

pub fn wears_hat(p: PlayerControl) -> bool {
    let hat = |o: NetworkedPlayerInfo_PlayerOutfit| Some(o).filter(|o| !o.is_null()).map(|o| o.HatId()).filter(|s| !s.is_null()).map(|s| s.to_string()).filter(|s| !s.is_empty());
    hat(p.CurrentOutfit()).or_else(|| now::data(p).and_then(|d| hat(d.DefaultOutfit()))).is_some_and(|h| h != "hat_NoHat")
}
/// Fewest tasks (impostors count as none), then the nearest.
fn best(list: Vec<PlayerControl>, from: Vector2) -> Option<PlayerControl> {
    list.into_iter().map(|p| (tasks(p).0, (p.GetTruePosition() - from).magnitude(), p)).min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))).map(|x| x.2)
}
fn krampus_target() -> u8 { best(now::players().into_iter().filter(|&p| valid(p)).collect(), position()).map_or(255, |p| p.PlayerId()) }
fn perchta_target(from: Vector2) -> u8 {
    let near = now::players().into_iter().filter(|&p| valid(p) && (p.GetTruePosition() - from).magnitude() <= PERCHTA_NEAR).collect();
    best(near, from).or_else(|| player(W.summoner.get()).filter(|&s| valid(s))).map_or(255, |p| p.PlayerId())
}

// ---------------------------------------------------------------------------------------------- what the host says

pub fn on_move(at: Vector2) {
    if !active() || leave_at() >= 0.0 { return; }
    W.net_pos.set(at);
    if !host() {
        // a new host takes the being over where it stands, and the cat at the place of its lap (the host moves on at 0.3 m, here at 0.6 m)
        W.pos.set(at);
        if being() == CAT {
            while CAT_ROUTE.get(W.waypoint.get()).is_some_and(|w| (at - *w).magnitude() < 0.6) { W.waypoint.set(W.waypoint.get() + 1); }
        }
    }
    W.heard.set(engine::time());
}

pub fn on_event(kind: u8, pid: u8, at: Vector2) {
    let now = engine::time();
    W.heard.set(now);
    match kind {
        EV_TAKEN => {
            // the death line first: even a being that has faded here already must not let the victim die "by himself"
            setup::victim(pid, being());
            if !active() { return; }
            W.taken.set(W.taken.get() + 1);
            W.act_until.set(now + ACT);
            if being() == WENDIGO || being() == PERCHTA {
                let p = at + v2(0.25, 0.0);
                W.pos.set(p);
                W.net_pos.set(p);
                view::shown_at(p);
            }
            view::take_fx(being(), at);
            if now::me().is_some_and(|m| m.PlayerId() == pid) {
                toast(match being() {
                    KRAMPUS => "The Krampus stuffed you into his sack.",
                    PERCHTA => "Frau Perchta came for the laziest one: you.",
                    WENDIGO => "You stood alone. The Wendigo took you.",
                    _ => "No hat, no mercy. The Yule Cat ate you.",
                });
            }
            if marked() == pid { W.marked.set(255); }
        }
        EV_GONE => if active() && leave_at() < 0.0 { W.leave_at.set(now); view::leave_sound(); }
        EV_HOWL => {
            if !active() { return; }
            W.marked.set(pid);
            W.marked_at.set(now);
            W.pos.set(at);
            W.net_pos.set(at);
            view::shown_at(at);
            view::howl_fx(pid, at);
            if now::me().is_some_and(|m| m.PlayerId() == pid) { toast("A howl right behind you! Find someone, quickly!"); }
        }
        EV_SPARED => if marked() == pid { W.marked.set(255); }
        _ => (),
    }
}
