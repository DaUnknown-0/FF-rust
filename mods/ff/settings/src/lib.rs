//! The settings of a lobby: the list of F1, the search, the card of changes, the clipboard, presets, and how the options get to the players.
use ff_base::prelude::*;
pub mod clipboard;
mod config;
pub mod option_codec;
pub mod option_sync_fix;
pub mod options;
pub mod owners;
pub mod paced_option_sync;
pub mod presets;
pub mod separate_save_files;
pub mod settings_change_feed;
pub mod settings_change_marks;
pub mod settings_overlay_view;
pub mod settings_restore_ui;
pub mod settings_search_ui;

pub use paced_option_sync::{send_paced, sending};
pub use separate_save_files::reload_early;
pub use settings_overlay_view::snapshot_colors;

/// The .NET patches of this package are only needed in a lobby. Building them takes some milliseconds each, which the start of the game
/// does not have to pay.
static READY: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
fn ready() -> bool { READY.get() }
fn late() {
    if READY.replace(true) { return; }
    host::batch(true);
    for p in [
        &option_sync_fix::RECEIVE, &option_sync_fix::SEND, &paced_option_sync::TOR_SYNC, &presets::MAP, &presets::SELECTION, &settings_overlay_view::BUILD,
        &clipboard::SERIALIZE, &clipboard::DESERIALIZE, &clipboard::COPY, &clipboard::PASTE,
    ] { p.install(); }
    host::batch(false);
    paced_option_sync::log_state();
    if let Err(e) = guard(presets::bind_vanilla) { warning!("[Presets] vanilla settings: {e}"); }
}
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); prefix @FIRST { late(); Run } }
patch! { HUD = HudManager::M_Start, (this: HudManager); prefix @FIRST { late(); Run } }
