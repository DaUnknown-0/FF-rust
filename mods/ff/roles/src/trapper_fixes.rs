//! Two holes in TOR's Trapper: a trap that caught somebody who left freezes the next meeting, and a Trapper by shift starts
//! with the wrong charges.
use crate::{shared::*, trapper_extras, trapper_limp};
use ff_base::prelude::*;
use il2::host::Managed;
use tor::{MeetingHudPatch_StartMeetingPatch, RPCProcedure, RoleInfo, TasksHandler, Trap, Trapper};

patch! { MEETING = PlayerControl::M_StartMeeting, (this: PlayerControl, target: NetworkedPlayerInfo);
    prefix @FIRST {
        let here: Vec<u8> = now::players().iter().map(|p| p.PlayerId()).collect();
        let mut gone = 0;
        for list in Trap::traps().to_vec().iter().filter(|t| !t.is_null()).map(|t| t.trappedPlayer()).filter(|l| !l.is_null()) {
            for (i, id) in list.to_vec().iter().enumerate().rev() { if !here.contains(id) { list.remove_at(i); gone += 1; } }
        }
        let map = Trap::trapPlayerIdMap();
        for (id, _) in map.to_vec() { if !here.contains(&id) { map.remove(&id); } }
        if gone > 0 { info!("[TrapperMeetingCrash] dropped {gone} trapped id(s) of players who left - this would have frozen the meeting for every ghost."); }
        Run
    }
}
// whatever else goes wrong in TOR's part: the meeting starts
patch_tor! { ARMOR = MeetingHudPatch_StartMeetingPatch::M_Prefix, (this: PlayerControl, target: NetworkedPlayerInfo);
    finalizer |e| {
        if let Some(e) = e { error!("[TrapperMeetingCrash] TOR's StartMeeting prefix threw - suppressed so the meeting still starts. Root cause: {e}"); }
        true
    }
}
patch_tor! { ROLES = RoleInfo::M_GetRolesString, (p: PlayerControl, colors: bool, modifiers: bool, no_ghost_info: bool) -> (text: Str);
    prefix @FIRST { if now::data(p).is_none() { text = Str::new(""); return Skip; } Run }
}

fn trapper_id() -> Option<u8> { Trapper::trapper().live().map(|p| p.PlayerId()) }
patch_tor! { SHIFT = RPCProcedure::M_shifterShift, (target: u8);
    state (before: (bool, Option<u8>));
    prefix { before = (is_me(Trapper::trapper()), trapper_id()); Run }
    postfix {
        let (was_me, was) = before;
        let me = is_me(Trapper::trapper());
        if me != was_me || trapper_id() != was { trapper_limp::reset_self_limp(); }
        if was_me && !me && now::my_data().is_some_and(|d| !d.IsDead()) { trapper_extras::set_traps_visible(false); }
        if !me || was_me { return; }
        trapper_extras::set_traps_visible(true);
        let Some(data) = now::data(Trapper::trapper()) else { return };
        Trapper::set_charges(Trapper::charges().max(Trapper::maxCharges() / 2));
        let done = thunk!("get|System.Tuple{int,int}|Item1" => i32, &TasksHandler::taskInfo(data) => &Managed);
        Trapper::set_rechargedTasks(done + Trapper::rechargeTasksNumber());
        info!("[TrapperShiftCharges] Local player became Trapper via shift; charges set to {}, recharge threshold rebased to {}.", Trapper::charges(), Trapper::rechargedTasks());
    }
}
