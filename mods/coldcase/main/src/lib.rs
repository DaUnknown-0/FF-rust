//! Unknown's Cold Case: the order in which the parts start.
use cc_base::prelude::*;
use cc_base::{ENABLED, GUID, NAME, REPO_NAME, VERSION};

pub fn load() {
    let on = ENABLED.get();
    if on {
        cc_base::start();
        #[cfg(feature = "looks")]
        cc_looks::start();
        #[cfg(feature = "cookies")]
        cc_cookies::start();
        #[cfg(feature = "extras")]
        cc_extras::start();
        // The maps need the Atlas of this DLL; it has started before us.
        let atlas = atlas_base::maps::count() > 0;
        #[cfg(feature = "maps")]
        if atlas { cc_maps::start(); }
        common::guest_options::guard_them("ColdCase");
        common::collective::show(GUID, || Some(format!("<color=#8CD9FF>{NAME}</color> v{}", VERSION.rich())));
        info!("[ColdCase] {} patches", il2::hook::install_all());
        info!("[ColdCase] {NAME} {VERSION} loaded{}.", if atlas { "" } else { " (Unknown's Atlas missing: no winter maps)" });
    } else { info!("[ColdCase] {NAME} {VERSION}: Enabled=false - patches NOT applied."); }
    il2::host::register_in_manager(ENABLED.setting(), on, Color::rgb(0.55, 0.85, 1.0), common::REPO_OWNER, REPO_NAME, VERSION.0);
}
