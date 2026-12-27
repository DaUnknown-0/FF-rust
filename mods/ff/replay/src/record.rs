//! What is written down while a round runs, on every client: positions, deaths, meetings. Nothing of it is shown before the end.
use crate::host::{self, Look};
use crate::pack::{Frame, Pack, MAX, STEP};
use crate::{map_image, markers, reports, view, world};
use ff_base::prelude::*;
use tor::DeadPlayer_CustomDeathReason as Reason;

pub static ON: Opt = Opt::new();
pub const NOWHERE: Vector2 = Frame::AWAY.p;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum What { #[default] Death, Meeting, Exile, Ability, Vent, Sabotage, Door, Look, Task, Device }

#[derive(Clone, Debug)]
pub struct Ev {
    pub t: f32,
    pub kind: What,
    /// A body stayed behind (not after an exile or a guess).
    pub body: bool,
    pub pos: Vector2,
    pub text: String,
    pub actor: u8,
    /// The victim of a death, the body of a cleaning
    pub target: u8,
    /// Host only: the tracks that could see the spot, as bits. None: not known.
    pub seen: Option<u64>,
    /// An ability of Unknown's Collection known only by its module; the report of the player replaces it.
    pub generic: bool,
    /// Meetings: the vote, as the card shows it
    pub result: String,
}
impl Default for Ev { fn default() -> Self { Ev { t: 0.0, kind: What::Death, body: false, pos: NOWHERE, text: String::new(), actor: 255, target: 255, seen: None, generic: false, result: String::new() } } }

/// His own costume, for the figures of the map view (also after he left).
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Worn { pub color: i32, pub hat: String, pub skin: String, pub visor: String, pub pet: String }

pub struct Track {
    pub id: u8,
    pub name: String,
    pub color: Color,
    pub pack: Pack,
    /// Host only: what others see of him, from a sample on
    pub looks: Vec<(usize, Look)>,
    pub print: host::Print,
    pub worn: Worn,
    /// Height of his name over his position (tall hats lift it), NaN unknown
    pub name_dy: f32,
}

pub struct Rec {
    pub tracks: RefCell<Vec<Track>>,
    pub events: RefCell<Vec<Ev>>,
    dead: RefCell<Vec<u8>>,
    ship: Held<ShipStatus>,
    /// A round is being recorded; its meeting is on; the last one can be watched
    pub on: Cell<bool>, pub meeting: Cell<bool>, pub ready: Cell<bool>,
    pub clock: Cell<f32>, due: Cell<f32>, next: Cell<f32>, /** Game time of the last look: there are frames between two looks. */ last: Cell<f32>,
    pub samples: Cell<usize>,
    game: Cell<Option<i32>>,
    pub map: RefCell<String>,
}
pub static REC: MainCell<Rec> = MainCell::new(Rec {
    tracks: RefCell::new(Vec::new()), events: RefCell::new(Vec::new()), dead: RefCell::new(Vec::new()), ship: Held::new(ShipStatus::NULL),
    on: Cell::new(false), meeting: Cell::new(false), ready: Cell::new(false), clock: Cell::new(0.0), due: Cell::new(0.0), next: Cell::new(0.0), last: Cell::new(0.0),
    samples: Cell::new(0), game: Cell::new(None), map: RefCell::new(String::new()),
});

pub fn duration() -> f32 { REC.tracks.borrow().iter().map(|t| t.pack.len()).max().unwrap_or(0).saturating_sub(1) as f32 * STEP }
pub fn index(id: u8) -> Option<usize> { REC.tracks.borrow().iter().position(|t| t.id == id) }

/// Every second frame.
pub fn tick() {
    if !now::started() { return; }
    let ship = ShipStatus::Instance();
    if !ship.alive() { return; }
    let new = !REC.ship.get().same(ship);
    // The ship can stand before the intro begins, and the clock waits for its end.
    if (new || REC.samples.get() < 240) && now::intro() { return; }
    if new {
        // The option is asked once per round.
        REC.ship.set(ship);
        REC.on.set(ON.bool());
        REC.ready.set(false);
        if REC.on.get() { begin(); }
    }
    if !REC.on.get() { return; }

    let meeting = now::meeting_or_exile();
    if meeting && !REC.meeting.get() {
        deaths(); // whoever died before it comes before it
        let e = host::meeting_event();
        REC.events.borrow_mut().push(e);
    }
    REC.meeting.set(meeting);
    // At the limit the clock stops with the samples: later events stay where playback can reach them.
    let time = engine::time();
    let passed = time - REC.last.replace(time);
    if !meeting && REC.samples.get() < MAX { REC.clock.set(REC.clock.get() + passed); }
    let t = engine::real_time();
    let quarter = t >= REC.next.get();
    if quarter { REC.next.set(t + 0.25); reports::device_tick(); }
    while REC.due.get() <= REC.clock.get() && REC.samples.get() < MAX { REC.due.set(REC.due.get() + STEP); sample(); }
    if quarter { deaths(); }
}

fn begin() {
    REC.meeting.set(false);
    REC.clock.set(0.0);
    REC.last.set(engine::time() - engine::delta_time());
    REC.due.set(0.0);
    REC.samples.set(0);
    REC.tracks.borrow_mut().clear();
    REC.events.borrow_mut().clear();
    REC.dead.borrow_mut().clear();
    view::forget_perspective();
    world::release_live();
    host::begin();
    for p in now::players() { add(p); }
    markers::begin();
    *REC.map.borrow_mut() = map_name();
    view::close();
    info!("[RoundReplay] recording started: {} player(s), map {}.", REC.tracks.borrow().len(), REC.map.borrow());
}
fn name_of(d: NetworkedPlayerInfo) -> Option<String> { let n = d.PlayerName(); if n.is_null() { None } else { Some(n.to_string()) } }
/// Whoever shows up late has an empty past.
fn add(p: PlayerControl) {
    let id = p.PlayerId();
    if index(id).is_some() { return; }
    let Some(d) = now::data(p).filter(|d| !d.Disconnected()) else { return };
    let t = Track { id, name: name_of(d).unwrap_or_else(|| "?".into()), color: now::color(p), pack: Pack::new(REC.samples.get()), looks: Vec::new(), print: host::Print::default(), worn: Worn { color: -1, ..Default::default() }, name_dy: f32::NAN };
    REC.tracks.borrow_mut().push(t);
}
/// Name and colour can still be missing right after the start.
fn refresh(i: usize, p: PlayerControl, d: NetworkedPlayerInfo) {
    let (name, color, o) = (name_of(d), now::color(p), d.DefaultOutfit());
    let worn = Worn { color: o.ColorId(), hat: o.HatId().to_string(), skin: o.SkinId().to_string(), visor: o.VisorId().to_string(), pet: o.PetId().to_string() };
    let tag = p.cosmetics().live().and_then(|c| c.nameText().live()).map(|t| t.transform().position().y - p.transform().position().y);
    let mut l = REC.tracks.borrow_mut();
    let t = &mut l[i];
    if let Some(n) = name { t.name = n; }
    if let Some(dy) = tag { t.name_dy = dy; }
    (t.color, t.worn) = (color, worn);
}

/// One player in the sample that is being taken.
pub struct Now { pub p: Gc<PlayerControl>, pub d: Gc<NetworkedPlayerInfo>, pub f: Frame }
fn sample() {
    for p in now::players() { if !now::dead(p) { add(p); } }
    REC.samples.set(REC.samples.get() + 1);
    let ids: Vec<u8> = REC.tracks.borrow().iter().map(|t| t.id).collect();
    let mut l: Vec<Now> = Vec::with_capacity(ids.len());
    for (i, id) in ids.into_iter().enumerate() {
        let p = now::player(id).unwrap_or(PlayerControl::NULL);
        let d = now::data(p).filter(|d| !d.IsDead() && !d.Disconnected()).unwrap_or(NetworkedPlayerInfo::NULL);
        let mut f = Frame::AWAY;
        if !d.is_null() {
            if REC.samples.get() <= 40 { let _ = guard(|| refresh(i, p, d)); }
            f = Frame { p: engine::position(p.transform().obj()).xy(), r: 0.0, vent: p.inVent(), sees: 0 };
        }
        l.push(Now { p: p.into(), d: d.into(), f });
    }
    // Light and sight belong to the sample; when they fail, the positions are still worth having.
    let failed = |e| warning!("[RoundReplay] host sample failed: {e}");
    let seen = if host::on_host() { guard(|| host::measure(&mut l)).map_err(failed).ok() } else { None };
    let before: Vec<Frame> = REC.tracks.borrow().iter().map(|t| t.pack.last).collect();
    for (t, n) in REC.tracks.borrow_mut().iter_mut().zip(&l) { t.pack.push(n.f); }
    markers::sample(&l);
    if let Some(s) = seen { let _ = guard(|| host::tell(&l, &before, s)).map_err(failed); }
}

/// New entries in The Other Roles' list of the dead.
fn deaths() {
    for d in tor::GameHistory::deadPlayers().to_vec() {
        let Some(p) = d.player().live() else { continue };
        let id = p.PlayerId();
        if REC.dead.borrow().contains(&id) { continue; }
        REC.dead.borrow_mut().push(id);
        let (reason, killer) = (d.deathReason(), d.killerIfExisting().live());
        let exile = reason == Reason::Exile;
        let body = !exile && reason != Reason::Guess && UObject::find_all::<DeadBody>(false).iter().any(|b| b.ParentId() == id);
        let alive = index(id).map(|i| REC.tracks.borrow()[i].pack.alive).filter(|p| !p.x.is_nan());
        let pos = alive.unwrap_or_else(|| p.transform().position().xy());
        let actor = killer.filter(|_| ports::cause_of(&d).is_empty()).map_or(255, |k| k.PlayerId());
        let me = index(id).map_or(0, bit);
        let seen = (host::on_host() && !exile).then(|| host::witnesses(pos, actor) & !me);
        let e = Ev { t: REC.clock.get(), kind: if exile { What::Exile } else { What::Death }, body, pos, text: ports::describe_death(&d, true), actor, target: id, seen, ..Default::default() };
        REC.events.borrow_mut().push(e);
    }
}
pub fn bit(track: usize) -> u64 { if track < 64 { 1 << track } else { 0 } }

patch! { ROUND_ENDS = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); prefix @FIRST {
    if REC.on.get() { if let Err(e) = guard(finish) { error!("[RoundReplay] round end failed: {e}"); } }
    Run
} }
fn finish() {
    REC.game.set(now::client().map(|c| c.GameId()));
    deaths();
    REC.on.set(false);
    if host::on_host() { world::keep_ship_state(); world::keep_live_ship(); }
    REC.ready.set(map_image::capture() && duration() > 1.0);
    info!("[RoundReplay] round finished: {:.0}s gameplay, {} event(s), {} KB, map image {}.", duration(), REC.events.borrow().len(), REC.tracks.borrow().iter().map(|t| t.pack.size()).sum::<usize>() / 1024, map_image::describe());
}

// The replay belongs to the lobby of its round: it does not follow the player into another one or into the main menu.
fn forget(why: &str) {
    if !REC.ready.get() && REC.game.get().is_none() { return; }
    let _ = guard(view::close);
    let _ = guard(world::release_live);
    REC.ready.set(false);
    REC.game.set(None);
    info!("[RoundReplay] last round's replay dropped ({why}).");
}
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { if now::client().map(|c| c.GameId()) != REC.game.get() { forget("another lobby"); } } }
patch! { LEFT = AmongUsClient::M_ExitGame, (this: AmongUsClient, reason: DisconnectReasons); postfix { forget("left the lobby"); } }

pub fn map_name() -> String {
    maps::atlas_name().or_else(|| guard(|| MapNames(GameOptionsManager::Instance().CurrentGameOptions().MapId() as i32).name()).ok().flatten().map(String::from)).unwrap_or_else(|| "?".into())
}

/// RoundReplay.ShouldShowButton
pub fn button() -> bool { REC.ready.get() && now::in_lobby_screen() && now::client().is_some() && ON.bool() }
