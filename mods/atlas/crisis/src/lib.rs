//! Extra sabotages on the maps of Among Us itself: package `crisis` of AUFTRAG_ATLAS.md.
use atlas_base::prelude::*;

mod crisis;
mod kinds;
mod overview;
mod paint;
mod repair;
mod screen;
mod specks;
mod tools;
mod world;

use repair::{window, Fuses, Heater, Hose, Leaks, Level, Rope, Shield, Spark, Turret, Valves, Vane, Wave};
/// The sign above a repair window says which crisis it is.
static GAMES: &[Game] = &[
    Game("vcspark", "ENGINE FAILURE", window::<Spark>),
    Game("vcleaks", "ENGINE FAILURE", window::<Leaks>),
    Game("vcturret", "METEOR SHOWER", window::<Turret>),
    Game("vcshield", "METEOR SHOWER", window::<Shield>),
    Game("vcvane", "BLIZZARD", window::<Vane>),
    Game("vcheater", "BLIZZARD", window::<Heater>),
    Game("vcvalves", "LAVA FLOOD", window::<Valves>),
    Game("vchose", "LAVA FLOOD", window::<Hose>),
    Game("vclevel", "TURBULENCE", window::<Level>),
    Game("vcrope", "TURBULENCE", window::<Rope>),
    Game("vcfuses", "BLACKOUT", window::<Fuses>),
    Game("vcwave", "COMMS CHAOS", window::<Wave>),
];
pub fn start() {
    games::add(GAMES);
    crisis::start();
}
