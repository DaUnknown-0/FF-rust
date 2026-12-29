//! ShipStatus.CalculateLightRadius: no player or no role yet, and whatever else TOR's part of it throws.
use crate::repaired;
use ff_base::prelude::*;

fn full(ship: ShipStatus) -> f32 { ship.live().map_or(1.0, |s| s.MaxLightRadius()) }
patch_tor! { NO_PLAYER = "TheOtherRoles.Patches.ShipStatusPatch|Prefix|float&,ShipStatus,NetworkedPlayerInfo", (radius: f32, ship: ShipStatus, player: NetworkedPlayerInfo) -> (goes_on: bool); when { !il2::own::active() } prefix {
    if player.live().is_some_and(|p| p.Role().alive()) { return Run; }
    radius = full(ship);
    goes_on = false;
    Skip
} }
patch_tor! { FAILED = "ShipStatus|CalculateLightRadius", (this: ShipStatus, player: NetworkedPlayerInfo) -> (radius: f32); finalizer |e| {
    let Some(e) = e else { return true };
    radius = full(this);
    repaired("M35", &format!("CalculateLightRadius threw, full sight for this call: {}", e.lines().next().unwrap_or("")));
    true
} }
