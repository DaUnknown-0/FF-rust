//! Only the exact same build may play together: while the Rust mods are a test version, a lobby is either all Rust in one version or
//! all C#. This side sees to it alone, the C# mods know nothing about it:
//! * host: no round begins while somebody does not fit, and after a short while whoever does not fit is removed;
//! * guest: leaves a lobby whose host runs something else, and says why.
//! Who runs what comes from the handshake (this mod, version and build) and from the mod inventory (all others).
use crate::{handshake, mod_inventory};
use ff_base::prelude::*;
use ff_base::{toast, VERSION};
use ff_manager::mod_check;

/// Seconds from the first look at somebody's character. Whoever only has other mods than the host may still use the Mod-Sync.
const TELL: f32 = 4.0;
const REMOVE: f32 = 15.0;
const REMOVE_OTHER_MODS: f32 = 60.0;
const LEAVE: f32 = 10.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fit { Exact, OtherMods, OtherBuild }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Step { Wait, Tell, Remove }
fn fit(client: i32) -> Fit {
    if !handshake::same_build(client) { Fit::OtherBuild } else if mod_inventory::of(client).is_none() || mod_check::has_issues(client) { Fit::OtherMods } else { Fit::Exact }
}
fn step(fit: Fit, waited: f32, told: bool) -> Step {
    let remove = match fit { Fit::Exact => return Step::Wait, Fit::OtherMods => REMOVE_OTHER_MODS, Fit::OtherBuild => REMOVE };
    if waited >= remove { Step::Remove } else if waited >= TELL && !told { Step::Tell } else { Step::Wait }
}

#[derive(Clone, Copy)]
struct Wait { client: i32, since: f32, told: bool }
struct State { waits: RefCell<Vec<Wait>>, next: Cell<f32>, host_since: Cell<f32>, names: RefCell<String> }
static S: MainCell<State> = MainCell::new(State { waits: RefCell::new(Vec::new()), next: Cell::new(0.0), host_since: Cell::new(0.0), names: RefCell::new(String::new()) });

fn reset() { S.waits.borrow_mut().clear(); S.host_since.set(0.0); S.names.borrow_mut().clear(); }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { reset(); } }

/// Names of everybody who does not fit, also of those who are still coming in. "" when the round may begin.
fn not_fitting(c: AmongUsClient) -> String {
    let own = c.ClientId();
    let all = c.allClients();
    let names: Vec<String> = all.iter().filter(|x| !x.is_null() && x.Id() != own && (!x.Character().alive() || fit(x.Id()) != Fit::Exact)).map(|x| crate::no_tags(&x.PlayerName().to_string())).collect();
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
        match step(fit, t - w.since, w.told) {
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
/// A line in the chat that only this player gets. The game takes 100 characters at most.
fn tell(client: i32, fit: Fit) {
    let text = if fit == Fit::OtherBuild { trf("uts.samebuild.chat", &[&VERSION.name()]) } else {
        let issues = mod_check::current().players.iter().find(|p| p.client == client).map(|p| p.issues.iter().map(|i| handshake::plain(i)).collect::<Vec<_>>().join(", ")).unwrap_or_default();
        trf("uts.samebuild.chat_mods", &[&issues])
    };
    let text: String = text.chars().take(100).collect();
    const SEND_CHAT: u8 = 13;
    rpc::send_raw(SEND_CHAT, client, |w| w.Write_String(&text));
}

fn guest(c: AmongUsClient, t: f32) {
    let host = c.HostId();
    if handshake::same_build(host) || !c.allClients().iter().any(|x| !x.is_null() && x.Id() == host && x.Character().alive()) { return S.host_since.set(0.0); }
    if S.host_since.get() == 0.0 { S.host_since.set(t); }
    if t - S.host_since.get() < LEAVE { return; }
    S.host_since.set(0.0);
    let text = match handshake::version_of(host).filter(|_| mod_inventory::of(host).is_some_and(|i| i.rust)) { Some(v) => trf("uts.samebuild.left_other", &[&format!("Rust {}", v.name()), &format!("Rust {}", VERSION.name())]), None => tr("uts.samebuild.left_none") };
    info!("[SameBuild] leaving, the host runs something else: {}", handshake::said(host));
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
        assert_eq!([0.0, 100.0].map(|t| step(Fit::Exact, t, false)), [Step::Wait; 2]);
        assert_eq!([0.0, 4.0, 14.9, 15.0].map(|t| step(Fit::OtherBuild, t, false)), [Step::Wait, Step::Tell, Step::Tell, Step::Remove]);
        assert_eq!([5.0, 59.0, 60.0].map(|t| step(Fit::OtherMods, t, true)), [Step::Wait, Step::Wait, Step::Remove]);
    }
}
