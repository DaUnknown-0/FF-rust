//! Players who have left, where The Other Roles still expects them, and its `/role` command.
use ff_base::prelude::*;
use tor::{Jackal, MeetingHudPatch, OnGameEndPatch, RPCProcedure, RoleInfo, Sidekick};

// -------------------------------------------------------------------------------------------------- /role

const README: &str = "https://raw.githubusercontent.com/TheOtherRolesAU/TheOtherRoles/main/README.md";
const RETRY: f32 = 30.0;
/// When the page was asked for last, and whether that still runs.
static ASKED: MainCell<Cell<(f32, bool)>> = MainCell::new(Cell::new((f32::NEG_INFINITY, false)));
fn load_again() {
    let (last, busy) = ASKED.get();
    if busy || engine::real_time() - last < RETRY { return; }
    ASKED.set((engine::real_time(), true));
    task::spawn(async {
        let page = kit::work(|| kit::http::get(README, "TheOtherRoles").and_then(|r| if r.ok() { Ok(r.text()) } else { Err(format!("status {}", r.status)) })).await;
        ASKED.set((ASKED.get().0, false));
        match page.and_then(|p| p) {
            Ok(text) => if RoleInfo::ReadmePage().is_empty() { RoleInfo::set_ReadmePage(&text) },
            Err(e) => warning!("[TorNullGuards] README reload failed: {e}"),
        }
    });
}
/// What the page says about a role. The last section of the page has no options behind it.
fn section<'a>(page: &'a str, role: &str) -> Option<&'a str> {
    let from = &page[page.find(&format!("## {role}"))?..];
    Some(&from[..from.find("### Game Options").unwrap_or(from.len())])
}
/// `own`: the texts of the role itself, for roles that the page does not know (all roles of other mods).
fn describe(page: &str, role: &str, own: &[String]) -> String {
    if page.is_empty() { return format!("{role}: description unavailable (the role list could not be downloaded). Retrying in the background - try /role again in a moment."); }
    if let Some(s) = section(page, role) { return s.to_string(); }
    match own.iter().find(|t| !t.trim().is_empty()) { Some(t) => format!("{role}: {t}"), None => format!("{role}: no description found in the role list.") }
}
// TOR waits in an endless loop for the page. Nobody needs this before the first /role.
static ROLE_ASKED: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
patch_tor! { DESCRIPTION = RoleInfo::M_GetRoleDescription, (role: RoleInfo) -> (text: Str); when { ROLE_ASKED.get() } prefix {
    if role.is_null() { text = Str::new(""); return Skip; }
    let page = RoleInfo::ReadmePage().to_string();
    if page.is_empty() { load_again(); }
    text = Str::new(&describe(&page, &role.name().to_string(), &[role.introDescription().to_string(), role.shortDescription().to_string()]));
    Skip
} }
patch! { SEND = ChatController::M_SendChat, (this: ChatController); prefix @FIRST {
    if !ROLE_ASKED.get() && this.freeChatField().live().is_some_and(|f| f.Text().to_string().to_lowercase().starts_with("/role")) {
        ROLE_ASKED.set(true);
        DESCRIPTION.install();
    }
    Run
} }

// -------------------------------------------------------------------------------------------------- players who have left

// The Bait reports itself some seconds later. When that player has left, body and data are still there, and the report counts.
patch_tor! { pub REPORT = RPCProcedure::M_uncheckedCmdReportDeadBody, (source: u8, target: u8); when { crate::ready() } prefix {
    if target == u8::MAX || now::player(target).is_some_and(|p| !p.Data().is_null()) { return Run; }
    let data = GameData::Instance().live().map_or(NetworkedPlayerInfo::NULL, |g| g.GetPlayerById(target));
    match now::player(source) {
        Some(p) if !data.is_null() => { p.ReportDeadBody(data); info!("[TorNullGuards] report for the departed player {target} sent via his player info."); }
        _ => info!("[TorNullGuards] dropped report for missing player {target} (reporter {source}) - the body's owner left before the delayed report fired."),
    }
    Skip
} }

/// CustomGameOverReason.TeamJackalWin
const TEAM_JACKAL_WINS: i32 = 11;
/// TOR takes the Jackal for the winner without a look whether there is one. A Sidekick who is left alone takes the place until TOR
/// clears both at the end of the same method.
pub fn lone_sidekick_wins() {
    if OnGameEndPatch::gameOverReason().0 != TEAM_JACKAL_WINS || Jackal::jackal().alive() { return; }
    let Some(sidekick) = Sidekick::sidekick().live().filter(|p| now::data(*p).is_some_and(|d| !d.IsDead())) else { return };
    Jackal::set_jackal(sidekick);
    Sidekick::set_sidekick(PlayerControl::NULL);
    info!("[TorNullGuards] lone surviving Sidekick promoted to Jackal for TeamJackalWin end-game processing.");
}

// TOR gives the votes back one by one and stops at a voter who has left. What comes after that loop is made up for here.
patch_tor! { SHOT = RPCProcedure::M_guesserShoot, (killer: u8, dying: u8, target: u8, role: u8); finalizer |e| {
    let Some(e) = e else { return false };
    error!("[TorNullGuards] guesserShoot threw (likely a disconnected voter) - swallowed: {e}");
    if let Some(m) = MeetingHud::Instance().live().filter(|_| now::am_host()) { let _ = guard(|| m.CheckForEndVoting()); }
    true
} }
patch_tor! { GUESSER_LIST = MeetingHudPatch::M_guesserOnClick, (target: i32, meeting: MeetingHud); finalizer |e| {
    let Some(e) = e else { return false };
    error!("[TorNullGuards] guesserOnClick threw while building the role list (likely a disconnected target) - swallowed: {e}");
    true
} }

#[cfg(test)]
mod tests {
    use super::*;
    const PAGE: &str = "# Roles\n## Jackal\nKills all.\n### Game Options\n| x |\n## Spy\nLooks red.";
    #[test]
    fn descriptions() {
        let none = [String::new(), " ".into()];
        assert_eq!(describe(PAGE, "Jackal", &none), "## Jackal\nKills all.\n");
        assert_eq!(describe(PAGE, "Spy", &none), "## Spy\nLooks red.");
        assert_eq!(describe(PAGE, "Pelican", &none), "Pelican: no description found in the role list.");
        assert_eq!(describe(PAGE, "Pelican", &["".into(), "Eats".into()]), "Pelican: Eats");
        assert!(describe("", "Spy", &["Own".into()]).starts_with("Spy: description unavailable (the role list"));
    }
}
