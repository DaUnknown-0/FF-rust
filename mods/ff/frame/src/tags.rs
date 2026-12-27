//! The names over the heads and in the meeting: text and colour. The Other Roles writes them plain and white in every frame and
//! then colours and extends them in four functions; here the result is made once and written when it differs from the label.
use super::roles::{is, Look};
use super::*;

/// What the roles make of one name. It changes with `Look::version` and is refreshed twice a second.
struct Person {
    data: Gc<NetworkedPlayerInfo>, player: Gc<PlayerControl>, id: u8,
    /// Colour over the head (without the alpha of the Chameleon) and in the meeting
    color: Color,
    /// The option "hide player names" hides this one from me
    hidden: bool,
    /// " (G)", hearts and so on: `tags` everywhere, then `light` in the meeting
    tags: Vec<u16>, light: &'static str,
    /// The Mafia's tag shows the real name even while names are hidden
    mafia: bool,
    shielded: bool,
}
struct State { people: Vec<Person>, version: u32, due: f32, color_due: f32, my_color: Color, mini: (i32, Vec<u16>), text: Vec<u16>, open: Vec<u16>, close: Vec<u16> }
static S: MainCell<RefCell<State>> = MainCell::new(RefCell::new(State {
    people: Vec::new(), version: 0, due: 0.0, color_due: 0.0, my_color: Color::WHITE, mini: (-1, Vec::new()), text: Vec::new(), open: Vec::new(), close: Vec::new(),
}));
fn units(s: &str, out: &mut Vec<u16>) { out.extend(s.encode_utf16()) }
/// Helpers.cs
pub fn colored(c: Color, s: &str) -> String {
    let b = |f: f32| (f.clamp(0.0, 1.0) * 255.0) as u8;
    format!("<color=#{:02X}{:02X}{:02X}{:02X}>{s}</color>", b(c.r), b(c.g), b(c.b), b(c.a))
}

pub fn write(l: &Look) {
    // Taken out for the time of the calls into the game; an error loses the memory, not more
    let empty = State { people: Vec::new(), version: 0, due: 0.0, color_due: 0.0, my_color: Color::WHITE, mini: (-1, Vec::new()), text: Vec::new(), open: Vec::new(), close: Vec::new() };
    let mut s = S.replace(empty);
    names(l, &mut s);
    S.replace(s);
}

fn names(l: &Look, s: &mut State) {
    let all = GameData::Instance().AllPlayers();
    let now = engine::real_time();
    let same = s.version == l.version && all.len() == s.people.len() && all.iter().zip(&s.people).all(|(d, p)| d == *p.data && p.player == d.Object());
    if !same || now >= s.due || now < s.due - 0.6 { study(l, s, all); s.version = l.version; s.due = now + 0.5; }

    let w = &l.who;
    let mixup = now::mushroom_mixup();
    let camouflage = roles::camouflage() || mixup || tor::SurveillanceMinigamePatch::nightVisionIsActive();
    let invisible = tor::Ninja::isInvisble();
    let morph = if roles::morphed() { tor::Morphling::morphTarget().live() } else { None };
    // miniUpdate: the age behind the Mini's name, and behind the Morphling's as long as it looks like the Mini
    let young = w.mini.alive() && !camouflage && !(w.mini == w.morphling && roles::morphed()) && !(w.mini == w.ninja && invisible);
    if young { age(l, &mut s.mini); }
    let votes = if l.in_meeting() { Some(l.meeting.playerStates()) } else { None };

    let mut text = std::mem::take(&mut s.text);
    for p in &s.people {
        let name = p.data.PlayerName();
        if p.player.alive() {
            let label = p.player.cosmetics().nameText();
            text.clear();
            let ninja = invisible && p.player == w.ninja;
            if p.mafia { text.extend_from_slice(name.units()); }
            else if !(camouflage || ninja || p.hidden) {
                let shown = match morph { Some(m) if p.player == w.morphling => now::data(m).map_or(name, |d| d.PlayerName()), _ => name };
                text.extend_from_slice(shown.units());
            }
            text.extend_from_slice(&p.tags);
            if young && (p.player == w.mini || (p.player == w.morphling && morph == Some(w.mini))) { text.extend_from_slice(&s.mini.1); }
            extra(p.id, &mut text);
            write::text(label, &text);
            let alpha = if w.moved_chameleons > 0 { tor::Chameleon::visibility(p.id) } else { 1.0 };
            write::text_color(label, p.color.alpha(alpha));
        }
        let Some(area) = votes.and_then(|v| v.iter().find(|a| a.alive() && a.TargetPlayerId() == p.id)) else { continue };
        let label = area.NameText();
        if !label.alive() { continue; }
        text.clear();
        if p.shielded { text.extend_from_slice(&s.open); }
        text.extend_from_slice(name.units());
        text.extend_from_slice(&p.tags);
        units(p.light, &mut text);
        if p.shielded { text.extend_from_slice(&s.close); }
        if young && p.player == w.mini { text.extend_from_slice(&s.mini.1); }
        extra(p.id, &mut text);
        write::text(label, &text);
        write::text_color(label, p.color);
    }
    s.text = text;
}
/// The age of further Minis; not a second time behind the first one's.
fn extra(id: u8, text: &mut Vec<u16>) {
    let end = ")</color>";
    if text.len() >= end.len() && text[text.len() - end.len()..].iter().copied().eq(end.encode_utf16()) { return; }
    ports::name_suffix(id, text);
}
fn age(l: &Look, kept: &mut (i32, Vec<u16>)) {
    let at_meeting = tor::Mini::ageOnMeetingStart();
    let years = if !tor::Mini::isGrowingUpInMeeting() && l.in_meeting() && at_meeting != 0.0 && at_meeting < 18.0 { at_meeting as i32 } else {
        let growing = tor::Mini::growingProgress();
        if growing == 1.0 { -1 } else { (growing * 18.0).floor() as i32 }
    };
    if kept.0 == years && years >= 0 { return; }
    kept.0 = years;
    kept.1.clear();
    if years >= 0 { units(&format!(" <color=#FAD934FF>({years})</color>"), &mut kept.1); }
}

/// resetNameTagsAndColors, setNameColors and setNameTags, as far as they only depend on the roles.
fn study(l: &Look, s: &mut State, all: List<NetworkedPlayerInfo>) {
    let w = &l.who;
    // This one runs through the patches of all role mods: once a second is enough
    let now = engine::real_time();
    if s.version != l.version || now >= s.color_due || now < s.color_due - 1.1 {
        s.color_due = now + 1.0;
        if let Some(r) = tor::RoleInfo::getRoleInfoForPlayer(l.me, false).to_vec().into_iter().next() { s.my_color = r.color(); }
    }
    let lovers = w.lover1.alive() && w.lover2.alive() && (l.am(w.lover1) || l.am(w.lover2));
    let light = l.in_meeting() && w.light_or_dark != 0;
    let shielded = l.in_meeting() && w.medic.alive() && w.shielded.alive() && tor::Medic::shieldVisible(w.shielded);
    if shielded { for (text, to) in [("[", &mut s.open), ("]", &mut s.close)] { to.clear(); units(&colored(tor::Medic::color(), text), to); } }
    s.people.clear();
    for data in all.iter() {
        let (p, id) = (data.Object(), data.PlayerId());
        let mut n = Person { data: data.into(), player: p.into(), id, color: Color::WHITE, hidden: false, tags: Vec::new(), light: "", mafia: false, shielded: false };
        if p.alive() {
            n.color = color(l, p, s.my_color, roles::impostor(data));
            n.hidden = w.hidden_names != 0 && hidden(l, p, roles::impostor(data));
            if l.impostor {
                let tag = if is(p, w.godfather) { " (G)" } else if is(p, w.mafioso) { " (M)" } else if is(p, w.janitor) { " (J)" } else { "" };
                units(tag, &mut n.tags);
                n.mafia = !tag.is_empty();
            }
            if lovers && (p == w.lover1 || p == w.lover2) { units(&colored(tor::Lovers::color(), " ♥"), &mut n.tags); }
            if l.am(w.lawyer) && is(p, w.lawyer_target) { units(&colored(tor::Lawyer::color(), " §"), &mut n.tags); }
            if is(p, w.former_thief) && (l.dead || p == l.me) { units(&colored(tor::Thief::color(), " $"), &mut n.tags); }
            if light { n.light = if tor::Helpers::isLighterColor(p) { " (L)" } else { " (D)" }; }
            n.shielded = shielded && p == w.shielded;
        }
        s.people.push(n);
    }
}
/// The last colour that TOR's functions give a name.
fn color(l: &Look, p: PlayerControl, mine: Color, impostor: bool) -> Color {
    let w = &l.who;
    if l.impostor && (is(p, w.spy) || w.sidekick_red != 0 && is(p, w.sidekick) || w.jackal_red != 0 && is(p, w.jackal)) { return tor::Spy::color(); }
    if l.am(w.sidekick) {
        if p == w.sidekick { return tor::Sidekick::color(); }
        if is(p, w.jackal) { return tor::Jackal::color(); }
    }
    if l.am(w.deputy) {
        if p == w.deputy { return tor::TheOtherRoles_Deputy::color(); }
        if w.knows_sheriff != 0 && is(p, w.sheriff) { return tor::TheOtherRoles_Sheriff::color(); }
    } else if l.am(w.jackal) && (p == w.jackal || is(p, w.sidekick) || is(p, w.fake_sidekick)) { return tor::Jackal::color(); }
    if p == l.me { return mine; }
    if l.impostor && impostor { Palette::ImpostorRed() } else { Color::WHITE }
}
/// Helpers.hidePlayerName with the option on.
fn hidden(l: &Look, p: PlayerControl, impostor: bool) -> bool {
    let w = &l.who;
    let me = l.me;
    let team = |all: &[PlayerControl]| all.contains(&me) && all.contains(&p);
    !(p == me
        || l.impostor && (impostor || p == w.spy || p == w.sidekick && w.sidekick_red != 0 || p == w.jackal && w.jackal_red != 0)
        || team(&[w.lover1, w.lover2])
        || (me == w.jackal || me == w.sidekick) && (p == w.jackal || p == w.sidekick || p == w.fake_sidekick)
        || w.knows_sheriff != 0 && team(&[w.sheriff, w.deputy]))
}
