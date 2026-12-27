//! Up to three Tiebreakers. TOR keeps only the last one, so the holders are counted here, and the host finds the result of a
//! vote himself: with several Tiebreakers their majority decides among the players who are tied.
use crate::{shared::*, true_modifier_chances};
use ff_base::prelude::*;
use tor::{AntiTeleport, Armored, Bait, Bloody, Chameleon, CustomOptionHolder, CustomRPC, HandleGuesser, Invert, List_RoleInfo, Lovers, MeetingHudPatch, MeetingHudPatch_MeetingCalculateVotesPatch as Votes, Mini, RPCProcedure, RoleId, RoleInfo, Shifter, Sunglasses, TORMapOptions, Tiebreaker, Vip};

static QUANTITY: Opt = Opt::new();
pub fn create_options() { crate::shared::quantity(&QUANTITY, 1310, Kind::Modifier, "Tiebreaker Quantity (max 3)", "uts.tiebreakermultiple.quantity_option", &CustomOptionHolder::modifierTieBreaker()); }
pub fn quantity() -> i32 { QUANTITY.qty() }

static HOLDERS: MainCell<RefCell<Vec<u8>>> = MainCell::new(RefCell::new(Vec::new()));
fn holds(id: u8) -> bool { HOLDERS.borrow().contains(&id) }
pub fn reset() { HOLDERS.borrow_mut().clear(); }
pub fn given(m: RoleId, player: u8) { if m == RoleId::Tiebreaker && !holds(player) && now::player(player).is_some() { HOLDERS.borrow_mut().push(player); } }
pub fn role_info(id: u8, roles: &List_RoleInfo) {
    if !holds(id) { return; }
    let t = RoleInfo::tiebreaker();
    if !roles.contains(&t) { roles.add(&t); }
}

/// TOR's draw gives fewer than wanted (one entry per modifier and player): the rest goes to players without a modifier.
pub fn top_up() {
    if true_modifier_chances::active() || !now::am_host() || CustomOptionHolder::modifierTieBreaker().getSelection() <= 0 { return; }
    let (have, want) = (HOLDERS.borrow().len(), quantity() as usize);
    if have == 0 || have >= want { return; }
    let no_guessers = HandleGuesser::isGuesserGm() && !CustomOptionHolder::guesserGamemodeHaveModifier().getBool();
    let mut free: Vec<u8> = now::players().into_iter().filter(|p| net::alive(*p) && !modified(*p)).map(|p| p.PlayerId()).filter(|id| !no_guessers || !HandleGuesser::isGuesser(*id)).collect();
    for _ in have..want.min(have + free.len()) {
        let (id, m) = (free.swap_remove(random(free.len())), RoleId::Tiebreaker.0 as u8);
        rpc::send_raw(CustomRPC::SetModifier.0 as u8, -1, |w| for b in [m, id, 0] { w.Write_Byte(b) });
        RPCProcedure::setModifier(m, id, 0);
    }
    info!("[TiebreakerMultiple] Tiebreakers assigned: {} (target {want}).", HOLDERS.borrow().len());
}
/// Has a modifier already. When in doubt: yes.
fn modified(p: PlayerControl) -> bool {
    let id = p.PlayerId();
    guard(|| {
        let one = |h: PlayerControl| is(h, id);
        holds(id)
            || [Bait::bait(), Bloody::bloody(), Vip::vip(), AntiTeleport::antiTeleport(), Sunglasses::sunglasses(), Invert::invert(), Chameleon::chameleon()].iter().any(|l| has(l, id))
            || one(Lovers::lover1()) || one(Lovers::lover2()) || one(Tiebreaker::tiebreaker()) || one(Mini::mini()) || one(Armored::armored()) || one(Shifter::shifter())
            || RoleInfo::getRoleInfoForPlayer(p, true).to_vec().iter().any(|r| r.isModifier() && (RoleId::Lover..=RoleId::Shifter).contains(&r.roleId()))
    }).unwrap_or_else(|e| { warning!("[TiebreakerMultiple] modifier check failed for {id}, skipping: {e}"); true })
}

const SKIP: u8 = 253;
const NO_VOTE: u8 = 254;
/// What the counted votes say: who has the most, whether that is a tie, and everything that has as many.
#[derive(Debug, PartialEq)]
struct Count { lead: Option<u8>, tied: Vec<u8>, skip_tied: bool }
fn count(votes: &[(u8, i32)]) -> Count {
    let most = votes.iter().map(|v| v.1).max();
    let top: Vec<u8> = votes.iter().filter(|v| Some(v.1) == most).map(|v| v.0).collect();
    Count { lead: if let [one] = top[..] { Some(one) } else { None }, skip_tied: top.contains(&SKIP), tied: top.into_iter().filter(|id| *id != SKIP).collect() }
}
/// The votes of the Tiebreakers for what is tied, and the player who has most of them.
fn majority(votes: &[u8], tied: &[u8], skip_tied: bool) -> (Vec<(u8, i32)>, Option<u8>) {
    let mut counts: Vec<(u8, i32)> = Vec::new();
    for v in votes {
        if !(if *v == SKIP { skip_tied } else { *v < 252 && tied.contains(v) }) { continue; }
        match counts.iter_mut().find(|c| c.0 == *v) { Some(c) => c.1 += 1, None => counts.push((*v, 1)) }
    }
    let winner = count(&counts).lead.filter(|id| *id != SKIP);
    (counts, winner)
}
fn swapped(vote: u8) -> u8 {
    let (a, b) = (MeetingHudPatch::swapped1(), MeetingHudPatch::swapped2());
    if !a.alive() || !b.alive() { return vote; }
    let (a, b) = (a.TargetPlayerId(), b.TargetPlayerId());
    if vote == a { b } else if vote == b { a } else { vote }
}
static C_VOTER_STATE: il2::meta::ClassRef = il2::meta::ClassRef::nested(&C_MeetingHud, "VoterState\0");

// Instead of TOR's own counting, on the host.
patch_tor! { RESOLVE = Votes::M_Prefix, (hud: MeetingHud) -> (result: bool); prefix { if !resolve(hud) { return Run; } result = false; Skip } }
fn resolve(hud: MeetingHud) -> bool {
    if !hud.alive() || hud.playerStates().is_null() { return false; }
    let areas: Vec<PlayerVoteArea> = hud.playerStates().iter().collect();
    if !areas.iter().all(|a| a.AmDead() || a.DidVote()) { return false; }
    if MeetingHudPatch::target().is_null() && TORMapOptions::blockSkippingInEmergencyMeetings() && TORMapOptions::noVoteIsSelfVote() {
        for a in areas.iter().filter(|a| a.VotedFor() == NO_VOTE) { a.set_VotedFor(a.TargetPlayerId()); }
    }
    let votes = Votes::CalculateVotes(hud);
    if votes.is_null() { return false; }
    let votes = votes.to_vec();
    let all: Vec<NetworkedPlayerInfo> = GameData::Instance().AllPlayers().iter().filter(|d| d.alive()).collect();
    let find = |id: u8| all.iter().copied().find(|d| d.PlayerId() == id);
    let Count { lead, tied, skip_tied } = count(&votes);
    let mut tie = lead.is_none();
    let mut out = lead.and_then(find).filter(|d| !d.IsDead());
    if !votes.is_empty() { Tiebreaker::set_isTiebreak(false); }
    if tied.len() > 1 || skip_tied && !tied.is_empty() {
        let holders = HOLDERS.borrow().clone();
        let theirs: Vec<u8> = holders.iter().filter(|id| now::player(**id).is_some()).filter_map(|id| areas.iter().find(|a| a.TargetPlayerId() == *id)).filter(|a| !a.AmDead()).map(|a| swapped(a.VotedFor())).collect();
        let there: Vec<u8> = tied.iter().copied().filter(|id| find(*id).is_some()).collect();
        let (counts, winner) = majority(&theirs, &there, skip_tied);
        rlog!("[TiebreakerMultiple][DIAG] tiebreakers={}, tiedCandidates={}, skipIsTie={skip_tied}, votes={counts:?}.", holders.len(), tied.len());
        match winner {
            Some(id) => {
                out = find(id);
                tie = false;
                rpc::send_raw(CustomRPC::SetTiebreak.0 as u8, -1, |_| {});
                RPCProcedure::setTiebreak();
                rlog!("[TiebreakerMultiple][DIAG] majority winner={id} -> exiled.");
            }
            None => info!("[TiebreakerMultiple][DIAG] {} -> stays tie.", if counts.is_empty() { "no tiebreaker voted a tied candidate" } else { "tiebreakers split evenly or for Skip" }),
        }
    }
    let states: Vec<MeetingHud_VoterState> = areas.iter().map(|a| MeetingHud_VoterState { VoterId: a.TargetPlayerId(), VotedForId: a.VotedFor() }).collect();
    hud.RpcVotingComplete(Arr::values(C_VOTER_STATE.get(), &states), out.unwrap_or(NetworkedPlayerInfo::NULL), tie);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counting() {
        assert_eq!(count(&[]), Count { lead: None, tied: vec![], skip_tied: false });
        assert_eq!(count(&[(3, 2), (SKIP, 1)]), Count { lead: Some(3), tied: vec![3], skip_tied: false });
        assert_eq!(count(&[(SKIP, 4), (1, 1)]), Count { lead: Some(SKIP), tied: vec![], skip_tied: true });
        assert_eq!(count(&[(3, 2), (SKIP, 2), (4, 1)]), Count { lead: None, tied: vec![3], skip_tied: true });
    }
    #[test]
    fn tiebreakers() {
        assert_eq!(majority(&[3], &[3, 4], false).1, Some(3));
        assert_eq!(majority(&[3, 4, 4], &[3, 4], false).1, Some(4));
        assert_eq!(majority(&[3, 4], &[3, 4], false).1, None); // even
        assert_eq!(majority(&[5, 254, 252], &[3, 4], false), (vec![], None)); // nobody voted for what is tied
        assert_eq!(majority(&[SKIP, SKIP, 3], &[3], true), (vec![(SKIP, 2), (3, 1)], None)); // Skip leads
        assert_eq!(majority(&[SKIP, 3], &[3, 4], false).1, Some(3)); // Skip is not tied
    }
}
