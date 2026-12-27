//! Where a note was written: map, phase, seconds since the round began.
use ff_base::prelude::*;

/// The ship of the round (only compared) and when it was first seen.
static ROUND: MainCell<Cell<(usize, f32)>> = MainCell::new(Cell::new((0, -1.0)));
pub fn tick() {
    let ship = ShipStatus::Instance();
    let id = if ship.alive() { ship.0 as usize } else { 0 };
    if ROUND.get().0 != id { ROUND.set((id, if id == 0 { -1.0 } else { task::time() })); }
}
pub fn round_seconds() -> f32 { tick(); let at = ROUND.get().1; if at < 0.0 { -1.0 } else { task::time() - at } }

pub fn map_key() -> String {
    let Some(ship) = ShipStatus::Instance().live() else { return if now::lobby() { "lobby" } else { "menu" }.into() };
    if let Some(k) = maps::atlas() { return k.to_lowercase(); }
    let n = ship.name().to_string().to_lowercase();
    if let Some(k) = ["submerged", "dleks", "skeld", "mira", "polus", "airship", "fungle"].into_iter().find(|k| n.contains(k)) { return k.into(); }
    let id = guard(|| GameOptionsManager::Instance().CurrentGameOptions().MapId()).unwrap_or(255);
    ["skeld", "mira", "polus", "dleks", "airship", "fungle", "submerged"].get(id as usize).map_or(n, |k| k.to_string())
}
pub fn phase() -> &'static str { if !now::ship() { "lobby" } else if now::meeting_or_exile() { "meeting" } else { "round" } }
