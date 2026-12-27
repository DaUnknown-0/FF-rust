//! The Mayor may give the second vote to somebody else: a small mark "2" beside every name.
use crate::shared::*;
use ff_base::prelude::*;
use tor::{CustomOptionHolder, HandleGuesser, MeetingHudPatch_MeetingCalculateVotesPatch, Swapper, TheOtherRoles_Mayor as Mayor};

static ON: Opt = Opt::new();
const RPC: u8 = 234;
const NOBODY: u8 = 255;
const SKIPPED: u8 = 253;
pub fn create_options() {
    ON.on_off(1285, Kind::Crewmate, "Mayor Can Split Votes", false, With { parent: Some(&CustomOptionHolder::mayorSpawnRate()), ..With::NONE });
    ON.title("uts.mayorsplit.option");
    place_after(&CustomOptionHolder::mayorChooseSingleVote(), &[&ON]);
}

/// `held`: TOR draws only one vote of the Mayor for now, the other one goes to this plate.
struct State { target: Cell<u8>, together: Cell<bool>, held: Cell<Option<(u8, Gc<NetworkedPlayerInfo>)>>, marks: RefCell<Vec<(u8, Gc<SpriteRenderer>)>> }
static S: MainCell<State> = MainCell::new(State { target: Cell::new(NOBODY), together: Cell::new(true), held: Cell::new(None), marks: RefCell::new(Vec::new()) });
fn enabled() -> bool { ON.bool() && S.together.get() && net::alive(Mayor::mayor()) && Mayor::voteTwice() }
fn may_vote_for(id: u8) -> bool { now::player(id).is_some_and(net::alive) }
/// 252 has not voted, 254 is dead.
fn is_vote(v: u8) -> bool { ![252, 254, NOBODY].contains(&v) }
fn plate(hud: MeetingHud, id: u8) -> Option<PlayerVoteArea> { hud.playerStates().iter().find(|p| p.alive() && p.TargetPlayerId() == id) }
/// Where a vote for `id` ends up after the Swapper.
fn swapped(id: u8, hud: MeetingHud) -> u8 {
    if id == SKIPPED || !living(Swapper::swapper()) { return id; }
    let (a, b) = (Swapper::playerId1(), Swapper::playerId2());
    if a == NOBODY || b == NOBODY || plate(hud, a).is_none() || plate(hud, b).is_none() { return id; }
    if id == a { b } else if id == b { a } else { id }
}
fn split_vote(states: Arr<MeetingHud_VoterState>) -> u8 {
    let target = S.target.get();
    if target == NOBODY || !enabled() || target != SKIPPED && !may_vote_for(target) { return NOBODY; }
    let me = Mayor::mayor().PlayerId();
    states.iter().find(|s| s.VoterId == me).filter(|s| is_vote(s.VotedForId) && s.VotedForId != target).map_or(NOBODY, |_| target)
}
provide! { split_vote = split_vote; }

patch_tor! { COUNT = MeetingHudPatch_MeetingCalculateVotesPatch::M_CalculateVotes, (hud: MeetingHud) -> (votes: tor::Dict_u8_i32);
    postfix {
        let target = S.target.get();
        if target == NOBODY || votes.is_null() || !hud.alive() || !enabled() || !may_vote_for(target) { return; }
        let Some(mine) = plate(hud, Mayor::mayor().PlayerId()) else { return };
        if mine.AmDead() || !is_vote(mine.VotedFor()) || mine.VotedFor() == target { return; }
        let (main, second) = (swapped(mine.VotedFor(), hud), swapped(target, hud));
        let n = votes.get(&main).unwrap_or(0);
        if n < 2 { return; }
        votes.set(&main, &(n - 1));
        votes.set(&second, &(votes.get(&second).unwrap_or(0) + 1));
        rlog!("[MayorSplit] Mayor's second vote: {main} -> {second}.");
    }
}
fn give_back() -> Option<(u8, Gc<NetworkedPlayerInfo>)> { S.held.take().inspect(|_| Mayor::set_voteTwice(true)) }
patch! { RESULTS = MeetingHud::M_PopulateResults, (this: MeetingHud, states: Arr<MeetingHud_VoterState>);
    prefix @FIRST {
        let target = split_vote(states);
        if target == NOBODY { return Run; }
        S.held.set(Some((swapped(target, this), Gc::new(Mayor::mayor().Data()))));
        Mayor::set_voteTwice(false);
        Run
    }
    postfix @LAST {
        let Some((on, voter)) = give_back() else { return };
        if !voter.alive() || voter.IsDead() { return; }
        let parent = if on == SKIPPED { this.SkippedVoting().live().map(|g| g.transform()) } else { plate(this, on).map(|p| p.transform()) };
        let Some(parent) = parent else { return };
        let there = parent.get::<VoteSpreader>().live().map_or(0, |s| s.Votes().len());
        this.BloopAVoteIcon(*voter, there as i32, parent);
    }
}

patch! { START = MeetingHud::M_Start, (this: MeetingHud);
    postfix @LAST {
        S.target.set(NOBODY);
        S.marks.borrow_mut().clear();
        give_back();
        S.together.set(ports::everyone_has_mod());
        if !enabled() || !is_me(Mayor::mayor()) { return; }
        // the marks of a Guesser stand where these would
        let x = if HandleGuesser::isGuesserGm() && HandleGuesser::isGuesser(Mayor::mayor().PlayerId()) { -0.5 } else { -0.95 };
        for plate in this.playerStates().iter().filter(|p| p.alive() && !p.AmDead() && p.Buttons().alive()) {
            let Some(button) = plate.Buttons().transform().Find("CancelButton").live() else { continue };
            let mark = mark(plate, button, x);
            S.marks.borrow_mut().push((plate.TargetPlayerId(), Gc::new(mark)));
        }
        paint();
    }
}
fn mark(plate: PlayerVoteArea, button: Transform, x: f32) -> SpriteRenderer {
    let go = instantiate_free(button.gameObject());
    go.set_name("UTS_MayorSplitMark");
    go.transform().SetParent(plate.transform());
    go.transform().set_position(button.position());
    go.transform().set_localPosition(v3(x, 0.03, -1.3));
    let r: SpriteRenderer = go.get();
    r.set_sprite(Swapper::getCheckSprite());
    let digit = GameObject::named("Digit");
    digit.set_layer(go.layer());
    digit.transform().SetParent_Transform_Boolean(go.transform(), false);
    digit.transform().set_localPosition(v3(0.2, -0.18, -0.1));
    let t = digit.add::<TextMeshPro>();
    if let Some(l) = now::hud().and_then(|h| h.TaskPanel().live()).and_then(|p| p.taskText().live()) { t.set_font(l.font()); }
    t.set_text("2");
    t.set_fontSize(2.2);
    t.set_alignment(TextAlignmentOptions::Center);
    t.set_outlineWidth(0.25);
    t.set_outlineColor(Color::BLACK.into());
    t.rectTransform().set_sizeDelta(v2(0.5, 0.5));
    t.set_sortingOrder(r.sortingOrder() + 1);
    stream::hide(go);
    let id = plate.TargetPlayerId();
    let click = go.get::<PassiveButton>().OnClick();
    click.RemoveAllListeners();
    click.AddListener(unity_action(move || clicked(id)));
    r
}
fn open(hud: MeetingHud) -> bool { hud.alive() && hud.state() != MeetingHud_VoteStates::Results }
fn clicked(id: u8) {
    if !open(MeetingHud::Instance()) || !enabled() || !is_me(Mayor::mayor()) { return; }
    let next = if S.target.get() == id { NOBODY } else { id };
    apply(next);
    if rpc::can_send() { rpc::send(RPC, |w| w.Write_Byte(next)); }
}
fn receive(r: MessageReader, sender: PlayerControl) {
    if r.Length() - r.Position() < 1 { return; }
    let target = r.ReadByte();
    if sender.alive() && sender.same(Mayor::mayor()) && open(MeetingHud::Instance()) { apply(target); }
}
on_load! { rpc::register(RPC, receive); }
fn apply(target: u8) {
    S.target.set(target);
    paint();
    info!("[MayorSplit] second vote mark: {}.", if target == NOBODY { "none".into() } else { target.to_string() });
}
fn paint() {
    let target = S.target.get();
    for (id, r) in &*S.marks.borrow() { if r.alive() { r.set_color(if *id == target { Mayor::color() } else { Color::new(1.0, 1.0, 1.0, 0.35) }); } }
}
patch! { UPDATE = MeetingHud::M_Update, (this: MeetingHud);
    postfix {
        let marks = S.marks.borrow();
        if marks.is_empty() { return; }
        let show = open(this) && enabled();
        for (_, r) in &*marks { if r.alive() && engine::active_self(r.gameObject()) != show { r.gameObject().SetActive(show); } }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn votes() { assert!([252, 254, 255].iter().all(|v| !super::is_vote(*v)) && super::is_vote(253) && super::is_vote(0)); }
}
