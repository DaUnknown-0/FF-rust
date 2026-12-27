//! Up to three Minis and three Armored players. TOR knows one holder of each (the last one): the others are "extra" and get here
//! what TOR gives to its own. Only when everybody has the mod.
use crate::shared::*;
use ff_base::prelude::*;
use tor::{Armored, Camouflager, CustomOptionHolder, Helpers, List_PlayerControl, List_RoleInfo, Mini, Morphling, MurderAttemptResult as Attempt, Ninja, OnGameEndPatch, PlayerControlFixedUpdatePatch as Targets, RoleId, RoleInfo, TheOtherRoles_Sheriff as Sheriff, Spy, SurveillanceMinigamePatch};
use tor::{AdditionalTempData, WinCondition};

static MINIS: Opt = Opt::new();
static ARMOREDS: Opt = Opt::new();
pub fn create_options() {
    quantity(&MINIS, 1350, Kind::Modifier, "Mini Quantity (max 3)", "uts.multimodifiers.mini_quantity", &CustomOptionHolder::modifierMini());
    quantity(&ARMOREDS, 1351, Kind::Modifier, "Armored Quantity (max 3)", "uts.multimodifiers.armored_quantity", &CustomOptionHolder::modifierArmored());
}
fn effective(o: &Opt) -> i32 { let n = o.qty(); if n > 1 && ports::everyone_has_mod() { n } else { 1 } }
pub fn mini_quantity() -> i32 { effective(&MINIS) }
pub fn armored_quantity() -> i32 { effective(&ARMOREDS) }

/// All holders. `loser`: the extra Mini whose exile ends the game.
struct State { minis: RefCell<Vec<u8>>, armoreds: RefCell<Vec<u8>>, broken: RefCell<Vec<u8>>, loser: Cell<Option<u8>> }
static S: MainCell<State> = MainCell::new(State { minis: RefCell::new(Vec::new()), armoreds: RefCell::new(Vec::new()), broken: RefCell::new(Vec::new()), loser: Cell::new(None) });
fn put(l: &RefCell<Vec<u8>>, id: u8) { let mut l = l.borrow_mut(); if !l.contains(&id) { l.push(id); } }
pub fn given(m: RoleId, player: u8) { if m == RoleId::Mini { put(&S.minis, player); } else if m == RoleId::Armored { put(&S.armoreds, player); } }
pub fn erased(player: u8) { for l in [&S.minis, &S.armoreds, &S.broken] { l.borrow_mut().retain(|id| *id != player); } }
pub fn reset() { for l in [&S.minis, &S.armoreds, &S.broken] { l.borrow_mut().clear(); } }
pub fn round_begins() { S.loser.set(None); }

fn extra_mini_id(id: u8) -> bool { S.minis.borrow().contains(&id) && !is(Mini::mini(), id) }
fn extra_mini(p: PlayerControl) -> bool { !S.minis.borrow().is_empty() && p.alive() && extra_mini_id(p.PlayerId()) }
fn young(p: PlayerControl) -> bool { extra_mini(p) && !Mini::isGrownUp() }
fn extra_armored(id: u8) -> bool { S.armoreds.borrow().contains(&id) && !is(Armored::armored(), id) }
fn whole_armor(id: u8) -> bool { extra_armored(id) && !S.broken.borrow().contains(&id) }
fn any_whole_armor() -> bool { Armored::armored().alive() && !Armored::isBrokenArmor() || S.armoreds.borrow().iter().any(|id| whole_armor(*id)) }
provide! { any_whole_armor = any_whole_armor; young_extra_mini = young; mini_size = size; name_suffix = suffix; }

pub fn role_info(id: u8, roles: &List_RoleInfo) {
    let add = |r: RoleInfo| if !roles.contains(&r) { roles.add(&r); };
    if S.minis.borrow().contains(&id) { add(RoleInfo::mini()); }
    if S.armoreds.borrow().contains(&id) { add(RoleInfo::armored()); }
}

// ---- how an extra Mini looks
fn morphed() -> Option<PlayerControl> { if Morphling::morphTimer() > 0.0 { Morphling::morphling().live() } else { None } }
fn size(p: PlayerControl) -> Option<f32> {
    if S.minis.borrow().is_empty() || Camouflager::camouflageTimer() > 0.0 { return None; }
    let looks_like = if morphed().is_some_and(|m| m.same(p)) { Morphling::morphTarget() } else { p };
    if !extra_mini(looks_like) || now::mushroom_mixup() { return None; }
    Some(Mini::growingProgress())
}
/// (age, language, text)
static AGE: MainCell<RefCell<(i32, i32, Vec<u16>)>> = MainCell::new(RefCell::new((-1, 0, Vec::new())));
/// The age behind the name, as TOR writes it for its own Mini.
fn suffix(id: u8, out: &mut Vec<u16>) {
    if !extra_mini_id(id) || Camouflager::camouflageTimer() > 0.0 || SurveillanceMinigamePatch::nightVisionIsActive() { return; }
    if morphed().is_some_and(|m| is(m, id)) || Ninja::isInvisble() && is(Ninja::ninja(), id) || now::mushroom_mixup() { return; }
    let at_meeting = Mini::ageOnMeetingStart();
    let age = if !Mini::isGrowingUpInMeeting() && at_meeting != 0.0 && at_meeting < 18.0 && now::meeting() { at_meeting as i32 } else {
        let progress = Mini::growingProgress();
        if progress == 1.0 { return; }
        (progress * 18.0).floor() as i32
    };
    let mut kept = AGE.borrow_mut();
    if (kept.0, kept.1) != (age, loc::epoch()) { *kept = (age, loc::epoch(), format!("<color=#FAD934FF>{}</color>", trf("uts.multimodifiers.age_suffix", &[&age])).encode_utf16().collect()); }
    out.extend_from_slice(&kept.2);
}

// ---- kills
patch_tor! { KILL_MINI = Helpers::M_checkMuderAttempt, (killer: PlayerControl, target: PlayerControl, no_rewind: bool, no_blank: bool, dead_killer: bool, no_medic: bool) -> (result: Attempt);
    postfix { if result == Attempt::PerformKill && young(target) { result = Attempt::SuppressKill; } }
}
// TOR leaves its young Mini out of the targets of the Impostors: the extra ones with it.
patch_tor! { TARGETS = Targets::M_setTarget, (crew_only: bool, vents: bool, not: List_PlayerControl, from: PlayerControl) -> (result: PlayerControl);
    prefix {
        if S.minis.borrow().is_empty() || not.is_null() || !Mini::mini().alive() || Mini::isGrownUp() || !not.contains(&Mini::mini()) { return Run; }
        let ids = S.minis.borrow().clone();
        for p in ids.into_iter().filter_map(now::player) { if extra_mini(p) && !not.contains(&p) { not.add(&p); } }
        Run
    }
}
const RPC: u8 = 245;
fn break_armor(id: u8) { rpc::send_dual(RPC, RPC, |w| for b in [0, id] { w.Write_Byte(b) }); put(&S.broken, id); }
fn receive(r: MessageReader, from: PlayerControl) {
    if r.ReadByte() != 0 { return; }
    let id = r.ReadByte();
    if extra_armored(id) && ports::armor_attempt(from, id) { put(&S.broken, id); }
}
on_load! { rpc::register(RPC, receive); rpc::register_legacy(RPC, receive); }
patch_tor! { ARMOR = Helpers::M_checkArmored, (target: PlayerControl, breaks: bool, shows: bool, counts: bool) -> (result: bool);
    postfix {
        if result || !counts || !target.alive() || !whole_armor(target.PlayerId()) || ports::armor_self_check() { return; }
        if breaks { break_armor(target.PlayerId()); }
        if shows { target.ShowFailedMurder(); }
        result = true;
    }
}
// What TOR's own question for the armor leaves out: the Sheriff shoots an armored Spy who may die to him.
patch_tor! { KILL_ARMORED = Helpers::M_checkMuderAttempt, (killer: PlayerControl, target: PlayerControl, no_rewind: bool, no_blank: bool, dead_killer: bool, no_medic: bool) -> (result: Attempt);
    postfix @LOW {
        if result != Attempt::PerformKill && result != Attempt::DelayVampireKill || !killer.alive() || !target.alive() || killer.same(target) { return; }
        if !whole_armor(target.PlayerId()) || !counts_as_attempt(killer, target) { return; }
        break_armor(target.PlayerId());
        if is_me(killer) { target.ShowFailedMurder(); }
        result = Attempt::BlankKill;
    }
}
fn counts_as_attempt(killer: PlayerControl, target: PlayerControl) -> bool {
    !is(Sheriff::sheriff(), killer.PlayerId()) || Sheriff::canKillNeutrals() && Helpers::isEvil(target) || Helpers::isKiller(target) || Sheriff::spyCanDieToSheriff() && target.same(Spy::spy())
}

// ---- an extra Mini as Impostor has TOR's cooldown for the Mini, and one that is voted out young ends the game
fn mini_cooldown(me: PlayerControl) {
    me.SetKillTimer(GameOptionsManager::Instance().currentNormalGameOptions().KillCooldown() * if Mini::isGrownUp() { 0.66 } else { 2.0 });
}
patch! { MURDER = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, flags: MurderResultFlags);
    postfix { if is_me(this) && extra_mini(this) && now::dead(target) && impostor(this) { mini_cooldown(this); } }
}
pub fn exiled(p: PlayerControl) {
    if young(p) && !prosecutor_wins(p.PlayerId()) && !impostor(p) && !neutral(p) {
        Mini::set_triggerMiniLose(true);
        S.loser.set(Some(p.PlayerId()));
    }
    if let Some(me) = now::me().filter(|me| extra_mini(*me) && impostor(*me) && !now::dead(*me)) { mini_cooldown(me); }
}
/// TOR would show its own Mini as the one who was voted out.
pub fn winners() {
    let Some(id) = S.loser.take() else { return };
    if OnGameEndPatch::gameOverReason().0 != tor::CustomGameOverReason::MiniLose.0 { return; }
    let Some(d) = now::player(id).and_then(now::data) else { return };
    set_winners(&[d]);
    AdditionalTempData::set_winCondition(WinCondition::MiniLose);
    rlog!("[MultiModifiers] Mini lose names the exiled extra Mini {}.", d.PlayerName());
}
