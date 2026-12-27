//! The vote of every meeting for the card of the replay. The count is the raw ballot; what The Other Roles makes of it (Mayor,
//! Swapper, Tiebreaker) is named below, so that the result can be followed.
use crate::host::who;
use crate::record::{What, REC};
use ff_base::prelude::*;

patch! { VOTED = MeetingHud::M_VotingComplete, (this: MeetingHud, states: Arr<MeetingHud_VoterState>, exiled: NetworkedPlayerInfo, tie: bool); prefix @FIRST {
    if REC.on.get() && !states.is_null() {
        let meeting = REC.events.borrow().iter().rposition(|e| e.kind == What::Meeting);
        if let Some(i) = meeting {
            let text = result(states, exiled, tie);
            REC.events.borrow_mut()[i].result = text;
        }
    }
    Run
} }

const DEAD: u8 = 252;
const SKIP: u8 = 253; // 254 missed, 255 not voted
#[derive(Debug, Default, PartialEq)]
struct Ballot { votes: Vec<(u8, Vec<u8>)>, skips: Vec<u8>, none: Vec<u8> }
/// `(voter, voted for)`, the most votes first.
fn count(votes: impl Iterator<Item = (u8, u8)>) -> Ballot {
    let mut b = Ballot::default();
    for (voter, target) in votes {
        if target == DEAD { continue; }
        let list = match target {
            SKIP => &mut b.skips,
            t if t > SKIP => &mut b.none,
            t => { let i = b.votes.iter().position(|v| v.0 == t).unwrap_or_else(|| { b.votes.push((t, Vec::new())); b.votes.len() - 1 }); &mut b.votes[i].1 }
        };
        list.push(voter);
    }
    b.votes.sort_by_key(|v| std::cmp::Reverse(v.1.len()));
    b
}
fn result(states: Arr<MeetingHud_VoterState>, exiled: NetworkedPlayerInfo, tie: bool) -> String {
    let anonymous = guard(|| GameManager::Instance().live().is_some_and(|g| g.LogicOptions().GetAnonymousVotes())).unwrap_or(false);
    let counts = |id| now::player(id).and_then(now::data).is_some_and(|d| !d.IsDead() && !d.Disconnected());
    let b = count(states.iter().map(|s| (s.VoterId, s.VotedForId)).filter(|v| counts(v.0)));
    let by = |ids: &[u8]| if anonymous { String::new() } else { format!(" - {}", ids.iter().map(|id| who(*id, false)).collect::<Vec<_>>().join(", ")) };
    let mut l: Vec<String> = b.votes.iter().map(|(id, v)| trf("uts.replay.mr.votes_for", &[&who(*id, true), &v.len()]) + &by(v)).collect();
    if !b.skips.is_empty() { l.push(trf("uts.replay.mr.skip", &[&b.skips.len()]) + &by(&b.skips)); }
    if !b.none.is_empty() { l.push(trf("uts.replay.mr.none_voted", &[&b.none.len()]) + &by(&b.none)); }
    if l.is_empty() { l.push(tr("uts.replay.mr.no_votes")); }
    if anonymous { l.push(tr("uts.replay.mr.anonymous")); }
    if let Err(e) = guard(|| roles(states, &b)).map(|r| l.extend(r)) { rlog!("[RoundReplay] vote record: {e}"); }
    l.push(String::new());
    l.push(if exiled.alive() { trf("uts.replay.mr.ejected", &[&who(exiled.PlayerId(), true)]) } else { tr(if tie { "uts.replay.mr.tie" } else { "uts.replay.mr.nobody" }) });
    l.join("\n")
}
fn roles(states: Arr<MeetingHud_VoterState>, b: &Ballot) -> Vec<String> {
    let mut l = Vec::new();
    let split = ports::split_vote(states);
    if let Some(m) = tor::TheOtherRoles_Mayor::mayor().live().map(|m| m.PlayerId()) {
        if split != 255 { l.push(trf("uts.replay.mr.mayor_split", &[&who(m, true), &who(split, true)])); }
        else if tor::TheOtherRoles_Mayor::voteTwice() && b.votes.iter().any(|v| v.1.contains(&m)) { l.push(trf("uts.replay.mr.mayor_x2", &[&who(m, true)])); }
    }
    let (a, c) = (tor::Swapper::playerId1(), tor::Swapper::playerId2());
    if a != 255 && c != 255 && now::data(tor::Swapper::swapper()).is_some_and(|d| !d.IsDead()) { l.push(trf("uts.replay.mr.swapped", &[&who(a, true), &who(c, true)])); }
    if tor::Tiebreaker::isTiebreak() { l.push(tr("uts.replay.mr.tiebreak")); }
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ballots() {
        let b = count([(1, 7), (2, 8), (3, 8), (4, SKIP), (5, 254), (6, 255), (7, DEAD), (8, 9)].into_iter());
        assert_eq!(b, Ballot { votes: vec![(8, vec![2, 3]), (7, vec![1]), (9, vec![8])], skips: vec![4], none: vec![5, 6] });
    }
}
