//! Package `feedback` of TOR - Forgotten Fixes: notes to the author of the mod, and what helps to find errors.
#![allow(non_upper_case_globals)]
mod button;
mod context;
pub mod crash_diagnostics;
mod edit;
pub mod error_toast;
mod hitboxes;
pub mod module;
mod multipart;
mod net;
mod owner;
mod panel;
mod perf_hud;
mod pick;
mod reg;
mod replies;
mod skin_vote;
mod speech;
mod startup_timing;
mod store;
mod text;
mod win;
use ff_base::prelude::*;

pub use module::init;

/// As it stands in the notes.
fn version() -> String { ff_base::VERSION.name() }

every_frame! { KEYS; { perf_hud::keys(); module::keys(); } }
// All that has time until its turn.
every_frame! { REST @8; {
    let now = engine::real_time();
    error_toast::tick(now);
    crash_diagnostics::tick(now);
    module::tick(now);
} }
