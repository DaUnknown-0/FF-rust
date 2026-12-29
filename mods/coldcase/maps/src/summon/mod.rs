//! The winter summoning circle of the Christmas manor (C# WinterSummon*.cs): the Book of Long Nights, five candles, four winter spirits.
//! The host decides everything and tells it on module 246, subs 24 to 32 (the C# bytes). A round lasts from the start or a meeting to the next meeting.
mod beings;
mod path;
mod setup;
mod ui;
mod view;

use atlas_base::{frame, uses};
use cc_base::prelude::*;
use common::kill_check;

pub const CENTER: Vector2 = v2(0.0, 9.7);
/// The picture of the circle in the world, stretched onto the rug (C# CircleW, CircleH).
const CIRCLE_W: f32 = 4.1;
const CIRCLE_H: f32 = 2.84;
/// The ellipse through the points of the star: sparks and the picture painted without a file.
const RING_RX: f32 = 1.56;
const RING_RY: f32 = 1.08;
/// The points of the star in summon_circle.png as a part of half its width and height: 0 on top, then clockwise.
const STAR_TIP: [(f32, f32); 5] = [(0.011, 0.833), (0.716, 0.404), (0.529, -0.531), (-0.507, -0.531), (-0.711, 0.396)];
pub const BOOK_SPOT: Vector2 = v2(-13.6, -2.6);
const CANDLE_REACH: f32 = 0.7;
const CALL_REACH: f32 = 1.9;
const BOOK_REACH: f32 = 0.9;
const SLACK: f32 = 1.5;
const FREEZE_SECS: f32 = 5.0;
const LOCK_SECS: f32 = 6.0;
/// No death in the first seconds of a round.
const SAFE_START: f32 = 20.0;

const SUB_LIGHT: u8 = 24;
const SUB_CANDLES: u8 = 25;
const SUB_FREEZE: u8 = 26;
const SUB_READ: u8 = 27;
const SUB_READ_RESULT: u8 = 28;
const SUB_CALL: u8 = 29;
const SUB_SUMMON: u8 = 30;
const SUB_MOVE: u8 = 31;
const SUB_EVENT: u8 = 32;
const EV_TAKEN: u8 = 0;
const EV_GONE: u8 = 1;
const EV_HOWL: u8 = 2;
const EV_SPARED: u8 = 3;
const EV_SHIELD: u8 = 4;

pub fn candle_at(k: usize) -> Vector2 { CENTER + v2(STAR_TIP[k].0 * CIRCLE_W * 0.5, STAR_TIP[k].1 * CIRCLE_H * 0.5) }

#[derive(Clone)]
struct Spots { book: uses::Spot, candles: [uses::Spot; 5], circle: uses::Spot }

struct Circle {
    built: Cell<bool>, root: RefCell<Option<Gc<GameObject>>>,
    lit: Cell<u8>, cold: Cell<bool>, locked_until: Cell<f32>,
    /// The order of this round, also on the clients, for a host who takes over.
    order: Cell<Option<[u8; 5]>>, readers: RefCell<Vec<u8>>,
    meeting: Cell<bool>, round_start: Cell<f32>,
    /// Player, thaws at, frozen since.
    frozen: RefCell<Vec<(u8, f32, f32)>>, local_frozen: Cell<bool>,
    spots: RefCell<Option<Spots>>,
}
static S: MainCell<Circle> = MainCell::new(Circle {
    built: Cell::new(false), root: RefCell::new(None), lit: Cell::new(0), cold: Cell::new(false), locked_until: Cell::new(0.0),
    order: Cell::new(None), readers: RefCell::new(Vec::new()), meeting: Cell::new(false), round_start: Cell::new(-1.0),
    frozen: RefCell::new(Vec::new()), local_frozen: Cell::new(false), spots: RefCell::new(None),
});

pub fn start() {
    setup::start();
    module().on_range(SUB_LIGHT..=SUB_EVENT, rpc);
}

// ---------------------------------------------------------------------------------------------- build and take down

pub fn build(world: GameObject) {
    destroy();
    setup::fresh();
    if !options::SUMMONING.bool() { info!("[ColdCase/Summon] off (option 2220)"); return; }
    let layer = world.layer();
    let root = season::place::unit_layer(world, "ColdCase_WinterSummon", layer);
    *S.root.borrow_mut() = Some(Gc::new(root));
    S.built.set(true);
    reset_round();
    S.round_start.set(-1.0);
    view::build(root, layer);
    path::build();
    *S.spots.borrow_mut() = Some(Spots {
        book: uses::spot(BOOK_SPOT, BOOK_REACH, "READ", "task_villa_btn_secret.png", request_read).first(),
        candles: std::array::from_fn(|k| uses::spot(candle_at(k), CANDLE_REACH, "LIGHT", "task_villa_btn_candle.png", move || request_light(k as u8)).first()),
        circle: uses::spot(CENTER, CALL_REACH, "CALL", "task_villa_btn_blow.png", press_circle).first(),
    });
    offer(false);
    info!("[ColdCase/Summon] built: circle at {:.1},{:.1}, book at {:.1},{:.1}", CENTER.x, CENTER.y, BOOK_SPOT.x, BOOK_SPOT.y);
}

pub fn destroy() {
    beings::end(true);
    ui::close();
    unfreeze();
    view::destroy();
    let spots = S.spots.borrow_mut().take();
    if let Some(s) = spots { s.book.remove(); s.circle.remove(); s.candles.iter().for_each(uses::Spot::remove); }
    let root = S.root.borrow_mut().take();
    if let Some(r) = root { if r.alive() { UObject::Destroy(r.get()); } }
    S.built.set(false);
    S.frozen.borrow_mut().clear();
    S.readers.borrow_mut().clear();
    S.order.set(None);
    setup::set_shield(false);
    setup::no_tests();
}

fn reset_round() {
    S.lit.set(0);
    S.cold.set(false);
    S.locked_until.set(0.0);
    S.order.set(None);
    S.readers.borrow_mut().clear();
    S.frozen.borrow_mut().clear();
    unfreeze();
    setup::set_shield(false);
}
fn meeting_start() {
    beings::end(true);
    ui::close();
    reset_round();
    S.round_start.set(-1.0);
}

// ---------------------------------------------------------------------------------------------- every frame

pub fn tick(dt: f32) {
    if !S.built.get() { return; }
    let now = engine::time();
    let meeting = frame::meeting();
    let was = S.meeting.replace(meeting);
    if meeting && !was { meeting_start(); }
    if meeting != was {
        let root = S.root.borrow().as_ref().map(|r| r.get());
        if let Some(r) = root.filter(|r| r.alive()) { r.SetActive(!meeting); }
    }
    if !meeting && S.round_start.get() < 0.0 && now::me().is_some_and(|m| m.CanMove()) { S.round_start.set(now); }
    freeze_tick(now);
    view::circle(now, S.lit.get(), S.cold.get(), now < S.locked_until.get());
    beings::tick(dt, now, meeting);
    view::fx(now, dt);
    ui::tick(meeting);
    offer(!meeting);
}

/// The snow of the Wendigo takes sight from everybody.
pub fn vision(_at: Vector2) -> f32 { if S.built.get() { 1.0 + (beings::BLIZZARD_VISION - 1.0) * beings::blizzard() } else { 1.0 } }

/// Which places of the use button are there right now.
fn offer(free: bool) {
    let Some(spots) = S.spots.borrow().clone() else { return };
    let can = free && !S.local_frozen.get() && !ui::open() && !now::i_am_dead();
    spots.book.on(can);
    let (cold, locked, mask) = (S.cold.get(), engine::time() < S.locked_until.get(), S.lit.get());
    let whole = cold || locked || mask == 31;
    spots.circle.on(can && whole);
    if whole {
        let (label, icon) = if cold { ("COLD", "task_villa_btn_candle.png") } else if locked { ("LIGHT", "task_villa_btn_candle.png") } else { ("CALL", "task_villa_btn_blow.png") };
        spots.circle.label(label);
        spots.circle.icon(icon);
        spots.circle.ready(!cold && !locked);
    }
    for (k, s) in spots.candles.iter().enumerate() { s.on(can && !whole && mask & (1 << k) == 0); }
}
fn press_circle() { if !S.cold.get() && engine::time() >= S.locked_until.get() && S.lit.get() == 31 { ui::open_chooser(); } }

// ---------------------------------------------------------------------------------------------- what players ask for

fn host() -> bool { !setup::as_client() && (now::free_play() || now::am_host()) }
fn request_light(k: u8) {
    let Some(me) = now::me() else { return };
    if host() { host_light(me, k) } else { module().send(SUB_LIGHT, |w| w.Write_Byte(k)); }
}
fn request_read() {
    let Some(me) = now::me() else { return };
    if host() { host_read(me) } else { module().send(SUB_READ, |_| ()); }
}
fn request_call(b: u8) {
    ui::close_chooser();
    let Some(me) = now::me() else { return };
    if host() { host_call(me, b) } else { module().send(SUB_CALL, |w| w.Write_Byte(b)); }
}

// ---------------------------------------------------------------------------------------------- the host decides

fn player(id: u8) -> Option<PlayerControl> { if id == 255 { None } else { now::player(id) } }
fn alive(p: PlayerControl) -> bool { common::net::alive(p) }
fn impostor(p: PlayerControl) -> bool { now::data(p).and_then(|d| d.Role().live()).is_some_and(|r| r.IsImpostor()) }
fn tasks(p: PlayerControl) -> (usize, usize) {
    let Some(t) = now::data(p).map(|d| d.Tasks()).filter(|t| !t.is_null()) else { return (0, 0) };
    (if impostor(p) { 0 } else { t.iter().filter(|t| !t.is_null() && t.Complete()).count() }, t.len())
}
fn name(p: PlayerControl) -> String { common::people::name(p) }
fn kills_allowed(now: f32) -> bool { S.round_start.get() >= 0.0 && now - S.round_start.get() >= SAFE_START && !S.meeting.get() }

/// The order of this round: the host throws it once, whoever takes over knows it from the book messages.
fn ensure_order() -> [u8; 5] {
    if let Some(o) = S.order.get() { return o; }
    let mut o = [0u8, 1, 2, 3, 4];
    for i in (1..5).rev() { o.swap(i, Random::Range_Int32_Int32(0, i as i32 + 1) as usize); }
    S.order.set(Some(o));
    o
}
fn round_open() -> bool { S.built.get() && !S.meeting.get() && options::SUMMONING.bool() }

fn host_light(who: PlayerControl, k: u8) {
    let now = engine::time();
    if !round_open() || S.cold.get() || now < S.locked_until.get() || k > 4 { return; }
    if !alive(who) || who.inVent() || frozen(who.PlayerId()) { return; }
    if (who.GetTruePosition() - candle_at(k as usize)).magnitude() > CANDLE_REACH + SLACK { return; }
    if S.lit.get() & (1 << k) != 0 { return; }
    let order = ensure_order();
    // the step is the number of burning candles: only the right one ever lights, so it also holds for a new host
    let step = S.lit.get().count_ones() as usize;
    if step < 5 && order[step] == k {
        let (mask, pid) = (S.lit.get() | 1 << k, who.PlayerId());
        module().send(SUB_CANDLES, |w| { w.Write_Byte(mask); w.Write_Byte(pid); });
        apply_candles(mask, pid);
        info!("[ColdCase/Summon] {} lit candle {k} (step {}/5)", name(who), step + 1);
    } else {
        host_fail(who, 0);
    }
}
fn host_fail(who: PlayerControl, reason: u8) {
    let pid = who.PlayerId();
    module().send(SUB_FREEZE, |w| { w.Write_Byte(pid); w.Write_Byte(reason); });
    apply_freeze(pid, reason);
    info!("[ColdCase/Summon] {} {}: frozen", name(who), if reason == 0 { "lit the wrong candle" } else { "called without reading" });
}
fn host_read(who: PlayerControl) {
    if !round_open() || !alive(who) { return; }
    if (who.GetTruePosition() - BOOK_SPOT).magnitude() > BOOK_REACH + SLACK { return; }
    let (o, pid) = (ensure_order(), who.PlayerId());
    module().send(SUB_READ_RESULT, |w| { w.Write_Byte(pid); for x in o { w.Write_Byte(x); } });
    apply_read(pid, o);
}
fn host_call(who: PlayerControl, b: u8) {
    let now = engine::time();
    if !round_open() || S.cold.get() || now < S.locked_until.get() || S.lit.get() != 31 || b > 3 { return; }
    let pid = who.PlayerId();
    if !alive(who) || who.inVent() || frozen(pid) { return; }
    if (who.GetTruePosition() - CENTER).magnitude() > CALL_REACH + SLACK { return; }
    if !S.readers.borrow().contains(&pid) { host_fail(who, 1); return; }
    let variant = u8::from(b == beings::PERCHTA && !perchta_fair(who));
    let at = CENTER + v2(0.0, -0.15);
    module().send(SUB_SUMMON, |w| { w.Write_Byte(b); w.Write_Byte(pid); w.Write_Byte(variant); w.Write_Single(at.x); w.Write_Single(at.y); });
    apply_summon(b, pid, variant, at);
    beings::host_start();
    info!("[ColdCase/Summon] {} called {}{}", name(who), beings::NAMES[b as usize], if b == beings::PERCHTA { if variant == 0 { " (fair face)" } else { " (ugly face)" } } else { "" });
}
/// Perchta shows her fair face when the caller has done half of the tasks (no impostor, no tasks counts as nothing done).
fn perchta_fair(who: PlayerControl) -> bool {
    if let Some(face) = setup::forced_face() { return face == 0; }
    let (done, total) = tasks(who);
    !impostor(who) && total > 0 && done * 2 >= total
}

// ---------------------------------------------------------------------------------------------- everybody shows it

fn apply_candles(mask: u8, lighter: u8) {
    let newly = mask & !S.lit.get();
    S.lit.set(mask & 31);
    for k in 0..5 { if newly & (1 << k) != 0 { view::candle_lit(k); } }
    if S.lit.get() == 31 {
        view::circle_awake();
        if now::me().is_some_and(|m| m.PlayerId() == lighter && alive(m)) { ui::open_chooser(); }
    }
}
fn apply_freeze(pid: u8, reason: u8) {
    let now = engine::time();
    let had_lit = S.lit.replace(0) != 0;
    S.locked_until.set(now + LOCK_SECS);
    let mut f = S.frozen.borrow_mut();
    f.retain(|x| x.0 != pid);
    f.push((pid, now + FREEZE_SECS, now));
    drop(f);
    view::freeze_fx(pid, had_lit);
    if now::me().is_some_and(|m| m.PlayerId() == pid) {
        ui::close();
        toast(if reason == 0 { "Wrong candle! The cold seizes you." } else { "You never read the Book of Long Nights. The cold seizes you." });
    }
}
fn apply_read(pid: u8, order: [u8; 5]) {
    S.order.set(Some(order));
    let mut r = S.readers.borrow_mut();
    if !r.contains(&pid) { r.push(pid); }
    drop(r);
    if now::me().is_some_and(|m| m.PlayerId() == pid) { ui::open_book(order); }
}
fn apply_summon(b: u8, summoner: u8, variant: u8, at: Vector2) {
    S.cold.set(true);
    S.lit.set(0);
    view::circle_spent();
    beings::begin(b, summoner, variant, at);
    if b == beings::PERCHTA && variant == 0 {
        setup::set_shield(true);
        kill_check::ensure("Perchta's shield", false);
    }
    toast(match b {
        beings::PERCHTA if variant == 0 => "Frau Perchta shows her fair face: the next attack on the crew will fail.",
        beings::PERCHTA => "Frau Perchta shows her ugly face. Who has been lazy?",
        beings::KRAMPUS => "The Krampus is loose. Listen for his bells!",
        beings::WENDIGO => "A blizzard rises. The Wendigo hunts whoever stands alone.",
        _ => "The Yule Cat prowls the house. Woe to anyone without a hat!",
    });
}
/// The blessing is for the crew: not for impostors, and not for neutral roles of The Other Roles and the add-ons (D06, 26.12.).
fn shielded_target(p: PlayerControl) -> bool {
    setup::shield() && alive(p) && !impostor(p) && !guard(|| tor::RoleInfo::getRoleInfoForPlayer(p, false).to_vec().iter().any(|r| !r.is_null() && r.isNeutral())).unwrap_or(false)
}
/// For the self test.
fn report() -> String {
    format!("built {} lit {:05b} cold {} locked {:.1} shield {} frozen {} readers {:?} order {:?} being: {}", S.built.get(), S.lit.get(), S.cold.get(), (S.locked_until.get() - engine::time()).max(0.0),
        setup::shield(), S.local_frozen.get(), S.readers.borrow(), S.order.get(), beings::state())
}
/// The blessing of Perchta stops an attack on this player (the killer's own computer asks).
fn use_shield(target: PlayerControl) {
    setup::set_shield(false);
    let pid = target.PlayerId();
    module().send(SUB_EVENT, |w| { w.Write_Byte(EV_SHIELD); w.Write_Byte(pid); w.Write_Single(0.0); w.Write_Single(0.0); });
    shield_used(pid);
}
fn shield_used(pid: u8) {
    setup::set_shield(false);
    let p = player(pid);
    if let Some(p) = p { p.ShowFailedMurder(); view::shield_fx(p.GetTruePosition()); }
    toast("Frau Perchta's blessing broke an attack!");
    info!("[ColdCase/Summon] shield broke an attack on {}", p.map_or_else(|| format!("#{pid}"), name));
}
fn toast(text: &str) {
    season::toast::show(text);
    info!("[ColdCase/Summon] toast: {text}");
}

// ---------------------------------------------------------------------------------------------- frozen

fn frozen(pid: u8) -> bool { let now = engine::time(); S.frozen.borrow().iter().any(|f| f.0 == pid && now < f.1) }
fn freeze_tick(now: f32) {
    let done: Vec<u8> = S.frozen.borrow().iter().filter(|f| now >= f.1).map(|f| f.0).collect();
    if !done.is_empty() {
        S.frozen.borrow_mut().retain(|f| now < f.1);
        done.into_iter().for_each(view::thaw_fx);
    }
    let me = now::me().filter(|&m| frozen(m.PlayerId()) && alive(m) && !S.meeting.get());
    if let Some(m) = me {
        if let Some(game) = Minigame::Instance().live() { game.ForceClose(); }
        m.set_moveable(false);
        if let Some(p) = m.MyPhysics().live() { p.body().set_velocity(Vector2::ZERO); }
        S.local_frozen.set(true);
    } else {
        unfreeze();
    }
    let list = S.frozen.borrow().clone();
    view::ice(now, &list, S.meeting.get());
}
fn unfreeze() {
    if !S.local_frozen.replace(false) { return; }
    if !ui::open() && !MeetingHud::Instance().alive() && !ExileController::Instance().alive() {
        if let Some(m) = now::me() { m.set_moveable(true); }
    }
}

// ---------------------------------------------------------------------------------------------- messages

fn finite(at: Vector2) -> bool { at.x.is_finite() && at.y.is_finite() }
fn rpc(sub: u8, r: MessageReader, from: PlayerControl) {
    if !S.built.get() { return; }
    let meeting = S.meeting.get();
    match sub {
        SUB_LIGHT => { let k = r.ReadByte(); if host() && from.alive() { host_light(from, k); } }
        SUB_CANDLES => {
            let (mask, lighter) = (r.ReadByte(), r.ReadByte());
            if common::net::require_host(from, "Summon.Candles") && !meeting { apply_candles(mask, lighter); }
        }
        SUB_FREEZE => {
            let (pid, reason) = (r.ReadByte(), r.ReadByte());
            if common::net::require_host(from, "Summon.Freeze") && !meeting { apply_freeze(pid, reason); }
        }
        SUB_READ => if host() && from.alive() { host_read(from); }
        SUB_READ_RESULT => {
            let pid = r.ReadByte();
            let o: [u8; 5] = std::array::from_fn(|_| r.ReadByte());
            if common::net::require_host(from, "Summon.Read") && !meeting && o.iter().all(|x| *x <= 4) { apply_read(pid, o); }
        }
        SUB_CALL => { let b = r.ReadByte(); if host() && from.alive() && b <= 3 { host_call(from, b); } }
        SUB_SUMMON => {
            let (b, pid, variant) = (r.ReadByte(), r.ReadByte(), r.ReadByte());
            let at = v2(r.ReadSingle(), r.ReadSingle());
            if common::net::require_host(from, "Summon.Being") && !meeting && b <= 3 && finite(at) { apply_summon(b, pid, variant, at); }
        }
        SUB_MOVE => {
            let at = v2(r.ReadSingle(), r.ReadSingle());
            if common::net::require_host(from, "Summon.Move") && finite(at) { beings::on_move(at); }
        }
        SUB_EVENT => {
            let (kind, pid) = (r.ReadByte(), r.ReadByte());
            let at = v2(r.ReadSingle(), r.ReadSingle());
            if !finite(at) { return; }
            if kind == EV_SHIELD {
                // comes from the killer's computer (D11: only somebody who can kill), from the victim's with a bomb; the host may always
                if !from.alive() || !setup::shield() { return; }
                if from.PlayerId() != pid && !common::net::is_host(from) && !(alive(from) && season::kill_gate::may_kill(from)) {
                    warning!("[ColdCase/Summon] blessing reported as spent by {}, ignored", name(from));
                    return;
                }
                shield_used(pid);
                return;
            }
            if common::net::require_host(from, "Summon.Event") { beings::on_event(kind, pid, at); }
        }
        _ => (),
    }
}
