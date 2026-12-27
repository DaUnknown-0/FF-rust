//! `updatePlayerInfo`: role and tasks under the names, for the dead, for oneself and for the Lawyer. Every player has a turn twice
//! a second, all at once when a role, a meeting or a task changed.
use super::roles::{Beat, Look};
use super::*;

/// A player and what hangs below the names.
struct Row { player: Gc<PlayerControl>, vote: Gc<PlayerVoteArea>, info: Gc<TextMeshPro>, vote_info: Gc<TextMeshPro> }
struct State { rows: RefCell<Vec<Row>>, seen: Cell<(u32, u32, bool)>, tab: Held<TextMeshPro>, turn: Beat }
static S: MainCell<State> = MainCell::new(State { rows: RefCell::new(Vec::new()), seen: Cell::new((0, 0, false)), tab: Held::new(TextMeshPro::NULL), turn: Beat::new() });
il2::fields! { struct Tasks of "System.Tuple{int,int}" { done: i32 = "m_Item1", all: i32 = "m_Item2" } }

pub fn update(l: &Look) {
    let results = l.in_meeting() && l.meeting.state() == MeetingHud_VoteStates::Results;
    let now = (l.version, tick::finished_tasks(l.me), results);
    let all = S.seen.replace(now) != now;
    // Taken out for the time of the calls into the game
    let mut rows = std::mem::take(&mut *S.rows.borrow_mut());
    if all {
        rows.retain(|r| r.player.alive());
        for p in now::players() { if !rows.iter().any(|r| r.player == p) { rows.push(Row { player: p.into(), vote: PlayerVoteArea::NULL.into(), info: TextMeshPro::NULL.into(), vote_info: TextMeshPro::NULL.into() }); } }
        for r in &mut rows {
            r.vote = if l.in_meeting() { l.meeting.playerStates().iter().find(|v| v.alive() && v.TargetPlayerId() == r.player.PlayerId()).unwrap_or(PlayerVoteArea::NULL).into() } else { PlayerVoteArea::NULL.into() };
            r.vote_info = TextMeshPro::NULL.into();
        }
    }
    let turn = S.turn.next();
    for (i, r) in rows.iter_mut().enumerate() {
        let mine = r.player == l.me;
        if all || (turn + i as u32) % 25 == 0 { step!("player info", row(l, r, mine, results)); }
        if r.info.alive() && r.player.alive() && told(l, *r.player) { write::active(r.info.gameObject(), r.player.Visible()); }
    }
    *S.rows.borrow_mut() = rows;
}
/// Is there anything to read about this player?
fn told(l: &Look, p: PlayerControl) -> bool { l.dead || p == l.me || lawyer(l, p) }
fn lawyer(l: &Look, p: PlayerControl) -> bool { l.who.lawyer_knows_role != 0 && l.am(l.who.lawyer) && roles::is(p, l.who.lawyer_target) }

static COLOR_NAME: il2::meta::Field = il2::meta::Field::new(&C_PlayerVoteArea, "ColorBlindName\0");
fn row(l: &Look, r: &mut Row, mine: bool, results: bool) {
    let p = *r.player;
    if !p.alive() { return; }
    if r.vote.alive() {
        let t: TextMeshPro = il2::obj::read(r.vote.0, COLOR_NAME.offset(), "PlayerVoteArea.ColorBlindName");
        if engine::active_self(t.gameObject()) {
            write::local(t.transform(), v3(0.3384, 0.23334, -0.01));
            if t.transform().localScale() != v3(0.72, 0.8, 0.8) { t.transform().set_localScale(v3(0.72, 0.8, 0.8)); }
        }
    }
    let c = p.cosmetics();
    let color_name = c.colorBlindText();
    if color_name.alive() && c.showColorBlindText() && engine::active_self(color_name.gameObject()) { write::local(color_name.transform(), v3(0.0, -1.0, 0.0)); }
    // Name and colour behind the things that the player stands behind
    let names = c.nameText().transform().parent();
    let at = engine::local_position(names.obj());
    if at.z != -0.0001 { names.set_localPosition(v3(at.x, at.y, -0.0001)); }
    if !told(l, p) { return; }

    if !r.info.alive() {
        r.info = below(c.nameText(), 0.225, 0.75).into();
        r.info.set_color(r.info.color().alpha(1.0));
    }
    if r.vote.alive() {
        if !r.vote_info.alive() { r.vote_info = below(r.vote.NameText(), -0.2, 0.6).into(); }
        write::local(r.vote.NameText().transform(), v3(0.3384, 0.0311, -0.1));
    }
    let Some(d) = now::data(p) else { return };
    let t = Tasks::of(&tor::TasksHandler::taskInfo(d));
    let tasks = if t.all > 0 { format!("<color=#FAD934FF>({}/{})</color>", t.done, t.all) } else { String::new() };
    let role = |modifiers: bool| tor::RoleInfo::GetRolesString(p, true, modifiers, false).to_string();
    let with_modifiers = || role(tor::TORMapOptions::ghostsSeeModifier());
    let both = |role: String| format!("{role} {tasks}").trim().to_owned();
    let see_roles = tor::TORMapOptions::ghostsSeeRoles();
    let (info, vote) = if mine {
        let role = if d.IsDead() { with_modifiers() } else { role(false) };
        write_tab(&tasks);
        let info = if roles::is(p, l.who.swapper) { role.clone() + &tags::colored(tor::Swapper::color(), &format!(" ({})", tor::Swapper::charges())) } else { role.clone() };
        (info, both(role))
    } else {
        let t = match (see_roles, l.who.ghosts_see_tasks != 0) {
            (true, true) => both(with_modifiers()),
            (false, true) => tasks.clone(),
            (true, false) => with_modifiers(),
            (false, false) if lawyer(l, p) => with_modifiers(),
            _ => String::new(),
        };
        (t.clone(), t)
    };
    put(*r.info, &info);
    if r.vote_info.alive() { put(*r.vote_info, if results { "" } else { &vote }); }
}
fn put(t: TextMeshPro, s: &str) { let units: Vec<u16> = s.encode_utf16().collect(); write::text(t, &units); }
/// The text "Info" beside a name, made from the name. Other mods look for it by its name.
fn below(name: TextMeshPro, y: f32, size: f32) -> TextMeshPro {
    let parent = name.transform().parent();
    if let Some(t) = parent.FindChild("Info").live().and_then(|t| t.get::<TextMeshPro>().live()) { return t; }
    let t = instantiate(name, parent);
    let at = engine::local_position(t.transform().obj());
    t.transform().set_localPosition(v3(at.x, at.y + y, at.z));
    t.set_fontSize(t.fontSize() * size);
    t.gameObject().set_name("Info");
    t
}
/// The caption of the task list.
fn write_tab(tasks: &str) {
    let panel = now::hud().map(|h| h.TaskPanel()).filter(|p| p.alive());
    let Some(panel) = panel else { return };
    if !S.tab.get().alive() { S.tab.set(panel.tab().transform().FindChild("TabText_TMP").get::<TextMeshPro>()); }
    put(S.tab.get(), &format!("Tasks {tasks}"));
}
