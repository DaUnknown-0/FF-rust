//! The two sounds of the role (ChanceAssets.cs), as Ogg instead of raw samples.
use common::assets::Cue;

pub static ACTIVATE: Cue = Cue::new("chance_activate", include_bytes!("../../chance_res/chance_activate.ogg"));
pub static CHAOS: Cue = Cue::new("chance_chaos", include_bytes!("../../chance_res/chance_chaos.ogg"));
