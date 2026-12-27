//! The role draft: no dead lock when somebody leaves, no timer left over from a draft that broke off, and the team on the intro.
use crate::repaired;
use ff_base::prelude::*;
use tor::{CustomOptionHolder, Helpers, RoleDraft, RoleInfo, SoundEffectsManager, Spy};

struct State { ran: Cell<bool>, empty: Cell<f32>, timer: Cell<f32>, still: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { ran: Cell::new(false), empty: Cell::new(0.0), timer: Cell::new(0.0), still: Cell::new(0.0) });

pub fn cleanup() {
    S.ran.set(false);
    RoleDraft::set_isRunning(false);
    RoleDraft::pickOrder().clear();
    RoleDraft::alreadyPicked().clear();
    RoleDraft::set_picked(false);
    RoleDraft::set_timer(0.0);
    let buttons = RoleDraft::buttons();
    for b in buttons.to_vec().into_iter().filter_map(|b| b.live()) {
        if let Some(p) = b.get::<PassiveButton>().live() { p.OnClick().RemoveAllListeners(); }
        UObject::Destroy(b.gameObject());
    }
    buttons.clear();
    SoundEffectsManager::stop("draft");
}
fn here(id: u8) -> bool { now::player(id).and_then(now::data).is_some_and(|d| !d.Disconnected()) }

every_frame! { WATCH @8; {
    if !now::started() || !RoleDraft::isRunning() {
        S.empty.set(0.0);
        if S.ran.get() { cleanup(); }
        return;
    }
    stay();
    S.ran.set(true);
    let order = RoleDraft::pickOrder();
    if order.len() == 0 {
        S.still.set(0.0);
        S.empty.set(S.empty.get() + engine::delta_time());
        if S.empty.get() > 20.0 {
            S.empty.set(0.0);
            repaired("A9", "draft: isRunning was stuck with an empty pickOrder, ended");
            cleanup();
        }
        return;
    }
    S.empty.set(0.0);
    for (i, id) in order.to_vec().into_iter().enumerate().rev().filter(|(_, id)| !here(*id)) {
        warning!("[TorFixes/A9] draft: removed disconnected player id {id} from pickOrder (position {i}), without this every client without the fix soft-locks.");
        order.remove_at(i);
    }
    // TOR's timer counts every frame of a pick: when it stands, an exception has ended the coroutine
    let timer = RoleDraft::timer();
    let moving = S.timer.replace(timer) != timer || engine::delta_time() == 0.0;
    S.still.set(if moving { 0.0 } else { S.still.get() + engine::delta_time() });
    if S.still.get() > 2.0 { S.still.set(0.0); repaired("TOR-005", "draft: the coroutine has died, cleaned up"); cleanup(); }
} }

patch_tor! { PICK = RoleDraft::M_receivePick, (player: u8, role: u8); prefix {
    if here(player) && RoleInfo::allRoleInfos().to_vec().iter().any(|r| r.roleId().0 as u8 == role && !r.isModifier()) { Run } else { Skip }
} }

fn is_impostor(p: PlayerControl) -> bool { now::data(p).and_then(|d| d.Role().live()).is_some_and(|r| r.IsImpostor()) }
// Who stands on the team screen. TOR hides the other Impostors whenever there may be a Spy, it means to do so only in a draft.
patch_tor! { TEAM = "TheOtherRoles.Patches.IntroPatch|setupIntroTeamIcons", (intro: IntroCutscene, team: List<PlayerControl>); prefix {
    let Some(me) = now::me().filter(|p| now::data(*p).is_some() && !team.is_null()) else { return Run };
    let show = |others: &[PlayerControl]| { team.clear(); team.add(me); for p in others { team.add(*p); } };
    let mut all = now::players();
    if RoleDraft::isEnabled() && CustomOptionHolder::spySpawnRate().getSelection() > 0 && all.iter().filter(|p| is_impostor(**p)).count() > 1 { show(&[]); return Skip; }
    if Spy::spy().alive() && is_impostor(me) {
        for i in (1..all.len()).rev() { all.swap(i, Random::Range_Int32_Int32(0, i as i32 + 1) as usize); }
        all.retain(|p| *p != me && (*p == Spy::spy() || is_impostor(*p)));
        show(&all);
    } else if Helpers::isNeutral(me) { show(&[]); }
    Skip
} }
