//! Chance.cs: who is a Chance, the values of each, when the role switches on.
use crate::options::*;
use crate::prelude::*;
use crate::{handshake, sounds};
use std::collections::BTreeMap;
use tor::Helpers;

pub const RPC_VALUES: u8 = 200;
pub const RPC_ACTIVATION: u8 = 250;
pub const NO_TASK_CHANGE: u8 = 255;
pub const ROLE_ID: i32 = 58;

/// What one Chance player has got.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Roll { pub speed: f32, pub cooldown: f32, pub vision: f32, pub tasks: u8, pub sabotage_cd: f32, pub kill_distance: f32, pub votes: u8, pub vent: bool }

/// The values of the options as they count in this round.
#[derive(Clone, Copy, Default, Debug)]
pub struct Ranges {
    pub speed: (f32, f32), pub cooldown: (f32, f32), pub tasks: (i32, i32), pub vision: (f32, f32), pub votes: (i32, i32), pub distance: (f32, f32), pub sabotage: (f32, f32),
    pub kill_death: f32, pub report: f32, pub vent: f32,
    pub speed_on: bool, pub cooldown_on: bool, pub kill_success_on: bool, pub report_on: bool, pub vision_on: bool, pub vent_on: bool, pub votes_on: bool, pub distance_on: bool, pub tasks_on: bool,
    mode: i32, unit: i32, meetings: i32, seconds: f32,
}

// Sabotage Tuning of Forgotten Fixes switches this one off (it reads and writes the field under its C# name).
il2::own_statics! { mod facade = "TOR_ChanceModifier.Chance" { sabotageEnabled: bool = false } }
pub fn sabotage_on() -> bool { thunk!("sget|TOR_ChanceModifier.Chance|sabotageEnabled" => bool) }
fn set_sabotage_on(v: bool) { thunk!("sset|TOR_ChanceModifier.Chance|sabotageEnabled" => (), v => bool) }

struct State {
    list: RefCell<Vec<(u8, Gc<PlayerControl>)>>, values: RefCell<BTreeMap<u8, Roll>>, ranges: Cell<Ranges>,
    /// Counts up whenever something of the values changes (the role text is made again then).
    version: Cell<u32>,
    meetings: Cell<i32>, start: Cell<Option<f32>>, ended: Cell<bool>, active: Cell<bool>,
    /// One roll per game: a roll that hits nobody is not repeated.
    spent: Cell<bool>,
    report_timer: Cell<f32>, last_sabotage: Cell<f32>,
}
static S: MainCell<State> = MainCell::new(State {
    list: RefCell::new(Vec::new()), values: RefCell::new(BTreeMap::new()), ranges: Cell::new(Ranges { speed: (0.5, 2.5), cooldown: (5.0, 60.0), tasks: (1, 10), vision: (0.25, 5.0), votes: (1, 1), distance: (1.0, 1.75), sabotage: (5.0, 30.0), kill_death: 30.0, report: 10.0, vent: 0.0, speed_on: false, cooldown_on: false, kill_success_on: false, report_on: false, vision_on: false, vent_on: false, votes_on: false, distance_on: false, tasks_on: false, mode: 0, unit: 0, meetings: 0, seconds: 0.0 }),
    version: Cell::new(0), meetings: Cell::new(0), start: Cell::new(None), ended: Cell::new(false), active: Cell::new(false), spent: Cell::new(false), report_timer: Cell::new(0.0), last_sabotage: Cell::new(-1.0),
});

pub fn ranges() -> Ranges { S.ranges.get() }
pub fn version() -> u32 { S.version.get() }
fn changed() { S.version.set(S.version.get().wrapping_add(1)); }
pub fn value(id: u8) -> Option<Roll> { S.values.borrow().get(&id).copied() }
/// The values of a player while he counts as a Chance.
pub fn of(id: u8) -> Option<Roll> { if is_chance(id) { value(id) } else { None } }
pub fn ids() -> Vec<u8> { S.list.borrow().iter().map(|p| p.0).collect() }
pub fn players() -> Vec<PlayerControl> { S.list.borrow().iter().filter_map(|p| p.1.get().live()).collect() }
pub fn last_sabotage() -> &'static Cell<f32> { &S.last_sabotage }
fn has_modifier() -> bool { CHANCE.sel() > 0 }
pub fn is_active() -> bool { S.active.get() && has_modifier() }
pub fn is_chance(id: u8) -> bool { is_active() && S.list.borrow().iter().any(|p| p.0 == id) }

pub fn clear_and_reload() {
    S.list.borrow_mut().clear();
    S.values.borrow_mut().clear();
    reload_ranges();
    S.meetings.set(0);
    S.start.set(None);
    S.ended.set(false);
    S.active.set(false);
    S.spent.set(false);
    S.report_timer.set(0.0);
    S.last_sabotage.set(-1.0);
}

fn ordered<T: PartialOrd + Copy>(a: T, b: T) -> (T, T) { if a <= b { (a, b) } else { (b, a) } }

fn reload_ranges() {
    changed();
    let n = |o: &Opt, or: f32| if o.created() { o.num() } else { or };
    let sel = |o: &Opt| if o.created() { o.sel() } else { 0 };
    let on = |o: &Opt| o.created() && o.bool();
    let mut tasks = ordered(n(&TASKS_MIN, 1.0) as i32, n(&TASKS_MAX, 10.0) as i32);
    let manager = GameOptionsManager::Instance();
    let game = (!manager.is_null()).then(|| manager.currentNormalGameOptions()).filter(|o| !o.is_null());
    if let Some(o) = game {
        let total = o.NumCommonTasks() + o.NumShortTasks() + o.NumLongTasks();
        if total > 0 { tasks.1 = tasks.1.min(total); }
    }
    tasks.0 = tasks.0.min(tasks.1);
    let mode = sel(&ACTIVATION_MODE);
    S.ranges.set(Ranges {
        speed: ordered(n(&SPEED_MIN, 0.5), n(&SPEED_MAX, 2.5)),
        cooldown: ordered(n(&COOLDOWN_MIN, 5.0), n(&COOLDOWN_MAX, 60.0)),
        tasks,
        vision: ordered(n(&VISION_MIN, 0.25), n(&VISION_MAX, 5.0)),
        votes: ordered(n(&VOTE_MIN, 1.0) as i32, n(&VOTE_MAX, 1.0) as i32),
        distance: ordered(n(&DISTANCE_MIN, 1.0), n(&DISTANCE_MAX, 1.75)),
        sabotage: ordered(n(&SABO_MIN, 5.0), n(&SABO_MAX, 30.0)),
        kill_death: n(&KILL_DEATH, 30.0), report: n(&REPORT, 10.0), vent: n(&VENT, 0.0),
        speed_on: on(&SPEED_ON), cooldown_on: on(&COOLDOWN_ON), kill_success_on: on(&KILL_SUCCESS_ON), report_on: on(&REPORT_ON), vision_on: on(&VISION_ON), vent_on: on(&VENT_ON), votes_on: on(&VOTE_ON), distance_on: on(&DISTANCE_ON),
        // task reduction needs the tasks of the start of the round: only with immediate activation
        tasks_on: mode == 0 && on(&TASKS_ON),
        mode, unit: sel(&ACTIVATION_UNIT), meetings: n(&ACTIVATION_MEETINGS, 0.0) as i32, seconds: n(&ACTIVATION_SECONDS, 0.0),
    });
    set_sabotage_on(on(&SABO_ON));
}

pub fn no_effect_note() -> String {
    if !CHANCE.created() || !has_modifier() || effects().iter().any(|o| o.created() && o.bool()) { return String::new(); }
    "<color=#FFCC66>Chance is on, but no effect is enabled: the role does nothing.</color>".into()
}

// ---------------------------------------------------------------------------------------------- activation

pub fn try_activate() -> bool {
    if is_active() || !has_modifier() || S.spent.get() { return false; }
    let r = ranges();
    let threshold = if r.unit == 0 { r.meetings as f32 } else { r.seconds };
    if r.mode == 0 || threshold <= 0.0 { activate(); return true; }
    if !now::started() { return false; }
    if r.unit == 0 {
        if S.meetings.get() < r.meetings { return false; }
    } else {
        let start = S.start.get().unwrap_or_else(|| { let t = engine::real_time(); S.start.set(Some(t)); t });
        if engine::real_time() - start < r.seconds { return false; }
    }
    activate();
    true
}

fn activate() {
    if is_active() || !has_modifier() { return; }
    if now::am_host() {
        assign_players();
        if S.list.borrow().is_empty() { S.spent.set(true); return; }
        rpc::send_raw(RPC_ACTIVATION, -1, |_| ());
    }
    apply_activation();
}

/// Also what the message of the host does.
pub fn apply_activation() {
    if S.active.get() || !has_modifier() { return; }
    S.active.set(true);
    changed();
    if now::me().is_some_and(|p| is_chance(p.PlayerId())) { sounds::ACTIVATE.play(0.75); }
}

pub fn meeting_started() { S.ended.set(false); }

pub fn meeting_ended() {
    if !now::am_host() || S.ended.replace(true) { return; }
    S.meetings.set(S.meetings.get() + 1);
    if !try_activate() && is_active() { randomize_players(); }
}

// ---------------------------------------------------------------------------------------------- the dice of the host

fn assign_players() {
    if !now::am_host() || !has_modifier() { return; }
    clean_players();
    if !S.list.borrow().is_empty() { return; }
    let rate = (CHANCE.sel() * 10).clamp(0, 100);
    let quantity = QUANTITY.sel() + 1;
    let mut candidates: Vec<PlayerControl> = now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.IsDead())).collect();
    // only players with this very version of the mod
    if handshake::any() { candidates.retain(|p| handshake::has_my_version(p.OwnerId())); }
    shuffle(&mut candidates);
    for p in candidates.into_iter().take(quantity.max(0) as usize) {
        if below(100) >= rate { continue; }
        send_values(p, true);
    }
}

pub fn randomize_players() {
    if !now::am_host() || !is_active() { return; }
    clean_players();
    let list = players();
    for p in list { if now::data(p).is_some_and(|d| !d.IsDead()) { send_values(p, false); } }
}

fn roll_values(new_tasks: bool, id: u8) -> Roll {
    let r = ranges();
    let span = |(low, high): (f32, f32)| low + unit() as f32 * (high - low);
    let speed = span(r.speed);
    let cooldown = span(r.cooldown);
    let vision = span(r.vision);
    let sabotage_cd = span(r.sabotage);
    let kill_distance = span(r.distance);
    let votes = between(r.votes.0, r.votes.1 + 1) as u8;
    let vent = unit() * 100.0 < r.vent as f64;
    let tasks = if !r.tasks_on { NO_TASK_CHANGE }
        else if let Some(old) = value(id).filter(|_| !new_tasks) { old.tasks }
        else { between(r.tasks.0, r.tasks.1 + 1) as u8 };
    Roll { speed, cooldown, vision, tasks, sabotage_cd, kill_distance, votes, vent }
}

/// Rolls for one player, tells everybody and takes it over.
pub fn send_values(p: PlayerControl, new_tasks: bool) {
    let id = p.PlayerId();
    let roll = roll_values(new_tasks, id);
    send(id, roll);
    apply(id, roll);
}
fn send(id: u8, roll: Roll) {
    rpc::send_raw(RPC_VALUES, -1, |w| {
        w.Write_Byte(id);
        w.Write_Single(roll.speed);
        w.Write_Single(roll.cooldown);
        w.Write_Single(roll.vision);
        w.Write_Byte(roll.tasks);
        w.Write_Single(roll.sabotage_cd);
        w.Write_Single(roll.kill_distance);
        w.Write_Byte(roll.votes);
        w.Write_Byte(roll.vent as u8);
    });
}
pub fn read_values(r: MessageReader) -> (u8, Roll) {
    let id = r.ReadByte();
    let speed = r.ReadSingle();
    let cooldown = r.ReadSingle();
    let vision = r.ReadSingle();
    let tasks = r.ReadByte();
    let sabotage_cd = r.ReadSingle();
    let kill_distance = r.ReadSingle();
    let votes = r.ReadByte();
    let vent = r.ReadByte() != 0;
    (id, Roll { speed, cooldown, vision, tasks, sabotage_cd, kill_distance, votes, vent })
}

/// Values of a player, rolled here or by the host.
pub fn apply(id: u8, roll: Roll) {
    changed();
    let p = now::player(id);
    let alive = p.and_then(now::data).is_some_and(|d| !d.Disconnected() && !d.IsDead());
    if let Some(p) = p.filter(|_| alive) {
        if !S.list.borrow().iter().any(|x| x.0 == id) { S.list.borrow_mut().push((id, Gc::new(p))); }
    }
    let mine = p.filter(|p| now::mine(*p));
    let old = value(id);
    if mine.is_some() && old.is_some() {
        sounds::CHAOS.play(0.8);
        notice("Chance: your values were rerolled");
    }
    // a new cooldown keeps the part of the old one that is still to run
    if let (Some(old), Some(me)) = (old.map(|o| o.cooldown), mine) {
        let impostor = now::data(me).is_some_and(|d| d.Role().live().is_some_and(|r| r.IsImpostor()));
        if ranges().cooldown_on && old > 0.01 && (old - roll.cooldown).abs() > 0.01 && impostor && me.killTimer() > 0.0 {
            me.set_killTimer((me.killTimer() * roll.cooldown / old).clamp(0.0, roll.cooldown));
            if let Err(e) = guard(|| if let Some(h) = now::hud() { h.KillButton().SetCoolDown(me.killTimer(), roll.cooldown) }) { error!("[Chance] kill button: {e}"); }
        }
    }
    S.values.borrow_mut().insert(id, roll);
}

/// Dead and gone players stop being a Chance.
fn clean_players() {
    let gone: Vec<u8> = S.list.borrow().iter().filter(|p| p.1.get().live().and_then(now::data).is_none_or(|d| d.Disconnected() || d.IsDead())).map(|p| p.0).collect();
    if gone.is_empty() { return; }
    changed();
    S.list.borrow_mut().retain(|p| !gone.contains(&p.0));
    for id in gone { S.values.borrow_mut().remove(&id); }
}

// ---------------------------------------------------------------------------------------------- what the role says

/// The text in the role overview; the values only to the player himself.
pub fn short_description(id: u8) -> String {
    let plain = || "You are CHAOS!".to_string();
    let Some(me) = now::me().filter(|m| m.PlayerId() == id) else { return plain() };
    let Some(v) = value(id) else { return plain() };
    let r = ranges();
    let impostor = now::data(me).is_some_and(|d| d.Role().live().is_some_and(|role| role.IsImpostor()));
    let tasks = v.tasks != NO_TASK_CHANGE && !Helpers::hasFakeTasks(me);
    describe(&v, &r, impostor, tasks, sabotage_on()).unwrap_or_else(plain)
}
fn describe(v: &Roll, r: &Ranges, impostor: bool, tasks: bool, sabotage: bool) -> Option<String> {
    let mut parts = Vec::new();
    if r.speed_on { parts.push(format!("Speed {:.2}×", v.speed)); }
    if r.cooldown_on && impostor { parts.push(format!("Kill CD {:.1}s", v.cooldown)); }
    if r.vision_on { parts.push(format!("Vision {:.2}×", v.vision)); }
    if tasks { parts.push(format!("Tasks {}", v.tasks)); }
    if r.votes_on { parts.push(format!("Votes ×{}", v.votes)); }
    if r.vent_on && v.vent { parts.push("Vent: yes".into()); }
    if r.distance_on { parts.push(format!("KillDist {:.1}", v.kill_distance)); }
    if sabotage && impostor { parts.push(format!("Sabo CD {:.1}s", v.sabotage_cd)); }
    (!parts.is_empty()).then(|| parts.join(" | "))
}

// ---------------------------------------------------------------------------------------------- the panicking Chance

/// Every client for itself: the living Chance near a body may report it.
pub fn auto_report(delta: f32) {
    let r = ranges();
    if !is_active() || !r.report_on || r.report <= 0.0 || !now::started() { return; }
    let Some(me) = now::me() else { return };
    if now::data(me).is_none_or(|d| d.IsDead()) || !is_chance(me.PlayerId()) { return; }
    S.report_timer.set(S.report_timer.get() + delta);
    if S.report_timer.get() < 1.0 { return; }
    S.report_timer.set(0.0);
    if now::meeting_or_exile() || !me.CanMove() { return; }
    let Some(body) = reportable_body(me) else { return };
    if unit() * 100.0 < r.report as f64 {
        if let Some(info) = GameData::Instance().live().and_then(|g| g.GetPlayerById(body.ParentId()).live()) { me.CmdReportDeadBody(info); }
    }
}
fn reportable_body(me: PlayerControl) -> Option<DeadBody> {
    let origin = me.GetTruePosition();
    let reach = me.MaxReportDistance();
    for c in Physics2D::OverlapCircleAll(origin, reach, Constants::PlayersOnlyMask()).iter() {
        if c.is_null() || !c.CompareTag("DeadBody") { continue; }
        let Some(body) = c.get::<DeadBody>().live() else { continue };
        if !body.enabled() || body.Reported() { continue; }
        let at = body.TruePosition();
        if at.distance(origin) <= reach && !PhysicsHelpers::AnythingBetween(origin, at, Constants::ShipAndObjectsMask(), false) { return Some(body); }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text() {
        let v = Roll { speed: 1.5, cooldown: 12.5, vision: 0.25, tasks: 3, sabotage_cd: 30.0, kill_distance: 1.75, votes: 2, vent: true };
        let mut r = Ranges { speed_on: true, cooldown_on: true, vision_on: true, votes_on: true, vent_on: true, distance_on: true, ..Ranges::default() };
        assert_eq!(describe(&v, &r, true, true, true).unwrap(), "Speed 1.50× | Kill CD 12.5s | Vision 0.25× | Tasks 3 | Votes ×2 | Vent: yes | KillDist 1.8 | Sabo CD 30.0s");
        // a crewmate has no kill cooldown and no sabotage
        assert_eq!(describe(&v, &r, false, false, true).unwrap(), "Speed 1.50× | Vision 0.25× | Votes ×2 | Vent: yes | KillDist 1.8");
        r = Ranges::default();
        assert_eq!(describe(&v, &r, true, false, false), None);
        assert_eq!((ordered(3, 1), ordered(1.0, 2.0)), ((1, 3), (1.0, 2.0)));
    }
}
