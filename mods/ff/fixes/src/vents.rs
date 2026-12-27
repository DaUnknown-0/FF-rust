//! Who may use vents, and the way out of a vent that was sealed over somebody.
use crate::repaired;
use ff_base::prelude::*;
use tor::{Helpers, Jackal, Sidekick, Spy, TheOtherRoles_Engineer as Engineer, TheOtherRoles_Godfather as Godfather, TheOtherRoles_Janitor as Janitor, TheOtherRoles_Mafioso as Mafioso, Thief, Vulture};

fn may_vent(p: PlayerControl) -> bool {
    if !p.alive() { return false; }
    if Engineer::engineer() == p || Jackal::canUseVents() && Jackal::jackal() == p || Sidekick::canUseVents() && Sidekick::sidekick() == p || Spy::canEnterVents() && Spy::spy() == p
        || Vulture::canUseVents() && Vulture::vulture() == p || Thief::canUseVents() && Thief::thief() == p { return true; }
    if !now::data(p).and_then(|d| d.Role().live()).is_some_and(|r| r.CanVent()) { return false; }
    // TOR asks both of the local player only, and so gives every other client another answer
    let godfather = Godfather::godfather();
    !(Janitor::janitor() == p || Mafioso::mafioso() == p && godfather.alive() && !now::dead(godfather))
}
patch_tor! { MAY_VENT = Helpers::M_roleCanUseVents, (player: PlayerControl) -> (may: bool); prefix { may = may_vent(player); Skip } }

fn sealed(v: Vent) -> bool { v.alive() && v.name().units().starts_with(&SEALED) }
static SEALED: [u16; 11] = { let (s, mut a, mut i) = (b"SealedVent_", [0u16; 11], 0); while i < 11 { a[i] = s[i] as u16; i += 1; } a };
patch! { CAN_USE = Vent::M_CanUse, (this: Vent, who: NetworkedPlayerInfo, can: *mut bool, could: *mut bool) -> (distance: f32); postfix {
    // only somebody inside gets out, nobody gets in
    let Some(p) = who.live().and_then(|d| d.Object().live()).filter(|p| p.inVent()) else { return };
    if !sealed(this) || now::mine(p) && Vent::currentVent() != this { return; }
    let may = !who.IsDead();
    let mut near = false;
    distance = f32::MAX;
    if may {
        let (from, to) = (p.Collider().bounds().center.xy(), this.transform().position().xy());
        distance = from.distance(to);
        near = distance <= this.UsableDistance() && !PhysicsHelpers::AnythingBetween_Collider2D_Vector2_Vector2_Int32_Boolean(p.Collider(), from, to, Constants::ShipOnlyMask(), false);
        if near { repaired("M33", "somebody in a sealed vent may leave it"); }
    }
    unsafe { *can = near; *could = may; }
} }
patch! { MOVE = Vent::M_TryMoveToVent, (this: Vent, to: Vent, error: *mut Str) -> (moved: bool); prefix {
    if !sealed(to) { return Run; }
    moved = false;
    unsafe { *error = Str::new("Vent is sealed"); }
    repaired("M33b", "move into a sealed vent refused");
    Skip
} }
patch! { ARROWS = Vent::M_SetButtons, (this: Vent, enabled: bool); postfix {
    if !enabled || !this.alive() { return; }
    for (button, to) in this.Buttons().iter().zip(this.NearbyVents().iter()) { if button.alive() && sealed(to) { button.gameObject().SetActive(false); } }
} }
