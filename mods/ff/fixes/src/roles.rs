//! Single mistakes in the rules of single roles.
use crate::repaired;
use ff_base::prelude::*;
use tor::{Guesser, HandleGuesser, Helpers, HudManagerStartPatch, JackInTheBox, List_PlayerControl, MapUtilities, Morphling, MurderAttemptResult, Portal, RPCProcedure, Sidekick, Silhouette, Spy,
    Sunglasses, TheOtherRoles_Sheriff as Sheriff, Thief, Vampire, Witch, Yoyo};

fn drop_id(list: &List_PlayerControl, id: u8) { for (i, p) in list.to_vec().into_iter().enumerate().rev() { if p.alive() && p.PlayerId() == id { list.remove_at(i); } } }

// ---------------------------------------------------------------------------------------------- Sheriff, Spy, Sidekick, Mini

// the option decides about the armor too, not only about the kill
patch_tor! { SPY_ARMOR = Helpers::M_checkArmored, (target: PlayerControl, break_it: bool, show: bool, counts: bool) -> (armored: bool); prefix {
    if !counts && target.alive() && target == Spy::spy() && Sheriff::spyCanDieToSheriff() { counts = true; }
    Run
} }
patch_tor! { PROMOTED = RPCProcedure::M_jackalCreatesSidekick, (target: u8); postfix {
    if now::player(target).is_some_and(|p| Sidekick::sidekick() == p) { drop_id(&Sunglasses::sunglasses(), target); }
} }
// Spy and Mini is a blocked pair: he sits out this one draw
patch_tor! { MODIFIER = tor::RoleManagerSelectRolesPatch::M_setModifierToRandomPlayer, (modifier: u8, players: List_PlayerControl, flag: u8) -> (chosen: u8); state (place: Option<usize>);
    prefix {
        let spy = Spy::spy();
        if modifier as i32 != tor::RoleId::Mini.0 || !spy.alive() || players.is_null() { return Run; }
        place = players.to_vec().iter().position(|p| *p == spy);
        if let Some(i) = place { players.remove_at(i); }
        Run
    }
    postfix { if let (Some(i), Some(spy)) = (place, Spy::spy().live()) { if !players.contains(&spy) { players.insert(i.min(players.len()), &spy); } } }
}

// ---------------------------------------------------------------------------------------------- Vampire

fn is_bite(killer: PlayerControl, target: PlayerControl) -> bool { killer.alive() && target.alive() && Vampire::vampire() == killer && Vampire::bitten() == target }
fn bite_is_over() {
    rpc::send_raw(tor::CustomRPC::VampireSetBitten.0 as u8, -1, |w| { w.Write_Byte(255); w.Write_Byte(255); });
    RPCProcedure::vampireSetBitten(255, 255);
}
// not for the kills that TOR does itself when a meeting is called
patch_tor! { BITE = Helpers::M_checkMurderAttemptAndKill, (killer: PlayerControl, target: PlayerControl, meeting_starts: bool, animate: bool, ignore_blank: bool, ignore_dead: bool) -> (result: MurderAttemptResult);
    prefix {
        if meeting_starts || !is_bite(killer, target) || !now::meeting() { return Run; }
        result = MurderAttemptResult::SuppressKill;
        bite_is_over();
        repaired("M17", "vampire bite ran out during a meeting, kill suppressed");
        Skip
    }
    postfix {
        if meeting_starts || !is_bite(killer, target) || !matches!(result, MurderAttemptResult::SuppressKill | MurderAttemptResult::BlankKill) { return; }
        bite_is_over();
        repaired("M6", "vampire bite ended without a kill, mark cleared");
    }
}

// ---------------------------------------------------------------------------------------------- Guesser

patch_tor! { TASKS = HandleGuesser::M_clearAndReload, (); postfix { if !HandleGuesser::isGuesserGm() { HandleGuesser::set_tasksToUnlock(0); } } }
// TOR takes everybody who is not the Nice Guesser for the Evil Guesser. It counts, so all clients must agree.
patch_tor! { SHOTS = Guesser::M_remainingShots, (player: u8, shoot: bool) -> (left: i32); prefix {
    let is = |p: PlayerControl| p.alive() && p.PlayerId() == player;
    if is(Guesser::niceGuesser()) {
        left = Guesser::remainingShotsNiceGuesser();
        if shoot { Guesser::set_remainingShotsNiceGuesser((left - 1).max(0)); }
    } else if is(Guesser::evilGuesser()) || !ports::everyone_has_mod() {
        left = Guesser::remainingShotsEvilGuesser();
        if shoot { Guesser::set_remainingShotsEvilGuesser((left - 1).max(0)); }
    } else { left = 0; }
    Skip
} }

// ---------------------------------------------------------------------------------------------- Witch and Thief

/// In a meeting?, the Thief, who was spelled.
type Stolen = Option<(bool, u8, Vec<PlayerControl>)>;
// TOR empties or keeps the list exactly the wrong way round when the Thief steals the Witch
patch_tor! { STEALS = RPCProcedure::M_thiefStealsRole, (victim: u8); state (stolen: Stolen);
    prefix {
        if let (Some(v), Some(thief)) = (now::player(victim), Thief::thief().live()) { if Witch::witch() == v { stolen = Some((now::meeting(), thief.PlayerId(), Witch::futureSpelled().to_vec())); } }
        Run
    }
    postfix {
        let Some((meeting, thief, spelled)) = stolen else { return };
        let list = List_PlayerControl::new();
        if !(meeting && Witch::witchVoteSavesTargets()) { for p in spelled.iter().filter(|p| !(p.alive() && p.PlayerId() == thief)) { list.add(p); } }
        Witch::set_futureSpelled(&list);
    }
}

// ---------------------------------------------------------------------------------------------- Portalmaker, Trickster, Yo-Yo

// TOR shows every teleport as the Morphling's target while he is morphed, and logs nobody when that target is dead. During
// the call the target is whoever is to be shown, with the death of the one who teleports.
patch_tor! { TELEPORT = Portal::M_startTeleport, (player: u8, exit: u8); state (before: Option<(PlayerControl, NetworkedPlayerInfo, bool)>);
    prefix {
        let morphling = Morphling::morphling();
        let Some(p) = now::player(player).filter(|_| morphling.alive() && Morphling::morphTimer() > 0.0) else { return Run };
        let target = Morphling::morphTarget();
        let shown = if p == morphling && now::data(target).is_some() { target } else { p };
        let Some(data) = now::data(shown) else { return Run };
        before = Some((target, data, data.IsDead()));
        Morphling::set_morphTarget(shown);
        data.set_IsDead(now::data(p).is_none_or(|d| d.IsDead()));
        Run
    }
    finalizer |e| { if let Some((target, data, dead)) = before { Morphling::set_morphTarget(target); data.set_IsDead(dead); } false }
}
// the vents of the boxes leave the ship's list before they are destroyed
patch_tor! { BOXES = JackInTheBox::M_clearJackInTheBoxes, (); prefix @FIRST {
    let boxes: Vec<Vent> = JackInTheBox::AllJackInTheBoxes().to_vec().iter().filter(|b| !b.is_null()).filter_map(|b| b.vent().live()).collect();
    if let (Some(ship), false) = (MapUtilities::CachedShipStatus().live(), JackInTheBox::AllJackInTheBoxes().len() == 0) {
        let vents = ship.AllVents();
        if !vents.is_null() { ship.set_AllVents(Arr::refs(&vents.iter().filter(|v| v.alive() && !boxes.contains(v)).collect::<Vec<_>>())); }
    }
    Run
} }
/// The way back is gone: the button starts over with "Mark Location".
pub fn cancel_yoyo() {
    let Some(b) = HudManagerStartPatch::yoyoButton().some() else { return };
    b.set_isEffectActive(false);
    b.set_HasEffect(false);
    b.set_DeputyTimer(b.MaxTimer());
    b.set_Timer(b.MaxTimer());
    b.set_Sprite(Yoyo::getMarkButtonSprite());
    b.set_buttonText("Mark Location");
    if let Some(a) = b.actionButton().live() { a.cooldownTimerText().set_color(Palette::EnabledColor()); }
}
patch_tor! { YOYO = Yoyo::M_clearAndReload, (); prefix { cancel_yoyo(); Yoyo::set_yoyo(PlayerControl::NULL); Silhouette::clearSilhouettes(); Run } }
