//! The shields of TOR - Forgotten Fixes, for all our mods. Without that mod nobody is protected.
use il2::prelude::*;

#[derive(Clone, Copy)]
pub struct Shields { pub protected: fn(u8) -> bool, pub newcomer: fn(u8) -> bool, pub friendly: fn(bool) }
static NOW: MainCell<Cell<Option<Shields>>> = MainCell::new(Cell::new(None));
pub fn provide(s: Shields) { NOW.set(Some(s)) }

/// Holds a shield against kills: first round, or the seconds after the start.
pub fn protected(player: u8) -> bool { NOW.get().is_some_and(|s| (s.protected)(player)) }
/// First round ever.
pub fn newcomer(player: u8) -> bool { NOW.get().is_some_and(|s| (s.newcomer)(player)) }
/// Looks for a target for something that is no kill: the shields do not hide anybody meanwhile.
pub fn friendly<T>(f: impl FnOnce() -> T) -> T {
    struct Off;
    impl Drop for Off { fn drop(&mut self) { if let Some(s) = NOW.get() { (s.friendly)(false) } } }
    let Some(s) = NOW.get() else { return f() };
    (s.friendly)(true);
    let _off = Off;
    f()
}
