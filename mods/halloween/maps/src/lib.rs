//! Unknown's Halloween: Ravenhollow Cemetery, the eject scenes.
mod ejects;
mod map;
mod ritual;
mod sound;
mod world;

/// The scenes of the exile need no Atlas for the bowl of candy; the cemetery does.
pub fn start() {
    if atlas_base::maps::count() == 0 { return; }
    hw_base::options::ravenhollow();
    ritual::start();
    world::start();
    map::register();
}
