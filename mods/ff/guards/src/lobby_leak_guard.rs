//! What must not outlive the lobby: its start screen, and the chat of the living. Also stops the errors of a start screen that some
//! getter has built out of nothing.
use ff_base::prelude::*;
use tor::{GameStartManagerPatch_GameStartManagerUpdatePatch as TorUpdate, Lovers};

/// An empty start screen: every part is missing, its `Start` and `Update` would throw in every frame.
fn empty(s: GameStartManager) -> bool { s.GameStartText().is_null() && s.StartButton().is_null() }
patch! { START = GameStartManager::M_Start, (this: GameStartManager); prefix @FIRST {
    if !empty(this) { return Run; }
    this.set_enabled(false);
    warning!("[LobbyLeakGuard] an empty GameStartManager was built by a getter, switched off. The in-round cleanup covers the leak.");
    Skip
} }
patch! { COUNTER = GameStartManager::M_SetStartCounter, (this: GameStartManager, sec: i8); prefix {
    if this.GameStartText().alive() { return Run; }
    warning!("[LobbyLeakGuard] SetStartCounter without a start screen - suppressed.");
    Skip
} }
patch_tor! { TOR_PART = TorUpdate::M_Postfix, (screen: GameStartManager); finalizer |e| {
    static LOGGED: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
    if let Some(e) = e { if !LOGGED.replace(true) { warning!("[LobbyLeakGuard] GameStartManager.Update threw ({}) - suppressed (this would otherwise repeat every frame).", e.lines().next().unwrap_or("")); } }
    e.is_some()
} }

/// `ForceClosed` that does not take must not become a loop.
const CLOSES: u8 = 8;
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Clamp { closes: u8, shown: bool, told: bool, stuck: bool }
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Do { close: bool, hide: bool, tell: bool, stuck: bool }
impl Clamp {
    /// The button still says "shown" after it was hidden, and every hiding walks through all menus of the chat: sixty times a second
    /// that crashed the game. So it is hidden once each time it appears.
    fn step(&mut self, window: bool, button: bool) -> Do {
        let mut d = Do::default();
        if !window { self.closes = 0; }
        else if self.closes < CLOSES { self.closes += 1; d.close = true; }
        else { d.stuck = !core::mem::replace(&mut self.stuck, true); }
        d.hide = button && !self.shown;
        self.shown = button;
        d.tell = d.hide && !core::mem::replace(&mut self.told, true);
        d
    }
}
struct S { clamp: Cell<Clamp>, leak: Cell<bool> }
static S: MainCell<S> = MainCell::new(S { clamp: Cell::new(Clamp { closes: 0, shown: false, told: false, stuck: false }), leak: Cell::new(false) });

pub fn outside() { S.clamp.set(Clamp::default()); S.leak.set(false); }
pub fn in_round() {
    // Also the empty one that a getter has built (TOR reads the screen whenever an option changes); `now::lobby_screen` leaves that one out.
    // It must go: `ChatController.ForceClosed` calls into it, so a meeting could not close.
    if let Some(screen) = GameStartManager::InstanceRaw().live() {
        if !S.leak.replace(true) { warning!("[LobbyLeakGuard] GameStartManager survived into the round - destroying the leak."); }
        UObject::Destroy(screen.gameObject());
    }
    if now::meeting_or_exile() || now::free_play() || now::my_data().is_none_or(|d| d.IsDead()) { return; }
    let Some(chat) = now::hud().and_then(|h| h.Chat().live()) else { return };
    let window = chat.state().0 >= 2 && chat.IsOpenOrOpening();
    let button = chat.chatButton().live().is_some_and(|b| engine::active_self(b.gameObject()));
    let mut clamp = S.clamp.get();
    if !window && !button && clamp.closes == 0 && !clamp.shown { return; }
    // Lovers with a chat of their own, and the trapper who reads the list of the traps
    if ports::trapper_log_open() || Lovers::enableChat() && now::me().is_some_and(|me| me == Lovers::lover1() || me == Lovers::lover2()) { return; }
    let d = clamp.step(window, button);
    S.clamp.set(clamp);
    if d.close { chat.ForceClosed(); }
    if d.stuck { warning!("[LobbyLeakGuard] the chat window stayed open through {CLOSES} ForceClosed calls - giving up for this round rather than retrying every frame."); }
    if d.tell { warning!("[LobbyLeakGuard] mid-round chat was visible for a living player - clamping (button={button}, window={window})."); }
    if d.hide { chat.SetVisible(false); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chat_is_hidden_once_each_time() {
        let mut c = Clamp::default();
        assert_eq!(c.step(false, true), Do { hide: true, tell: true, ..Do::default() });
        for _ in 0..100 { assert_eq!(c.step(false, true), Do::default()); }
        assert_eq!(c.step(false, false), Do::default());
        assert_eq!(c.step(false, true), Do { hide: true, ..Do::default() });
    }
    #[test]
    fn closing_gives_up() {
        let mut c = Clamp::default();
        for _ in 0..CLOSES { assert!(c.step(true, false).close); }
        assert_eq!(c.step(true, false), Do { stuck: true, ..Do::default() });
        assert_eq!(c.step(true, false), Do::default());
        c.step(false, false);
        assert!(c.step(true, false).close);
    }
}
