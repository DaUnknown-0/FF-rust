//! Package `guards` of TOR - Forgotten Fixes: what keeps The Other Roles from breaking a round, from leaking and from doing the same
//! work in every frame. No options.
#![allow(non_upper_case_globals)]
mod bridges;
mod cameras;
mod crash_guards;
mod decon_diag;
mod hud_update_guard;
mod leak_fixes;
mod lobby_fixes;
mod lobby_leak_guard;
mod map_icons;
mod null_guards;
mod perf_fixes;
mod submerged_fixes;

use ff_base::prelude::*;
use tor::RPCProcedure;

/// One part failing must not keep the others from running.
fn each(parts: &[fn()]) { for f in parts { if let Err(e) = guard(f) { error!("[Guards] {e}"); } } }

/// Nobody needs these .NET patches in the main menu, and each costs some milliseconds of the start.
static READY: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
fn ready() -> bool { READY.get() }
fn late() {
    if READY.replace(true) { return; }
    host::batch(true);
    for p in [
        &crash_guards::CUFFED_AGAIN, &crash_guards::NO_METER, &null_guards::REPORT, &perf_fixes::SHOW_HOST, &hud_update_guard::UPDATE,
        &submerged_fixes::OXYGEN_REPAIR, &submerged_fixes::DESTROYED,
    ] { p.install(); }
    host::batch(false);
}

patch! { HUD = HudManager::M_Start, (this: HudManager); prefix @FIRST { late(); Run } }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str);
    prefix @FIRST { late(); Run }
    postfix { each(&[perf_fixes::forget_host, bridges::release]); }
}
patch_tor! { RESET = RPCProcedure::M_resetVariables, ();
    prefix { each(&[leak_fixes::clear_leftovers, lobby_fixes::forget, crash_guards::hide_missing_keys]); Run }
    postfix { each(&[leak_fixes::forget_danger_meter, perf_fixes::forget_host, crash_guards::prop_hunt_begins]); }
    finalizer |e| { crash_guards::show_keys(); false }
}
patch! { OVER = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); prefix @LAST { each(&[null_guards::lone_sidekick_wins, perf_fixes::release_listeners]); Run } }

every_frame! { TICK @8; {
    if now::in_round() { each(&[lobby_leak_guard::in_round, lobby_fixes::in_round]); } else { lobby_leak_guard::outside(); }
} }
