//! Somebody dies while the Swapper chooses: TOR reads its arrays of the last meeting and gives back too many charges.
use crate::repaired;
use ff_base::prelude::*;
use tor::{MeetingHudPatch, Swapper};

const NOBODY: u8 = 255;
patch_tor! { CHECK = MeetingHudPatch::M_swapperCheckAndReturnSwap, (meeting: MeetingHud, dying: u8); state (allowed: Option<i32>);
    prefix {
        let (a, b) = (Swapper::playerId1(), Swapper::playerId2());
        let confirmed = a != NOBODY && b != NOBODY && (dying == a || dying == b);
        allowed = Some(Swapper::charges() + confirmed as i32);
        if !meeting.alive() || !Swapper::swapper().alive() || meeting.state() == MeetingHud_VoteStates::Results || now::me() != Swapper::swapper().live() { return Run; }
        let n = meeting.playerStates().len();
        if MeetingHudPatch::selections().len() == n && MeetingHudPatch::renderers().len() >= n && MeetingHudPatch::swapperButtonList().len() >= n { return Run; }
        if dying == a || dying == b { Swapper::set_playerId1(NOBODY); Swapper::set_playerId2(NOBODY); }
        repaired("A10", "swapper meeting arrays missing or stale, the swap was reset without them");
        Skip
    }
    postfix {
        let Some(allowed) = allowed.filter(|a| Swapper::charges() > *a) else { return };
        repaired("H8", &format!("swap refund gave {} charges, clamped to {allowed}", Swapper::charges()));
        Swapper::set_charges(allowed);
        if let Some(label) = MeetingHudPatch::meetingExtraButtonText().live() { label.set_text(&format!("Swaps: {allowed}")); }
    }
}
