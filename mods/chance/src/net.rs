//! The call ids of the mod, as C# reads them in PlayerControl.HandleRpc.
use crate::chance::{self, RPC_ACTIVATION, RPC_VALUES};
use crate::chaos::{self, RPC_MODIFIER_CLEAR, RPC_REASSIGN};
use crate::prelude::*;
use crate::{crates, events, handshake, twists};

pub const RPC_HANDSHAKE: u8 = 251;
/// Events, twists and crates share one call id; the first byte says which.
pub const RPC_EXTRAS: u8 = 225;
pub const EXTRA_EVENT: u8 = 0;
pub const EXTRA_TWIST: u8 = 1;
pub const EXTRA_CRATE: u8 = 2;

pub fn open() {
    rpc::register_legacy(RPC_VALUES, values);
    rpc::register_legacy(RPC_REASSIGN, reassign);
    rpc::register_legacy(RPC_MODIFIER_CLEAR, modifier_clear);
    rpc::register_legacy(RPC_ACTIVATION, activation);
    rpc::register_legacy(RPC_HANDSHAKE, |r, sender| if sender.alive() { handshake::receive(r, sender.OwnerId()) });
    rpc::register_legacy(RPC_EXTRAS, extras);
}

pub fn from_host(sender: PlayerControl, call_id: u8, what: &str) -> bool {
    if common::net::is_host(sender) { return true; }
    let (player, owner) = if sender.alive() { (sender.PlayerId().to_string(), sender.OwnerId().to_string()) } else { ("?".into(), "?".into()) };
    warning!("[Chance] Rejected host-only RPC {call_id} ({what}) from non-host sender {player} (owner {owner}).");
    false
}
fn values(r: MessageReader, sender: PlayerControl) {
    if !from_host(sender, RPC_VALUES, "SetValues") { return; }
    let (id, roll) = chance::read_values(r);
    chance::apply(id, roll);
}
fn reassign(r: MessageReader, sender: PlayerControl) {
    if !from_host(sender, RPC_REASSIGN, "ChaosReassign") { return; }
    let player = r.ReadByte();
    let role = r.ReadByte();
    info!("[Chaos] RPC received: player {player} -> role {role}");
    chaos::apply_reassign(player, role);
}
fn modifier_clear(r: MessageReader, sender: PlayerControl) {
    if !from_host(sender, RPC_MODIFIER_CLEAR, "ChaosModifierClear") { return; }
    chaos::apply_modifier_clear(r.ReadByte());
}
fn activation(_: MessageReader, sender: PlayerControl) {
    if from_host(sender, RPC_ACTIVATION, "Activation") { chance::apply_activation(); }
}
fn extras(r: MessageReader, sender: PlayerControl) {
    match r.ReadByte() {
        EXTRA_EVENT => events::receive(r, sender),
        EXTRA_TWIST => twists::receive(r, sender),
        EXTRA_CRATE => crates::receive(r, sender),
        _ => {}
    }
}

/// An extras message of the given kind to everybody.
pub fn send_extra(kind: u8, write: impl FnOnce(MessageWriter)) { rpc::send_raw(RPC_EXTRAS, -1, |w| { w.Write_Byte(kind); write(w) }); }
