//! Up to three Jesters, each of them wins alone. TOR knows one; the host picks the extra ones among plain Crewmates. Only when
//! everybody has the mod.
use crate::shared::*;
use ff_base::prelude::*;
use tor::{AdditionalTempData, CustomGameOverReason, CustomOptionHolder, ExileControllerWrapUpPatch, Helpers, IntroPatch_SetUpRoleTextPatch, Lawyer, List_RoleInfo, Lovers, Mini, OnGameEndPatch, Pursuer, RPCProcedure, RoleDraft, RoleId, RoleInfo, TheOtherRoles_Jester as Jester, WinCondition};

static QUANTITY: Opt = Opt::new();
pub fn create_options() { quantity(&QUANTITY, 1376, Kind::Neutral, "Jester Quantity (max 3)", "uts.multijester.quantity_option", &CustomOptionHolder::jesterSpawnRate()); }
/// How many this round shall have.
fn wanted() -> usize { let n = QUANTITY.qty() as usize; if n > 1 && ports::everyone_has_mod() { n } else { 1 } }

/// What the end screen needs, read before TOR and the game clean up.
#[derive(Default)]
struct End { jesters: Vec<u8>, winner: Option<u8>, lovers: Vec<u8>, lawyer: Option<(u8, u8)> }
/// `winner`: the Jester who was voted out. `picks`: Jesters taken in the draft.
struct State { extras: RefCell<Vec<u8>>, winner: Cell<Option<u8>>, picks: Cell<usize>, end: RefCell<End> }
static S: MainCell<State> = MainCell::new(State { extras: RefCell::new(Vec::new()), winner: Cell::new(None), picks: Cell::new(0), end: RefCell::new(End { jesters: Vec::new(), winner: None, lovers: Vec::new(), lawyer: None }) });
fn extra_id(id: u8) -> bool { S.extras.borrow().contains(&id) }
fn extra(p: PlayerControl) -> bool { !S.extras.borrow().is_empty() && p.alive() && extra_id(p.PlayerId()) }
fn i_am_extra() -> bool { now::me().is_some_and(extra) }
pub fn reset() { S.extras.borrow_mut().clear(); S.winner.set(None); S.picks.set(0); }
pub fn erased(id: u8) {
    if !extra_id(id) { return; }
    S.extras.borrow_mut().retain(|e| *e != id);
    rlog!("[MultiJester] extra Jester {id} was erased.");
}

// ---- who gets it
pub fn assign() {
    if !now::am_host() || !now::normal_tor_game() || CustomOptionHolder::isDraftMode().getBool() { return; }
    let want = wanted();
    if want <= 1 || !Jester::jester().alive() { return; }
    let mut free: Vec<u8> = now::players().into_iter().filter(|p| plain_crewmate(*p)).map(|p| p.PlayerId()).collect();
    if free.is_empty() { info!("[MultiJester] quantity {want} requested, but no plain crewmate left to promote."); return; }
    let ids: Vec<u8> = (0..(want - 1).min(free.len())).map(|_| free.swap_remove(random(free.len()))).collect();
    if let Err(e) = guard(|| rpc::send(RPC, |w| { w.Write_Byte(ids.len() as u8); for id in &ids { w.Write_Byte(*id); } })) { error!("[MultiJester] broadcast failed: {e}"); }
    let n = ids.len();
    apply(ids);
    rlog!("[MultiJester] {n} extra Jester(s) assigned (quantity {want}, TOR's Jester is {}).", people::name(Jester::jester()));
}
fn plain_crewmate(p: PlayerControl) -> bool {
    guard(|| {
        if gone(p) || impostor(p) || Lawyer::isProsecutor() && is(Lawyer::target(), p.PlayerId()) { return false; }
        let roles = RoleInfo::getRoleInfoForPlayer(p, false);
        roles.len() == 1 && roles.get(0).same(&RoleInfo::crewmate())
    }).unwrap_or(false)
}
const RPC: u8 = 243;
on_load! { rpc::register(RPC, receive); }
fn receive(r: MessageReader, from: PlayerControl) {
    let ids: Vec<u8> = (0..r.ReadByte()).map(|_| r.ReadByte()).collect();
    if net::require_host(from, "MultiJester.Assign") { apply(ids); }
}
fn apply(ids: Vec<u8>) {
    rlog!("[MultiJester] extra Jesters = {ids:?}.");
    *S.extras.borrow_mut() = ids;
    intro_card();
}
/// The role on the intro card, in case it was already written when the message came.
fn intro_card() {
    if !i_am_extra() { return; }
    let Some(intro) = now::intro_object() else { return };
    let (role, gray) = (RoleInfo::jester(), Color::from(Color32 { r: 76, g: 84, b: 78, a: 255 }));
    let write = |t: TextMeshPro, text: Str, c: Color| if t.alive() { t.set_text(text); t.set_color(c); };
    write(intro.RoleText(), role.name(), role.color());
    write(intro.RoleBlurbText(), role.introDescription(), role.color());
    write(intro.TeamTitle(), Str::new("Neutral"), gray);
    if let Some(m) = intro.BackgroundBar().live().and_then(|b| b.material().live()) { m.set_color(gray); }
    info!("[MultiJester] local intro role card re-stamped as Jester.");
}
patch_tor! { ROLE_TEXTS = IntroPatch_SetUpRoleTextPatch::M_SetRoleTexts, (intro: IntroCutscene); postfix { intro_card(); } }

// In the draft everybody picks: the second and third Jester become extra ones, and the role stays on offer until then.
patch_tor! { DRAFT_ROLE = RPCProcedure::M_setRole, (role: u8, player: u8);
    prefix {
        if role != RoleId::Jester.0 as u8 || !RoleDraft::isRunning() { return Run; }
        let want = wanted();
        if want <= 1 { return Run; }
        if !Jester::jester().alive() { S.picks.set(1); return Run; }
        if is(Jester::jester(), player) || S.picks.get() >= want { return Run; }
        S.picks.set(S.picks.get() + 1);
        if !extra_id(player) { S.extras.borrow_mut().push(player); }
        rlog!("[MultiJester] draft pick {}/{want}: player {player} is an extra Jester.", S.picks.get());
        if let Err(e) = guard(intro_card) { warning!("[MultiJester] intro card: {e}"); }
        Skip
    }
}
patch_tor! { DRAFT_PICK = RoleDraft::M_receivePick, (player: u8, role: u8);
    postfix {
        const JESTER: u8 = RoleId::Jester.0 as u8;
        if role != JESTER || !RoleDraft::isRunning() { return; }
        let want = wanted();
        if want <= 1 || S.picks.get() >= want { return; }
        let picked = RoleDraft::alreadyPicked();
        // the Sidekick is never on offer, so it can stand for the pick
        if let Some(i) = picked.to_vec().iter().rposition(|r| *r == JESTER) { picked.set(i, &(RoleId::Sidekick.0 as u8)); }
    }
}

// ---- what a Jester is
pub fn role_info(id: u8, roles: &List_RoleInfo) {
    if !extra_id(id) { return; }
    roles.remove(&RoleInfo::crewmate());
    let j = RoleInfo::jester();
    if !roles.contains(&j) { roles.add(&j); }
}
patch_tor! { FAKE_TASKS = Helpers::M_hasFakeTasks, (p: PlayerControl) -> (result: bool); postfix { result = result || extra(p); } }
patch_tor! { VISION = Helpers::M_hasImpVision, (p: NetworkedPlayerInfo) -> (result: bool); postfix { if !result && p.alive() && Jester::hasImpostorVision() { result = extra_id(p.PlayerId()); } } }
patch_tor! { KILLER = Helpers::M_isKiller, (p: PlayerControl) -> (result: bool); postfix { result = result && !extra(p); } }
patch! { EMERGENCY = EmergencyMinigame::M_Update, (this: EmergencyMinigame);
    postfix @LOW {
        if Jester::canCallEmergency() || !i_am_extra() { return; }
        this.StatusText().set_text(tr("uts.multijester.no_emergency"));
        this.NumberText().set_text("");
        this.ClosedLid().gameObject().SetActive(true);
        this.OpenLid().gameObject().SetActive(false);
        this.set_ButtonActive(false);
    }
}

// ---- the win
/// No "x impostors remain" for them, as for TOR's Jester.
pub fn exiled_extra(c: ExileController) -> bool { let i = c.initData(); !i.is_null() && i.networkedPlayer().live().is_some_and(|d| extra(d.Object())) }
patch_tor! { EXILED = ExileControllerWrapUpPatch::M_WrapUpPostfix, (p: PlayerControl);
    postfix {
        if !p.alive() { return; }
        let (id, extra) = (p.PlayerId(), extra(p));
        if extra || is(Jester::jester(), id) { S.winner.set(Some(id)); }
        if !extra || is(Mini::mini(), id) && !Mini::isGrownUp() && !neutral(p) || prosecutor_wins(id) { return; }
        Jester::set_triggerJesterWin(true);
        rlog!("[MultiJester] extra Jester {} was exiled - Jester win.", people::name(p));
    }
}
pub fn keep_for_the_end(end: EndGameResult) {
    let id = |p: PlayerControl| p.live().map(|p| p.PlayerId());
    let reason = end.GameOverReason();
    let lovers_win = Lovers::existingAndAlive() && (reason.0 == CustomGameOverReason::LoversWin.0 || GameManager::Instance().DidHumansWin(reason) && !Lovers::existingWithKiller());
    let bonus = !Lawyer::isProsecutor() && !Pursuer::notAckedExiled();
    let e = End {
        jesters: S.extras.borrow().clone(),
        winner: S.winner.get(),
        lovers: if lovers_win { [id(Lovers::lover1()), id(Lovers::lover2())].into_iter().flatten().collect() } else { Vec::new() },
        lawyer: id(Lawyer::lawyer()).zip(id(Lawyer::target())).filter(|_| bonus),
    };
    *S.end.borrow_mut() = e;
}
pub fn winners() {
    let e = S.end.take();
    if e.jesters.is_empty() { return; }
    let data = |id: u8| now::player(id).and_then(now::data);
    if OnGameEndPatch::gameOverReason().0 == CustomGameOverReason::JesterWin.0 {
        let Some((id, winner)) = e.winner.and_then(|id| Some((id, data(id)?))) else { return };
        // the Lawyer of the Jester who won wins as well
        let lawyer = e.lawyer.filter(|(lawyer, target)| *target == id && *lawyer != id).and_then(|l| data(l.0));
        AdditionalTempData::set_winCondition(WinCondition::JesterWin);
        set_winners(&[Some(winner), lawyer].into_iter().flatten().collect::<Vec<_>>());
        if lawyer.is_some() { AdditionalTempData::additionalWinConditions().add(&WinCondition::AdditionalLawyerBonusWin); }
        info!("[MultiJester] sole winner: {}.", winner.PlayerName());
        return;
    }
    // Crewmates win: the game counts the extra Jesters among them
    let names: Vec<Str> = e.jesters.iter().filter(|id| !e.lovers.contains(id)).filter_map(|id| data(*id)).map(|d| d.PlayerName()).collect();
    let w = EndGameResult::CachedWinners();
    for i in (0..w.len()).rev() { let c = w.get(i); if !c.is_null() && names.iter().any(|n| n.units() == c.PlayerName().units()) { w.remove_at(i); } }
}
