//! Discussion and voting time of a meeting depend on how many players live.
use ff_base::prelude::*;

static ON: Opt = Opt::new();
static TALK: [Opt; 3] = [Opt::new(), Opt::new(), Opt::new()];
static VOTE: [Opt; 3] = [Opt::new(), Opt::new(), Opt::new()];
/// The game ends a vote below this at once.
const SHORTEST_VOTE: f32 = 5.0;
pub fn create_options() {
    ON.on_off(1210, Kind::General, "Override Meeting Duration", false, With { header: true, on_change: Some(changed), ..With::NONE });
    ON.title("uts.meetingdurationoverride.enabled");
    let rows: [(&Opt, i32, &str, f32, f32, &str); 6] = [
        (&TALK[0], 1211, "Discussion Base Time", 15.0, 120.0, "uts.meetingdurationoverride.discussion_base"),
        (&TALK[1], 1212, "Discussion Per Alive Player", 0.0, 30.0, "uts.meetingdurationoverride.discussion_per_alive"),
        (&TALK[2], 1213, "Discussion Reduction Per Dead Player", 0.0, 30.0, "uts.meetingdurationoverride.discussion_per_dead"),
        (&VOTE[0], 1214, "Voting Base Time (Min 5 s)", 30.0, 120.0, "uts.meetingdurationoverride.voting_base"),
        (&VOTE[1], 1215, "Voting Per Alive Player", 0.0, 30.0, "uts.meetingdurationoverride.voting_per_alive"),
        (&VOTE[2], 1216, "Voting Reduction Per Dead Player", 0.0, 30.0, "uts.meetingdurationoverride.voting_per_dead"),
    ];
    for (o, id, name, default, max, title) in rows {
        o.number(id, Kind::General, name, default, 0.0, max, 2.5, With { parent: Some(ON.opt()), ..With::NONE });
        o.title(title);
    }
    WAS_ON.set(ON.opt().getBool());
}

static WAS_ON: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
/// Switched on with untouched values: they start as the times of the lobby.
fn changed() {
    let on = ON.opt().getBool();
    if WAS_ON.replace(on) || !on || !now::am_host() { return; }
    if (TALK[0].opt().getFloat() - 15.0).abs() > 0.01 || (VOTE[0].opt().getFloat() - 30.0).abs() > 0.01 { return; }
    let Some(o) = times() else { return };
    let set = |to: &Opt, seconds: f32| to.opt().updateSelection(((seconds / 2.5).round_ties_even() as i32).clamp(0, to.opt().selections().len() as i32 - 1), true);
    let (talk, vote) = (o.DiscussionTime(), o.VotingTime());
    set(&TALK[0], talk as f32);
    if vote > 0 { set(&VOTE[0], (vote as f32).max(SHORTEST_VOTE)); }
    info!("[MeetingDurationOverride] started from the vanilla times ({talk} s / {vote} s).");
}
fn times() -> Option<NormalGameOptionsV08> { GameOptionsManager::Instance().some()?.currentNormalGameOptions().some() }

fn seconds([base, living, dead]: [f32; 3], alive: i32, gone: i32, least: f32) -> i32 { (base + alive as f32 * living - gone as f32 * dead).round_ties_even().max(least) as i32 }
/// The times of the lobby, while a round has others.
static LOBBY: MainCell<Cell<Option<(i32, i32)>>> = MainCell::new(Cell::new(None));
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud);
    postfix {
        if !ON.bool() || !now::am_host() { return; }
        let Some(o) = times() else { return };
        if LOBBY.get().is_none() { LOBBY.set(Some((o.DiscussionTime(), o.VotingTime()))); }
        let (mut alive, mut dead) = (0, 0);
        for d in GameData::Instance().AllPlayers().iter().filter(|d| d.alive() && !d.Disconnected()) { if d.IsDead() { dead += 1 } else { alive += 1 } }
        let of = |l: &[Opt; 3], least| seconds([l[0].num(), l[1].num(), l[2].num()], alive, dead, least);
        let (talk, vote) = (of(&TALK, 0.0), of(&VOTE, SHORTEST_VOTE));
        o.set_DiscussionTime(talk);
        o.set_VotingTime(vote);
        GameManager::Instance().LogicOptions().SyncOptions();
        info!("[MeetingDurationOverride] alive={alive} dead={dead} -> discussion={talk}s voting={vote}s (synced).");
    }
}
fn restore() {
    let (Some((talk, vote)), Some(o)) = (LOBBY.get(), times()) else { return };
    o.set_DiscussionTime(talk);
    o.set_VotingTime(vote);
    LOBBY.set(None);
    info!("[MeetingDurationOverride] Restored host's discussion/voting time.");
}
patch! { END = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); postfix { restore(); } }
patch! { JOIN = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { restore(); } }

#[cfg(test)]
mod tests {
    use super::seconds;
    #[test]
    fn times() {
        assert_eq!(seconds([30.0, 2.5, 5.0], 7, 3, 5.0), 32); // 32.5, rounded to even as Unity does
        assert_eq!((seconds([15.0, 0.0, 30.0], 5, 5, 0.0), seconds([0.0, 0.0, 0.0], 5, 5, 5.0)), (0, 5));
    }
}
