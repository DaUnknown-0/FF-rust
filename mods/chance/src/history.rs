//! Role history of the chaos mode (ChaosMode.cs): the end screen shows the whole chain, "Sheriff → Engineer → Mayor".
use crate::prelude::*;
use std::collections::BTreeMap;
use tor::{Helpers, RoleInfo};

struct State { started: Cell<bool>, roles: RefCell<BTreeMap<u8, Vec<String>>> }
static S: MainCell<State> = MainCell::new(State { started: Cell::new(false), roles: RefCell::new(BTreeMap::new()) });
const MARKER: &str = "Players and roles at the end of the game:";
const ARROW: &str = " → ";
static C_VECTOR3: il2::meta::ClassRef = il2::meta::ClassRef::new("UnityEngine.CoreModule.dll\0", "UnityEngine\0", "Vector3\0");

pub fn clear() {
    S.started.set(false);
    S.roles.borrow_mut().clear();
}

/// The roles (no modifiers) of a player as one text.
fn roles_of(p: PlayerControl, colors: bool) -> String {
    RoleInfo::getRoleInfoForPlayer(p, false).to_vec().into_iter().filter(|r| !r.is_null())
        .map(|r| if colors { Helpers::cs(r.color(), r.name()).to_string() } else { r.name().to_string() }).collect::<Vec<_>>().join(" ")
}

/// Takes the roles of everybody before the first one changes.
pub fn ensure_started() {
    if S.started.replace(true) { return; }
    for p in now::players() {
        if now::data(p).is_none_or(|d| d.Role().is_null()) { continue; }
        let first = roles_of(p, true);
        S.roles.borrow_mut().insert(p.PlayerId(), vec![first]);
    }
}

pub fn record(id: u8) {
    let Some(p) = now::player(id) else { return };
    let name = roles_of(p, true);
    let mut all = S.roles.borrow_mut();
    let list = all.entry(id).or_default();
    if list.last() != Some(&name) { list.push(name); }
}

fn chain_of(id: u8) -> Option<Vec<String>> { S.roles.borrow().get(&id).filter(|h| h.len() > 1).cloned() }

/// Without the colour and size marks.
fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(a) = rest.find('<') {
        // as "<.*?>": a mark ends in the same line
        match rest[a..].find(['>', '\n']).filter(|i| rest.as_bytes()[a + i] == b'>') {
            Some(i) => { out += &rest[..a]; rest = &rest[a + i + 1..]; }
            None => { out += &rest[..a + 1]; rest = &rest[a + 1..]; }
        }
    }
    out + rest
}

/// Puts the chain where the role stands now.
fn replaced(text: &str, role: &str, history: &[String], colors: bool) -> String {
    let mut chain = history.join(ARROW);
    if !colors { chain = plain(&chain); }
    match Some(role).filter(|r| !r.is_empty()).and_then(|r| text.rfind(r)) {
        Some(at) => format!("{}{chain}{}", &text[..at], &text[at + role.len()..]),
        None => chain,
    }
}

patch_tor! { TEXT = RoleInfo::M_GetRolesString, (p: PlayerControl, colors: bool, modifiers: bool, quiet: bool) -> (result: Str); postfix {
    if p.is_null() || result.is_null() || !now::client().is_some_and(|c| c.GameState() == InnerNetClient_GameStates::Ended) { return; }
    let Some(history) = chain_of(p.PlayerId()) else { return };
    result = Str::new(&replaced(&result.to_string(), &roles_of(p, colors), &history, colors));
} }

patch! { END = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); prefix @FIRST {
    if !S.started.get() { return Run; }
    let ids: Vec<u8> = S.roles.borrow().keys().copied().collect();
    for id in ids { if let Err(e) = guard(|| record(id)) { warning!("[Chaos] final role record failed: {e}"); } }
    Run
} }

/// Long chains run off the screen: keep the newest roles that fit.
fn trim_summary() {
    let chains: Vec<Vec<String>> = S.roles.borrow().values().filter(|h| h.len() > 1).cloned().collect();
    if chains.is_empty() { return; }
    let texts = UObject::find_all::<TMP_Text>(false);
    let Some(summary) = texts.iter().find(|t| t.alive() && !t.text().is_null() && t.text().to_string().contains(MARKER)) else { return };
    let Some(cam) = Camera::main().live() else { return };
    let right = cam.ViewportToWorldPoint(v3(1.0, 1.0, cam.nearClipPlane())).x;
    let corners = Arr::values(C_VECTOR3.get(), &[Vector3::ZERO; 4]);
    summary.rectTransform().GetWorldCorners(corners);
    let room = right - corners.get(0).x - 0.15;
    if room <= 1.0 { return; }
    summary.set_enableWordWrapping(false);
    let mut changed = false;
    let lines: Vec<String> = summary.text().to_string().split('\n').map(|line| {
        if !line.contains(ARROW) || summary.GetPreferredValues_String(line).x <= room { return line.to_string(); }
        let shorter = shorten(line, &chains, |candidate| summary.GetPreferredValues_String(candidate).x <= room);
        changed |= shorter.is_some();
        shorter.unwrap_or_else(|| line.to_string())
    }).collect();
    if changed {
        let text = lines.join("\n");
        summary.set_text(text.as_str());
        Helpers::set_previousEndGameSummary(format!("<size=110%>{text}</size>").as_str());
    }
}
/// The first chain that stands in the line, cut from the front until it fits (at least the last role stays).
fn shorten(line: &str, chains: &[Vec<String>], fits: impl Fn(&str) -> bool) -> Option<String> {
    for history in chains {
        let full = history.join(ARROW);
        if !line.contains(&full) { continue; }
        for keep in (1..history.len()).rev() {
            let candidate = line.replace(&full, &format!("...{ARROW}{}", history[history.len() - keep..].join(ARROW)));
            if keep == 1 || fits(&candidate) { return Some(candidate); }
        }
        break;
    }
    None
}
patch! { SCREEN = EndGameManager::M_SetEverythingUp, (this: EndGameManager); postfix @LOW {
    if let Err(e) = guard(trim_summary) { error!("[Chaos] end-game summary trim failed: {e}"); }
} }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chains() {
        let h: Vec<String> = ["<color=#F00>Sheriff</color>", "Mayor", "Seer"].map(String::from).to_vec();
        assert_eq!(plain("a <color=#F00>b</color> < c"), "a b < c");
        assert_eq!(replaced("Ann - Seer (2/3)", "Seer", &h, false), "Ann - Sheriff → Mayor → Seer (2/3)");
        assert_eq!(replaced("Ann", "Seer", &h[1..], true), "Mayor → Seer");
        let line = "Ann - Mayor → Seer → Lighter";
        let c = vec![["Mayor", "Seer", "Lighter"].map(String::from).to_vec()];
        assert_eq!(shorten(line, &c, |_| true).unwrap(), "Ann - ... → Seer → Lighter");
        assert_eq!(shorten(line, &c, |_| false).unwrap(), "Ann - ... → Lighter");
        assert_eq!(shorten("Ben - Seer", &c, |_| true), None);
    }
}
