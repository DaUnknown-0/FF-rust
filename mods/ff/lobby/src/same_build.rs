//! Every mod plays only with the same version of itself, all four numbers, and Rust only with Rust (the Mod-Sync fetches the version of the host). Different mods may have different
//! versions, and a mod that only one side has is none of this file's business: it says itself what goes on without it, as in C# (the button
//! "Play without Halloween"). This side sees to it alone, the C# mods know nothing about it:
//! * host: no round begins while somebody does not fit, and after a short while whoever does not fit is removed;
//! * guest: leaves a lobby whose host runs something else, and says which mod it is.
//! Who runs what comes from the handshake (this mod, version and build) and from the mod inventory (all others).
use crate::{handshake, mod_inventory};
use ff_base::prelude::*;
use ff_base::{toast, VERSION};
use ff_base::version::Version;
use ff_manager::mod_catalog::{self, LocalModState};
use ff_manager::{mod_check, rust_switch};

/// Seconds from the first look at somebody's character. Whoever only has other mods than the host may still use the Mod-Sync.
const TELL: f32 = 4.0;
const TELL_SILENT: f32 = 10.0; // has not said anything yet: a slow start looks the same as no mod at all
const REMOVE: f32 = 15.0; // more than LEAVE: then the player has read the reason and is gone
const REMOVE_OTHER_MODS: f32 = 60.0;
const LEAVE: f32 = 10.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fit { Exact, /** Another version, which the Mod-Sync can fetch */ OtherMods, /** A mod that is in Rust on one side only */ OtherRust, OtherBuild }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Step { Wait, Tell, Remove }
fn fit(client: i32) -> Fit {
    if !handshake::same_build(client) { return Fit::OtherBuild; }
    if mod_inventory::of(client).is_none() { return Fit::OtherMods; }
    match mod_check::current().players.iter().find(|p| p.client == client && p.differs) { None => Fit::Exact, Some(p) if p.rust => Fit::OtherRust, Some(_) => Fit::OtherMods }
}
fn step(fit: Fit, waited: f32, told: bool, silent: bool) -> Step {
    let remove = match fit { Fit::Exact => return Step::Wait, Fit::OtherMods => REMOVE_OTHER_MODS, Fit::OtherRust | Fit::OtherBuild => REMOVE };
    if waited >= remove { Step::Remove } else if waited >= (if silent { TELL_SILENT } else { TELL }) && !told { Step::Tell } else { Step::Wait }
}

#[derive(Clone, Copy)]
struct Wait { client: i32, since: f32, told: bool }
struct State { waits: RefCell<Vec<Wait>>, next: Cell<f32>, host_since: Cell<f32>, names: RefCell<String> }
static S: MainCell<State> = MainCell::new(State { waits: RefCell::new(Vec::new()), next: Cell::new(0.0), host_since: Cell::new(0.0), names: RefCell::new(String::new()) });

fn reset() { S.waits.borrow_mut().clear(); S.host_since.set(0.0); S.names.borrow_mut().clear(); }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { reset(); } }

/// Which mods of this player are different, without colours.
fn issues(client: i32) -> String {
    let own = handshake::version_of(client).filter(|_| !handshake::same_build(client) && mod_inventory::of(client).is_some_and(|i| i.rust)).map(|v| handshake::plain(&trf("uts.modcheck.version", &[&"Forgotten Fixes", &v.name(), &VERSION.name()])));
    own.into_iter().chain(mod_check::current().players.iter().find(|p| p.client == client).into_iter().flat_map(|p| p.issues.iter().map(|i| handshake::plain(i)))).collect::<Vec<_>>().join(", ")
}
/// Names of everybody who does not fit, also of those who are still coming in. "" when the round may begin.
fn not_fitting(c: AmongUsClient) -> String {
    let own = c.ClientId();
    let all = c.allClients();
    let names: Vec<String> = all.iter().filter(|x| !x.is_null() && x.Id() != own && (!x.Character().alive() || fit(x.Id()) != Fit::Exact)).map(|x| {
        let (name, why) = (crate::no_tags(&x.PlayerName().to_string()), if x.Character().alive() { issues(x.Id()) } else { String::new() });
        if why.is_empty() { name } else { format!("{name} ({why})") }
    }).collect();
    names.join(", ")
}
/// The line for the host in the corner of the lobby.
pub fn blocked() -> Option<String> { let n = S.names.borrow(); (!n.is_empty()).then(|| trf("uts.samebuild.blocked", &[&*n])) }

patch! { BEGIN = GameStartManager::M_BeginGame, (this: GameStartManager); prefix @HIGH {
    let Some(c) = now::client().filter(|_| now::am_host()) else { return Run };
    let names = not_fitting(c);
    if names.is_empty() { return Run; }
    info!("[SameBuild] start blocked, not the same version: {names}");
    toast::warn(&trf("uts.samebuild.blocked", &[&names]));
    *S.names.borrow_mut() = names;
    Skip
} }

every_frame! { TICK @8; {
    let t = engine::real_time();
    if t < S.next.get() { return; }
    S.next.set(t + 0.5);
    let (Some(screen), Some(c)) = (now::lobby_screen(), now::client()) else { return reset() };
    if now::me().is_none() { return; }
    if now::am_host() { S.host_since.set(0.0); host(c, screen, t) } else { S.waits.borrow_mut().clear(); S.names.borrow_mut().clear(); guest(c, t) }
} }

fn host(c: AmongUsClient, screen: GameStartManager, t: f32) {
    let own = c.ClientId();
    let mut here = Vec::new();
    for x in c.allClients().iter().filter(|x| !x.is_null() && x.Id() != own && x.Character().alive()) {
        let (client, fit) = (x.Id(), fit(x.Id()));
        here.push(client);
        let mut l = S.waits.borrow_mut();
        if fit == Fit::Exact { l.retain(|w| w.client != client); continue; }
        let i = l.iter().position(|w| w.client == client).unwrap_or_else(|| { l.push(Wait { client, since: t, told: false }); l.len() - 1 });
        let w = l[i];
        match step(fit, t - w.since, w.told, !handshake::client_has_mod(client) && mod_inventory::of(client).is_none()) {
            Step::Wait => {}
            Step::Tell => { l[i].told = true; drop(l); tell(client, fit); }
            Step::Remove => {
                l.remove(i);
                drop(l);
                info!("[SameBuild] client {client} removed: {fit:?}, {}", handshake::said(client));
                c.KickPlayer(client, false);
            }
        }
    }
    S.waits.borrow_mut().retain(|w| here.contains(&w.client));
    let names = not_fitting(c);
    // Somebody came in while the numbers were running.
    if !names.is_empty() && screen.startState() == GameStartManager_StartingStates::Countdown { screen.ResetStartState(); }
    *S.names.borrow_mut() = names;
}
/// A line in the chat with the name of this player. It goes to everybody: a chat line to a single player counts as cheating on the servers
/// (Impostor, ValidateBroadcast), and they throw out who sent it, the host. That was so in 2.0.0.
fn tell(client: i32, fit: Fit) {
    let rust = mod_inventory::of(client).is_some_and(|i| i.rust);
    let text = if fit == Fit::OtherBuild && !rust { trf("uts.samebuild.chat", &[&VERSION.name()]) } else { trf("uts.samebuild.chat_mods", &[&issues(client)]) };
    let (Some(c), Some(me)) = (now::client(), now::me()) else { return };
    let name = c.allClients().iter().find(|x| !x.is_null() && x.Id() == client).map(|x| crate::no_tags(&x.PlayerName().to_string())).unwrap_or_default();
    me.RpcSendChat(&line(&name, &text));
}

/// The game takes 100 characters at most.
fn line(name: &str, text: &str) -> String { let all = if name.trim().is_empty() { text.into() } else { format!("{name}: {text}") }; all.chars().take(100).collect() }

/// The mods of the host that this player has as well, but in Rust on one side only, as "name version (kind)", theirs and ours. Another
/// version of the same kind is offered by the Mod-Sync. Atlas counts only with one of its maps, that the host decides.
fn others(host: i32) -> Vec<(String, String)> {
    let Some(theirs) = mod_inventory::of(host) else { return Vec::new() };
    mod_catalog::inventory().rows.iter().filter(|r| !r.entry.not_shared() && !r.entry.board_gated).filter_map(|r| {
        let h = theirs.get(r.entry.id).filter(|h| h.state == LocalModState::Active as u8)?;
        let mine = (r.version.filter(|_| r.state == LocalModState::Active), rust_switch::is_rust(r.entry.guid));
        differs(h.rust, mine).then(|| (format!("{} {}", r.entry.short, mod_check::kind(h.version, h.rust)), mod_check::kind(mine.0, mine.1)))
    }).collect()
}
fn differs(theirs_in_rust: bool, mine: (Option<Version>, bool)) -> bool { mine.0.is_some() && theirs_in_rust != mine.1 }

fn guest(c: AmongUsClient, t: f32) {
    let host = c.HostId();
    let (same, others) = (handshake::same_build(host), others(host));
    if same && others.is_empty() || !c.allClients().iter().any(|x| !x.is_null() && x.Id() == host && x.Character().alive()) { return S.host_since.set(0.0); }
    if S.host_since.get() == 0.0 { S.host_since.set(t); }
    if t - S.host_since.get() < LEAVE { return; }
    S.host_since.set(0.0);
    let own = handshake::version_of(host).filter(|_| !same && mod_inventory::of(host).is_some_and(|i| i.rust)).map(|v| (format!("Forgotten Fixes {}", mod_check::kind(Some(v), true)), mod_check::kind(Some(VERSION), true)));
    let all: Vec<_> = own.into_iter().chain(others).collect();
    let list = |f: fn(&(String, String)) -> &str| all.iter().map(f).collect::<Vec<_>>().join(", ");
    // Forgotten Fixes in C#, or none: the answer is the button, whatever else differs
    let text = if all.is_empty() || !same && !mod_inventory::of(host).is_some_and(|i| i.rust) { tr("uts.samebuild.left_none") } else { trf("uts.samebuild.left_other", &[&list(|x| &x.0), &list(|x| &x.1)]) };
    info!("[SameBuild] leaving, the host runs something else: {} {}", handshake::said(host), list(|x| &x.0));
    // The entry for the way back stays: after the change in the Mod Manager and the restart the main menu leads straight back here.
    // the menu reads the reason from here; only a disconnect that comes from the server fills it by itself
    c.set_LastCustomDisconnect(&text);
    c.HandleDisconnect(DisconnectReasons::Custom, &text);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn steps() {
        assert_eq!([0.0, 100.0].map(|t| step(Fit::Exact, t, false, false)), [Step::Wait; 2]);
        assert_eq!([0.0, 4.0, 14.9, 15.0].map(|t| step(Fit::OtherBuild, t, false, false)), [Step::Wait, Step::Tell, Step::Tell, Step::Remove]);
        assert_eq!([4.0, 15.0].map(|t| step(Fit::OtherRust, t, true, false)), [Step::Wait, Step::Remove]);
        assert_eq!([5.0, 59.0, 60.0].map(|t| step(Fit::OtherMods, t, true, false)), [Step::Wait, Step::Wait, Step::Remove]);
        // still loading, or without the mod
        assert_eq!([4.0, 9.9, 10.0, 15.0].map(|t| step(Fit::OtherBuild, t, false, true)), [Step::Wait, Step::Wait, Step::Tell, Step::Remove]);
    }
    #[test]
    fn says_who_is_meant() {
        assert_eq!(line("Blue", "please update"), "Blue: please update");
        assert_eq!(line(" ", "please update"), "please update");
        assert_eq!(line("Blue", &"ü".repeat(200)).chars().count(), 100);
    }
    #[test]
    fn what_differs() {
        let v = |s| Version::parse(s);
        assert!(differs(true, (v("1.7.1.1"), false)) && differs(false, (v("1.7.1.1"), true)));
        // the same kind: another version is for the Mod-Sync
        assert!(!differs(true, (v("1.7.1.1"), true)) && !differs(false, (v("1.4.0"), false)));
        // not there at all: the mod itself knows what to do without
        assert!(!differs(true, (None, false)));
    }
}
