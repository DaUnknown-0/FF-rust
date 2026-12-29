//! The Bomber's bomb: a late callback belongs to the bomb that started it, and only a kill that happened is reported.
use crate::rpc_boundary;
use ff_base::prelude::*;
use tor::{Bomb, Bomber, DeadPlayer_CustomDeathReason as DeathReason, GameHistory, Helpers, MurderAttemptResult, SoundEffectsManager};

/// The bomb of this callback is still the one on the map and the round goes on.
fn still_there(callback: &Managed) -> bool {
    let bomb = thunk!("get|TheOtherRoles.Objects.Bomb+<>c__DisplayClass9_0|<>4__this" => Bomb, callback => &Managed);
    !bomb.is_null() && bomb.same(&Bomber::bomb()) && bomb.bomb().alive() && bomb.background().alive() && !now::meeting_or_exile() && now::started()
}
patch_tor! { LIGHTS = "TheOtherRoles.Objects.Bomb+<>c__DisplayClass9_0|<.ctor>b__0", (this: Managed, x: f32); when { !il2::own::active() } prefix { if still_there(&this) { Run } else { Skip } } }
patch_tor! { BURNS = "TheOtherRoles.Objects.Bomb+<>c__DisplayClass9_0|<.ctor>b__1", (this: Managed, x: f32); when { !il2::own::active() } prefix { if still_there(&this) { Run } else { Skip } } }

fn blast(at: Vector3) {
    let (Some(bomber), Some(me)) = (Bomber::bomber().live(), now::me()) else { return };
    let Some(data) = now::data(me) else { return };
    if at.xy().distance(me.transform().position().xy()) < Bomber::destructionRange() && !data.IsDead() {
        let result = Helpers::checkMurderAttemptAndKill(bomber, me, false, false, true, true);
        if result == MurderAttemptResult::PerformKill && data.IsDead() {
            let kind = tor::RPCProcedure_GhostInfoTypes::DeathReasonAndKiller.0 as u8;
            rpc::send_raw(tor::CustomRPC::ShareGhostInfo.0 as u8, -1, |w| {
                for b in [me.PlayerId(), kind, me.PlayerId(), DeathReason::Bomb.0 as u8, bomber.PlayerId()] { w.Write_Byte(b); }
            });
            GameHistory::overrideDeathReasonAndKiller(me, DeathReason::Bomb, bomber);
        }
    }
    if let Err(e) = guard(|| SoundEffectsManager::playAtPosition("bombExplosion", at.xy(), 1.6, Bomber::hearRange(), false)) { warning!("[TorFixes/TOR-015] Bombenton: {e}"); }
}
patch_tor! { EXPLODES = Bomb::M_explode, (bomb: Bomb); prefix {
    let Some(body) = bomb.clone().some().and_then(|b| b.bomb().live()) else { return Skip };
    let at = body.transform().position();
    if Bomber::isActive() { rpc_boundary::bomb_goes_off(at.xy()); }
    if !bomb.same(&Bomber::bomb()) { return Skip; }
    if let Err(e) = guard(|| blast(at)) { error!("[TorFixes/TOR-015] {e}"); }
    if bomb.same(&Bomber::bomb()) {
        Bomber::clearBomb(true);
        Bomb::set_canDefuse(false);
        Bomber::set_isActive(false);
    }
    Skip
} }
