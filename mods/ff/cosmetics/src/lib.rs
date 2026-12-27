//! Package `cosmetics` of TOR - Forgotten Fixes: the costumes and pets of the mod, the hats of The Other Roles (loading, memory,
//! variants, search) and the author's "Coding...".
#![allow(non_upper_case_globals)]
mod costume_hats;
mod costume_locks;
mod costume_package;
mod easter_egg_coding;
mod feeling_cute_skin;
mod figures;
mod hat_search;
mod hat_texture_diet;
mod hat_variants;
mod pet_list;
mod png;
mod startup_hats;
mod uts_pets;

use ff_base::prelude::*;
pub use hat_variants::set_group;

/// Something remembered for an object of the game, by its address.
type ByPointer<T> = std::collections::HashMap<usize, T, Pointers>;
/// Addresses need no safe hash, and this one is asked for every figure in every frame.
#[derive(Clone, Copy, Default)]
struct Pointers;
struct Hash(u64);
impl std::hash::BuildHasher for Pointers { type Hasher = Hash; fn build_hasher(&self) -> Hash { Hash(0) } }
impl std::hash::Hasher for Hash {
    fn finish(&self) -> u64 { self.0 }
    fn write(&mut self, _: &[u8]) { unreachable!() }
    fn write_usize(&mut self, p: usize) { self.0 = (p as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29); }
}

/// What the downloads call themselves.
fn agent() -> String { format!("UsefulTORStuff/{}", ff_base::VERSION) }

/// UnknownHat.TryPatch and FeelingCuteHat.Init: loads the costumes that are not on the disk yet and registers them.
pub fn load_costumes() { for p in costume_package::packages() { p.load(); } }
/// UTSPets.Init
pub fn load_pets() { uts_pets::start() }

provide! {
    hats_loading = startup_hats::loading;
    live_pet_ids = uts_pets::live_ids;
}

static NEXT: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
every_frame! { SECOND @16; {
    let now = engine::real_time();
    if now < NEXT.get() { return; }
    NEXT.set(now + 1.0);
    figures::tidy();
    uts_pets::second();
    if now::hud().is_some() { costume_locks::clean_outfit(); }
} }
