//! Our options only change rules when the host has them too. A client reads its own value only after it came from the host of
//! this lobby, otherwise the default. The host, freeplay and options marked `always` (communication, display) are exempt.
use super::now;
use il2::prelude::*;
use std::collections::HashSet;

struct State { host_has_mod: Cell<bool>, announced: Cell<Option<bool>>, received: RefCell<HashSet<i32, Same>>, host: Cell<i32>, game: Cell<i32>, resync: Cell<bool> }
static S: MainCell<State> = MainCell::new(State { host_has_mod: Cell::new(true), announced: Cell::new(None), received: RefCell::new(HashSet::with_hasher(Same)), host: Cell::new(i32::MIN), game: Cell::new(i32::MIN), resync: Cell::new(false) });
// ids are small numbers: they are their own hash
#[derive(Clone, Copy)] struct Same;
impl std::hash::BuildHasher for Same { type Hasher = Id; fn build_hasher(&self) -> Id { Id(0) } }
struct Id(u64);
impl std::hash::Hasher for Id { fn finish(&self) -> u64 { self.0.wrapping_mul(0x9E37_79B9_7F4A_7C15) } fn write(&mut self, b: &[u8]) { for x in b { self.0 = self.0 << 8 | *x as u64; } } fn write_i32(&mut self, v: i32) { self.0 = v as u32 as u64; } }

/// Are the features that depend on settings active at all?
pub fn active() -> bool { now::client().is_none() || now::am_host() || S.host_has_mod.get() }

/// A new host in the same lobby keeps the values everybody has agreed on; only another lobby clears them. When this client
/// becomes the host it sends everything once (see `evaluate`).
fn check_host() {
    let Some(c) = now::client() else { return };
    let (host, game) = (c.HostId(), c.GameId());
    if S.host.get() == host && S.game.get() == game { return; }
    if S.game.get() != game { S.received.borrow_mut().clear(); S.resync.set(false); }
    else if S.host.get() != i32::MIN && now::am_host() { S.resync.set(true); }
    S.host.set(host);
    S.game.set(game);
}
/// An option arrived from the host.
pub fn record(id: i32) { check_host(); S.received.borrow_mut().insert(id); }
/// Has the host of this lobby sent this option? (Always true for the host himself.)
pub fn may_use(id: i32) -> bool {
    check_host();
    now::client().is_none() || now::am_host() || (S.host_has_mod.get() && S.received.borrow().contains(&id))
}
/// In the lobby. `host_has_mod`: from the version handshake. True: send all options once, we have just become the host.
pub fn evaluate(host_has_mod: bool) -> bool {
    if now::client().is_none() { return false; }
    check_host();
    set(now::am_host() || host_has_mod);
    let owed = S.resync.replace(false) && now::am_host();
    if owed { info!("[Gate] became host in this lobby: sending a full option sync."); }
    owed
}
pub fn reset_on_join() {
    S.received.borrow_mut().clear();
    S.host.set(i32::MIN);
    S.game.set(i32::MIN);
    S.resync.set(false);
    set(now::am_host());
}
fn set(active: bool) {
    S.host_has_mod.set(active);
    if S.announced.replace(Some(active)) == Some(active) { return; }
    if active { info!("[Gate] settings-driven features are active."); }
    else { info!("[Gate] host is missing TOR - Forgotten Fixes: settings-driven features are disabled locally (options fall back to their defaults)."); }
}
