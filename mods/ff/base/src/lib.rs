//! What every feature of TOR - Forgotten Fixes uses. `use ff_base::prelude::*;` brings it all in. Read PORTING.md first.
#![allow(clippy::type_complexity)]
pub mod assets;
pub mod download;
pub mod gate;
pub mod input_lock;
pub mod loc;
pub mod local_tools;
mod loc_tor;
pub mod maps;
pub mod menu;
pub mod modal;
pub mod net;
pub mod now;
pub mod opt;
pub mod panels;
pub mod payload;
pub mod people;
pub mod ports;
pub mod round_log;
pub mod rpc;
pub mod stream;
pub mod toast;
pub mod ui;
pub mod ui_game;
pub mod ui_slider;
pub mod version;

pub use loc_tor::keep_color;
/// The BepInEx GUID of the mod.
pub const GUID: &str = "com.tormod.usefultorstuff";
pub const NAME: &str = "TOR - Forgotten Fixes";
pub const VERSION: version::Version = version::Version(il2::RUST_VERSION);
pub const REPO_OWNER: &str = "DaUnknown-0";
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
