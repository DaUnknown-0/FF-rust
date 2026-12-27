//! Who voted for whom in the earlier meetings of the round, as far as this player was allowed to see it then. A button in the
//! upper left corner of a meeting opens the card.
use crate::{card, hex, plain, tasks, without_tags, Held};
use ff_base::prelude::*;
use tor::TheOtherRoles_Mayor as Mayor;

static ON: Opt = Opt::new();
pub fn create_options() {
    ON.on_off(1352, Kind::General, "Vote History In Meetings", true, With::NONE);
    ON.title("uts.votehistory.option_name");
    ON.always();
}
const SKIP: u8 = 253;
const MAX_LINES: usize = 24;

/// `voters`: coloured name and number of votes; the rest of `votes` is anonymous.
struct Target { id: u8, name: String, votes: u32, voters: Vec<(String, u32)> }
/// `named`: this player could see who voted.
struct Meeting { number: u32, named: bool, targets: Vec<Target> }
struct State {
    meetings: RefCell<Vec<Meeting>>, number: Cell<u32>,
    /// The last one in the list is the meeting that is running.
    running: Cell<bool>,
    open: Cell<bool>, root: Held<GameObject>, card: Held<GameObject>, text: Held<TextMeshProUGUI>,
}
static S: MainCell<State> = MainCell::new(State { meetings: RefCell::new(Vec::new()), number: Cell::new(0), running: Cell::new(false), open: Cell::new(false), root: Held::new(GameObject::NULL), card: Held::new(GameObject::NULL), text: Held::new(TextMeshProUGUI::NULL) });

/// The rule of The Other Roles for the colours of the vote icons.
fn can_see_voters() -> bool {
    if !GameManager::Instance().LogicOptions().GetAnonymousVotes() { return true; }
    let (Some(me), Some(d)) = (now::me(), now::my_data()) else { return false };
    if d.IsDead() && tor::TORMapOptions::ghostsSeeVotes() { return true; }
    Mayor::mayor().live() == Some(me) && Mayor::canSeeVoteColors() && tasks(d).done >= Mayor::tasksNeededToSeeVoteColors()
}
/// The coloured name of a player. When the plate hides it (camouflage), the name of the colour: no more than the icon says.
fn who(hud: MeetingHud, id: u8) -> String {
    let info = GameData::Instance().live().and_then(|g| g.GetPlayerById(id).live());
    let color = info.map(|i| i.DefaultOutfit().ColorId()).filter(|c| (0..Palette::PlayerColors().len() as i32).contains(c));
    let plate = hud.playerStates().iter().find(|a| a.alive() && a.TargetPlayerId() == id).and_then(|a| a.NameText().live()).map(|t| t.text().to_string());
    let hidden = plate.is_some_and(|p| without_tags(&p, "").split('\n').next().unwrap_or("").trim().is_empty());
    let name = if hidden { color.map(|c| Palette::GetColorName(c).to_string()) } else { info.map(|i| i.PlayerName().to_string()) };
    let shade = color.map_or(Color::WHITE, |c| {
        let c = Color::from(Palette::PlayerColors().get(c as usize));
        // black, brown and maroon would be hard to read on the dark card
        if 0.299 * c.r + 0.587 * c.g + 0.114 * c.b >= 0.4 { c } else { c.lerp(Color::WHITE, 0.45) }
    });
    format!("<color=#{}>{}</color>", hex(shade), plain(&name.unwrap_or_else(|| "?".into())))
}

patch! { VOTE_ICON = MeetingHud::M_BloopAVoteIcon, (this: MeetingHud, voter: NetworkedPlayerInfo, index: i32, parent: Transform); postfix {
    if !ON.bool() || !voter.alive() || !parent.alive() { return; }
    let skipped = this.SkippedVoting().live().is_some_and(|s| s.transform().same(parent));
    let id = if skipped { SKIP } else { let Some(a) = parent.get::<PlayerVoteArea>().live() else { return }; a.TargetPlayerId() };
    if !S.running.replace(true) {
        let named = guard(can_see_voters).unwrap_or(false);
        S.meetings.borrow_mut().push(Meeting { number: S.number.get(), named, targets: Vec::new() });
    }
    let (named, known) = S.meetings.borrow().last().map_or((false, false), |m| (m.named, m.targets.iter().any(|t| t.id == id)));
    let target = if known { String::new() } else if skipped { format!("<color=#B4BDC9>{}</color>", tr("uts.votehistory.skip")) } else { who(this, id) };
    let voter = named.then(|| who(this, voter.PlayerId()));
    if let Some(m) = S.meetings.borrow_mut().last_mut() { m.vote(id, target, voter); }
    render();
} }
impl Meeting {
    fn vote(&mut self, id: u8, target: String, voter: Option<String>) {
        let i = self.targets.iter().position(|t| t.id == id).unwrap_or_else(|| { self.targets.push(Target { id, name: target, votes: 0, voters: Vec::new() }); self.targets.len() - 1 });
        let t = &mut self.targets[i];
        t.votes += 1;
        let Some(v) = voter else { return };
        match t.voters.iter_mut().find(|x| x.0 == v) { Some(x) => x.1 += 1, None => t.voters.push((v, 1)) }
    }
}
/// The newest meeting first; in it the most votes first and the skipped ones last. `word`: a text with a number.
fn text(meetings: &[Meeting], word: impl Fn(&str, u32) -> String) -> String {
    let mut lines = Vec::new();
    for m in meetings.iter().rev() {
        lines.push(format!("<color=#5FD8CF><b>{}</b></color>", word("meeting", m.number)));
        let mut targets: Vec<&Target> = m.targets.iter().collect();
        targets.sort_by_key(|t| (t.id == SKIP, std::cmp::Reverse(t.votes)));
        lines.extend(targets.into_iter().map(|t| {
            let mut voters: Vec<String> = t.voters.iter().map(|(name, n)| if *n > 1 { format!("{name} x{n}") } else { name.clone() }).collect();
            let unknown = t.votes - t.voters.iter().map(|v| v.1).sum::<u32>();
            if unknown > 0 && !voters.is_empty() { voters.push(format!("<color=#8C9AAD>{}</color>", word("anon", unknown))); }
            format!("   {} ({}){}{}", t.name, t.votes, if voters.is_empty() { "" } else { ": " }, voters.join(", "))
        }));
    }
    lines.truncate(MAX_LINES);
    lines.join("\n")
}

patch! { MEETING_STARTS = MeetingHud::M_Start, (this: MeetingHud); postfix {
    S.number.set(S.number.get() + 1);
    S.running.set(false);
    if ON.bool() && !S.meetings.borrow().is_empty() { show(); } else { hide(); }
} }
patch! { MEETING_ENDS = MeetingHud::M_OnDestroy, (this: MeetingHud); postfix { hide(); } }
pub fn clear() { S.meetings.borrow_mut().clear(); S.number.set(0); S.running.set(false); hide(); }

fn hide() { let r = S.root.get(); if engine::active_self(r) { r.SetActive(false); } }
fn show() {
    let root = S.root.get().live().unwrap_or_else(|| {
        let root = ui::canvas("UTSVoteHistory", 7950, false);
        S.root.set(root);
        ui::button_at(root, &tr("uts.votehistory.button"), ui::TOP_LEFT, v2(24.0, -104.0), v2(210.0, 48.0), ui::TEAL, 24.0, || { S.open.set(!S.open.get()); show(); });
        let (card, text) = card::new(root, ui::TOP_LEFT, v2(24.0, -164.0), 0.92, ui::TEAL, &tr("uts.votehistory.title"), 19.0);
        S.card.set(card);
        S.text.set(text);
        root
    });
    root.SetActive(true);
    S.card.get().SetActive(S.open.get());
    render();
}
/// Also while the card is open: the votes of this meeting appear one by one.
fn render() { if S.open.get() && engine::active_self(S.root.get()) { let t = text(&S.meetings.borrow(), |key, n| trf(&format!("uts.votehistory.{key}"), &[&n])); ui::set_text(S.text.get(), &t); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines() {
        let mut m = Meeting { number: 2, named: true, targets: Vec::new() };
        for (id, target, voter) in [(SKIP, "Skip", Some("A")), (1, "One", Some("B")), (2, "Two", Some("B")), (2, "", Some("B")), (2, "", None), (SKIP, "", None), (SKIP, "", None), (SKIP, "", None)] { m.vote(id, target.into(), voter.map(Into::into)); }
        let l: Vec<String> = text(&[Meeting { number: 1, named: false, targets: vec![Target { id: 3, name: "T".into(), votes: 4, voters: Vec::new() }] }, m], |key, n| format!("{key} {n}")).lines().map(Into::into).collect();
        assert_eq!(l, ["<color=#5FD8CF><b>meeting 2</b></color>", "   Two (3): B x2, <color=#8C9AAD>anon 1</color>", "   One (1): B", "   Skip (4): A, <color=#8C9AAD>anon 3</color>",
            "<color=#5FD8CF><b>meeting 1</b></color>", "   T (4)"]);
    }
}
