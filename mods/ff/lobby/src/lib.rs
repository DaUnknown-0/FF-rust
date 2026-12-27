//! Package `lobby` of TOR - Forgotten Fixes: who runs which mod (handshake, inventory, sync with the host), the menu and the lines in
//! the lobby, the password in front of the start button, connections and departures.
#![allow(non_upper_case_globals)]
use ff_base::prelude::*;

pub mod connection_light;
pub mod downloads;
pub mod handshake;
pub mod host_consent;
mod leave_log;
pub mod lobby_commands;
pub mod lobby_menu_ui;
mod lobby_text;
pub mod mod_inventory;
pub mod mod_sync;
pub mod mod_sync_ui;
mod password_gate;
mod password_hash;
pub mod rejoin;
mod same_build;
mod wire;

/// Says a thing again to those who have not answered: every 2 seconds, five times per arrival. A player without the mod costs a handful
/// of small messages and then nothing.
struct Again { left: Cell<u8>, at: Cell<f32> }
impl Again {
    const fn new() -> Self { Again { left: Cell::new(0), at: Cell::new(0.0) } }
    fn arm(&self) { self.left.set(5); self.at.set(0.0); }
    fn due(&self) -> bool { self.left.get() > 0 && engine::real_time() >= self.at.get() && now::me().is_some() }
    fn used(&self) { self.left.set(self.left.get().saturating_sub(1)); self.at.set(engine::real_time() + 2.0); }
    fn stop(&self) { self.left.set(0); }
}
/// A line in the own chat. False when there is no chat yet.
fn say(text: &str) -> bool {
    let (Some(chat), Some(me)) = (now::hud().and_then(|h| h.Chat().live()), now::me()) else { return false };
    chat.AddChat(me, text, true);
    true
}
/// A player name inside of rich text must not bring tags of its own.
fn no_tags(name: &str) -> String { name.replace(['<', '>'], "") }
