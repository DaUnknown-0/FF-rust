//! Unknown's Atlas: the order in which the parts start (AtlasPlugin.Load).
use atlas_base::prelude::*;
use atlas_base::{ENABLED, GUID, NAME, REPO_NAME, VERSION};

pub fn load() {
    let on = ENABLED.get();
    if on {
        atlas_base::start();
        atlas_mechanics::start();
        atlas_crisis::start();
        atlas_winter::start();
        atlas_worlds::start();
        atlas_show::start();
        if options::there() { common::guest_options::guard_them("Atlas"); }
        common::collective::show(GUID, || Some(format!("<color=#E3B64F>{NAME}</color> v{}", VERSION.rich())));
        info!("{} patches", il2::hook::install_all());
    } else { info!("disabled in the config, only listed in the Mod Manager"); }
    il2::host::register_in_manager(ENABLED.setting(), on, Color::rgb(0.89, 0.71, 0.31), common::REPO_OWNER, REPO_NAME, VERSION.0);
}
