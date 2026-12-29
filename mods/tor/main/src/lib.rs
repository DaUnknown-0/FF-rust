//! The Other Roles 4.8.0 in Rust. The original is by TheOtherRolesAU (GPL-3), this port keeps its behaviour, its messages and its texts.
/// The first mod of all: from here on every other mod finds the members of The Other Roles in Rust.
pub fn load() {
    il2::own::switch_on();
    tor_data::begin();
    tor_rules::info::start();
    tor_options::start();
    tor_net::start();
    tor_play::start();
    tor_buttons::start();
    il2::hook::install_all();
    tor_modes::start();
    il2::log::info("Loading TOR completed!");
}
