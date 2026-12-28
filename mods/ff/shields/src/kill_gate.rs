//! Where the three shields refuse a kill. Four doors, because the game has more than one way to kill:
//! 1. `setTarget`: a protected player cannot even be aimed at (the only door that also stops roles with a kill of their own),
//! 2. `checkMuderAttempt` on the killer's client: every kill of a role,
//! 3. `CheckMurder` on the host: every kill of an impostor, also of one without this mod,
//! 4. `KillButton.DoClick`: a target that some other mod has put on the button.
//! Friendly abilities (Medic, Shifter, Tracker, ...) may aim at protected players: they open the gate while they choose.
use crate::{anti_start_kill, chase_mode, early_death_shield, newcomer_shield, tell_me};
use ff_base::prelude::*;
use std::cell::OnceCell;
use tor::{CustomButton, HudManagerStartPatch, Jackal, List_PlayerControl, MurderAttemptResult, PlayerControlFixedUpdatePatch, Thief};

pub fn is_protected(id: u8) -> bool { newcomer_shield::LIST.has(id) || anti_start_kill::LIST.has(id) || early_death_shield::LIST.has(id) }
fn nobody_protected() -> bool { !newcomer_shield::LIST.active() && !anti_start_kill::LIST.active() && !early_death_shield::LIST.active() }

// ---------------------------------------------------------------------------------------------- friendly abilities

static FRIENDLY: MainCell<Cell<u32>> = MainCell::new(Cell::new(0));
fn friendly(on: bool) { FRIENDLY.set(if on { FRIENDLY.get() + 1 } else { FRIENDLY.get().saturating_sub(1) }) }
pub fn reset() { FRIENDLY.set(0) }
macro_rules! friendly { ($($n:ident $m:ident;)*) => { $(patch_tor! { $n = PlayerControlFixedUpdatePatch::$m, (); prefix { friendly(true); Run } finalizer |e| { friendly(false); false } })* } }
friendly! {
    MEDIC M_medicSetTarget;
    SHIFTER M_shifterSetTarget;
    MORPHLING M_morphlingSetTarget;
    DEPUTY M_deputySetTarget;
    TRACKER M_trackerSetTarget;
    ERASER M_eraserSetTarget;
    ARSONIST M_arsonistSetTarget;
    PURSUER M_pursuerSetTarget;
}
// The same for our other mods.
on_load! {
    ff_base::shields::provide(ff_base::shields::Shields { protected: is_protected, newcomer: |id| newcomer_shield::LIST.has(id), friendly });
    host::set_data("UTS.Shield.SetPeaceful", &net_fn!("System.Action{bool}", |on: bool| { friendly(on) }));
    host::set_data("UTS.Shield.IsKillProtected", &net_fn!("System.Func{byte,bool}", |id: u8| -> bool { is_protected(id) }));
    host::set_data("UTS.Shield.IsNewcomer", &net_fn!("System.Func{byte,bool}", |id: u8| -> bool { newcomer_shield::LIST.has(id) }));
}

// ---------------------------------------------------------------------------------------------- 1. aiming

/// The Jackal kills and recruits with one target, so protected players stay in reach while recruiting is still open. The
/// kill button is refused below instead.
fn jackal_can_recruit() -> bool {
    Jackal::canCreateSidekick() && now::me().is_some_and(|me| Jackal::jackal().live().is_some_and(|j| j.PlayerId() == me.PlayerId()) && now::data(me).is_some_and(|d| !d.IsDead()))
}
static LIST: MainCell<OnceCell<List_PlayerControl>> = MainCell::new(OnceCell::new());
/// The list of players that cannot be aimed at, with the protected ones in it. None: nothing to add.
fn cannot_aim_at(given: &List_PlayerControl) -> Option<List_PlayerControl> {
    if nobody_protected() || FRIENDLY.get() > 0 { return None; }
    let mut out = newcomer_shield::LIST.ids().or(early_death_shield::LIST.ids());
    if !out.is_empty() && (chase_mode() || jackal_can_recruit()) { out = crate::shield::Ids::NONE; }
    let spawn = anti_start_kill::LIST.ids();
    let me = now::me().map(|p| p.PlayerId());
    // Whoever has not left the spawn area aims at nobody, and nobody aims at them.
    let all = me.is_some_and(|me| spawn.has(me));
    if me.is_some() { out = out.or(spawn); }
    let (known, everybody) = (given.to_vec(), PlayerControl::AllPlayerControls());
    let mut more = everybody.iter().filter(|p| p.alive() && (out.has(p.PlayerId()) || all) && (Some(p.PlayerId()) != me || !all) && !known.contains(p)).peekable();
    more.peek()?;
    // A list of our own: the given one belongs to the caller and lives on.
    let list = LIST.get_or_init(List_PlayerControl::new);
    list.clear();
    if !known.is_empty() { thunk!("call|System.Collections.Generic.List{PlayerControl}|AddRange" => (), &list.0 => &Managed, &given.0 => &Managed); }
    for p in more { list.add(&p); }
    Some(List_PlayerControl(list.0.clone()))
}
patch_tor! { AIM = PlayerControlFixedUpdatePatch::M_setTarget, (impostors: bool, in_vents: bool, cannot: List_PlayerControl, from: PlayerControl) -> (r: PlayerControl);
    prefix { if let Some(l) = cannot_aim_at(&cannot) { cannot = l; } Run }
}
patch_tor! { JACKAL_KILL = CustomButton::M_onClickEvent, (this: CustomButton); prefix @FIRST {
    if !newcomer_shield::LIST.active() && !early_death_shield::LIST.active() || !jackal_can_recruit() { return Run; }
    let Some(t) = Jackal::currentTarget().live() else { return Run };
    if !newcomer_shield::LIST.has(t.PlayerId()) && !early_death_shield::LIST.has(t.PlayerId()) || !HudManagerStartPatch::jackalKillButton().same(&this) { return Run; }
    rlog!("[NewcomerShield] the Jackal's kill on the shielded {} was refused.", people::name(t));
    Skip
} }

// ---------------------------------------------------------------------------------------------- 2. kills of roles

fn judge(killer: Option<PlayerControl>, target: PlayerControl, result: MurderAttemptResult) -> MurderAttemptResult {
    let (mut r, t) = (result, target.PlayerId());
    let k = killer.map(|k| k.PlayerId());
    if k == Some(t) { return r; } // the Bomber asks about himself, no kill
    let kills = |r| r == MurderAttemptResult::PerformKill || r == MurderAttemptResult::DelayVampireKill;
    if k.is_some_and(|k| anti_start_kill::LIST.has(k)) || k.is_some() && anti_start_kill::LIST.has(t) {
        // TOR has already noted that the Thief dies of the attempt
        if Thief::suicideFlag() && Thief::thief().live().is_some_and(|p| Some(p.PlayerId()) == k) { Thief::set_suicideFlag(false); }
        // a blank or a shield of TOR kills nobody: leave the answer as it is
        if kills(r) { r = MurderAttemptResult::SuppressKill; rlog!("[AntiStartKill] blocked a role kill on {} (spawn protection).", people::name(target)); }
    }
    if chase_mode() { return r; }
    if kills(r) && early_death_shield::LIST.has(t) { r = MurderAttemptResult::SuppressKill; rlog!("[EarlyDeathShield] blocked a role kill on {} (shielded).", people::name(target)); }
    if r != MurderAttemptResult::SuppressKill && newcomer_shield::LIST.has(t) {
        r = MurderAttemptResult::SuppressKill;
        if newcomer_shield::NOTIFY.bool() && k.is_some() && k == now::me().map(|p| p.PlayerId()) { tell_me(&tr("uts.newcomershield.kill_blocked")); }
    }
    r
}
patch_tor! { ROLE_KILL = tor::Helpers::M_checkMuderAttempt, (killer: PlayerControl, target: PlayerControl, a: bool, b: bool, c: bool, d: bool) -> (result: MurderAttemptResult);
    postfix { if !nobody_protected() && target.alive() { result = judge(killer.live(), target, result); } }
}

// ---------------------------------------------------------------------------------------------- 3. kills of impostors

patch! { IMPOSTOR_KILL = PlayerControl::M_CheckMurder, (this: PlayerControl, target: PlayerControl); prefix {
    if nobody_protected() || !target.alive() { return Run; }
    let t = target.PlayerId();
    let (who, why) = if this.alive() && (anti_start_kill::LIST.has(this.PlayerId()) || anti_start_kill::LIST.has(t)) { ("AntiStartKill", "spawn protection") }
        else if chase_mode() { return Run; }
        else if early_death_shield::LIST.has(t) { ("EarlyDeathShield", "shielded") }
        else if newcomer_shield::LIST.has(t) { ("NewcomerShield", "shielded") }
        else { return Run; };
    rlog!("[{who}] blocked a vanilla kill on {} ({why}).", people::name(target));
    Skip
} }

// ---------------------------------------------------------------------------------------------- 4. the kill button

static LOGGED: MainCell<Cell<f32>> = MainCell::new(Cell::new(-10.0));
patch! { BUTTON = KillButton::M_DoClick, (this: KillButton); prefix @FIRST {
    let Some(target) = this.currentTarget().live() else { return Run };
    let shield = is_protected(target.PlayerId());
    if !shield && !ports::young_extra_mini(target) {
        let ready = this.isActiveAndEnabled() && !this.isCoolingDown() && now::me().is_some_and(|me| now::data(me).is_some_and(|d| !d.IsDead()) && me.CanMove());
        if ready && ports::block_at_kill_button(target) { this.set_currentTarget(PlayerControl::NULL); }
        return Run;
    }
    this.set_currentTarget(PlayerControl::NULL);
    let t = engine::real_time();
    if t - LOGGED.get() >= 2.0 {
        LOGGED.set(t);
        rlog!("[ShieldKillButtonGuard] kill on {} refused at the kill button ({}).", people::name(target), if shield { "UTS shield" } else { "young extra Mini" });
    }
    Run
} }
