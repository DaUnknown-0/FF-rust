//! The Other Roles and the map Submerged, only while that mod is loaded.
use ff_base::prelude::*;
use tor::{ExileControllerWrapUpPatch, SubmergedCompatibility};

fn on() -> bool { crate::ready() && SubmergedCompatibility::Loaded() }

/// Submerged gives the oxygen system the number 130.
const OXYGEN: SystemTypes = SystemTypes(130);
const REPAIR: u8 = 64;
// TOR hands an int to a method that takes a byte, and the exception ends the Engineer's repair on every client
patch_tor! { pub OXYGEN_REPAIR = SubmergedCompatibility::M_RepairOxygen, (); when { on() && !il2::own::active() } prefix {
    if let Err(e) = guard(|| ShipStatus::Instance().RpcUpdateSystem(OXYGEN, REPAIR)) { warning!("[SubmergedFixes] O2 mask RPC failed: {e}"); }
    // One of the systems of the ship, so an object of the game although its class is written in .NET
    if let Err(e) = guard(|| {
        let system = thunk!("sget|Submerged.Systems.Oxygen.SubmarineOxygenSystem|Instance" => Obj);
        if !system.is_null() { thunk!("call|Submerged.Systems.Oxygen.SubmarineOxygenSystem|RepairDamage" => (), system => Obj, PlayerControl::LocalPlayer() => PlayerControl, REPAIR => u8); }
    }) { warning!("[SubmergedFixes] local O2 mask failed: {e}"); }
    Skip
} }

// Called for everything that Submerged destroys, also for what is gone already
patch_tor! { pub DESTROYED = ExileControllerWrapUpPatch::M_Prefix, (gone: GameObject); when { on() } prefix { if gone.alive() { Run } else { Skip } } }
