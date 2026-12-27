//! Package modifiers of Forgotten Fixes: the Revenger, several holders of a single modifier, several Jesters, real modifier
//! chances, a random number of impostors, and the Snitch's reveal.
#![allow(non_upper_case_globals)]
mod shared;
pub mod impostor_count_range;
pub mod lover_revenger;
pub mod multi_jester;
pub mod multi_modifiers;
pub mod snitch_logic;
pub mod tiebreaker_multiple;
pub mod true_modifier_chances;

/// Right after `ff_roles::create_options()`.
pub fn create_options() {
    lover_revenger::create_options();
    tiebreaker_multiple::create_options();
    multi_modifiers::create_options();
}
/// After SabotageTuning, MeetingMapPing and VoteHistory.
pub fn create_options_late() {
    impostor_count_range::create_options();
    true_modifier_chances::create_options();
    multi_jester::create_options();
}
