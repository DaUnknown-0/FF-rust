//! What every feature of TOR - Forgotten Fixes uses: the shared crate `common`, and what belongs to this mod alone.
//! `use ff_base::prelude::*;` brings it all in. Read PORTING.md first.
#![allow(clippy::type_complexity)]
pub mod gate;
pub mod loc;
mod loc_tor;
pub mod local_tools;
pub mod menu;
pub mod ports;
pub mod rpc { common::channel! { 240, "UTSRpc" } }
pub use common::{assets, collection, collective, download, input_lock, kill_check, link, maps, modal, net, now, opt, panels, payload, people, rlog, round_log, shields, stream, toast, ui, ui_game, ui_slider, version, REPO_OWNER};

/// A file from `mods/ff_res`: `asset!("name.png")`.
#[macro_export]
macro_rules! asset { ($name:expr) => { include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ff_res/", $name)) as &'static [u8] }; }
// The parts of `common` this mod sets up.
il2::on_load! {
    opt::gate(gate::may_use);
    input_lock::allow(ports::hard_input_lock);
}

pub use loc_tor::keep_color;
/// The BepInEx GUID of the mod.
pub const GUID: &str = "com.tormod.usefultorstuff";
pub const NAME: &str = "TOR - Forgotten Fixes";
pub const VERSION: version::Version = version::Version(il2::version(include_str!("../../version.txt")));
pub const REPO_NAME: &str = "Useful-TOR-stuff";

pub mod prelude {
    pub use crate::assets::{Cue, Icon};
    pub use crate::loc::{tr, tr_or, trf};
    pub use crate::opt::{Kind, Opt, With};
    pub use crate::{asset, assets, download, gate, input_lock, loc, maps, menu, modal, net, now, panels, payload, people, ports, provide, rlog, round_log, rpc, stream, toast, ui, ui_game, ui_slider, version, GUID};
    pub use game::engine;
    pub use game::*;
    pub use il2::prelude::*;
    pub use il2::{cfg, host, net_fn, on_load, task};
}
