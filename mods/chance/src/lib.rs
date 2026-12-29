//! TOR - Unknown Chaos (the Chance modifier), ported from 1.5.0.
// Based on The Other Roles (https://github.com/TheOtherRolesAU/TheOtherRoles), GPL-3.0.
mod chance;
mod chaos;
mod crates;
mod effects;
mod events;
mod extras;
mod gate;
mod handshake;
mod history;
mod net;
mod options;
/// The check of the password, the same as in the gate of Forgotten Fixes.
#[path = "../../ff/lobby/src/password_hash.rs"]
mod password_hash;
mod random;
mod sounds;
#[cfg(debug_assertions)]
mod test;
mod twists;
mod votes;

mod prelude {
    pub(crate) use crate::random::{below, between, shuffle, unit};
    pub use crate::notice;
    pub use common::{now, opt::{Kind, Opt, With}, rpc, ui};
    pub use game::{engine, *};
    pub use il2::prelude::*;
    pub use il2::host;
    pub(crate) use crate::meeting_hud;
}
use prelude::*;
use common::version::Version;
use std::sync::OnceLock;

pub const NAME: &str = "TOR - Unknown Chaos";
pub const GUID: &str = "com.tormod.chancemodifier";
pub const VERSION: Version = Version(il2::version(include_str!("../version.txt")));

static VOTE_LOGGING: OnceLock<Setting<bool>> = OnceLock::new();
pub fn vote_logging() -> bool { VOTE_LOGGING.get().is_some_and(|s| s.get()) }

pub fn load() {
    let enabled = Setting::bind("General", "Enabled", true, "Enable this mod");
    VOTE_LOGGING.get_or_init(|| Setting::bind("Debug", "VoteLogging", false, "Log per-voter vote multiplier diagnostics each meeting (default off)."));
    let on = enabled.get();
    host::register_in_manager(&enabled, on, options::YELLOW, "DaUnknown-0", "TOR-Chance", VERSION.0);
    if !on { info!("ChanceMod is disabled in config, skipping load."); return; }
    options::create();
    common::guest_options::guard_them("Chance");
    net::open();
    common::collective::show(GUID, || Some(format!("<color=#FF8C00>{NAME}</color> v{}", VERSION.rich())));
    gate::start();
    info!("[Chance] {} patches", il2::hook::install_all());
}

/// The meeting on screen.
pub(crate) fn meeting_hud() -> Option<MeetingHud> { MeetingHud::Instance().live() }

/// A line at the side of the screen, only for this player.
pub fn notice(text: &str) {
    if let Some(n) = now::hud().and_then(|h| h.Notifier().live()) { n.AddDisconnectMessage(text); }
}
