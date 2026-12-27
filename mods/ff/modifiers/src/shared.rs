//! What the modules share, and one patch for every method that several of them change. The order inside is that of the C# mod.
use crate::{impostor_count_range, lover_revenger, multi_jester, multi_modifiers, snitch_logic, tiebreaker_multiple, true_modifier_chances};
use ff_base::prelude::*;
use tor::{CustomOption, Lawyer, List_PlayerControl, List_RoleInfo, RPCProcedure, RoleId, RoleInfo, RoleManagerSelectRolesPatch as Assign};

/// Shows `options` right below `anchor` in the settings (at the end of the list without it).
pub fn place_after(anchor: &CustomOption, options: &[&Opt]) {
    let all = CustomOption::options();
    for o in options { all.remove(o.opt()); }
    let at = all.to_vec().iter().position(|o| o.same(anchor)).map_or(all.len(), |i| i + 1);
    for (i, o) in options.iter().enumerate() { all.insert(at + i, o.opt()); }
}
/// "1" to "3" holders, below the chance of the role or modifier.
pub fn quantity(o: &'static Opt, id: i32, kind: Kind, name: &str, title: &'static str, chance: &CustomOption) {
    o.choice(id, kind, name, &["1", "2", "3"], With { parent: Some(chance), ..With::NONE });
    o.title(title);
    place_after(chance, &[o]);
}

pub fn is_me(p: PlayerControl) -> bool { p.alive() && p.same(PlayerControl::LocalPlayer()) }
pub fn is(p: PlayerControl, id: u8) -> bool { p.alive() && p.PlayerId() == id }
pub fn has(l: &List_PlayerControl, id: u8) -> bool { l.to_vec().iter().any(|p| is(*p, id)) }
/// Dead, disconnected or no longer there.
pub fn gone(p: PlayerControl) -> bool { !net::alive(p) }
pub fn impostor(p: PlayerControl) -> bool { now::data(p).is_some_and(|d| d.Role().alive() && d.Role().IsImpostor()) }
pub fn neutral(p: PlayerControl) -> bool { RoleInfo::getRoleInfoForPlayer(p, true).to_vec().iter().any(|r| r.isNeutral()) }
/// This exile is the win of a living Prosecutor.
pub fn prosecutor_wins(exiled: u8) -> bool { Lawyer::isProsecutor() && is(Lawyer::target(), exiled) && now::data(Lawyer::lawyer()).is_some_and(|d| !d.IsDead()) }
/// 0 to n - 1
pub fn random(n: usize) -> usize { Random::Range_Int32_Int32(0, n as i32) as usize }
pub fn chance(percent: i32) -> bool { Random::Range_Int32_Int32(1, 101) <= percent }
pub fn say(who: PlayerControl, text: &str) {
    let Some(chat) = now::hud().and_then(|h| h.Chat().live()).filter(|_| who.alive()) else { return };
    if let Err(e) = guard(|| chat.AddChat(who, text, true)) { warning!("chat: {e}"); }
}
pub fn set_winners(list: &[NetworkedPlayerInfo]) {
    let w = EndGameResult::CachedWinners();
    if w.is_null() { return; }
    w.clear();
    for d in list { w.add(CachedPlayerData::new(*d)); }
}
/// The next one still runs when this one fails, as with separate patches.
fn each(what: &str, f: impl FnOnce()) { if let Err(e) = guard(f) { error!("[{what}] {e}"); } }

patch_tor! { ROLE_INFO = RoleInfo::M_getRoleInfoForPlayer, (p: PlayerControl, modifiers: bool) -> (result: List_RoleInfo);
    postfix {
        if !p.alive() { return; }
        if let Some(l) = lover_revenger::role_info(p, &result) { result = l; }
        if result.is_null() { return; }
        let id = p.PlayerId();
        multi_jester::role_info(id, &result);
        if modifiers {
            multi_modifiers::role_info(id, &result);
            tiebreaker_multiple::role_info(id, &result);
        }
    }
}
patch_tor! { SELECTION = Assign::M_getSelectionForRoleId, (role: RoleId, multiply: bool) -> (result: i32);
    postfix {
        if multiply && !true_modifier_chances::active() {
            result *= match role { RoleId::Tiebreaker => tiebreaker_multiple::quantity(), RoleId::Mini => multi_modifiers::mini_quantity(), RoleId::Armored => multi_modifiers::armored_quantity(), _ => 1 };
        }
        if let Some(rolled) = true_modifier_chances::selection(role, multiply) { result = rolled; }
    }
}
// While the end of a draft is paced, the call that is held back must not roll.
patch_tor! { ASSIGN = Assign::M_assignModifiers, ();
    prefix { if !ports::draft_skipping() { true_modifier_chances::roll(); } Run }
    postfix {
        if ports::draft_skipping() { return; }
        each("TiebreakerMultiple", tiebreaker_multiple::top_up);
        true_modifier_chances::report();
    }
}
patch_tor! { SET_MODIFIER = RPCProcedure::M_setModifier, (modifier: u8, player: u8, flag: u8);
    postfix {
        let m = RoleId(modifier as i32);
        multi_modifiers::given(m, player);
        tiebreaker_multiple::given(m, player);
        true_modifier_chances::given(m);
    }
}
patch_tor! { ERASE = RPCProcedure::M_erasePlayerRoles, (player: u8, keep_modifier: bool);
    postfix { multi_jester::erased(player); if !keep_modifier { multi_modifiers::erased(player); } }
}
fn reset() { multi_jester::reset(); multi_modifiers::reset(); tiebreaker_multiple::reset(); true_modifier_chances::reset(); }
patch_tor! { RESET = RPCProcedure::M_resetVariables, (); postfix { reset(); lover_revenger::reset(); } }
patch! { JOIN = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { reset(); impostor_count_range::joined(); } }
patch! { SELECT = RoleManager::M_SelectRoles, (this: RoleManager);
    prefix @HIGH { impostor_count_range::roll(); Run }
    postfix @LOW { each("ImpostorCountRange", impostor_count_range::assigned); multi_jester::assign(); }
}
patch! { INTRO_END = IntroCutscene::M_OnDestroy, (this: IntroCutscene); postfix { multi_modifiers::round_begins(); lover_revenger::round_begins(); } }
patch! { REMAIN = TranslationController::M_GetString_StringNames_Array, (this: TranslationController, id: StringNames, parts: Arr<Obj>) -> (text: Str);
    postfix @LOW {
        if id != StringNames::ImpostorsRemainP && id != StringNames::ImpostorsRemainS || text.is_empty() { return; }
        let Some(exile) = ExileController::Instance().live() else { return };
        if impostor_count_range::secret() || multi_jester::exiled_extra(exile) { text = Str::new(""); }
    }
}

fn exiled(c: ExileController) -> PlayerControl { let i = c.initData(); if i.is_null() { PlayerControl::NULL } else { i.networkedPlayer().live().map_or(PlayerControl::NULL, |d| d.Object()) } }
fn meeting_over(exiled: PlayerControl) { each("LoverRevenger", lover_revenger::meeting_over); each("MultiModifiers", || multi_modifiers::exiled(exiled)); }
patch! { WRAP_UP = ExileController::M_WrapUp, (this: ExileController); postfix { meeting_over(exiled(this)); } }
patch! { WRAP_UP_AIRSHIP = AirshipExileController::M_WrapUpAndSpawn, (this: AirshipExileController) -> (r: Obj);
    postfix { let p = exiled(this.up()); now::after_airship(this, "modifiers", move || meeting_over(p)); }
}

// A finalizer, because TOR's own part fails when its single Jester or Mini is not in the game.
patch_tor! { GAME_END = "AmongUsClient|OnGameEnd|EndGameResult", (this: AmongUsClient, end: EndGameResult);
    prefix @FIRST { multi_jester::keep_for_the_end(end); Run }
    finalizer @LOW |error| {
        each("LoverRevenger", lover_revenger::winners);
        each("MultiJester", multi_jester::winners);
        each("MultiModifiers", multi_modifiers::winners);
        false
    }
}

static NEXT: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
// Once a second in the lobby.
every_frame! { LOBBY @16; {
    let t = engine::unscaled_time();
    if t < NEXT.get() || now::lobby_screen().is_none() { return; }
    NEXT.set(t + 1.0);
    snitch_logic::lobby();
    impostor_count_range::lobby();
} }
