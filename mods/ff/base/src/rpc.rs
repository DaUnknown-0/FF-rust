//! The message channel of the mod: call id 240, then one byte for the module, then the module's own payload.
//!
//! Older builds do not know 240, so migrated features send twice: first on their old call id, then here (`send_dual`). New
//! builds apply both copies, which is only right for messages that may be applied twice. The old id may only disappear in a
//! breaking release. The module bytes are the old call ids (244 SidekickAllowed, 245 MultiModifiers, 248 SelfLimp, ...).
use super::now;
use game::*;
use il2::prelude::*;

pub const CALL_ID: u8 = 240;
pub type Handler = fn(MessageReader, PlayerControl);
static MODULES: MainCell<RefCell<[Option<Handler>; 256]>> = MainCell::new(RefCell::new([None; 256]));
static LEGACY: MainCell<RefCell<[Option<Handler>; 256]>> = MainCell::new(RefCell::new([None; 256]));

/// The receiver of a module on the channel: `on_load! { rpc::register(248, receive); }`, `fn receive(r: MessageReader, sender: PlayerControl)`.
pub fn register(module: u8, handler: Handler) {
    if MODULES.borrow_mut()[module as usize].replace(handler).is_some() { error!("[UTSRpc] module byte {module} registered twice - the later handler wins."); }
}
/// The receiver on an old call id of its own. The Other Roles does not get to see the message.
pub fn register_legacy(call_id: u8, handler: Handler) {
    if LEGACY.borrow_mut()[call_id as usize].replace(handler).is_some() { error!("[UTSRpc] call id {call_id} registered twice - the later handler wins."); }
}
pub fn modules() -> Vec<u8> { MODULES.borrow().iter().enumerate().filter(|(_, h)| h.is_some()).map(|(i, _)| i as u8).collect() }

/// A message can go out: right after joining a lobby the local player does not exist yet.
pub fn can_send() -> bool { now::client().is_some() && now::me().is_some() }
/// One message on any call id, to everybody (`to` = -1) or one client.
pub fn send_raw(call_id: u8, to: i32, write: impl FnOnce(MessageWriter)) {
    let (Some(c), Some(me)) = (now::client(), now::me()) else { return };
    let w = c.StartRpcImmediately(me.NetId(), call_id, SendOption::Reliable, to);
    write(w);
    c.FinishRpcImmediately(w);
}
/// A message of a module on the channel.
pub fn send(module: u8, write: impl FnOnce(MessageWriter)) { send_raw(CALL_ID, -1, |w| { w.Write_Byte(module); write(w) }) }
pub fn send_to(client: i32, module: u8, write: impl FnOnce(MessageWriter)) { send_raw(CALL_ID, client, |w| { w.Write_Byte(module); write(w) }) }
/// Old call id first, then the channel. Only for messages that may be applied twice.
pub fn send_dual(module: u8, legacy: u8, write: impl Fn(MessageWriter)) {
    if let Err(e) = guard(|| send_raw(legacy, -1, &write)) { error!("[UTSRpc] legacy send (callId {legacy}) failed: {e}"); }
    if let Err(e) = guard(|| send(module, &write)) { error!("[UTSRpc] channel send (module {module}) failed: {e}"); }
}

patch! { RECEIVE = PlayerControl::M_HandleRpc, (this: PlayerControl, call_id: u8, reader: MessageReader);
    prefix @HIGH {
        if call_id != CALL_ID { return Run; }
        let module = reader.ReadByte();
        let handler = MODULES.borrow()[module as usize];
        match handler {
            Some(h) => { if let Err(e) = guard(|| h(reader, this)) { error!("[UTSRpc] dispatch failed: {e}"); } }
            None => warning!("[UTSRpc][DIAG] unknown module byte {module} on channel {CALL_ID} - ignored."),
        }
        Skip
    }
}
patch! { RECEIVE_OLD = PlayerControl::M_HandleRpc, (this: PlayerControl, call_id: u8, reader: MessageReader);
    prefix {
        let handler = LEGACY.borrow()[call_id as usize];
        let Some(h) = handler else { return Run };
        if let Err(e) = guard(|| h(reader, this)) { error!("[UTSRpc] call id {call_id} failed: {e}"); }
        Skip
    }
}
