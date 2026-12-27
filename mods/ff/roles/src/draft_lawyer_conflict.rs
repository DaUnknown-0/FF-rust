//! Role draft: when Lawyer or Prosecutor is taken, the other one can no longer be a role of its own. The host chooses what the
//! one who picks it gets.
use crate::{lawyer_lover_tracker::LAWYER_MEETING, shared::place_after};
use ff_base::prelude::*;
use tor::{CustomGamemodes, CustomOption, CustomOptionHolder, CustomRPC, HandleGuesser, RPCProcedure, RoleDraft, RoleId, RoleInfo, TORMapOptions};

static MODE: Opt = Opt::new();
/// The other one is not offered, any other role on the buttons, Crewmate who is also a Guesser.
const HIDE: i32 = 0;
const GUESSER: i32 = 2;
pub fn create_options() {
    MODE.choice(1284, Kind::Neutral, "Draft: Lawyer/Prosecutor Already Picked", &["Not Offered", "Random Other Role", "Crewmate + Guesser"], With { parent: Some(&CustomOptionHolder::lawyerSpawnRate()), ..With::NONE });
    MODE.title("uts.draftlawyer.option");
    MODE.values(&["uts.draftlawyer.mode_hide", "uts.draftlawyer.mode_random", "uts.draftlawyer.mode_guesser"]);
    place_after(LAWYER_MEETING.opt(), &[&MODE]);
}
// sent by older builds, which this one still has to understand
on_load! { rpc::register(236, |_, _| {}); }

/// `held`: what the chance for the Prosecutor really is, while the draft sees another one. `grants`: who becomes a Guesser.
struct State { held: Cell<Option<i32>>, grants: RefCell<Vec<u8>> }
static S: MainCell<State> = MainCell::new(State { held: Cell::new(None), grants: RefCell::new(Vec::new()) });
/// In a draft: which of the two is taken, and which one is not.
fn taken() -> Option<(RoleId, RoleId)> {
    if !RoleDraft::isRunning() { return None; }
    let picked = RoleDraft::alreadyPicked();
    let has = |r: RoleId| picked.contains(&(r.0 as u8));
    if has(RoleId::Lawyer) { Some((RoleId::Lawyer, RoleId::Prosecutor)) } else if has(RoleId::Prosecutor) { Some((RoleId::Prosecutor, RoleId::Lawyer)) } else { None }
}
fn guesser_mode() -> bool { TORMapOptions::gameMode() == CustomGamemodes::Guesser }
/// None: the mod is off in this lobby.
fn mode() -> Option<i32> {
    if !gate::active() { return None; }
    let m = MODE.sel();
    Some(if m == GUESSER && !(guesser_mode() && ports::everyone_has_mod()) { HIDE } else { m })
}
fn name(r: RoleId) -> &'static str { if r == RoleId::Lawyer { "Lawyer" } else { "Prosecutor" } }

// TOR offers the Prosecutor when this chance says so: 0 never, 10 (100%) always
every_frame! { TICK @4; {
    if tor::RoleDraft::isRunning() { stay(); }
    match taken().filter(|_| mode() == Some(HIDE)) {
        Some((role, _)) => {
            let o = CustomOptionHolder::lawyerIsProsecutorChance();
            if S.held.get().is_none() { S.held.set(Some(o.selection())); info!("[DraftLawyer] {} taken: the other one is not offered any more.", name(role)); }
            o.set_selection(if role == RoleId::Lawyer { 0 } else { 10 });
        }
        None => release(),
    }
} }
fn release() { if let Some(v) = S.held.take() { CustomOptionHolder::lawyerIsProsecutorChance().set_selection(v); } }
fn selection_for_sync(o: &CustomOption) -> i32 { S.held.get().filter(|_| o.same(&CustomOptionHolder::lawyerIsProsecutorChance())).unwrap_or_else(|| o.selection()) }
provide! { selection_for_sync = selection_for_sync; }

patch_tor! { SEND_PICK = RoleDraft::M_sendPick, (role: u8);
    prefix {
        let Some((taken, _)) = taken().filter(|t| role == t.1.0 as u8) else { return Run };
        let Some(m) = mode().filter(|m| *m != GUESSER) else { return Run };
        role = another().0 as u8;
        rlog!("[DraftLawyer] pick {} while {} is taken (mode {m}): now {}.", name(if taken == RoleId::Lawyer { RoleId::Prosecutor } else { RoleId::Lawyer }), name(taken), role_name(RoleId(role as i32)));
        Run
    }
}
fn role_name(r: RoleId) -> String { RoleInfo::allRoleInfos().to_vec().iter().find(|i| i.roleId() == r).map_or_else(|| r.0.to_string(), |i| i.name().to_string()) }
/// One of the other roles that stand on the buttons.
fn another() -> RoleId {
    let all: Vec<(String, RoleId)> = RoleInfo::allRoleInfos().to_vec().iter().filter(|i| !i.name().is_null()).map(|i| (i.name().to_string().replace(' ', "\n"), i.roleId())).collect();
    let (mut shown, mut known): (Vec<usize>, bool) = (Vec::new(), false);
    for b in RoleDraft::buttons().to_vec().into_iter().filter(|b| b.alive()) {
        let Some(holder) = b.transform().Find("textHolder").live() else { continue };
        let Some(t) = holder.get::<TextMeshPro>().live() else { continue };
        let text = t.text().to_string();
        let Some(i) = all.iter().position(|r| r.0 == text) else { continue };
        known = true;
        if all[i].1 != RoleId::Lawyer && all[i].1 != RoleId::Prosecutor && !shown.contains(&i) { shown.push(i); }
    }
    if shown.is_empty() {
        info!("[DraftLawyer] {}. Ersatz: Crewmate.", if known { "Keine andere angebotene Rolle" } else { "Rollentexte nicht erkannt" });
        return RoleId::Crewmate;
    }
    all[shown[Random::Range_Int32_Int32(0, shown.len() as i32) as usize]].1
}
// everybody sees the pick as Crewmate, and the host makes them a Guesser when the round starts
patch_tor! { RECEIVE_PICK = RoleDraft::M_receivePick, (player: u8, role: u8);
    prefix {
        if taken().is_none_or(|t| role != t.1.0 as u8) || mode() != Some(GUESSER) { return Run; }
        let order = RoleDraft::pickOrder();
        if order.len() == 0 || order.get(0) != player { return Run; }
        role = RoleId::Crewmate.0 as u8;
        if now::am_host() { let mut g = S.grants.borrow_mut(); if !g.contains(&player) { g.push(player); } }
        Run
    }
}
patch! { INTRO = IntroCutscene::M_OnDestroy, (this: IntroCutscene);
    postfix {
        release();
        let grants = S.grants.take();
        if grants.is_empty() || !now::am_host() || !guesser_mode() || !now::client().is_some_and(|c| c.IsGameStarted()) || !now::ship() { return; }
        for id in grants {
            let Some(p) = now::player(id) else { continue };
            let Some(d) = now::data(p).filter(|d| !d.Disconnected() && !HandleGuesser::isGuesser(id)) else { continue };
            let role = d.Role();
            if !role.alive() || role.IsImpostor() || !RoleInfo::getRoleInfoForPlayer(p, false).to_vec().iter().any(|r| r.roleId() == RoleId::Crewmate) {
                rlog!("[DraftLawyer] player {id} claimed a Guesser but is no Crewmate - not granted.");
                continue;
            }
            rpc::send_raw(CustomRPC::SetGuesserGm.0 as u8, -1, |w| w.Write_Byte(id));
            RPCProcedure::setGuesserGm(id);
            rlog!("[DraftLawyer] player {id} is a Guesser on top (Crewmate + Guesser).");
        }
    }
}
fn reset() { release(); S.grants.borrow_mut().clear(); }
patch! { JOIN = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { reset(); } }
patch! { ROUND = ShipStatus::M_Start, (this: ShipStatus); prefix { reset(); Run } }
