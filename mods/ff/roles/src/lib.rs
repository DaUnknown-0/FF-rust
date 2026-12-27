//! Package roles of Forgotten Fixes: extras, fixes and options for the roles of The Other Roles, and for the map and the vote
//! in a meeting.
#![allow(non_upper_case_globals)]
mod shared;
pub mod bomber;
pub mod draft_lawyer_conflict;
pub mod invert;
pub mod lawyer_lover_tracker;
pub mod map_language;
pub mod mayor_split_vote;
pub mod medic;
pub mod meeting_duration;
pub mod meeting_map_ping;
pub mod newcomer_meeting_protection;
pub mod sabotage_tuning;
pub mod sheriff_parity_win;
pub mod sidekick_kill_jackal;
pub mod spy;
pub mod swapper_lights_fix;
pub mod time_master_unguessable;
pub mod trapper_extras;
pub mod trapper_fixes;
pub mod trapper_limp;
pub mod trickster;
pub mod vulture_guess_eat;

/// Before the options of the package `modifiers`.
pub fn create_options() {
    sheriff_parity_win::create_options();
    il2::lap("roles sheriff_parity_win");
    vulture_guess_eat::create_options();
    il2::lap("roles vulture_guess_eat");
    meeting_duration::create_options();
    il2::lap("roles meeting_duration");
    bomber::create_options();
    il2::lap("roles bomber");
    swapper_lights_fix::create_options();
    il2::lap("roles swapper_lights_fix");
    medic::create_options();
    il2::lap("roles medic");
    sidekick_kill_jackal::create_options();
    il2::lap("roles sidekick_kill_jackal");
    spy::create_options();
    il2::lap("roles spy");
    time_master_unguessable::create_options();
    il2::lap("roles time_master_unguessable");
    trapper_limp::create_options();
    il2::lap("roles trapper_limp");
    invert::create_options();
    il2::lap("roles invert");
    trickster::create_options();
    il2::lap("roles trickster");
    trapper_extras::create_options();
    il2::lap("roles trapper_extras");
    lawyer_lover_tracker::create_options();
    il2::lap("roles lawyer_lover_tracker");
    draft_lawyer_conflict::create_options();
    il2::lap("roles draft_lawyer_conflict");
    mayor_split_vote::create_options();
    il2::lap("roles mayor_split_vote");
}
/// After LoverRevenger, TiebreakerMultiple and MultiModifiers.
pub fn create_options_late() {
    sabotage_tuning::create_options();
    meeting_map_ping::create_options();
}
