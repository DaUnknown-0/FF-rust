//! ChanceVersionHandshake.cs: who in the lobby has the Chance Modifier. Own call id, and unlike the shared handshake four numbers of the version.
use crate::net::RPC_HANDSHAKE;
use crate::prelude::*;
use crate::{chance, GUID, NAME, VERSION};
use common::handshake::Again;
use common::payload::{Payload, Res};
use common::version::Version;
use il2::host;
use std::collections::BTreeMap;

type Build = [u8; 16];
#[derive(Clone, Copy)]
struct Peer { version: Version, build: Build }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Verdict { Older, Newer, Modified, Same }

struct State { peers: RefCell<BTreeMap<i32, Peer>>, sent: Cell<bool>, again: Again, news: Cell<bool>, message: RefCell<String>, next: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { peers: RefCell::new(BTreeMap::new()), sent: Cell::new(false), again: Again::new(), news: Cell::new(true), message: RefCell::new(String::new()), next: Cell::new(0.0) });

/// The same for every Rust build of a version; a C# DLL says the id of its module here.
fn my_build() -> Build {
    let mut g = [0; 16];
    g.copy_from_slice(&kit::sha256(format!("{NAME} native {:?}", VERSION.0).as_bytes())[..16]);
    g
}
/// Guid.ToString() of .NET: the first three groups are little-endian.
fn guid_text(b: &Build) -> String {
    const ORDER: [usize; 16] = [3, 2, 1, 0, 5, 4, 7, 6, 8, 9, 10, 11, 12, 13, 14, 15];
    ORDER.iter().enumerate().map(|(i, &at)| format!("{}{:02x}", if matches!(i, 4 | 6 | 8 | 10) { "-" } else { "" }, b[at])).collect()
}
fn judge(p: &Peer) -> Verdict {
    match VERSION.cmp(&p.version) { std::cmp::Ordering::Greater => Verdict::Older, std::cmp::Ordering::Less => Verdict::Newer, _ if p.build != my_build() => Verdict::Modified, _ => Verdict::Same }
}
fn peer(client: i32) -> Option<Peer> { S.peers.borrow().get(&client).copied() }
fn keep(client: i32, p: Peer) { S.peers.borrow_mut().insert(client, p); S.news.set(true); }

/// Somebody has said a version at all.
pub fn any() -> bool { !S.peers.borrow().is_empty() }
/// The player runs exactly the version of this mod: only then does he get values.
pub fn has_my_version(client: i32) -> bool { peer(client).is_some_and(|p| p.version == VERSION) }

fn share() {
    let Some(c) = now::client().filter(|_| rpc::can_send()) else { return };
    let (v, build, client) = (VERSION.0, my_build(), c.ClientId());
    rpc::send_raw(RPC_HANDSHAKE, -1, |w| {
        for n in &v[..3] { w.Write_Byte(*n as u8); }
        w.WritePacked(client);
        w.Write_Byte(if v[3] < 0 { 0xFF } else { v[3].min(254) as u8 });
        for b in build { w.Write_Byte(b); }
    });
    keep(client, Peer { version: VERSION, build });
}
fn parse(p: &mut Payload) -> Res<Peer> {
    let mut v = [p.byte()? as i32, p.byte()? as i32, p.byte()? as i32, -1];
    p.packed()?;
    let mut build = [0; 16];
    if p.remaining() >= 17 {
        let revision = p.byte()?;
        if revision != 0xFF { v[3] = revision as i32; }
        for b in &mut build { *b = p.byte()?; }
    }
    Ok(Peer { version: Version(v), build })
}
/// The version belongs to whoever sent the message, whatever client id he writes into it.
pub fn receive(r: MessageReader, sender: i32) {
    if let Ok(p) = Payload::peek(r).and_then(|mut p| parse(&mut p)) { keep(sender, p); }
}

/// Everybody who has a character and data.
fn mismatch() -> String {
    let Some(c) = now::client() else { return String::new() };
    let mut out = String::new();
    for x in c.allClients().iter() {
        if x.is_null() || !x.Character().alive() { continue; }
        let Some(data) = now::data(x.Character()) else { continue };
        let name = data.PlayerName().to_string();
        let line = match peer(x.Id()) {
            None => format!("{name} is missing the Chance Modifier (or has a different version)"),
            Some(p) => match judge(&p) {
                Verdict::Older => format!("{name} has an older Chance Modifier (v{})", p.version),
                Verdict::Newer => format!("{name} has a newer Chance Modifier (v{})", p.version),
                Verdict::Modified => format!("{name} has a modified Chance Modifier v{} <size=30%>({})</size>", p.version, guid_text(&p.build)),
                Verdict::Same => continue,
            },
        };
        out += &format!("<color=#FF0000FF>{line}\n</color>");
    }
    out
}
fn publish() {
    if now::client().is_none() || !S.news.replace(false) { return; }
    let rows: Vec<(i32, String)> = S.peers.borrow().iter().map(|(client, p)| {
        let code = match judge(p) { Verdict::Older => "old", Verdict::Newer => "new", Verdict::Modified => "mod", Verdict::Same => "ok" };
        (*client, format!("{code}\u{1f}{}", p.version))
    }).collect();
    common::handshake::board(GUID, "Chance", &rows);
}
/// Forgotten Fixes lists all mods in one check of its own: then this mod writes none.
fn combined_check() -> bool {
    const DICT: &str = "System.Collections.Generic.Dictionary{string,System.Object}";
    let data = host::data("ModManager.RegisteredMod.com.tormod.usefultorstuff");
    if data.is_null() { return false; }
    if !data.is(DICT) || !thunk!("call|System.Collections.Generic.Dictionary{string,System.Object}|ContainsKey" => bool, &data => &Managed, Str::new("RuntimeEnabled") => Str) { return true; }
    let running = thunk!("call|System.Collections.Generic.Dictionary{string,System.Object}|get_Item" => Managed, &data => &Managed, Str::new("RuntimeEnabled") => Str);
    !running.is("System.Boolean") || running.as_bool()
}
fn others_missing() -> bool {
    now::client().is_some_and(|c| c.allClients().iter().any(|x| !x.is_null() && x.Character().alive() && x.Id() != c.ClientId() && peer(x.Id()).is_none()))
}
fn lobby(screen: GameStartManager) {
    if now::me().is_some() && !S.sent.replace(true) { share(); }
    if now::client().is_none() { return; }
    if S.again.due() { if others_missing() { S.again.used(); share(); } else { S.again.stop(); } }
    publish();
    if !now::am_host() || screen.startState() == GameStartManager_StartingStates::Countdown { return; }
    let t = engine::real_time();
    if t >= S.next.get() {
        S.next.set(t + 0.25);
        let mut message = match guard(combined_check) { Ok(true) => String::new(), _ => mismatch() };
        let note = chance::no_effect_note();
        if !note.is_empty() { message = if message.is_empty() { note } else { format!("{message}\n{note}") }; }
        *S.message.borrow_mut() = message;
    }
    write(screen);
}
fn write(screen: GameStartManager) {
    let message = S.message.borrow().clone();
    if message.is_empty() { return; }
    let Some(text) = screen.GameStartText().live() else { return };
    let before = text.text().to_string();
    let shown = screen.GameStartTextParent().live().is_some_and(|g| g.activeSelf());
    if !shown || before.is_empty() {
        text.set_text(message);
        text.transform().set_localPosition(screen.StartButton().transform().localPosition() + v3(0.0, 5.0, 0.0));
        text.transform().set_localScale(v3(2.0, 2.0, 1.0));
        screen.GameStartTextParent().SetActive(true);
    } else if !before.contains(&message) {
        text.set_text(format!("{before}\n{message}"));
    }
}

patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix {
    S.peers.borrow_mut().clear();
    S.news.set(true);
    S.sent.set(false);
    S.again.arm();
} }
patch! { SOMEBODY = AmongUsClient::M_OnPlayerJoined, (this: AmongUsClient, client: ClientData); postfix {
    S.again.arm();
    if now::me().is_some() { share(); }
} }
patch! { SCREEN = GameStartManager::M_Start, (this: GameStartManager); postfix { S.sent.set(false); S.again.arm(); } }
patch! { UPDATE = GameStartManager::M_Update, (this: GameStartManager); postfix @LOW { lobby(this); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guid() {
        let b: Build = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        assert_eq!(guid_text(&b), "03020100-0504-0706-0809-0a0b0c0d0e0f");
    }
}
