//! TOR - Forgotten Fixes: the order in which the packages start (UsefulTORStuffPlugin.Load).
#![allow(non_upper_case_globals)]
use ff_base::prelude::*;
use ff_base::{version, REPO_NAME, REPO_OWNER};
use ff_frame as _;
use ff_guards as _;
use ff_manager::{mod_manager_core as registry, mod_manager_delete, restart, rust_switch, uts_updater, MOD_MANAGER, SHOW_TEST_VERSIONS};
use il2::{hook, host};
mod bloody;
mod facade;

il2::cfg! { ENABLED: bool = ("General", "Enabled", true, "Enable this mod"); }

pub fn load() {
    // "Enable Vanilla": next to the normal The Other Roles this is the Mod Manager and nothing else
    let vanilla = rust_switch::vanilla();
    if !vanilla {
        // first of all, so that errors of the start count as well
        ff_feedback::error_toast::install();
        // files of deleted mods that were still in use last time
        mod_manager_delete::process_pending();
    }
    let on = ENABLED.get() && !vanilla;
    registry::set_mod_manager_enabled(MOD_MANAGER.get());
    version::set_show_test_versions(SHOW_TEST_VERSIONS.get());
    restart::is_restart();
    il2::lap("settings");
    if on { ff_feedback::crash_diagnostics::install(); options(); } else { manager_only(vanilla); }
    let n = hook::install_all();
    uts_updater::start();
    il2::lap("updater");
    registry::mark_update_check_now();
    host::register_in_manager(ENABLED.setting(), ENABLED.get(), Color::GREEN, REPO_OWNER, REPO_NAME, ff_base::VERSION.0);
    if on {
        il2::lap("mod manager");
        ff_feedback::init();
        ff_settings::reload_early();
        ff_fixes::rpc_boundary::warn_unchecked_modules();
        il2::lap("unchecked modules");
        facade::install();
    }
    il2::lap("rest");
    info!("{n} patches");
}
/// Switched off, the mod still runs the Mod Manager: the switch to turn it on again is in there.
fn manager_only(vanilla: bool) {
    info!("{}, loading the Mod Manager only", if vanilla { "vanilla" } else { "disabled in the config" });
    // of the shared windows only what keeps clicks from going through to the main menu, nothing that hangs in The Other Roles or in a round
    hook::only(if vanilla { &["ff_manager::uts_updater", "ff_manager::mod_manager_button", "ff_manager::mod_manager_ui", "common::modal::DOWN", "common::modal::UP", "common::modal::REPEAT"] }
        else { &["ff_manager::uts_updater", "ff_manager::mod_manager_button", "ff_manager::mod_manager_ui", "common::modal"] });
    loc::load_only();
}
/// The order decides where the options stand in the settings.
fn options() {
    ff_cosmetics::load_costumes();
    ff_cosmetics::load_pets();
    il2::lap("costumes and pets");
    ff_roles::create_options();
    il2::lap("ff_roles::create_options");
    ff_modifiers::create_options();
    il2::lap("ff_modifiers::create_options");
    ff_roles::create_options_late();
    il2::lap("ff_roles::create_options_late");
    ff_stats::create_vote_option();
    il2::lap("ff_stats::create_vote_option");
    ff_modifiers::create_options_late();
    il2::lap("ff_modifiers::create_options_late");
    ff_shields::create_options();
    il2::lap("ff_shields::create_options");
    ff_stats::create_options();
    il2::lap("ff_stats::create_options");
    ff_music::create_options();
    il2::lap("ff_music::create_options");
    ff_replay::create_options();
    // the colours of the titles before a translation is in them
    ff_settings::snapshot_colors();
    il2::lap("ff_settings::snapshot_colors");
    loc::apply("initial load");
    il2::lap("language");
}

static NEXT: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
il2::every_frame! { CLIENTS @16; when { ENABLED.get() } { facade::clients(); } }
// the language can also be changed in the config by the Mod Manager or another mod
il2::every_frame! { LANGUAGE @16; when { ENABLED.get() } {
    let now = engine::real_time();
    if now >= NEXT.get() { NEXT.set(now + 0.5); loc::watch_config(); }
} }

#[cfg(test)]
mod tests {
    /// Our own messages use 240 (this mod) and 230 (Unknown's Collection). The bindings are made from the installed The Other Roles.
    #[test]
    fn channels_are_free() { assert!((200..256).all(|i| tor::CustomRPC(i).name().is_none())); }
}
