//! The patches of Chance.cs: what the values of a Chance change in the game.
use crate::chance::{self, NO_TASK_CHANGE, ROLE_ID};
use crate::prelude::*;
use std::collections::BTreeMap;
use tor::*;
use tor::CustomButton;

fn impostor(p: PlayerControl) -> bool { now::data(p).is_some_and(|d| d.Role().live().is_some_and(|r| r.IsImpostor())) }
fn me_impostor() -> bool { now::me().is_some_and(impostor) }
fn options() -> Option<NormalGameOptionsV08> { let m = GameOptionsManager::Instance(); if m.is_null() { return None; } Some(m.currentNormalGameOptions()).filter(|o| !o.is_null()) }
fn is(a: PlayerControl, b: PlayerControl) -> bool { a.alive() && b.alive() && a.same(b) }

// ---------------------------------------------------------------------------------------------- the round

patch_tor! { ROLES = TheOtherRoles::M_clearAndReloadRoles, (); postfix { chance::clear_and_reload(); } }
patch_tor! { VARIABLES = RPCProcedure::M_resetVariables, (); postfix { chance::clear_and_reload(); } }
patch! { ASSIGN = RoleManager::M_SelectRoles, (this: RoleManager); postfix @LOW { if now::am_host() { chance::try_activate(); } } }
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); postfix { chance::meeting_started(); } }
patch! { WRAP_UP = ExileController::M_WrapUp, (this: ExileController); postfix { chance::meeting_ended(); } }
patch! { HUD = HudManager::M_Update, (this: HudManager); postfix {
    if now::am_host() && now::started() && !chance::is_active() { chance::try_activate(); }
    if let Err(e) = guard(|| chance::auto_report(engine::delta_time())) { error!("[Chance] auto report: {e}"); }
    if chance::ranges().vent_on { if let Err(e) = guard(|| place_vent_button(this)) { error!("[Chance] vent button: {e}"); } }
    if chance::sabotage_on() { if let Err(e) = guard(sabotage_cooldown) { warning!("[Chance] sabotage cooldown: {e}"); } }
} }

// ---------------------------------------------------------------------------------------------- the role in the overview

struct Cache { version: u32, impostor: bool, info: BTreeMap<u8, RoleInfo> }
static INFO: MainCell<RefCell<Cache>> = MainCell::new(RefCell::new(Cache { version: u32::MAX, impostor: false, info: BTreeMap::new() }));
fn role_info(p: PlayerControl) -> RoleInfo {
    let id = p.PlayerId();
    let (version, impostor) = (chance::version(), me_impostor());
    let cached = {
        let mut c = INFO.borrow_mut();
        if c.version != version || c.impostor != impostor { c.info.clear(); c.version = version; c.impostor = impostor; }
        c.info.get(&id).cloned()
    };
    cached.unwrap_or_else(|| {
        let info = RoleInfo::new("Chance", Color::rgb(1.0, 140.0 / 255.0, 0.0), "You are CHAOS!", chance::short_description(id).as_str(), RoleId(ROLE_ID), false, true);
        INFO.borrow_mut().info.insert(id, info.clone());
        info
    })
}
patch_tor! { NAMES = RoleInfo::M_getRoleInfoForPlayer, (p: PlayerControl, modifiers: bool) -> (result: List_RoleInfo); postfix {
    if !p.alive() || !modifiers || result.is_null() || !chance::is_chance(p.PlayerId()) { return; }
    result.add(&role_info(p));
} }

// ---------------------------------------------------------------------------------------------- vision, tasks, speed

patch! { VISION = ShipStatus::M_CalculateLightRadius, (this: ShipStatus, player: NetworkedPlayerInfo) -> (radius: f32); while { chance::ranges().vision_on } postfix @LAST {
    if let Some(v) = player.live().and_then(|d| chance::of(d.PlayerId())) { radius *= v.vision; }
} }
patch! { TASKS = ShipStatus::M_Begin, (this: ShipStatus); postfix {
    if !now::am_host() { return; }
    for p in chance::players() {
        let Some(v) = chance::value(p.PlayerId()).filter(|v| v.tasks != NO_TASK_CHANGE) else { continue };
        let Some(data) = now::data(p).filter(|d| !d.Tasks().is_null()) else { continue };
        let tasks = data.Tasks();
        if tasks.len() <= v.tasks as usize { continue; }
        let keep: Vec<u8> = tasks.iter().take(v.tasks as usize).map(|t| t.TypeId()).collect();
        data.RpcSetTasks(game::bytes(&keep));
    }
} }
patch! { SPEED = PlayerPhysics::M_FixedUpdate, (this: PlayerPhysics); while { chance::ranges().speed_on } postfix @LAST {
    if !now::mine(this) || this.body().is_null() || this.myPlayer().is_null() { return; }
    let Some(me) = now::me() else { return };
    if now::data(me).is_none_or(|d| d.IsDead()) { return; }
    let Some(v) = chance::of(me.PlayerId()) else { return };
    if !now::started() || !this.myPlayer().CanMove() { return; }
    this.body().set_velocity(this.body().velocity() * v.speed);
} }

// ---------------------------------------------------------------------------------------------- kill cooldown

/// A kill timer that The Other Roles has just set, scaled to the cooldown of the Chance.
fn new_timer(time: f32, before: f32, lobby: f32, lobby_full: f32, cooldown: f32) -> f32 {
    let restart = time > before + 0.001 || (before - time > 0.5 && (time - lobby_full).abs() < 0.01);
    if !restart { return time.clamp(0.0, cooldown); }
    if lobby > 0.01 { (time * cooldown / lobby).clamp(0.0, cooldown) } else { cooldown }
}
patch! { TIMER = PlayerControl::M_SetKillTimer, (this: PlayerControl, time: f32); state (before: f32);
    prefix @FIRST { before = if chance::ranges().cooldown_on && this.alive() { this.killTimer() } else { 0.0 }; Run }
    postfix {
        if !chance::ranges().cooldown_on || !this.alive() { return; }
        let Some(v) = chance::of(this.PlayerId()) else { return };
        if is(this, BountyHunter::bountyHunter()) { return; }
        let lobby = options().map_or(0.0, |o| o.KillCooldown());
        let full = lobby * if is(this, Mini::mini()) { if Mini::isGrownUp() { 0.66 } else { 2.0 } } else { 1.0 };
        this.set_killTimer(new_timer(time, before, lobby, full, v.cooldown));
        if now::mine(this) { if let Some(h) = now::hud() { h.KillButton().SetCoolDown(this.killTimer(), v.cooldown); } }
    }
}

// ---------------------------------------------------------------------------------------------- kills that fail

/// Frame of a failed kill of the local player: the kill button sets the cooldown of the lobby right after it.
static FAILED: MainCell<Cell<i32>> = MainCell::new(Cell::new(-1));
/// Bites of the Vampire that got through once: the second check of the same bite must not fail.
static BITES: MainCell<RefCell<BTreeMap<u32, f32>>> = MainCell::new(RefCell::new(BTreeMap::new()));
patch_tor! { MURDER = Helpers::M_checkMuderAttempt, (killer: PlayerControl, target: PlayerControl, block_rewind: bool, ignore_blank: bool, ignore_dead: bool, ignore_medic: bool) -> (result: MurderAttemptResult); postfix {
    let r = chance::ranges();
    if !r.kill_success_on || result != MurderAttemptResult::PerformKill || !killer.alive() || !chance::is_chance(killer.PlayerId()) { return; }
    if !target.alive() || target.same(killer) { return; }
    if is(killer, Witch::witch()) && now::meeting_or_exile() { return; }
    let key = killer.PlayerId() as u32 * 256 + target.PlayerId() as u32;
    let bitten = BITES.borrow_mut().remove(&key);
    if bitten.is_some_and(|at| engine::time() - at < 30.0) { return; }
    if unit() * 100.0 >= r.kill_death as f64 {
        result = MurderAttemptResult::BlankKill;
        if now::mine(killer) {
            FAILED.set(engine::frame_count());
            if let Err(e) = guard(|| Helpers::showFlash(Color::rgb(0.55, 0.55, 0.6), 0.5, "Chance: kill failed")) { warning!("[Chance] flash: {e}"); }
        }
    } else if is(killer, Vampire::vampire()) {
        BITES.borrow_mut().insert(key, engine::time());
    }
} }
patch! { CLICK = KillButton::M_DoClick, (this: KillButton); postfix {
    if FAILED.get() != engine::frame_count() { return; }
    FAILED.set(-1);
    let Some(me) = now::me() else { return };
    if !chance::ranges().cooldown_on { return; }
    let Some(v) = chance::value(me.PlayerId()) else { return };
    let lobby = options().map_or(-1.0, |o| o.KillCooldown());
    if (me.killTimer() - lobby).abs() > 0.01 { return; }
    me.set_killTimer(v.cooldown);
    if let Some(h) = now::hud() { h.KillButton().SetCoolDown(v.cooldown, v.cooldown); }
} }

// ---------------------------------------------------------------------------------------------- vents

fn may_vent(id: u8) -> bool { chance::of(id).is_some_and(|v| v.vent) }
patch_tor! { VENTS = Helpers::M_roleCanUseVents, (p: PlayerControl) -> (result: bool); postfix {
    if chance::ranges().vent_on && p.alive() && may_vent(p.PlayerId()) { result = true; }
} }

const SLOT_EPS: f32 = 0.25;
/// The first place of TOR's button grid that no custom button takes; above the grid when all are taken.
fn free_slot(slots: &[Vector3], fallback: Vector3, taken: &[Vector3]) -> Vector3 {
    slots.iter().copied().find(|s| !taken.iter().any(|o| (o.x - s.x).abs() < SLOT_EPS && (o.y - s.y).abs() < SLOT_EPS)).unwrap_or(fallback)
}
fn place_vent_button(hud: HudManager) {
    if hud.ImpostorVentButton().is_null() || hud.UseButton().is_null() { return; }
    let Some(me) = now::me() else { return };
    if now::data(me).is_none() || impostor(me) || !may_vent(me.PlayerId()) { return; }
    let button = hud.ImpostorVentButton();
    if !button.isActiveAndEnabled() { return; }
    let taken: Vec<Vector3> = CustomButton::buttons().to_vec().into_iter()
        .filter(|b| !b.is_null() && !b.mirror() && b.actionButtonGameObject().live().is_some_and(|g| g.activeSelf()))
        .map(|b| b.PositionOffset()).collect();
    use CustomButton_ButtonPositions as Grid;
    let slots = [Grid::lowerRowRight(), Grid::lowerRowCenter(), Grid::lowerRowLeft(), Grid::upperRowLeft(), Grid::upperRowCenter(), Grid::upperRowFarLeft(), Grid::upperRowRight(), Grid::highRowRight()];
    let chosen = free_slot(&slots, Grid::highRowRight() + v3(0.0, 0.6, 0.0), &taken);
    let u = hud.UseButton().transform().position();
    button.transform().set_position(v3(u.x + chosen.x, u.y + chosen.y, u.z - 1.0));
}

// ---------------------------------------------------------------------------------------------- kill distance

/// Only the target search of the kill roles takes the distance of the Chance: this counts how deep we are in one.
static KILL_SCOPE: MainCell<Cell<u32>> = MainCell::new(Cell::new(0));
macro_rules! kill_search { ($($name:ident = $method:ident;)*) => {$(
    patch_tor! { $name = PlayerControlFixedUpdatePatch::$method, ();
        prefix { KILL_SCOPE.set(KILL_SCOPE.get() + 1); Run }
        finalizer |_e| { KILL_SCOPE.set(KILL_SCOPE.get().saturating_sub(1)); false }
    }
)*}; }
kill_search! {
    IMPOSTOR = M_impostorSetTarget; SHERIFF = M_sheriffSetTarget; JACKAL = M_jackalSetTarget; SIDEKICK = M_sidekickSetTarget; VAMPIRE = M_vampireSetTarget;
    WARLOCK = M_warlockSetTarget; WITCH = M_witchSetTarget; NINJA = M_ninjaSetTarget; THIEF = M_thiefSetTarget;
}
patch_tor! { TARGET = PlayerControlFixedUpdatePatch::M_setTarget, (only_crewmates: bool, in_vents: bool, spared: List_PlayerControl, searching: PlayerControl) -> (result: PlayerControl); prefix {
    if !chance::ranges().distance_on || KILL_SCOPE.get() == 0 { return Run; }
    let Some(from) = searching.live().or_else(now::me).filter(|p| now::data(*p).is_some()) else { return Run };
    let Some(v) = chance::of(from.PlayerId()) else { return Run };
    result = nearest(from, v.kill_distance, only_crewmates, in_vents, spared.clone());
    Skip
} }
fn nearest(from: PlayerControl, reach: f32, only_crewmates: bool, in_vents: bool, spared: List_PlayerControl) -> PlayerControl {
    if !ShipStatus::Instance().alive() || now::data(from).is_none_or(|d| d.IsDead()) { return PlayerControl::NULL; }
    let (own, here, mask) = (from.PlayerId(), from.GetTruePosition(), Constants::ShipAndObjectsMask());
    let (mut best, mut near) = (PlayerControl::NULL, reach);
    let spared: Vec<PlayerControl> = if spared.is_null() { Vec::new() } else { spared.to_vec() };
    let Some(data) = GameData::Instance().live() else { return best };
    for d in data.AllPlayers().iter() {
        if d.is_null() || d.Disconnected() || d.PlayerId() == own || d.IsDead() { continue; }
        if only_crewmates && d.Role().live().is_none_or(|r| r.IsImpostor()) { continue; }
        let p = d.Object();
        if !p.alive() || spared.iter().any(|s| s.same(p)) || p.inVent() && !in_vents { continue; }
        let way = p.GetTruePosition() - here;
        let far = way.magnitude();
        if far <= near && !PhysicsHelpers::AnyNonTriggersBetween(here, way.normalized(), far, mask) { best = p; near = far; }
    }
    best
}

// ---------------------------------------------------------------------------------------------- sabotage

static SABOTAGE: MainCell<RefCell<Option<(Gc<ShipStatus>, Gc<Obj>)>>> = MainCell::new(RefCell::new(None));
fn sabotage_system() -> Option<SabotageSystemType> {
    let ship = ShipStatus::Instance().live()?;
    if let Some((of, system)) = SABOTAGE.borrow().as_ref() { if of.get().same(ship) { return system.get().cast::<SabotageSystemType>().some(); } }
    if ship.Systems().is_null() { return None; }
    let system: Obj = ship.Systems().iter().find(|s| s.0 == SystemTypes::Sabotage)?.1.up();
    let sabotage = system.cast::<SabotageSystemType>().some()?;
    *SABOTAGE.borrow_mut() = Some((Gc::new(ship), Gc::new(system)));
    Some(sabotage)
}
/// The timer after this frame: held down to the value of the Chance, and set to it when a new cooldown has just begun.
fn limited(now: f32, last: f32, target: f32) -> f32 {
    let fresh = if last >= 0.0 { now > last + 0.5 } else { now > 0.5 };
    if now > target || fresh && now < target { target } else { now }
}
fn sabotage_cooldown() {
    let Some(system) = sabotage_system() else { return };
    let mut target: Option<f32> = None;
    if me_impostor() || now::am_host() {
        for id in chance::ids() {
            let Some(v) = chance::of(id) else { continue };
            if !now::player(id).is_some_and(|p| now::data(p).is_some_and(|d| !d.IsDead()) && impostor(p)) { continue; }
            target = Some(target.map_or(v.sabotage_cd, |t| t.max(v.sabotage_cd)));
        }
    }
    let last = chance::last_sabotage();
    if let Some(t) = target {
        let now = system.Timer();
        let new = limited(now, last.get(), t);
        if new != now { system.set_Timer(new); }
    }
    last.set(system.Timer());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cooldown() {
        // a new cooldown of the lobby (30) becomes the one of the Chance (10)
        assert_eq!(new_timer(30.0, 0.0, 30.0, 30.0, 10.0), 10.0);
        // half of it, as after a Cleaner
        assert_eq!(new_timer(15.0, 0.0, 30.0, 30.0, 10.0), 5.0);
        // the timer only runs down
        assert_eq!(new_timer(7.0, 7.02, 30.0, 30.0, 10.0), 7.0);
        // set down to the value of the lobby from far above it
        assert_eq!(new_timer(30.0, 60.0, 30.0, 30.0, 10.0), 10.0);
        assert_eq!(new_timer(5.0, 0.0, 0.0, 0.0, 12.0), 12.0);
    }
    #[test]
    fn sabotage() {
        assert_eq!(limited(30.0, -1.0, 10.0), 10.0);
        assert_eq!(limited(9.0, 9.1, 10.0), 9.0);
        assert_eq!(limited(9.9, 0.0, 20.0), 20.0);
        assert_eq!(limited(0.3, -1.0, 20.0), 0.3);
    }
    #[test]
    fn slots() {
        let (a, b, c) = (v3(1.0, 0.0, 0.0), v3(0.0, 0.0, 0.0), v3(9.0, 9.0, 0.0));
        assert_eq!(free_slot(&[a, b], c, &[]), a);
        assert_eq!(free_slot(&[a, b], c, &[v3(1.1, 0.1, 5.0)]), b);
        assert_eq!(free_slot(&[a, b], c, &[a, b]), c);
    }
}
