//! Game objects The Other Roles only forgets instead of destroying them, and sizes it multiplies again and again.
use ff_base::prelude::*;
use il2::obj::is_a;
use tor::{Garlic, JackInTheBox, MapBehaviourPatch, NinjaTrace, Portal, RPCProcedure, RegionMenuOpenPatch, RoleManagerSelectRolesPatch, Tracker, Trap};

/// What is left of the last round. TOR replaces these lists in `resetVariables`, the only place that empties them, so everything goes
/// right before it. A Garlic takes its background along, a portal its animation.
pub fn clear_leftovers() {
    let mut old: Vec<GameObject> = Vec::new();
    for b in JackInTheBox::AllJackInTheBoxes().to_vec().iter().filter(|b| !b.is_null()) {
        old.extend(b.vent().live().map(|v| v.gameObject()));
        old.push(b.gameObject());
    }
    old.extend(NinjaTrace::traces().to_vec().iter().filter(|t| !t.is_null()).map(|t| t.trace()));
    old.extend(Garlic::garlics().to_vec().iter().filter(|g| !g.is_null()).map(|g| g.garlic()));
    old.extend([Portal::firstPortal(), Portal::secondPortal()].iter().filter(|p| !p.is_null()).map(|p| p.portalGameObject()));
    for o in old { if o.alive() { UObject::Destroy(o); } }
    let n = forget_here_points();
    if n > 0 { info!("[TorLeakFixes/HerePoints] destroyed {n} map icon(s) on clearAndReload (TOR only drops the dictionary, so these would have kept rendering next round)."); }
}
/// TOR destroys the danger meter in the same method, but keeps asking the destroyed one.
pub fn forget_danger_meter() { Tracker::set_DangerMeterParent(GameObject::NULL); Tracker::set_Meter(Obj::NULL); }
patch_tor! { ERASED = RPCProcedure::M_erasePlayerRoles, (player: u8, keep_modifier: bool); postfix { if Tracker::tracker().is_null() { forget_danger_meter(); } } }

/// Destroys the player icons on the map. The number of those that were still there.
pub fn forget_here_points() -> usize {
    let points = MapBehaviourPatch::herePoints();
    if points.len() == 0 { return 0; }
    let mut n = 0;
    for (_, icon) in points.to_vec() { if let Some(i) = icon.live() { UObject::Destroy(i.gameObject()); n += 1; } }
    points.clear();
    n
}

// The trap goes, the arrow in the HUD that points at it stayed
patch_tor! { REVEALED = Trap::M_clearRevealedTraps, (); prefix {
    for t in Trap::traps().to_vec().iter().filter(|t| !t.is_null() && t.revealed()) {
        let arrow = t.arrow();
        if !arrow.is_null() && arrow.arrow().alive() { UObject::Destroy(arrow.arrow()); }
    }
    Run
} }

patch! { ROLES = RoleManager::M_SelectRoles, (this: RoleManager); postfix @LAST {
    let map = RoleManagerSelectRolesPatch::playerRoleMap();
    if !map.is_null() { thunk!("call|System.Collections.Generic.List{System.Tuple{byte,byte}}|Clear" => (), &map => &Managed); }
} }

// The game uses one piece of code for `Open` of eleven menus: only the real region menu may take the warning.
patch! { REGIONS = RegionMenu::M_Open, (this: RegionMenu); postfix @LAST {
    if !this.alive() || !is_a(this.obj().class(), C_RegionMenu.get()) { return; }
    let Some(warning) = RegionMenuOpenPatch::serverWarning().live() else { return };
    let (at, menu) = (warning.transform(), this.transform());
    if !at.parent().same(menu) { at.SetParent_Transform_Boolean(menu, true); }
} }

/// TOR multiplies the size of the colour chips by this whenever the tab opens.
const CHIP: f32 = 0.76;
patch! { CHIPS = PlayerTab::M_OnEnable, (this: PlayerTab); postfix @LAST {
    for t in this.ColorChips().copy().into_iter().filter_map(|c| c.live()).map(|c| c.transform()) {
        let x = t.localScale().x; // hidden chips have 0
        if x > 0.01 && x < CHIP - 0.01 { t.set_localScale(Vector3::ONE * CHIP); }
    }
} }
