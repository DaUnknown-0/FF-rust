//! The lobby: the start countdown in every language, the version handshake that got lost, options that a guest must not apply.
use crate::swallowed;
use ff_base::prelude::*;
use tor::{CustomOption, GameStartManagerPatch, GameStartManagerPatch_GameStartManagerUpdatePatch as TorUpdate, Helpers};

// TOR knows the countdown by a text that starts with "Starting", in English only. For the time of its update the text says
// what the state says.
const COUNTING: &str = "Starting";
patch_tor! { COUNTDOWN = TorUpdate::M_Postfix, (lobby: GameStartManager); state (shown: Option<String>);
    prefix {
        let label = lobby.GameStartText();
        if !label.alive() { return Run; }
        let text = label.text();
        let says = text.units().iter().copied().take(COUNTING.len()).eq(COUNTING.encode_utf16());
        match (lobby.startState() == GameStartManager_StartingStates::Countdown, says) {
            (true, false) => { shown = Some(text.to_string()); label.set_text(COUNTING); }
            (false, true) => label.set_text(""), // TOR clears it and hides the line
            _ => {}
        }
        Run
    }
    finalizer |e| {
        // a message about versions that TOR wrote meanwhile stays
        if let (Some(old), Some(label)) = (shown, lobby.GameStartText().live()) { if label.text().is(COUNTING) { label.set_text(&old); } }
        false
    }
}

pub fn joined() { GameStartManagerPatch::playerVersions().clear(); }

/// TOR sends its version once. Whoever was not listening yet is told twice more.
const AGAIN_AFTER: [f32; 2] = [2.5, 6.0];
static SHARE: MainCell<Cell<(f32, usize)>> = MainCell::new(Cell::new((0.0, AGAIN_AFTER.len())));
fn share_again() { SHARE.set((engine::real_time(), 0)); }
patch! { LOBBY = GameStartManager::M_Start, (this: GameStartManager); postfix { share_again(); } }
patch! { COMES = AmongUsClient::M_OnPlayerJoined, (this: AmongUsClient, who: ClientData); postfix { share_again(); } }
every_frame! { HANDSHAKE @16; {
    let (since, n) = SHARE.get();
    if n >= AGAIN_AFTER.len() || engine::real_time() - since < AGAIN_AFTER[n] || now::lobby_screen().is_none() { return; }
    SHARE.set((since, n + 1));
    if now::client().is_some_and(|c| c.GameState() == InnerNetClient_GameStates::Joined) && now::me().is_some() { Helpers::shareGameVersion(); }
} }

/// The map options of Hide N Seek and Prop Hunt: their change writes the map, which only the host may choose.
const MAP_OPTIONS: [i32; 2] = [3020, 4020];
fn normal_options() -> Option<NormalGameOptionsV08> { let o = GameOptionsManager::Instance().currentNormalGameOptions(); if o.is_null() { None } else { Some(o) } }
patch_tor! { SELECTION = CustomOption::M_updateSelection, (this: CustomOption, selection: i32, notify: bool); state (map: Option<u8>);
    prefix {
        if MAP_OPTIONS.contains(&this.id()) && now::client().is_some() && !now::am_host() { map = normal_options().map(|o| o.MapId()); }
        Run
    }
    finalizer |e| {
        if let (Some(id), Some(o)) = (map, map.and_then(|_| normal_options())) { if o.MapId() != id { o.set_MapId(id); } }
        swallowed("B8", "updateSelection after applying the value (options menu closed?)", e)
    }
}
