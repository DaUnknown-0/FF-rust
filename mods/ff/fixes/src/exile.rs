//! What TOR does after an exile: once per exile, on The Airship after the coroutine and the choice of the spawn point.
use crate::repaired;
use ff_base::prelude::*;
use tor::{Chameleon, Dict_u8_f32, ExileControllerWrapUpPatch as WrapUp};

/// TOR reads this list after the first exile, but only makes it when the role is dealt out.
pub fn round_starts() { if Chameleon::lastMoved().is_null() { Chameleon::set_lastMoved(&Dict_u8_f32::new()); } }

/// Who left, by id: 255 for nobody.
static LAST: MainCell<Cell<Option<(u8, f32)>>> = MainCell::new(Cell::new(None));
// On Submerged two ways lead here
patch_tor! { ONCE = WrapUp::M_WrapUpPostfix, (exiled: PlayerControl); prefix {
    if !ports::everyone_has_mod() { return Run; }
    let (id, t) = (exiled.live().map_or(255, |p| p.PlayerId()), engine::real_time());
    if LAST.get().is_some_and(|l| l.0 == id && t - l.1 < 4.0) { repaired("M11", "second wrap-up of the same exile skipped"); return Skip; }
    LAST.set(Some((id, t)));
    Run
} }
patch_tor! { NO_DATA = "TheOtherRoles.Patches.ExileControllerWrapUpPatch+BaseExileControllerPatch|Postfix", (screen: ExileController); prefix {
    let Some(s) = screen.live() else { return Skip };
    if !s.initData().is_null() { return Run; }
    if now::started() { WrapUp::WrapUpPostfix(PlayerControl::NULL); }
    Skip
} }

// ---------------------------------------------------------------------------------------------- The Airship

static WAITING: MainCell<RefCell<Vec<Gc<PlayerControl>>>> = MainCell::new(RefCell::new(Vec::new()));
pub fn forget() { WAITING.borrow_mut().clear(); }
// TOR's postfix on a coroutine runs before its body
patch_tor! { TOO_EARLY = "TheOtherRoles.Patches.ExileControllerWrapUpPatch+AirshipExileControllerPatch|Postfix", (screen: AirshipExileController); prefix { Skip } }
patch! { AIRSHIP = AirshipExileController::M_WrapUpAndSpawn, (this: AirshipExileController) -> (r: Obj); postfix @LAST {
    let data = this.initData();
    let exiled = if data.is_null() { None } else { data.networkedPlayer().live().and_then(|d| d.Object().live()) };
    let exiled = Gc::new(exiled.unwrap_or(PlayerControl::NULL));
    now::after_airship(this, "TOR-050", move || if now::started() { WAITING.borrow_mut().push(exiled) });
} }
every_frame! { SPAWNED @8; {
    if WAITING.borrow().is_empty() { return; }
    stay();
    if !now::started() { forget(); return; }
    if !now::me().is_some_and(|p| p.CanMove()) || UObject::find::<SpawnInMinigame>(false).alive() { return; }
    for exiled in WAITING.take() { WrapUp::WrapUpPostfix(exiled.get()); }
} }
