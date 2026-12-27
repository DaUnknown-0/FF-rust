//! Package shields of TOR - Forgotten Fixes.
#![allow(non_upper_case_globals)]
mod anti_start_kill;
mod death_time_history;
mod early_death_shield;
mod early_death_shield_ui;
mod ff_kill_check_guard;
mod kill_gate;
mod newcomer_shield;
mod sheriff_hard_proof;
mod shield;
mod shield_notice;
mod uts_attack_rules;
mod uts_shield_outlines;
pub mod window;

use ff_base::prelude::*;

/// Call it once, where the C# mod creates the options of its shields.
/// For other mods: 0 newcomer shield, 1 anti start kill, 2 early death shield.
pub fn protects(shield: i32, id: u8) -> bool { [&newcomer_shield::LIST, &anti_start_kill::LIST, &early_death_shield::LIST].get(shield as usize).is_some_and(|l| l.has(id)) }

pub fn create_options() {
    newcomer_shield::create_options();
    anti_start_kill::create_options();
    sheriff_hard_proof::create_options();
    early_death_shield::create_options();
}

/// Mathf.RoundToInt
fn round(x: f32) -> i32 { x.round_ties_even() as i32 }
/// Hide N Seek and Prop Hunt: hunting is the game there, and no meeting would ever end a shield.
fn chase_mode() -> bool { tor::HideNSeek::isHideNSeekGM() || tor::PropHunt::isPropHuntGM() }
fn living(p: PlayerControl) -> bool { now::data(p).is_some_and(|d| !d.IsDead() && !d.Disconnected()) }
/// A line in our own chat window.
fn tell_me(text: &str) {
    if let (Some(me), Some(chat)) = (now::me(), now::hud().and_then(|h| h.Chat().live())) { chat.AddChat(me, text, true); }
}
/// One part failing must not keep the others from running.
fn each(parts: &[fn()]) { for f in parts { if let Err(e) = guard(f) { error!("[Shields] {e}"); } } }

// ---------------------------------------------------------------------------------------------- the moments of a round

static NEXT: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
/// Something was changed in a panel: do not wait for the next half second.
fn tick_now() { NEXT.set(0.0) }
every_frame! { HALF_SECOND @8; {
    let t = engine::real_time();
    if t < NEXT.get() { return; }
    NEXT.set(t + 0.5);
    if now::client().is_none() { return; }
    each(&[newcomer_shield::tick, early_death_shield::tick, early_death_shield_ui::tick, window::tick]);
} }
// First of all prefixes: nothing that fails later can keep it from running.
patch! { INTRO_OVER = IntroCutscene::M_OnDestroy, (this: IntroCutscene); prefix @FIRST {
    for s in [&newcomer_shield::START, &anti_start_kill::START, &early_death_shield::START] { s.intro_is_over(); }
    each(&[death_time_history::intro_over, sheriff_hard_proof::round_starts]);
    Run
} }
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); postfix {
    each(&[anti_start_kill::meeting_starts, early_death_shield::meeting_starts, newcomer_shield::meeting_starts, sheriff_hard_proof::meeting_starts]);
} }
fn new_round() { each(&[kill_gate::reset, newcomer_shield::reset, anti_start_kill::reset, early_death_shield::reset, sheriff_hard_proof::reset, uts_shield_outlines::reset]) }
patch_tor! { RESET = tor::RPCProcedure::M_resetVariables, (); postfix { new_round(); } }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix {
    new_round();
    each(&[newcomer_shield::new_lobby, early_death_shield_ui::new_lobby, window::close]);
} }

provide! {
    newcomer_shielded = |id| newcomer_shield::LIST.has(id);
    newcomer_shield = newcomer_shield::state;
    early_death_shielded = |id| early_death_shield::LIST.has(id);
    early_death_shield = early_death_shield::state;
    ensure_kill_check = ff_kill_check_guard::ensure;
    attack_rule = uts_attack_rules::evaluate;
    reset_shield_notices = shield_notice::reset;
}
