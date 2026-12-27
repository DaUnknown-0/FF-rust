//! Package fixes of TOR - Forgotten Fixes: bugs of The Other Roles itself. No options: every part turns a crash or a stuck
//! state into what TOR means to do.
#![allow(non_upper_case_globals)]
mod bombs;
mod buttons;
mod chat_commands;
mod companion_roles;
mod dotnet;
mod draft;
mod exile;
mod hats;
mod lobby;
mod meetings;
mod prop_hunt;
mod roles;
mod round_end;
pub mod rpc_boundary;
mod rpc_rules;
mod sight;
mod swapper;
mod texts;
mod updater;
mod vents;

use ff_base::prelude::*;
use tor::{CustomButton, RPCProcedure};

/// One part failing must not keep the others from running.
fn each(parts: &[fn()]) { for f in parts { if let Err(e) = guard(f) { error!("[TorFixes] {e}"); } } }

static HITS: MainCell<RefCell<Vec<(&'static str, u32)>>> = MainCell::new(RefCell::new(Vec::new()));
/// A repair happened. Some can come every frame: the first three are logged, then every hundredth.
fn repaired(id: &'static str, what: &str) {
    let mut hits = HITS.borrow_mut();
    let i = hits.iter().position(|h| h.0 == id).unwrap_or_else(|| { hits.push((id, 0)); hits.len() - 1 });
    hits[i].1 += 1;
    let n = hits[i].1;
    if n <= 3 || n % 100 == 0 { warning!("[TorFixes/{id}] {what} (hit #{n})"); }
}
/// The same for an exception of TOR that ends here.
fn swallowed(id: &'static str, what: &str, e: Option<&str>) -> bool {
    if let Some(e) = e { repaired(id, &format!("{what} threw, swallowed: {}", e.lines().next().unwrap_or(""))); }
    true
}

// ---------------------------------------------------------------------------------------------- the moments of a round

fn clear_counts() { ports::clear_round_counts(); ports::reset_shield_notices(); }
patch! { ROUND = ShipStatus::M_Start, (this: ShipStatus); prefix @FIRST { each(&[clear_counts, exile::round_starts]); Run } }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { each(&[clear_counts, exile::forget, lobby::joined]); } }
patch! { OVER = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult);
    prefix { exile::forget(); Run }
    postfix @LAST { each(&[round_end::mark_who_left, round_end::clear_triggers, clear_counts]); }
}
patch_tor! { RESET = RPCProcedure::M_resetVariables, (); prefix { each(&[draft::cleanup, texts::clear_messages]); Run } }
patch! { HUD_GONE = HudManager::M_OnDestroy, (this: HudManager); prefix { texts::clear_messages(); Run } }
patch_tor! { MEETING_ENDED = CustomButton::M_MeetingEndedUpdate, ();
    prefix { if !tor::Yoyo::markStaysOverMeeting() { roles::cancel_yoyo(); } Run }
    postfix { let rooms = tor::Snitch::playerRoomMap(); if !rooms.is_null() { rooms.clear(); } }
}
