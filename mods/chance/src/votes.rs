//! The vote weight of a Chance: the count of the meeting, and the icons that show it.
use crate::chance;
use crate::prelude::*;
use tor::*;
use tor::TheOtherRoles_Mayor as Mayor;

/// The values of `VotedFor` that are no vote: missed, unvoted, dead.
fn is_vote(voted: u8) -> bool { !matches!(voted, 252 | 254 | 255) }
fn voter_alive(id: u8) -> bool { now::player(id).and_then(now::data).is_some_and(|d| !d.IsDead() && !d.Disconnected()) }
fn mayor_twice(id: u8) -> bool { Mayor::voteTwice() && Mayor::mayor().live().is_some_and(|m| m.PlayerId() == id) }
fn weight(id: u8) -> Option<u8> { chance::of(id).map(|v| v.votes) }

/// What a vote of weight `mult` adds to the count, which already holds `base` votes of this voter.
fn delta(mult: i32, base: i32) -> i32 { if base == 2 && mult == 1 { 0 } else { mult - base } }
/// How many icons one vote gets on the results screen.
fn icons(mult: u8, mayor: bool) -> usize {
    match mult { 0 => 0, m if mayor => (m as usize - 1).max(1), m => m as usize }
}

/// The Swapper moves the votes of two players: the added votes have to follow.
fn swapped(hud: MeetingHud, voted: u8) -> u8 {
    if !Swapper::swapper().live().and_then(now::data).is_some_and(|d| !d.IsDead()) { return voted; }
    let (a, b) = (Swapper::playerId1(), Swapper::playerId2());
    if a == 255 || b == 255 || hud.playerStates().is_null() { return voted; }
    let there = |id: u8| hud.playerStates().iter().any(|s| !s.is_null() && s.TargetPlayerId() == id);
    if !there(a) || !there(b) { return voted; }
    if voted == a { b } else if voted == b { a } else { voted }
}

patch_tor! { COUNT = MeetingHudPatch_MeetingCalculateVotesPatch::M_CalculateVotes, (hud: MeetingHud) -> (result: Dict_u8_i32); postfix {
    let meeting = hud.live().or_else(meeting_hud);
    let active = chance::is_active();
    let debug = crate::vote_logging();
    if debug { info!("[Chance] vote postfix: fired (hud={}, __0={}, active={active}, result={}).", meeting.is_some(), !hud.is_null(), !result.is_null()); }
    if result.is_null() || !active || !chance::ranges().votes_on { return; }
    let Some(meeting) = meeting.filter(|m| !m.playerStates().is_null()) else { return };
    for area in meeting.playerStates().iter() {
        if area.is_null() || !is_vote(area.VotedFor()) { continue; }
        let voter = area.TargetPlayerId();
        if !chance::is_chance(voter) || !voter_alive(voter) { continue; }
        let voted = swapped(meeting, area.VotedFor());
        let Some(mult) = weight(voter) else { continue };
        let base = if mayor_twice(voter) { 2 } else { 1 };
        let more = delta(mult as i32, base);
        let current = result.get(&voted);
        if debug { info!("[Chance] vote postfix: voter={voter} votedFor={voted} mult={mult} base={base} delta={more} before={}.", current.unwrap_or(0)); }
        if more == 0 { continue; }
        match current {
            Some(n) => { let next = (n + more).max(0); if next == 0 { result.remove(&voted); } else { result.set(&voted, &next); } }
            None if more > 0 => result.set(&voted, &more),
            None => {}
        }
    }
} }

static C_VOTER_STATE: il2::meta::ClassRef = il2::meta::ClassRef::nested(&C_MeetingHud, "VoterState\0");
/// The states once per icon; None keeps them as they are.
fn weighted(states: Arr<MeetingHud_VoterState>) -> Option<Arr<MeetingHud_VoterState>> {
    if states.is_null() || !chance::is_active() || !chance::ranges().votes_on { return None; }
    let mut out = Vec::with_capacity(states.len());
    for s in states.iter() {
        let n = match weight(s.VoterId) {
            Some(mult) if is_vote(s.VotedForId) && voter_alive(s.VoterId) => icons(mult, mayor_twice(s.VoterId)),
            _ => 1,
        };
        for _ in 0..n { out.push(s); }
    }
    if crate::vote_logging() { info!("[Chance] vote display: fired, states {} → {}.", states.len(), out.len()); }
    Some(Arr::values(C_VOTER_STATE.get(), &out))
}
// The C# TOR draws the results in a prefix of its own, which reads the states of the game: change what that prefix gets.
patch_tor! { SHOWN = MeetingHudPatch_MeetingHudPopulateVotesPatch::M_Prefix, (hud: MeetingHud, states: Arr<MeetingHud_VoterState>); when { !il2::own::active() } prefix {
    if let Some(more) = weighted(states) { states = more; }
    Run
} }
// The Rust TOR draws them in its patch of the game method, which runs after this one.
patch! { SHOWN_RUST = MeetingHud::M_PopulateResults, (this: MeetingHud, states: Arr<MeetingHud_VoterState>); when { il2::own::active() } prefix @FIRST {
    if let Some(more) = weighted(states) { states = more; }
    Run
} }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weights() {
        assert_eq!((delta(3, 1), delta(0, 1), delta(1, 1)), (2, -1, 0));
        // the Mayor already counts twice
        assert_eq!((delta(1, 2), delta(3, 2), delta(0, 2)), (0, 1, -2));
        assert_eq!((icons(0, false), icons(1, false), icons(3, false)), (0, 1, 3));
        assert_eq!((icons(0, true), icons(1, true), icons(3, true)), (0, 1, 2));
    }
}
