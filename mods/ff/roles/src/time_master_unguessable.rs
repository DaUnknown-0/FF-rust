//! In the meeting after the shield of the Time Master saved somebody, he cannot be guessed.
use crate::shared::*;
use ff_base::prelude::*;
use tor::{CustomOptionHolder, MeetingHudPatch, RPCProcedure, RoleId, RoleInfo, TimeMaster};

pub static ON: Opt = Opt::new();
static SAVED: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
pub fn create_options() {
    ON.on_off(1260, Kind::Crewmate, "Time Master Unguessable In The Meeting After A Saved Kill", false, With { parent: Some(&CustomOptionHolder::timeMasterSpawnRate()), ..With::NONE });
    ON.title("uts.timemasterunguessable.option_name");
    place_after(&CustomOptionHolder::timeMasterShieldDuration(), &[&ON]);
}
fn active() -> bool { SAVED.get() && ON.bool() }

patch_tor! { REWIND = RPCProcedure::M_timeMasterRewindTime, (); postfix { SAVED.set(true); } }
patch_tor! { RESET = RPCProcedure::M_resetVariables, (); postfix { SAVED.set(false); } }
patch! { CLOSE = MeetingHud::M_Close, (this: MeetingHud); postfix { SAVED.set(false); } }
patch! { INTRO = IntroCutscene::M_OnDestroy, (this: IntroCutscene); postfix { SAVED.set(false); } }

// the list of roles to choose from is made while this runs
patch_tor! { GRID = MeetingHudPatch::M_guesserOnClick, (target: i32, meeting: MeetingHud);
    state (taken: Option<(usize, RoleInfo)>);
    prefix {
        if !active() { return Run; }
        let list = RoleInfo::allRoleInfos();
        taken = list.to_vec().into_iter().enumerate().find(|(_, r)| !r.is_null() && r.roleId() == RoleId::TimeMaster);
        if let Some((i, _)) = &taken { list.remove_at(*i); }
        Run
    }
    finalizer |_e| {
        if let Some((i, role)) = &taken { let list = RoleInfo::allRoleInfos(); list.insert((*i).min(list.len()), role); }
        false
    }
}
patch_tor! { SHOT = RPCProcedure::M_guesserShoot, (killer: u8, dying: u8, guessed: u8, role: u8);
    prefix {
        let him = TimeMaster::timeMaster();
        if active() && role == RoleId::TimeMaster.0 as u8 && him.alive() && him.PlayerId() == dying && ports::everyone_has_mod() { return Skip; }
        Run
    }
}
