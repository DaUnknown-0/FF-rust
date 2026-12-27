//! Package `manager` of TOR - Forgotten Fixes: the Mod Manager with updates, the catalog of our mods and its downloader, modpacks,
//! "Restart now", the what's-new panel, and the collected mod names at the ping counter.
#![allow(non_upper_case_globals)]
pub mod collective;
pub mod menu_glyphs;
pub mod mod_catalog;
pub mod mod_check;
pub mod mod_downloader;
pub mod mod_manager_button;
pub mod mod_manager_core;
pub mod mod_manager_delete;
pub mod mod_manager_ui;
pub mod mod_updater;
pub mod modpacks;
pub mod plugin_download;
mod plugins;
pub mod release_feed;
pub mod restart;
pub mod restart_shortcuts;
mod rust_update;
pub mod rust_switch;
pub mod uts_updater;
pub mod whats_new;

il2::cfg! {
    /// With it off, every mod shows its own update button in the main menu.
    pub MOD_MANAGER: bool = ("ModManager", "Enabled", true, "When enabled, update buttons move into the Mod Manager UI. When disabled, update buttons appear at their original positions.");
    /// Mod Sync asks before a download, also shown as this mod's extra switch in the Mod Manager.
    pub MOD_SYNC: bool = ("ModSync", "Enabled", true, "In a lobby, compare your installed mods with the host's and offer to download what is missing or mismatched. Download links come from a catalog compiled into this mod - the host only sends which mod it runs, never where to get it. Nothing is ever downloaded without an explicit click.");
    pub SHOW_TEST_VERSIONS: bool = ("Version", "ShowTestVersions", false, "Show the 4th version component (the test-version number, e.g. v1.2.3.4) in mod version lines. Stable builds (vX.Y.Z) are unaffected. Toggleable in the Mod Manager.");
}
/// GUID of the second plugin inside the Forgotten Fixes DLL, not a mod of its own.
pub const FAST_START: &str = "a.tormods.faststart";
