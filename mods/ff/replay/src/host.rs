//! What only the host writes down: who could see whom, what everybody looked like, vents, sabotages, doors and abilities.
//! He sees the whole round anyway (his client gets every message); all of it stays hidden until the round is over.
use crate::pack::Frame;
use crate::record::{bit, index, Ev, Now, What, NOWHERE, REC};
use crate::{hex, reports};
use ff_base::prelude::*;

/// Where the light of a player starts, from his position
pub const LIGHT: Vector2 = v2(0.0, -0.1);

#[derive(Clone, Debug, Default)]
pub struct Look { pub color: i32, pub hat: String, pub visor: String, pub skin: String, pub name: String, pub hidden: bool }
impl Look { fn same_as(&self, o: &Look) -> bool { (self.color, &self.hat, &self.visor, &self.skin, self.hidden) == (o.color, &o.hat, &o.visor, &o.skin, o.hidden) } }
/// The same as addresses: only when one of them changes, the texts are read. They are compared, never followed.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Print { color: i32, parts: [usize; 3], hidden: bool }

pub struct State {
    on: Cell<bool>,
    /// The index in ShipPrefabs, -1 for a map that is not one of the game. Decides what the view may load.
    pub map: Cell<i32>,
    pub ship_at: Cell<Vector2>,
    /// Sample, door, open
    pub doors: RefCell<Vec<(usize, usize, bool)>>,
    open: RefCell<Vec<bool>>,
    shut_rooms: RefCell<Vec<SystemTypes>>,
    invisible: RefCell<Vec<u8>>,
    /// One bit per entry of SABOTAGES
    sabotage: Cell<u8>,
    uses: RefCell<Vec<(u8, u8, f32)>>,
    meeting: RefCell<Option<Ev>>,
    /// Frame and player of the message that is being handled
    sender: Cell<(i32, u8)>,
    /// Bodies that were cleaned or eaten: when, whose
    pub gone: RefCell<Vec<(f32, u8)>>,
    light_failed: Cell<bool>,
    /// Height of a player's body in the round, for the figures
    pub body: Cell<f32>,
    taps: Cell<i32>,
}
pub static HOST: MainCell<State> = MainCell::new(State {
    on: Cell::new(false), map: Cell::new(-1), ship_at: Cell::new(Vector2::ZERO), doors: RefCell::new(Vec::new()), open: RefCell::new(Vec::new()), shut_rooms: RefCell::new(Vec::new()),
    invisible: RefCell::new(Vec::new()), sabotage: Cell::new(0), uses: RefCell::new(Vec::new()), meeting: RefCell::new(None), sender: Cell::new((-1, 0)),
    gone: RefCell::new(Vec::new()), light_failed: Cell::new(false), body: Cell::new(0.7), taps: Cell::new(0),
});
/// The round is or was recorded by the host.
pub fn on_host() -> bool { HOST.on.get() }
fn writing() -> bool { REC.on.get() && on_host() }

pub fn begin() {
    HOST.on.set(now::am_host());
    HOST.invisible.borrow_mut().clear();
    HOST.sabotage.set(0);
    HOST.shut_rooms.borrow_mut().clear();
    HOST.uses.borrow_mut().clear();
    HOST.meeting.replace(None);
    HOST.sender.set((-1, 0));
    HOST.doors.borrow_mut().clear();
    HOST.open.borrow_mut().clear();
    HOST.gone.borrow_mut().clear();
    reports::begin();
    let ship = ShipStatus::Instance();
    HOST.map.set(map_of(ship));
    HOST.ship_at.set(ship.transform().position().xy());
}
/// From the ship itself, the game options are wrong in freeplay. A map of Unknown's Atlas is built from the Skeld and answers 0.
fn map_of(ship: ShipStatus) -> i32 {
    match ship.obj().class_name().rsplit('.').next().unwrap_or("") {
        "SkeldShipStatus" => if ship.transform().localScale().x < 0.0 { 3 } else { 0 },
        "MiraShipStatus" => 1,
        "PolusShipStatus" => 2,
        "AirshipStatus" => 4,
        "FungleShipStatus" => 5,
        other => { info!("[RoundReplay] ship class '{other}' is no vanilla map: the perspective view uses the live copy."); -1 }
    }
}

// ---- per sample ----
/// What `measure` found out for `tell`.
#[derive(Default)]
pub struct Seen { looks: Vec<(usize, Look, Look)>, shut: Vec<SystemTypes> }

/// Fills in light and sight, before the sample is stored.
pub fn measure(l: &mut [Now]) -> Seen {
    let ship = ShipStatus::Instance();
    let n = REC.samples.get() - 1;
    let (walls_moved, shut) = doors(ship, n);
    let mut out = Seen { looks: Vec::new(), shut };
    let last: Vec<_> = REC.tracks.borrow().iter().map(|t| (t.pack.last, t.print.hidden)).collect();
    let mut hidden = vec![false; l.len()];
    for (i, now) in l.iter_mut().enumerate() {
        if !now.f.here() { continue; }
        now.f.r = guard(|| ship.CalculateLightRadius(*now.d)).unwrap_or_else(|e| { if !HOST.light_failed.replace(true) { warning!("[RoundReplay] light radius failed: {e}"); } 1.0 });
        let print = print(*now.p);
        hidden[i] = print.hidden;
        // In the first two seconds the costumes are still being put on.
        let first = n < 8 || REC.tracks.borrow()[i].looks.is_empty();
        if !first && REC.tracks.borrow()[i].print == print { continue; }
        let look = look(*now.p, print);
        let t = &mut REC.tracks.borrow_mut()[i];
        t.print = print;
        match t.looks.last().map(|x| x.1.clone()) {
            None => t.looks.push((n, look)),
            Some(_) if first => t.looks[0].1 = look,
            Some(old) if old.same_as(&look) => {}
            Some(old) => { t.looks.push((n, look.clone())); out.looks.push((i, old, look)); }
        }
    }
    // Between two players who both stand still nothing changes: they are asked again when a door moved, and every two seconds.
    let still: Vec<bool> = l.iter().zip(&last).zip(&hidden).map(|((n, o), h)| n.f == Frame { sees: 0, ..o.0 } && *h == o.1).collect();
    let far = l.len().min(64);
    for a in 0..far {
        let f = l[a].f;
        if f.r <= 0.0 || f.vent { continue; }
        let old = if still[a] && !walls_moved && (n + a) % 8 != 0 { Some(last[a].0.sees) } else { None };
        for b in 0..far {
            let g = &l[b].f;
            if a == b || !g.here() || g.vent || hidden[b] { continue; }
            let see = match old { Some(old) if still[b] => old & bit(b) != 0, _ => now::can_see(f.p + LIGHT, f.r, g.p) };
            if see { l[a].f.sees |= bit(b); }
        }
    }
    out
}
/// The events of the sample, once it is stored.
pub fn tell(l: &[Now], before: &[Frame], s: Seen) {
    let ids: Vec<u8> = REC.tracks.borrow().iter().map(|t| t.id).collect();
    for (i, (n, old)) in l.iter().zip(before).enumerate() {
        if !n.f.here() || !old.here() || n.f.vent == old.vent { continue; }
        let at = if n.f.vent { old.p } else { n.f.p };
        note(What::Vent, ids[i], at, trf(if n.f.vent { "uts.replay.ev.vent_in" } else { "uts.replay.ev.vent_out" }, &[&who(ids[i], true), &room_at(at)]), 255);
    }
    if s.looks.len() >= 3 { unseen(What::Look, 255, l[s.looks[0].0].f.p, trf("uts.replay.ev.mass_look", &[&s.looks.len()]), 255); }
    else { for (i, from, to) in &s.looks { note(What::Look, ids[*i], l[*i].f.p, look_text(ids[*i], &ids, from, to), 255); } }

    let ship = ShipStatus::Instance();
    sabotages(ship);
    for room in s.shut { unseen(What::Door, 255, room_center(ship, room), trf("uts.replay.ev.doors", &[&room_name(room)]), 255); }
    if REC.samples.get() == 9 { let _ = guard(measure_body); }
}
fn measure_body() {
    let me = PlayerControl::LocalPlayer();
    // without the size of a Mini or a Giant
    let h = me.cosmetics().currentBodySprite().BodySprite().bounds().extents.y * 2.0 / (me.transform().localScale().y / 0.7).max(0.1);
    if h > 0.2 && h < 2.0 { HOST.body.set(h); }
}

fn print(p: PlayerControl) -> Print {
    let Some(c) = p.cosmetics().live() else { return Print { color: -1, ..Default::default() } };
    let parts = [c.hat().live().map_or(0, |h| h.Hat().0 as usize), c.visor().live().map_or(0, |v| v.visorData().0 as usize), c.skin().live().map_or(0, |s| s.skin().0 as usize)];
    let body = c.currentBodySprite();
    let faint = !body.is_null() && body.BodySprite().live().is_some_and(|r| r.color().a < 0.3);
    Print { color: c.ColorId(), parts, hidden: faint || HOST.invisible.borrow().contains(&p.PlayerId()) }
}
fn look(p: PlayerControl, print: Print) -> Look {
    let Some(c) = p.cosmetics().live() else { return Look { color: -1, ..Default::default() } };
    let id = |d: CosmeticData| d.live().map_or(String::new(), |d| d.ProductId().to_string());
    Look {
        color: print.color, hidden: print.hidden,
        hat: c.hat().live().map_or(String::new(), |h| id(h.Hat().up())),
        visor: c.visor().live().map_or(String::new(), |v| id(v.visorData().cast())),
        skin: c.skin().live().and_then(|s| s.skin().live()).map_or(String::new(), |s| s.name().to_string()),
        name: c.nameText().live().map_or(String::new(), |t| first_line(&t.text().to_string())),
    }
}
/// The name in a name tag: The Other Roles writes colours and further lines into it.
fn first_line(s: &str) -> String {
    let mut tag = false;
    let keep = |c: &char| match c { '<' => { tag = true; false } '>' => { tag = false; false } _ => !tag };
    s.split('\n').next().unwrap_or("").chars().filter(keep).collect::<String>().trim().into()
}
fn own_color(id: u8) -> i32 { now::player(id).and_then(now::data).map_or(-1, |d| d.DefaultOutfit().ColorId()) }
fn look_text(id: u8, all: &[u8], from: &Look, to: &Look) -> String {
    let me = who(id, true);
    if to.hidden != from.hidden { return trf(if to.hidden { "uts.replay.ev.invisible" } else { "uts.replay.ev.visible" }, &[&me]); }
    if to.color == own_color(id) { return trf("uts.replay.ev.look_self", &[&me]); }
    match all.iter().find(|o| **o != id && own_color(**o) == to.color) {
        Some(like) => trf("uts.replay.ev.look_like", &[&me, &who(*like, false)]),
        None => trf("uts.replay.ev.look_other", &[&me]),
    }
}

// ---- sabotages and doors ----
const SABOTAGES: [SystemTypes; 7] = [SystemTypes::Electrical, SystemTypes::Reactor, SystemTypes::Laboratory, SystemTypes::LifeSupp, SystemTypes::Comms, SystemTypes::HeliSabotage, SystemTypes::MushroomMixupSabotage];
/// The reactor of Polus is the laboratory, the one of the Airship the helicopter: one sabotage, one key.
pub fn sabotage_key(s: SystemTypes) -> &'static str {
    match s {
        SystemTypes::Electrical => "uts.replay.sab.lights",
        SystemTypes::LifeSupp => "uts.replay.sab.o2",
        SystemTypes::Comms => "uts.replay.sab.comms",
        SystemTypes::MushroomMixupSabotage => "uts.replay.sab.mushroom",
        _ => "uts.replay.sab.reactor",
    }
}
fn is_active(s: ISystemType) -> bool {
    let o = s.obj();
    macro_rules! ask { ($($t:ident)*) => { $({ let x = o.cast::<$t>(); if !x.is_null() { return x.IsActive(); } })* }; }
    ask!(SwitchSystem ReactorSystemType HeliSabotageSystem LifeSuppSystemType HudOverrideSystemType HqHudSystemType MushroomMixupSabotageSystem);
    false
}
fn sabotages(ship: ShipStatus) {
    let mut on = 0u8;
    for (key, system) in ship.Systems().iter() {
        if let Some(i) = SABOTAGES.iter().position(|s| *s == key) { if !system.is_null() && is_active(system) { on |= 1 << i; } }
    }
    let changed = HOST.sabotage.replace(on) ^ on;
    if changed == 0 { return; }
    for (i, s) in SABOTAGES.into_iter().enumerate().filter(|(i, _)| changed >> i & 1 == 1) {
        let (starts, what) = (on >> i & 1 == 1, tr(sabotage_key(s)));
        let by = if starts { reports::saboteur(s) } else { 255 };
        let text = if by != 255 { trf("uts.replay.ev.sab_on_by", &[&what, &who(by, true)]) } else { trf(if starts { "uts.replay.ev.sab_on" } else { "uts.replay.ev.sab_off" }, &[&what]) };
        unseen(What::Sabotage, by, room_center(ship, s), text, 255);
    }
}
/// Something moved, and the rooms that are newly closed.
fn doors(ship: ShipStatus, n: usize) -> (bool, Vec<SystemTypes>) {
    let (mut open, mut log, mut moved) = (HOST.open.borrow_mut(), HOST.doors.borrow_mut(), false);
    let all = ship.AllDoors();
    if open.len() != all.len() { *open = vec![true; all.len()]; }
    for (i, d) in all.iter().enumerate() {
        let now = !d.alive() || d.IsOpen();
        if now != open[i] { open[i] = now; log.push((n, i, now)); moved = true; }
    }
    if !moved { return (false, Vec::new()); }
    let mut shut: Vec<SystemTypes> = all.iter().zip(open.iter()).filter(|(_, o)| !**o).map(|(d, _)| d.Room()).collect();
    shut.sort();
    shut.dedup();
    let before = HOST.shut_rooms.replace(shut.clone());
    shut.retain(|r| !before.contains(r));
    (true, shut)
}
/// PlainShipRoom: which one, and its outline
fn room(r: PlainShipRoom) -> Option<(SystemTypes, Collider2D)> { let r = r.live()?; Some((r.RoomId(), r.roomArea().live()?)) }
pub fn room_name(room: SystemTypes) -> String { TranslationController::Instance().GetString(room).to_string() }
fn room_at(p: Vector2) -> String {
    let ship = ShipStatus::Instance();
    let found = guard(|| ship.FastRooms().iter().filter_map(|(_, o)| room(o)).find(|(_, area)| area.OverlapPoint(p)).map(|r| room_name(r.0)));
    found.ok().flatten().unwrap_or_else(|| "-".into())
}
fn room_center(ship: ShipStatus, id: SystemTypes) -> Vector2 { ship.FastRooms().iter().find(|r| r.0 == id).and_then(|r| room(r.1)).map_or(NOWHERE, |(_, area)| area.bounds().center.xy()) }

// ---- events ----
/// An event at a place, with everybody who could see it.
pub fn note(kind: What, actor: u8, pos: Vector2, text: String, target: u8) {
    if !writing() { return; }
    let seen = (!pos.x.is_nan()).then(|| witnesses(pos, actor));
    REC.events.borrow_mut().push(Ev { t: REC.clock.get(), kind, pos, text, actor, target, seen, ..Default::default() });
}
/// An event that is no matter of seeing the place.
fn unseen(kind: What, actor: u8, pos: Vector2, text: String, target: u8) {
    if writing() { REC.events.borrow_mut().push(Ev { t: REC.clock.get(), kind, pos, text, actor, target, ..Default::default() }); }
}
/// Who could see this spot at the latest sample: alive, not in a vent, within his light and no wall in between. Not the actor.
pub fn witnesses(pos: Vector2, actor: u8) -> u64 {
    let eyes: Vec<_> = REC.tracks.borrow().iter().enumerate().filter(|(_, t)| t.id != actor && t.pack.last.here() && !t.pack.last.vent && t.pack.last.r > 0.0).map(|(i, t)| (i, t.pack.last)).collect();
    eyes.into_iter().filter(|(_, f)| now::can_see(f.p + LIGHT, f.r, pos)).fold(0, |m, (i, _)| m | bit(i))
}
fn place_of(id: u8) -> Vector2 { now::player(id).map_or(NOWHERE, |p| p.transform().position().xy()) }
/// A player as a coloured name, with `role` also his role (the replay only opens after the round).
pub fn who(id: u8, role: bool) -> String {
    if let Some(p) = now::player(id) { return ports::who(p, role); }
    index(id).map_or("?".into(), |i| { let t = &REC.tracks.borrow()[i]; format!("<color=#{}>{}</color>", hex(t.color), t.name) })
}

// ---- reports and the emergency button ----
patch! { MEETING = PlayerControl::M_StartMeeting, (this: PlayerControl, target: NetworkedPlayerInfo); prefix @FIRST {
    if writing() && this.alive() {
        let (id, at) = (this.PlayerId(), this.transform().position().xy());
        let text = if target.alive() { trf("uts.replay.ev.report", &[&who(id, true), &who(target.PlayerId(), true)]) } else { trf("uts.replay.ev.button", &[&who(id, true)]) };
        let e = Ev { kind: What::Meeting, pos: at, text, actor: id, seen: Some(witnesses(at, id)), ..Default::default() };
        HOST.meeting.replace(Some(e));
    }
    Run
} }
/// The start of a meeting takes the sentence of whoever called it, when there is one.
pub fn meeting_event() -> Ev {
    let e = HOST.meeting.take().unwrap_or_else(|| Ev { kind: What::Meeting, text: tr("uts.replay.meeting"), ..Default::default() });
    Ev { t: REC.clock.get(), ..e }
}

// ---- who sent the message that is being handled ----
patch! { FROM = PlayerControl::M_HandleRpc, (this: PlayerControl, call: u8, reader: MessageReader);
    prefix @FIRST {
        if REC.on.get() {
            HOST.sender.set((engine::frame_count(), this.PlayerId()));
            if call == 230 { collection_ability(this, reader); }
        }
        Run
    }
    postfix @LAST { HOST.sender.set((-1, 0)); }
}
/// After a message that failed no postfix runs: the sender is only good for its frame.
fn sender() -> Option<u8> { let (frame, id) = HOST.sender.get(); if frame >= 0 && frame == engine::frame_count() { Some(id) } else { now::me().map(|p| p.PlayerId()) } }

// ---- abilities of The Other Roles: each of its procedures runs on every client ----
/// Who did it, to whom. None: the sender, nobody.
#[derive(Default)]
struct Use { by: Option<u8>, on: Option<u8> }
fn to(p: u8) -> Option<Use> { Some(Use { by: None, on: Some(p) }) }
fn by(p: u8) -> Option<Use> { Some(Use { by: Some(p), on: None }) }
const ONLY: Option<Use> = Some(Use { by: None, on: None });
/// Counts what this client does itself (its button needs no report then), says who the sender is when the host writes.
fn tapped() -> Option<u8> {
    if !REC.on.get() { return None; }
    let s = sender()?;
    if now::me().is_some_and(|me| me.PlayerId() == s) { HOST.taps.set(HOST.taps.get() + 1); }
    on_host().then_some(s)
}
fn tap(name: &str, key: &str, u: Option<Use>) {
    let (Some(sender), Some(u)) = (tapped(), u) else { return };
    if REC.meeting.get() { return; }
    let (a, target) = (u.by.unwrap_or(sender), u.on.unwrap_or(255));
    note(What::Ability, a, place_of(a), trf(key, &[&who(a, true), &if target != 255 { who(target, false) } else { String::new() }]), target);
    if name == "cleanBody" { HOST.gone.borrow_mut().push((REC.clock.get(), target)); }
}
macro_rules! taps { ($($name:ident $method:ident ($($a:ident: $t:ty),*) $u:expr;)*) => { $(
    patch_tor! { $name = tor::RPCProcedure::$method, ($($a: $t),*); prefix @FIRST { tap(stringify!($name), concat!("uts.replay.tor.", stringify!($name)), $u); Run } }
)* }; }
taps! {
    morphlingMorph M_morphlingMorph (p: u8) to(p);
    camouflagerCamouflage M_camouflagerCamouflage () ONLY;
    medicSetShielded M_medicSetShielded (p: u8) to(p);
    shieldedMurderAttempt M_shieldedMurderAttempt () ONLY;
    timeMasterShield M_timeMasterShield () ONLY;
    timeMasterRewindTime M_timeMasterRewindTime () ONLY;
    trackerUsedTracker M_trackerUsedTracker (p: u8) to(p);
    vampireSetBitten M_vampireSetBitten (p: u8, reset: u8) if reset == 0 { to(p) } else { None };
    placeGarlic M_placeGarlic (at: Managed) ONLY;
    deputyUsedHandcuffs M_deputyUsedHandcuffs (p: u8) to(p);
    jackalCreatesSidekick M_jackalCreatesSidekick (p: u8) to(p);
    setFutureErased M_setFutureErased (p: u8) to(p);
    setFutureShifted M_setFutureShifted (p: u8) to(p);
    setFutureShielded M_setFutureShielded (p: u8) to(p);
    setFutureSpelled M_setFutureSpelled (p: u8) to(p);
    placePortal M_placePortal (at: Managed) ONLY;
    usePortal M_usePortal (p: u8, exit: u8) by(p);
    placeJackInTheBox M_placeJackInTheBox (at: Managed) ONLY;
    lightsOut M_lightsOut () ONLY;
    placeCamera M_placeCamera (at: Managed) ONLY;
    sealVent M_sealVent (vent: i32) ONLY;
    cleanBody M_cleanBody (body: u8, cleaner: u8) Some(Use { by: Some(cleaner), on: Some(body) });
    setBlanked M_setBlanked (p: u8, on_: u8) if on_ != 0 { to(p) } else { None };
    setTrap M_setTrap (at: Managed) ONLY;
    triggerTrap M_triggerTrap (p: u8, trap: u8) by(p);
    placeBomb M_placeBomb (at: Managed) ONLY;
    defuseBomb M_defuseBomb () ONLY;
    yoyoMarkLocation M_yoyoMarkLocation (at: Managed) ONLY;
    yoyoBlink M_yoyoBlink (first: bool, at: Managed) ONLY;
    engineerFixLights M_engineerFixLights () ONLY;
    engineerUsedRepair M_engineerUsedRepair () ONLY;
    breakArmor M_breakArmor () ONLY;
}
// Being invisible lasts: it belongs to the look, not to the moment.
patch_tor! { INVISIBLE = tor::RPCProcedure::M_setInvisible, (p: u8, flag: u8); prefix @FIRST {
    let mut l = HOST.invisible.borrow_mut();
    l.retain(|x| *x != p);
    if flag != 255 { l.push(p); }
    Run
} }
// These two happen in the meeting.
patch_tor! { SWAP = tor::RPCProcedure::M_swapperSwap, (a: u8, b: u8); prefix @FIRST {
    if let Some(s) = tapped() { unseen(What::Ability, s, place_of(s), trf("uts.replay.tor.swapperSwap", &[&who(s, true), &who(a, false), &who(b, false)]), 255); }
    Run
} }
patch_tor! { GUESS = tor::RPCProcedure::M_guesserShoot, (killer: u8, dying: u8, guessed: u8, role: u8); prefix @FIRST {
    if tapped().is_some() {
        let name = tor::RoleInfo::allRoleInfos().to_vec().into_iter().find(|r| !r.is_null() && r.roleId().0 as u8 == role).map_or("?".into(), |r| r.name().to_string());
        let result = tr(if dying == guessed { "uts.replay.guess_hit" } else { "uts.replay.guess_miss" });
        unseen(What::Ability, killer, place_of(killer), trf("uts.replay.tor.guesserShoot", &[&who(killer, true), &who(guessed, false), &name, &result]), guessed);
    }
    Run
} }

// ---- abilities of Unknown's Collection: the module of the message says which role ----
/// Modules that are no ability
const SILENT: [&str; 12] = ["PlayerTuning", "TeslaVersionHandshake", "UCColorGrant", "Colorblind", "Giant", "Sleepwalker", "LastWords", "Gambler", "King", "SixthSense", "Witness", "AuditorHud"];
fn collection_ability(sender: PlayerControl, reader: MessageReader) {
    if !writing() || REC.meeting.get() || !sender.alive() { return; }
    let Some(module) = next_byte(reader) else { return };
    if ff_base::collection::here() {
        if let Some(name) = ability_name(module) { ability(sender, module, &name); }
        return;
    }
    static MODULES: MainCell<std::cell::OnceCell<Vec<(u8, String)>>> = MainCell::new(std::cell::OnceCell::new());
    let all = MODULES.get_or_init(|| guard(modules).unwrap_or_else(|e| { warning!("[RoundReplay] UC module table unreadable: {e}"); Vec::new() }));
    let Some(name) = all.iter().find(|m| m.0 == module).map(|m| m.1.as_str()).filter(|n| !SILENT.contains(n)) else { return };
    ability(sender, module, name);
}
/// The Collection in this DLL: its role as the player knows it.
fn ability_name(module: u8) -> Option<String> {
    let loud = |key: &str| !SILENT.iter().any(|s| s.bytes().map(|b| b.to_ascii_lowercase()).eq(key.bytes().filter(|b| *b != b'_')));
    ff_base::collection::by_module(module).filter(|r| loud(r.key)).map(|r| r.name)
}
il2::on_test! { "abilities" => |_| (180..=250).filter_map(|m| Some(format!("{m} {}", ability_name(m)?))).collect::<Vec<_>>().join(", "); }
fn ability(sender: PlayerControl, module: u8, name: &str) {
    let (id, t) = (sender.PlayerId(), REC.clock.get());
    // A burst is one use.
    if HOST.uses.borrow().iter().any(|u| (u.0, u.1) == (id, module) && t - u.2 < 2.0) { return; }
    { let mut l = HOST.uses.borrow_mut(); l.retain(|u| (u.0, u.1) != (id, module)); l.push((id, module, t)); }
    note(What::Ability, id, sender.transform().position().xy(), trf("uts.replay.ev.uc", &[&who(id, true), &name]), 255);
    if let Some(e) = REC.events.borrow_mut().last_mut() { e.generic = e.actor == id; }
}
/// The next byte of a message, without taking it out.
pub fn next_byte(r: MessageReader) -> Option<u8> { if r.is_null() || r.Position() >= r.Length() { None } else { r.Buffer().slice().get((r.Offset() + r.Position()) as usize).copied() } }
/// The classes behind UCRpc's handlers, a closure counts for the class around it.
fn modules() -> Vec<(u8, String)> {
    let mut l = Vec::new();
    let e = thunk!("call|System.Collections.IDictionary|GetEnumerator" => Managed, &thunk!("sget|UnknownsCollection.UCRpc|handlers" => Managed) => &Managed);
    while thunk!("call|System.Collections.IEnumerator|MoveNext" => bool, &e => &Managed) {
        let key = thunk!("get|System.Collections.IDictionaryEnumerator|Key" => Managed, &e => &Managed);
        let run = thunk!("get|System.Collections.IDictionaryEnumerator|Value" => Managed, &e => &Managed);
        let method = thunk!("get|System.Delegate|Method" => Managed, &run => &Managed);
        let class = thunk!("get|System.Reflection.MemberInfo|DeclaringType" => Managed, &method => &Managed);
        if class.is_null() { continue; }
        if let Some(k) = key.as_int() { l.push((k as u8, plain_class(&class.show()).into())); }
    }
    l
}
/// "UnknownsCollection.Mixer+<>c__DisplayClass3_0" -> "Mixer"
fn plain_class(full: &str) -> &str {
    let mut s = full;
    while let Some((outer, inner)) = s.rsplit_once('+') { if inner.contains('<') { s = outer; } else { return inner; } }
    s.rsplit('.').next().unwrap_or(s)
}

// ---- this client's own ability buttons ----
fn says_yes(f: Managed) -> bool { thunk!("call|System.Func{bool}|Invoke" => bool, &f => &Managed) }
patch_tor! { CLICK = tor::CustomButton::M_onClickEvent, (this: tor::CustomButton);
    state (before: Option<i32>);
    prefix @FIRST { if REC.on.get() && !REC.meeting.get() && this.Timer() < 0.0 && says_yes(this.HasButton()) && says_yes(this.CouldUse()) { before = Some(HOST.taps.get()); } Run }
    postfix {
        // Not used, or a procedure of The Other Roles has described it. No label: a kill button, the death says it.
        if before == Some(HOST.taps.get()) { let label = this.buttonText().to_string(); if !label.trim().is_empty() { reports::ability(label); } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        assert_eq!(first_line("<color=#FF0000FF>Al</color> \n<size=70%>Sheriff</size>"), "Al");
        assert_eq!((plain_class("UnknownsCollection.Mixer"), plain_class("UnknownsCollection.Mixer+<>c"), plain_class("A.B+C+<>c__DisplayClass3_0")), ("Mixer", "Mixer", "C"));
        assert_eq!(sabotage_key(SystemTypes::Laboratory), sabotage_key(SystemTypes::HeliSabotage));
    }
    #[test]
    fn same_look() {
        let l = Look { color: 3, hat: "hat_a".into(), name: "A".into(), ..Default::default() };
        assert!(l.same_as(&Look { name: "B".into(), ..l.clone() }) && !l.same_as(&Look { hidden: true, ..l.clone() }));
    }
}
