//! Unknown's Cold Case: what every part of it stands on. The way in: `mods/coldcase/base/NOTES.md`.
//! ```ignore
//! use cc_base::prelude::*;                         // game, il2, season::prelude, SEASON, options, ports, module()
//! options::KRAMPUS.bool()
//! SEASON.sprite("cookies.cookie_cane.png", 0.5, v2(0.5, 0.5))     SEASON.cue("cookie_crunch").play_at(at, 0.7)
//! module().on(20, appears);  module().send(20, |w| ..)
//! ```
pub mod art;
pub mod options;
pub mod ports;
pub mod titles;

pub mod prelude {
    pub use crate::{module, options, ports, SEASON};
    pub use season::prelude::*;
}
pub use common::{collective, net, now, opt, people};
use common::store::{Setup as Files, Store};
use prelude::*;
use season::{cause::{self, Cause}, net::Module, Setup};

pub const GUID: &str = "com.daunknown.unknownscoldcase";
pub const NAME: &str = "Unknown's Cold Case";
pub const VERSION: common::version::Version = common::version::Version(il2::version(include_str!("../../version.txt")));
pub const REPO_NAME: &str = "UnknownsColdCase";
/// `<color=#8CD9FF>`
pub const ICE: Color = Color::rgb(0.55, 0.85, 1.0);

il2::cfg! {
    pub ENABLED: bool = ("General", "Enabled", true, "Master switch of Unknown's Cold Case.");
    /// Nobody asks this one: `season::calm::on()` is the switch for all mods.
    REDUCE_FLASHES: bool = ("Accessibility", "ReduceFlashes", false, "Damp flashing, shaking and swaying pictures on your screen (one switch for all mods, also in the settings menu: \"Reduce Flashes and Shaking\"). Only affects you.");
}
/// Bound only when the mod is switched on, like in C#.
mod later {
    il2::cfg! {
        pub SOURCE: String = ("Assets", "DownloadSource", "", "Leave empty. Test override for the asset download (only the asset repository or http://127.0.0.1:<port>/).");
        pub PAUSED: String = ("Lobby", "PausedFeatures", "", "Written by the mod: features the host switched off for one round, they come back in the next lobby.");
    }
}

/// The packages of the asset repository. Through `SEASON` a picture that lies in the DLL is found under the same kind of name.
pub static STORE: Store = Store::new(Files {
    name: NAME, tag: "ColdCase/Assets", folder: "coldcase-assets", repo: "UnknownsColdCase-Assets", agent: "UnknownsColdCase",
    catalog: include_str!("../../../coldcase_res/catalog.txt"), rank, packed: true, quiet,
});
/// Nobody waits for the films.
fn quiet(n: &str) -> bool { n.starts_with("intro_") }
/// What the packages of a map begin with.
fn packages_of(map: &str) -> &str { if map == "wintermanor" { "wmanor" } else { map } }
/// The map the host has chosen goes first.
fn rank(n: &str) -> u8 { rank_for(&season::place::asked_map(), n) }
fn rank_for(map: &str, n: &str) -> u8 {
    if !map.is_empty() && n.strip_prefix(packages_of(map)).is_some_and(|r| r.starts_with('_')) { 0 } else if !quiet(n) { 1 } else { 2 }
}

pub static SEASON: Season = Season::new(Setup {
    name: NAME, short: "Cold Case", path: module_path!(), color: "#8CD9FFFF", version: VERSION, store: &STORE, module: 246, no_packs: ", no costume hats", names_features: true, paused: || later::PAUSED.setting(),
});
/// The one module of this mod on channel 230. 0 and 1 belong to the handshake, 10 snowballs, 20 to 23 Krampus, 24 to 32 the summoning circle,
/// 33 and 34 mistletoe, 35 and 36 vents, 37 and 38 blizzard, 39 black ice, 40 to 59 cookies (54: a boot is opened, `cc-looks`).
pub fn module() -> &'static Module { SEASON.module() }

/// First of all when the mod loads: everything the other parts ask for.
pub fn start() {
    REDUCE_FLASHES.setting();
    SEASON.open();
    season::calm::join(REDUCE_FLASHES.setting());
    SEASON.embed(&[("cookies.cookie_menu_icon.png", include_bytes!("../../../coldcase_res/cookies.cookie_menu_icon.png"))]);
    STORE.load_from(&later::SOURCE.get());
    STORE.open();
    options::create();
    features();
    cause::add(&BURNT);
    cause::doom(|id| ports::poisoned(id).then(|| "<color=#B98CFF>Burnt Cookie</color>".into()));
    titles::start();
}

/// What every client has to carry out: the names stand in the warning of the lobby, in this order.
fn features() {
    use season::pause::Switch::{Option, Own};
    SEASON.feature("Christmas Cookies", Own("cookies", ports::cookies_on, ports::set_cookies));
    for (name, o) in [("Mistletoe Truce", &options::MISTLETOE), ("Snowed-In Vents", &options::SNOW_VENTS), ("Black Ice Patches", &options::BLACK_ICE), ("Blizzards", &options::BLIZZARD), ("Footprints In The Snow", &options::FOOTPRINTS), ("St. Nicholas Boots", &options::BOOTS), ("Krampus Event", &options::KRAMPUS)] { SEASON.feature(name, Option(o)); }
    season::uc::needs(ports::cookies_on);
    SEASON.open_pause();
}

static BURNT: Cause = Cause { of: &SEASON, name: "Burnt Cookie", hit: |id| ports::poisoned(id), says: &[
    ("Black as coal and still warm. I thought: how bad can a cookie be?", "Schwarz wie Kohle und noch warm. Ich dachte: Wie schlimm kann ein Plätzchen schon sein?"),
    ("Burnt Cookie. Tastes like charcoal, regret and a little bit of afterlife.", "Burnt Cookie. Schmeckt nach Holzkohle, Reue und ein bisschen Jenseits."),
    ("Somebody forgot the oven. I forgot to look before biting.", "Jemand hat den Ofen vergessen. Ich habe vergessen hinzusehen, bevor ich abbeiße."),
    ("No impostor needed. I managed this all by myself, with one single bite.", "Dafür brauchte es keinen Impostor. Das habe ich ganz allein geschafft, mit einem einzigen Bissen."),
] };

il2::on_test! {
    // cc: what the base has
    "cc" => |_| { let (have, all) = STORE.count(); format!("files {have}/{all} cookies {} boots {} hats {} asked map '{}'", ports::cookies_on(), ports::boots_wanted(), ports::costume_hats().len(), season::place::asked_map()) };
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn order_of_the_downloads() {
        assert_eq!(["hats_hw_elf.hwp", "intro_wintermanor.hwp", "sfx.hwp"].map(|n| rank_for("", n)), [1, 2, 1]);
        assert_eq!(["wmanor_a.hwp", "glacier_a.hwp"].map(|n| rank_for("wintermanor", n)), [0, 1]);
        assert_eq!(rank_for("glacier", "glacier_a.hwp"), 0);
    }
}
