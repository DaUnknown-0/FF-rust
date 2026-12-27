//! The end of a round: reasons of other mods, who left, and the triggers that would end the next round.
use ff_base::prelude::*;
use tor::{AdditionalTempData, Arsonist, Helpers, Lawyer, Mini, OnGameEndPatch, TheOtherRoles_Jester as Jester, Vulture};

// TOR's own reasons are 10 to 16. Higher ones come from other mods: the game gets a reason it knows, everybody who asks
// `OnGameEndPatch.gameOverReason` gets the real one.
patch_tor! { FOREIGN_REASON = OnGameEndPatch::M_Prefix, (client: AmongUsClient, result: EndGameResult); prefix {
    let reason = result.GameOverReason();
    if reason.0 <= 16 { return Run; }
    OnGameEndPatch::set_gameOverReason(reason);
    result.set_GameOverReason(GameOverReason::ImpostorByKill);
    Helpers::toggleZoom(true);
    Skip
} }

/// The end screen draws whoever left the round as alive.
pub fn mark_who_left() {
    let rows = AdditionalTempData::playerRoles();
    let Some(game) = GameData::Instance().live().filter(|_| rows.len() > 0) else { return };
    // the last one of a name counts
    let left: std::collections::HashMap<String, bool> = game.AllPlayers().iter().filter(|p| p.alive() && !p.PlayerName().is_null()).map(|p| (p.PlayerName().to_string(), p.Disconnected())).collect();
    for r in rows.to_vec().iter().filter(|r| !r.is_null() && !r.PlayerName().is_null()) { if left.get(&r.PlayerName().to_string()) == Some(&true) { r.set_IsAlive(false); } }
}
pub fn clear_triggers() {
    Mini::set_triggerMiniLose(false);
    Jester::set_triggerJesterWin(false);
    Arsonist::set_triggerArsonistWin(false);
    Vulture::set_triggerVultureWin(false);
    Lawyer::set_triggerProsecutorWin(false);
}
