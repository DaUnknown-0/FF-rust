//! A crisis runs: the host decides who may start which one, counts, and says when it is over. Everybody shows it.
//!
//! Operation 20, second byte: 0 the ones allowed in this round (u16, host), 1 begins (id, tenths of a second, host), 2 level, tenths, who works
//! (host, four times a second at most), 3 over (0 repaired, 1 meeting, 2 lost, host), 4 I work at a station (u8, bool), 5 I want this one (id).
use crate::kinds::{self, Kind, Place, KINDS};
use crate::{overview, screen, tools::*, world};
use alarm::{Hint, Station};
use atlas_base::{peers, prelude::*};
use common::net;

const OP: u8 = 20;
const ALLOW: u8 = 0;
const START: u8 = 1;
const STATE: u8 = 2;
const END: u8 = 3;
const INPUT: u8 = 4;
const REQUEST: u8 = 5;
const FIXED: u8 = 0;
const MEETING: u8 = 1;
const LOST: u8 = 2;

/// Percent in the beginning.
const FIRST: f32 = 30.0;
/// Percent a second: nobody works, both work, somebody repairs one that kills nobody.
const RISE: f32 = 1.5;
const FALL: f32 = 6.0;
const FALL_ALONE: f32 = 25.0;
const REACH: f32 = 1.4;
/// Seconds in which the sabotages of the game rest afterwards.
const REST: f32 = 30.0;

struct State {
    /// The ship this belongs to, and since which frame it is there.
    ship: Cell<usize>, seen: Cell<i32>, ready: Cell<bool>, map: Cell<u8>,
    /// Bits of the ids. None: the host has not said it yet.
    allowed: Cell<Option<u16>>, told: Cell<u8>, tell_at: Cell<f32>,
    now: Cell<Option<&'static Kind>>, level: Cell<f32>, left: Cell<f32>, works: Cell<[bool; 2]>,
    /// The local player: at which station his window is, what he does there.
    window: Cell<u8>, mine: Cell<[bool; 2]>, again: Cell<f32>,
    /// Host: who works at which station.
    there: RefCell<[Vec<u8>; 2]>, /** when it was told last, and what: level, who works */ state_at: Cell<f32>, told_state: Cell<(u8, u8)>, stations: RefCell<Vec<Station>>,
    /// Tests: every crisis, whatever the options say.
    all: Cell<bool>,
    /// Seconds since the crisis was counted last.
    due: Cell<f32>,
}
static S: MainCell<State> = MainCell::new(State {
    ship: Cell::new(0), seen: Cell::new(0), ready: Cell::new(false), map: Cell::new(255), allowed: Cell::new(None), told: Cell::new(0), tell_at: Cell::new(0.0), now: Cell::new(None), level: Cell::new(0.0), left: Cell::new(0.0),
    works: Cell::new([false; 2]), window: Cell::new(0), mine: Cell::new([false; 2]), again: Cell::new(0.0), there: RefCell::new([Vec::new(), Vec::new()]), state_at: Cell::new(0.0), told_state: Cell::new((255, 0)), stations: RefCell::new(Vec::new()), all: Cell::new(false), due: Cell::new(0.0),
});

pub fn running() -> Option<&'static Kind> { S.now.get() }
/// 0 to 1
pub fn level() -> f32 { (S.level.get() / 100.0).clamp(0.0, 1.0) }
pub fn works(station: usize) -> bool { S.works.get()[station] }
/// Where the running one is.
pub fn place() -> Option<&'static Place> { running()?.on(S.map.get()) }
pub fn map() -> u8 { S.map.get() }
/// This is a map of the game, and it is known which crises there are.
pub fn ready() -> bool { S.ready.get() && S.allowed.get().is_some() }

pub fn start() {
    rpc::register(OP, |r, from| {
        let host = net::is_host(from);
        match r.ReadByte() {
            ALLOW if host => S.allowed.set(Some(r.ReadUInt16())),
            START if host => { let (id, sec) = (r.ReadByte(), r.ReadUInt16() as f32 / 10.0); if let Some(k) = kinds::find(id) { begin(k, sec); } }
            STATE if host => { S.level.set(r.ReadByte() as f32); S.left.set(r.ReadUInt16() as f32 / 10.0); let f = r.ReadByte(); S.works.set([f & 1 != 0, f & 2 != 0]); }
            END if host => end(r.ReadByte()),
            INPUT if now::am_host() => { let (station, on) = (r.ReadByte(), r.ReadBoolean()); host_input(from, station, on); }
            REQUEST if now::am_host() => host_request(from, r.ReadByte()),
            _ => (),
        }
    });
    peers::extra(|| wanted(map_id(ShipStatus::NULL)).next().is_some());
    il2::ask::answer("UnknownsAtlas.Crisis", outside);
}
/// For a mod that is a DLL of its own and lets the host start or end them.
/// "list": a line per crisis: number, title, 1 when this map has it. "now": the number of the one that runs. "others": who has another Atlas.
/// "start <number>", "repair": "1" when it is done.
fn outside(question: &str) -> String {
    let (what, id) = question.split_once(' ').unwrap_or((question, ""));
    let done = |b: bool| if b { "1".into() } else { String::new() };
    match what {
        "list" => { let map = round().map(map_id); KINDS.iter().map(|k| format!("{}\t{}\t{}", k.id, k.title, map.is_some_and(|m| k.on(m).is_some()) as u8)).collect::<Vec<_>>().join("\n") }
        "now" => running().map_or(String::new(), |k| k.id.to_string()),
        "others" => peers::version_mismatches().join("\n"),
        "start" => {
            let Some(k) = id.parse().ok().and_then(kinds::find).filter(|k| now::am_host() && round().is_some_and(|s| k.on(map_id(s)).is_some())) else { return String::new() };
            if busy() { info!("[Atlas/VanillaCrisis] {} refused: a sabotage is running or resting", k.key); return String::new(); }
            host_begin(k);
            done(true)
        }
        "repair" => { let on = now::am_host() && running().is_some(); if on { host_end(FIXED); } done(on) }
        _ => String::new(),
    }
}

// ---------------------------------------------------------------------------------------------- what there is in this round

fn map_id(ship: ShipStatus) -> u8 {
    if ship.alive() {
        if ship.is::<AirshipStatus>() { return kinds::AIRSHIP; }
        if ship.is::<FungleShipStatus>() { return kinds::FUNGLE; }
        match ship.Type() {
            ShipStatus_MapType::Hq => return kinds::MIRA,
            ShipStatus_MapType::Pb => return kinds::POLUS,
            ShipStatus_MapType::Ship => return if ship.transform().localScale().x < 0.0 { 3 } else { kinds::SKELD },
            _ => (),
        }
    }
    guard(|| GameOptionsManager::Instance().CurrentGameOptions().MapId()).unwrap_or(255)
}
/// Switched on by this player, on this map.
fn wanted(map: u8) -> impl Iterator<Item = &'static Kind> {
    let (test, on) = (S.all.get(), options::crises_on());
    KINDS.iter().filter(move |k| (test || on) && k.on(map).is_some() && (test || options::crisis(k.id) != options::Mode::Off))
}
pub fn allowed(k: &Kind) -> bool { S.allowed.get().is_some_and(|m| m >> k.id & 1 != 0) }
/// A sabotage of the game that one of ours stands for.
pub fn replaced(system: SystemTypes) -> bool { !S.all.get() && KINDS.iter().any(|k| k.replaces == system && k.on(S.map.get()).is_some() && allowed(k) && options::crisis(k.id) == options::Mode::Replace) }
fn prepare() {
    let who = if now::free_play() { Vec::new() } else { peers::version_mismatches() };
    let mask = if who.is_empty() { wanted(S.map.get()).fold(0, |m, k| m | 1 << k.id) } else { 0 };
    if !who.is_empty() && wanted(S.map.get()).next().is_some() {
        warning!("[Atlas/VanillaCrisis] extra sabotages disabled this round, not everyone has this Atlas: {} player(s)", who.len());
        peers::notify(&format!("Extra sabotages are off this round: {}", peers::shortened(&who, ", ")));
    }
    S.allowed.set(Some(mask));
    info!("[Atlas/VanillaCrisis] round on map {}: allowed mask {mask}", S.map.get());
}

// ---------------------------------------------------------------------------------------------- the local player

/// He clicked the button on the overview.
pub fn request(id: u8) {
    info!("[Atlas/VanillaCrisis] map button {id} clicked");
    if now::am_host() { if let Some(me) = now::me() { host_request(me, id); } } else { rpc::send(OP, |w| { w.Write_Byte(REQUEST); w.Write_Byte(id); }); }
}
fn report(station: u8, on: bool) {
    S.again.set(engine::time() + 1.5);
    if now::am_host() { if let Some(me) = now::me() { host_input(me, station, on); } } else { rpc::send(OP, |w| { w.Write_Byte(INPUT); w.Write_Byte(station); w.Write(on); }); }
}
/// The repair game says it at its own place; which station that is belongs to us. Said again and again: a new host has to hear it, too.
fn my_work() {
    let (at, on, mut mine) = (S.window.get() as usize, link::mine(link::LEVER), S.mine.get());
    let before = mine;
    mine[at] = on;
    mine[1 - at] = false;
    S.mine.set(mine);
    for i in [1 - at, at] { if mine[i] != before[i] || (mine[i] && engine::time() >= S.again.get()) { report(i as u8, mine[i]); } }
}
pub fn open(k: &'static Kind, station: usize) -> bool {
    S.window.set(station as u8);
    link::input(link::LEVER, false);
    link::strain(&k.strain);
    tell_game();
    games::open(k.works[station].game, || ())
}
fn tell_game() { link::set(link::State { active: S.now.get().is_some(), level: S.level.get(), left: S.left.get() }); }

// ---------------------------------------------------------------------------------------------- the host

fn sabotages() -> Option<SabotageSystemType> { sabotage::system::<SabotageSystemType>(SystemTypes::Sabotage) }
fn game_critical() -> bool {
    [SystemTypes::Reactor, SystemTypes::Laboratory].into_iter().any(|s| sabotage::system::<ReactorSystemType>(s).is_some_and(|s| s.IsActive()))
        || sabotage::system::<LifeSuppSystemType>(SystemTypes::LifeSupp).is_some_and(|s| s.IsActive()) || sabotage::system::<HeliSabotageSystem>(SystemTypes::HeliSabotage).is_some_and(|s| s.IsActive())
}
/// Nothing can be started at the moment.
pub fn busy() -> bool { S.now.get().is_some() || game_critical() || sabotages().is_some_and(|s| s.AnyActive() || s.Timer() > 0.0) }
fn host_request(from: PlayerControl, id: u8) {
    let Some(k) = kinds::find(id) else { return };
    if !now::data(from).and_then(|d| d.Role().live()).is_some_and(|r| r.IsImpostor()) { return; }
    if !allowed(k) || k.on(S.map.get()).is_none() { info!("[Atlas/VanillaCrisis] {} refused: not allowed this round", k.key); return; }
    // the button was clicked before the meeting, the message came after it began
    if frame::meeting() || busy() { info!("[Atlas/VanillaCrisis] {} refused: a sabotage is running or resting", k.key); return; }
    host_begin(k);
}
fn host_begin(k: &'static Kind) {
    for l in S.there.borrow_mut().iter_mut() { l.clear(); }
    S.state_at.set(-9.0);
    sabotage::hold(REST);
    begin(k, k.seconds);
    rpc::send(OP, |w| { w.Write_Byte(START); w.Write_Byte(k.id); w.Write_UInt16((k.seconds * 10.0).round() as u16); });
}
fn host_input(from: PlayerControl, station: u8, on: bool) {
    let Some(p) = place() else { return };
    if !net::alive(from) || station > 1 { return; }
    let (id, mut there) = (from.PlayerId(), S.there.borrow_mut());
    let near = p.stations.get(station as usize).is_some_and(|at| uses::host_near(from, *at, REACH));
    there[station as usize].retain(|p| *p != id);
    if !on || !near { return; }
    there[1 - station as usize].retain(|p| *p != id);
    there[station as usize].push(id);
}
fn state() {
    S.state_at.set(engine::time());
    S.told_state.set(told());
    // nobody listens there, and the message would be written all the same
    if now::free_play() { return; }
    let (level, tenths, w) = (S.level.get().round().clamp(0.0, 100.0) as u8, (S.left.get() * 10.0).round().clamp(0.0, 65535.0) as u16, S.works.get());
    rpc::send(OP, |m| { m.Write_Byte(STATE); m.Write_Byte(level); m.Write_UInt16(tenths); m.Write_Byte(w[0] as u8 | (w[1] as u8) << 1); });
}
fn told() -> (u8, u8) { let w = S.works.get(); (S.level.get().round().clamp(0.0, 100.0) as u8, w[0] as u8 | (w[1] as u8) << 1) }
/// What two of them do with the level in `dt` seconds.
fn next_level(level: f32, critical: bool, [a, b]: [bool; 2], dt: f32) -> f32 {
    let rate = if critical { match (a, b) { (true, true) => -FALL, (false, false) => RISE, _ => 0.0 } } else if a || b { -FALL_ALONE } else { 0.0 };
    (level + rate * dt).clamp(0.0, 100.0)
}
fn host_tick(k: &'static Kind, dt: f32) {
    let meeting = frame::meeting();
    if k.critical() && meeting { return host_end(MEETING); }
    let works = {
        let mut there = S.there.borrow_mut();
        for l in there.iter_mut() { l.retain(|id| now::player(*id).is_some_and(net::alive)); }
        [!there[0].is_empty(), !there[1].is_empty()]
    };
    S.works.set(works);
    if k.critical() { S.left.set((S.left.get() - dt).max(0.0)); }
    if !meeting { S.level.set(next_level(S.level.get(), k.critical(), works, dt)); }
    sabotage::hold(REST);
    // what has changed, four times a second at most; the seconds count on everybody's computer
    let ago = engine::time() - S.state_at.get();
    if ago >= 1.0 || (ago >= 0.25 && told() != S.told_state.get()) { state(); }
    if S.level.get() <= 0.0 { host_end(FIXED); } else if k.critical() && (S.level.get() >= 100.0 || S.left.get() <= 0.0) { host_end(LOST); }
}
fn host_end(result: u8) {
    let Some(k) = S.now.get() else { return };
    state();
    end(result);
    rpc::send(OP, |w| { w.Write_Byte(END); w.Write_Byte(result); });
    sabotage::game_pause(REST);
    if result != LOST { return; }
    if now::free_play() { info!("[Atlas/VanillaCrisis] {} lost, freeplay: the game would end now", k.key); } else if let Some(m) = GameManager::Instance().live() { m.RpcEndGame(GameOverReason::ImpostorBySabotage, false); }
}

// ---------------------------------------------------------------------------------------------- everybody

fn begin(k: &'static Kind, seconds: f32) {
    if S.now.get().is_some() { stop(); }
    let Some(p) = k.on(S.map.get()) else { return };
    S.now.set(Some(k));
    S.due.set(0.0);
    S.level.set(if k.critical() { FIRST } else { 100.0 });
    S.left.set(seconds);
    S.works.set([false; 2]);
    S.mine.set([false; 2]);
    tell_game();
    link::input(link::LEVER, false);
    sabotage::elsewhere(true);
    if let Some(c) = k.start { c.play(0.8); }
    k.alarm.begin(p.stations);
    k.alarm.quiet(!k.critical());
    let hint = |text| Hint { text, up: 1.1, color: Color::rgb(1.0, 0.55, 0.45) };
    *S.stations.borrow_mut() = p.stations.iter().zip(k.works).enumerate().map(|(i, (at, w))| alarm::station(*at, REACH, w.verb, "task_button.png", hint(w.hint), (v2(0.0, 0.4), 1.2), move || { open(k, i); })).collect();
    world::begin(k);
    screen::begin(k);
    overview::begin();
    info!("[Atlas/VanillaCrisis] {}: {seconds:.0} s", k.key);
}
fn stop() -> Option<&'static Kind> {
    let k = S.now.take()?;
    S.level.set(0.0);
    S.works.set([false; 2]);
    S.mine.set([false; 2]);
    tell_game();
    sabotage::elsewhere(false);
    k.alarm.end();
    for s in S.stations.take() { s.remove(); }
    shake(0.0);
    world::end();
    screen::end();
    overview::end();
    Some(k)
}
fn end(result: u8) {
    let Some(k) = stop() else { return };
    if result == LOST { BOOM.play(1.0); }
    info!("[Atlas/VanillaCrisis] {} ended: {}", k.key, ["fixed", "meeting", "lost"].get(result as usize).unwrap_or(&"?"));
}
/// The camera of the game shakes by itself, it only wants to know how much.
pub fn shake(amount: f32) {
    static CAMERA: MainCell<Held<FollowerCamera>> = MainCell::new(Held::new(FollowerCamera::NULL));
    if !CAMERA.get().alive() { let Some(c) = Camera::main().live().and_then(|c| c.get::<FollowerCamera>().live()) else { return }; CAMERA.set(c); }
    let c = CAMERA.get();
    c.set_shakeAmount(if calm::on() { 0.0 } else { amount });
    c.set_shakePeriod(30.0);
}
const URGENT: [Color; 2] = [Color::rgb(1.0, 0.29, 0.25), Color::rgb(1.0, 0.45, 0.4)];
fn show(k: &'static Kind) {
    let (level, left, w) = (S.level.get().round() as i32, S.left.get().ceil() as i32, S.works.get());
    let key = [level, if k.critical() { left } else { 0 }, w[0] as i32 | (w[1] as i32) << 1, k.id as i32];
    let bar = || k.strain.bar.to_lowercase();
    if k.critical() {
        k.alarm.say(key, URGENT[alarm::blink() as usize], || {
            let say = |i: usize| format!("{} {}", k.works[i].verb.to_lowercase(), if w[i] { "ON" } else { "off" });
            (format!("{}  {left}s   ({} {level}%   {}   {})", k.title.to_uppercase(), bar(), say(0), say(1)), format!("{left}s</color> <color=#FFD27A>({} {level}%)</color>", bar()))
        });
    } else {
        // without a signal the crew does not know what it has to do
        if k.fx == kinds::Fx::Comms { k.alarm.alone(now::me().and_then(now::data).and_then(|d| d.Role().live()).is_some_and(|r| !r.IsImpostor())); }
        k.alarm.tell(key, Color::rgb(1.0, 0.75, 0.35), || (format!("{}   ({} {level}%)", k.title.to_uppercase(), bar()), format!("{}</color> <color=#FFD27A>({})</color>", k.title, k.works[0].hint.to_lowercase())));
    }
}
/// On a map of the game, in a round.
fn round() -> Option<ShipStatus> { let s = ShipStatus::Instance().live()?; (!place::active() && !place::building() && (now::started() || now::free_play())).then_some(s) }
every_frame! { TICK; while { now::ship() && !place::active() } {
    let Some(ship) = round() else { return };
    let n = engine::frame_count();
    if S.ship.replace(ship.0 as usize) != ship.0 as usize { S.seen.set(n); S.ready.set(false); }
    if !S.ready.get() {
        // a map of ours is built in the same frame the ship comes
        if n - S.seen.get() < 2 { return; }
        S.ready.set(true);
        S.map.set(map_id(ship));
        if now::am_host() { prepare(); }
        S.told.set(0);
        S.tell_at.set(0.0);
    }
    let Some(mask) = S.allowed.get() else { return };
    let (host, t) = (now::am_host(), engine::time());
    if host && S.told.get() < 3 && t >= S.tell_at.get() {
        S.told.set(S.told.get() + 1);
        S.tell_at.set(t + 3.0);
        rpc::send(OP, |w| { w.Write_Byte(ALLOW); w.Write_UInt16(mask); });
    }
    if mask != 0 { world::prepare(mask, t); }
    let Some(k) = S.now.get() else { return };
    let dt = engine::delta_time();
    // twenty times a second is enough to count and to write
    let due = S.due.get() + dt;
    S.due.set(due);
    if n % 3 == 0 {
        S.due.set(0.0);
        my_work();
        if host { host_tick(k, due); } else if k.critical() { S.left.set((S.left.get() - due).max(0.0)); }
        if S.now.get().is_none() { return; }
        tell_game();
        show(k);
    }
    let meeting = frame::meeting();
    let rough = if k.fx == kinds::Fx::Turbulence { 0.6 + 0.6 * noise(t * 0.7, 3.1) } else { 1.0 };
    shake(if meeting { 0.0 } else { (k.shake * (0.5 + level()) * rough).max(world::kick(t)) });
    world::tick(k, dt, t, meeting);
    screen::tick(k, t, meeting);
} }
patch! { GONE = ShipStatus::M_OnDestroy, (this: ShipStatus); postfix {
    let _ = guard(stop);
    S.ship.set(0);
    S.ready.set(false);
    S.allowed.set(None);
    S.map.set(255);
    overview::gone();
    world::gone();
} }
// "Replace": the sabotage of the game cannot be started any more, also not by somebody whose map still has its button
patch! { REPLACED = SabotageSystemType::M_UpdateSystem, (this: SabotageSystemType, player: PlayerControl, reader: MessageReader); while { ready() && S.allowed.get() != Some(0) } prefix {
    let at = reader.Position();
    let system = SystemTypes(reader.ReadByte());
    reader.set_Position(at);
    if !replaced(system) { return Run; }
    info!("[Atlas/VanillaCrisis] vanilla sabotage {} refused: replaced by an extra sabotage", system.0);
    Skip
} }

il2::on_test! {
    // `do tormods crisis all | start <id> | stand <station> | open <station> | work <station> <0|1> | level <n> | left <s> | end <0|1|2> | map <0|1> | button <id> | vanilla <system> | state`
    "crisis" => |a| {
        let n = |i: usize| a.get(i).and_then(|v| v.parse::<f32>().ok());
        let k = n(1).and_then(|n| kinds::find(n as u8));
        match (a.first().copied().unwrap_or("state"), n(1)) {
            ("all", _) => { S.all.set(true); prepare(); }
            ("start", _) => { let Some(k) = k else { return "which one?".into() }; if let Some(s) = sabotages() { s.set_Timer(0.0); } if busy() || !allowed(k) || k.on(S.map.get()).is_none() { return format!("{} refused", k.key); } host_begin(k); }
            ("ask", _) => { if let Some(s) = sabotages() { s.set_Timer(0.0); } if let (Some(me), Some(k)) = (now::me(), k) { host_request(me, k.id); } }
            ("stand", Some(i)) => { let (Some(p), Some(me)) = (place(), now::me()) else { return "none runs".into() }; let Some(at) = p.stations.get(i as usize) else { return "no such station".into() }; me.NetTransform().RpcSnapTo(*at + v2(0.0, -0.7)); }
            ("open", Some(i)) => { let Some(k) = running() else { return "none runs".into() }; if i as usize >= k.works.len() { return "no such station".into(); } return format!("{} {}", k.works[i as usize].game, open(k, i as usize)); }
            ("work", Some(i)) => if let Some(me) = now::me() { host_input(me, i as u8, n(2) == Some(1.0)); }
            // somebody else holds this station
            ("ghost", Some(i)) => { let id = now::players().iter().find(|p| !now::mine(**p)).map(|p| p.PlayerId()); if let Some(id) = id { let mut l = S.there.borrow_mut(); l[i as usize & 1].retain(|p| *p != id); if n(2) == Some(1.0) { l[i as usize & 1].push(id); } } }
            ("level", Some(v)) => S.level.set(v),
            ("left", Some(v)) => S.left.set(v),
            ("end", Some(v)) => host_end(v as u8),
            ("map", Some(v)) => { if let Some(h) = now::hud() { let o = MapOptions::new(); o.set_Mode(if v == 1.0 { MapOptions_Modes::Sabotage } else { MapOptions_Modes::Normal }); h.ToggleMapVisible(o); } }
            ("button", Some(v)) => return overview::press(v as u8),
            ("role", Some(v)) => if let (Some(r), Some(me)) = (RoleManager::InstanceRaw().live(), now::me()) { r.SetRole(me, if v == 1.0 { RoleTypes::Impostor } else { RoleTypes::Crewmate }); }
            ("rest", _) => { if let Some(s) = sabotages() { s.set_Timer(0.0); } }
            _ => (),
        }
        let w = S.works.get();
        format!("{} map {} level {:.0} left {:.1} works {}/{} allowed {:?} rest {:.0} window {:?} light {:.2} specks {} {}", running().map_or("idle", |k| k.key), S.map.get(), S.level.get(), S.left.get(), w[0], w[1], S.allowed.get(), sabotages().map_or(-1.0, |s| s.Timer()), { #[cfg(feature = "play")] { games::state() } #[cfg(not(feature = "play"))] { () } }, now::me().and_then(|m| Some(ShipStatus::Instance().live()?.CalculateLightRadius(m.Data()))).unwrap_or(-1.0), world::count(), overview::state())
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_holds_it_two_repair_it() {
        assert_eq!(next_level(30.0, true, [false; 2], 1.0), 31.5);
        assert_eq!(next_level(30.0, true, [true, false], 1.0), 30.0);
        assert_eq!(next_level(30.0, true, [true; 2], 1.0), 24.0);
        assert_eq!(next_level(30.0, false, [false; 2], 1.0), 30.0);
        assert_eq!(next_level(30.0, false, [true, false], 1.0), 5.0);
        assert_eq!((next_level(1.0, true, [true; 2], 1.0), next_level(99.9, true, [false; 2], 1.0)), (0.0, 100.0));
    }
}
