//! The way back into the lobby after a restart: code, region and time of every lobby are kept in the config, and for 30 minutes the main
//! menu offers one button that leads straight back. It covers the restart after a mod sync as well as a crash. Whoever leaves by himself
//! or is thrown out gets no such button.
use ff_base::prelude::*;

const MAX_AGE: i64 = 30 * 60;
il2::cfg! {
    CODE: String = ("ModSync", "RejoinCode", "", "Lobby code remembered before a mod sync restart. Cleared once used or expired.");
    REGION: String = ("ModSync", "RejoinRegion", "", "Server region of the remembered lobby.");
    STAMP: String = ("ModSync", "RejoinStamp", "", "UTC timestamp of the remembered lobby (round-trip format). Entries expire after 30 minutes.");
}
/// A restart is coming: leaving the lobby for it does not clear the entry.
static RESTART: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));

fn remember() {
    let Some(c) = now::client().filter(|c| c.GameId() != 0) else { return };
    let code = GameCode::IntToGameName(c.GameId());
    if code.is_null() || code.is_empty() { return; }
    let region = guard(region_name).unwrap_or_default();
    let t = kit::Clock::utc();
    CODE.set(code.to_string());
    REGION.set(region.clone());
    STAMP.set(format!("{}T{}.{:03}0000Z", t.date(), t.time(), t.milli));
    info!("[ModSync] remembered lobby {code} ({region}) for the post-restart rejoin.");
}
fn servers() -> Option<ServerManager> { ServerManager::InstanceRaw().live() }
fn region_name() -> String { servers().map(|s| s.CurrentRegion()).filter(|r| !r.is_null()).map(|r| r.Name().to_string()).unwrap_or_default() }
fn clear() { for c in [&CODE, &REGION, &STAMP] { if !c.get().is_empty() { c.set(String::new()); } } }
provide! { remember_lobby = || { RESTART.set(true); remember(); }; }

/// Seconds since 1970 of "2026-12-27T14:05:09.1230000Z".
fn seconds(stamp: &str) -> Option<i64> {
    let (date, time) = stamp.trim().strip_suffix('Z')?.split_once('T')?;
    let mut n = [0u16; 6];
    let mut parts = date.split('-').chain(time.split('.').next()?.split(':'));
    for x in &mut n { *x = parts.next()?.parse().ok()?; }
    let [year, month, day, hour, minute, second] = n;
    if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 59 { return None; }
    Some(kit::Clock { year, month, day, hour, minute, second, milli: 0 }.seconds())
}
/// Code and region of the lobby from before, while it is fresh.
fn fresh() -> Option<(String, String)> {
    let code = CODE.get().trim().to_uppercase();
    if code.is_empty() { return None; }
    if kit::Clock::utc().seconds() - seconds(&STAMP.get())? > MAX_AGE { clear(); return None; }
    Some((code, REGION.get()))
}
fn switch_region(name: &str) {
    let Some(s) = servers().filter(|_| !name.is_empty()) else { return };
    let same = |r: IRegionInfo| !r.is_null() && r.Name().to_string().to_lowercase() == name.to_lowercase();
    if same(s.CurrentRegion()) { return; }
    match s.AvailableRegions().iter().find(|r| same(*r)) {
        Some(r) => { s.SetRegion(r); info!("[ModSync] rejoin switched region to {name}."); }
        None => warning!("[ModSync] rejoin region '{name}' not available - joining on the current region."),
    }
}
fn join() {
    let Some((code, region)) = fresh() else { return };
    if let Err(e) = guard(|| switch_region(&region)) { warning!("[ModSync] rejoin region switch failed: {e}"); }
    clear();
    let id = GameCode::GameNameToInt(&code);
    if let Some(c) = now::client().filter(|_| id != 0) { c.StartCoroutine_IEnumerator(c.CoJoinOnlineGameFromCode(id)); }
}

patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { RESTART.set(false); remember(); } }
patch! { LEAVES = AmongUsClient::M_ExitGame, (this: AmongUsClient, reason: DisconnectReasons); prefix {
    if !RESTART.get() && matches!(reason, DisconnectReasons::ExitGame | DisconnectReasons::Kicked | DisconnectReasons::Banned) { clear(); }
    Run
} }
// before The Other Roles changes the quit button this is a copy of
patch! { MENU = MainMenuManager::M_Start, (this: MainMenuManager); prefix @FIRST { if let Err(e) = guard(button) { warning!("[ModSync] rejoin button failed: {e}"); } Run } }
fn button() {
    let Some((code, _)) = fresh() else { return };
    let Some(template) = GameObject::Find("ExitGameButton").live() else { return };
    const CYAN: Color = Color::rgb(0.0, 1.0, 1.0);
    let b = instantiate_free(template);
    b.set_name("UTSRejoinButton");
    b.get::<AspectPosition>().set_anchorPoint(v2(0.458, 0.34));
    let press = b.get::<PassiveButton>();
    press.set_OnClick(Button_ButtonClickedEvent::new());
    UnityEvent(press.OnClick().0).AddListener(unity_action(move || { b.SetActive(false); join() }));
    let text = b.get_in_children::<TMP_Text>(false);
    // the code stays off a stream
    let streaming = guard(|| DataManager::Settings().Gameplay().StreamerMode()).unwrap_or(false);
    let label = trf("uts.modsync.rejoin_button", &[&if streaming { "######" } else { &code }]);
    task::spawn_while(move || text.alive(), task::lerp(0.1, move |_| text.SetText_String_Boolean(label.as_str(), true)));
    let paint = move |c: Color| unity_action(move || if text.alive() { text.set_color(c) });
    press.OnMouseOut().AddListener(paint(CYAN));
    press.OnMouseOver().AddListener(paint(Color::WHITE));
    text.set_color(CYAN);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stamps() {
        assert_eq!(seconds("1970-01-02T00:00:01.5000000Z"), Some(86401));
        assert_eq!(seconds("2026-12-27T14:05:09.1230000Z").unwrap() - seconds("2026-12-27T13:35:09Z").unwrap(), 1800);
        for s in ["", "2026-12-27", "2026-13-27T14:05:09Z", "2026-12-27T14:05Z", "2026-12-27T14:05:09.1230000+01:00"] { assert_eq!(seconds(s), None, "{s}"); }
    }
}
