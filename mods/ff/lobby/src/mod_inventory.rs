//! Which mods of the catalog every client runs, and in which version (module 224). Said once per lobby and whenever somebody joins, so
//! a missing mod is not simply silent: the mod that is there tells about it. Also said with the Mod-Sync switched off, other than in C#:
//! `same_build` needs it, the switch only decides about the offers. Only catalog ids travel, never names or addresses.
use crate::{handshake, mod_sync, wire};
use ff_base::prelude::*;
use ff_base::version::Version;
use ff_manager::mod_catalog::{self, LocalModState};
use ff_manager::mod_check;
use std::rc::Rc;

/// The one of the C# mod is only read: heard there, its Mod-Sync would offer the Rust version like an update from the C# releases.
const MODULE: u8 = 224;
const MODULE_CSHARP: u8 = 255;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Row { pub id: u8, pub state: u8, /** None when missing */ pub version: Option<Version> }
#[derive(Default, PartialEq, Eq, Debug)]
pub struct Inventory { pub rows: Vec<Row>, /** Plugins that are in nobody's catalog, only counted */ pub unknown: i32, /** Said by the Rust version */ pub rust: bool }
impl Inventory {
    pub fn get(&self, id: u8) -> Option<&Row> { self.rows.iter().find(|r| r.id == id) }
    /// Whether this client runs this mod in Rust: all of those have the number of its Forgotten Fixes.
    pub fn in_rust(&self, id: u8) -> bool { self.rust && self.get(id).is_some_and(|r| r.version.is_some() && r.version == mod_catalog::by_guid(GUID).and_then(|e| self.get(e.id)).and_then(|r| r.version)) }
}

struct State { all: RefCell<Vec<(i32, Rc<Inventory>)>>, sent: Cell<bool>, answer: Cell<bool>, next_answer: Cell<f32>, again: crate::Again }
static S: MainCell<State> = MainCell::new(State { all: RefCell::new(Vec::new()), sent: Cell::new(false), answer: Cell::new(false), next_answer: Cell::new(0.0), again: crate::Again::new() });

pub fn of(client: i32) -> Option<Rc<Inventory>> { S.all.borrow().iter().find(|x| x.0 == client).map(|x| x.1.clone()) }
/// None: the host has no Forgotten Fixes, an older one, or has not spoken yet.
pub fn of_host() -> Option<Rc<Inventory>> { of(now::client()?.HostId()) }
fn has(client: i32) -> bool { S.all.borrow().iter().any(|x| x.0 == client) }
/// True: the first one of this client.
fn keep(client: i32, i: Inventory) -> bool {
    let mut l = S.all.borrow_mut();
    let new = !l.iter().any(|x| x.0 == client);
    l.retain(|x| x.0 != client);
    l.push((client, Rc::new(i)));
    new
}
provide! {
    mod_inventory = |client| of(client).map(|i| i.rows.iter().map(|r| (r.id, r.state, r.version)).collect());
    host_mods = || of_host().map(|i| i.rows.iter().filter(|r| r.state == LocalModState::Active as u8).filter_map(|r| Some((r.id, r.version?))).collect());
}

/// count, per mod: id, state, major, minor, build, fourth number (-1: none); then the number of unknown plugins
fn write(i: &Inventory) -> Vec<u8> {
    let mut b = Vec::new();
    wire::packed(&mut b, i.rows.len() as i32);
    for r in &i.rows {
        b.extend([r.id, r.state]);
        let v = r.version.map_or([0, 0, 0, -1], |v| [v.0[0], v.0[1].max(0), v.0[2].max(0), v.0[3]]);
        for n in v { wire::packed(&mut b, n); }
    }
    wire::packed(&mut b, i.unknown);
    b
}
/// Mods that our catalog does not know are left out.
fn read(p: &mut payload::Payload) -> payload::Res<Inventory> {
    let n = p.packed()?;
    if n > 512 { return Err("too many entries"); }
    let mut i = Inventory::default();
    for _ in 0..n {
        let (id, state) = (p.byte()?, p.byte()?);
        let v = [p.packed()? as i32, p.packed()? as i32, p.packed()? as i32, p.packed()? as i32];
        if mod_catalog::by_id(id).is_none() { continue; }
        let state = if state <= LocalModState::Disabled as u8 { state } else { LocalModState::Missing as u8 };
        let version = (state != LocalModState::Missing as u8).then(|| Version([v[0].max(0), v[1].max(0), v[2].max(0), v[3].max(-1)]));
        i.rows.retain(|r| r.id != id);
        i.rows.push(Row { id, state, version });
    }
    i.unknown = p.packed().map_or(0, |n| (n as i32).clamp(0, 999));
    Ok(i)
}
fn share() {
    let Some(c) = now::client().filter(|_| rpc::can_send()) else { return };
    let local = mod_catalog::inventory();
    let version = |r: &mod_catalog::LocalEntry| if r.entry.guid == GUID { r.version.map(|_| handshake::MINE) } else { r.version };
    let i = Inventory { rows: local.rows.iter().map(|r| Row { id: r.entry.id, state: r.state as u8, version: version(r) }).collect(), unknown: local.unknown as i32, rust: true };
    let message = bytes(&write(&i));
    if let Err(e) = guard(|| rpc::send(MODULE, |w| w.Write_Array(message))) { error!("[ModSync] inventory send failed: {e}"); }
    keep(c.ClientId(), i);
}
fn receive_rust(r: MessageReader, sender: PlayerControl) { receive(r, sender, true); }
fn receive_csharp(r: MessageReader, sender: PlayerControl) { receive(r, sender, false); }
fn receive(r: MessageReader, sender: PlayerControl, rust: bool) {
    if !sender.alive() { return; }
    let client = sender.OwnerId();
    let i = match payload::Payload::peek(r).and_then(|mut p| read(&mut p)) { Ok(i) => Inventory { rust, ..i }, Err(e) => { warning!("[ModSync] malformed inventory from client {client} ignored: {e}"); return; } };
    let new = keep(client, i);
    mod_sync::invalidate();
    mod_check::invalidate();
    // The first one from the other end of the host's line is answered with ours, guests do not answer each other.
    if new && now::client().is_some_and(|c| client != c.ClientId() && (now::am_host() || client == c.HostId())) { S.answer.set(true); }
}
on_load! { rpc::register(MODULE, receive_rust); rpc::register(MODULE_CSHARP, receive_csharp); }

patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix {
    S.all.borrow_mut().clear();
    S.sent.set(false);
    S.answer.set(false);
    S.again.arm();
    mod_sync::reset();
    mod_check::invalidate();
} }
patch! { ARRIVED = AmongUsClient::M_OnPlayerJoined, (this: AmongUsClient, who: ClientData); postfix { S.again.arm(); share(); } }
patch! { LOBBY = GameStartManager::M_Start, (this: GameStartManager); postfix { S.sent.set(false); S.again.arm(); } }
every_frame! { TICK @8; {
    if now::lobby_screen().is_none() || now::me().is_none() { return; }
    if !S.sent.replace(true) { share(); return; }
    if S.answer.get() && engine::real_time() >= S.next_answer.get() {
        S.answer.set(false);
        S.next_answer.set(engine::real_time() + 1.0); // several arrivals at once cost one answer
        share();
    }
    if !S.again.due() { return; }
    let Some(c) = now::client() else { return };
    let missing = if now::am_host() { c.allClients().iter().any(|x| !x.is_null() && x.Id() != c.ClientId() && !has(x.Id()) && x.Character().alive()) } else { !has(c.HostId()) };
    if missing { S.again.used(); share(); } else { S.again.stop(); }
} }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bytes_on_the_wire() {
        let row = |id, state, v: Option<[i32; 4]>| Row { id, state, version: v.map(Version) };
        let i = Inventory { rows: vec![row(1, 1, Some([1, 9, 0, -1])), row(3, 2, Some([1, 7, 1, 200])), row(5, 0, None)], unknown: 4, rust: false };
        let j = Inventory { rows: vec![row(1, 1, Some([1, 10, 0, 1])), row(3, 1, Some([1, 10, 0, 1])), row(4, 1, Some([1, 3, 0, -1])), row(5, 0, None)], unknown: 0, rust: true };
        assert_eq!([1, 3, 4, 5].map(|id| (j.in_rust(id), Inventory { rust: false, rows: j.rows.clone(), unknown: 0 }.in_rust(id))), [(true, false), (true, false), (false, false), (false, false)]);
        let b = write(&i);
        assert_eq!(b[..11], [3, 1, 1, 1, 9, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F]);
        assert_eq!(b[11..], [3, 2, 1, 7, 1, 0xC8, 1, 5, 0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F, 4]);
        let read = |b: &[u8]| super::read(&mut payload::Payload::new(b));
        assert_eq!(read(&b), Ok(i));
        // an unknown mod, a state from the future, no number of unknown plugins
        assert_eq!(read(&[2, 200, 1, 1, 0, 0, 0, 4, 9, 1, 0, 0, 0]), Ok(Inventory { rows: vec![row(4, 0, None)], unknown: 0, rust: false }));
        assert!(read(&[2, 1, 1]).is_err() && read(&[0x81, 4]).is_err());
    }
}
