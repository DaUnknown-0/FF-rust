//! `PlayerControl.FixedUpdate`: the steps of the local player, in the order of The Other Roles. A step that belongs to a role
//! runs for its player only; for everybody once after a change of roles and once a second, so that what it cleans up is cleaned.
use super::roles::{held, Beat, Look, Seen, Things};
use super::*;
use il2::host::Thunk;
use il2::meta::Field;
use tor::PlayerControlFixedUpdatePatch as Tick;

macro_rules! call { ($what:expr) => { step!($what, il2::thunk!(concat!("call|TheOtherRoles.Patches.PlayerControlFixedUpdatePatch|", $what) => ())) }; }

static BEAT: Beat = Beat::new();
static ROLES: Seen = Seen::new();
static TASKS: MainCell<Cell<(usize, u32)>> = MainCell::new(Cell::new((0, 0)));

pub fn tick(p: PlayerControl) {
    if !tor::PropHunt::isPropHuntGM() { step!("playerSizeUpdate", outlines::size(p)); }
    if p != PlayerControl::LocalPlayer() { return; }
    let Some(l) = Look::take() else { return };
    let (w, things, beat) = (&l.who, Things::read(), BEAT.next());
    let settle = ROLES.is_new(l.version) || beat % 50 == 0;
    let own = |role: PlayerControl| settle || l.am(role);

    step!("setBasePlayerOutlines", outlines::base(&l));
    step!("refreshRoleDescription", description(&l));
    step!("updatePlayerInfo", info::update(&l));
    if held(w.time_master) || tor::TimeMaster::isRewinding() || halloween() { call!("bendTimeUpdate"); }
    if own(w.morphling) { call!("morphlingSetTarget"); }
    if own(w.medic) { call!("medicSetTarget"); }
    if own(w.shifter) { call!("shifterSetTarget"); }
    if own(w.sheriff) { call!("sheriffSetTarget"); }
    if own(w.deputy) { call!("deputySetTarget"); }
    if things.cuffs_known > 0 { call!("deputyUpdate"); }
    if own(w.detective) { call!("detectiveUpdateFootPrints"); }
    if own(w.tracker) { call!("trackerSetTarget"); }
    if own(w.vampire) { call!("vampireSetTarget"); }
    if things.garlics > 0 { step!("Garlic.UpdateAll", il2::thunk!("call|TheOtherRoles.Objects.Garlic|UpdateAll" => ())); }
    if things.traps > 0 && held(w.trapper) { step!("Trap.Update", tor::Trap::Update()); }
    if own(w.eraser) { call!("eraserSetTarget"); }
    step!("engineerUpdate", outlines::vents(&l));
    if own(w.tracker) || things.tracker_arrows > 0 { call!("trackerUpdate"); }
    if own(w.jackal) { call!("jackalSetTarget"); }
    if own(w.sidekick) { call!("sidekickSetTarget"); }
    step!("impostorSetTarget", kill_target(&l, beat));
    if own(w.warlock) { call!("warlockSetTarget"); }
    if own(w.deputy) { step!("deputyCheckPromotion", il2::thunk!("call|TheOtherRoles.Patches.PlayerControlFixedUpdatePatch|deputyCheckPromotion" => (), false => bool)); }
    if own(w.sidekick) { call!("sidekickCheckPromotion"); }
    if l.am(w.security_guard) { step!("securityGuardSetTarget", vent_to_seal(l.me)); }
    // The four that count finished tasks
    let done = finished_tasks(l.me);
    let more = settle || TASKS.replace((l.me.0 as usize, done)) != (l.me.0 as usize, done);
    if more { call!("securityGuardUpdate"); }
    if own(w.arsonist) { call!("arsonistSetTarget"); }
    if held(w.snitch) && w.snitch_waits != 0 && (settle || beat % 5 == 0) { call!("snitchUpdate"); }
    if l.am(w.bounty_hunter) { step!("bountyHunterUpdate", bounty(&l)); }
    if own(w.vulture) { step!("vultureUpdate", vulture(settle || beat % 5 == 0)); }
    if l.am(w.medium) && ShipStatus::Instance().live().is_some_and(|s| s.AllVents().len() > 0) { call!("mediumSetTarget"); }
    step!("morphlingAndCamouflagerUpdate", looks());
    if own(w.lawyer) { call!("lawyerUpdate"); }
    if own(w.pursuer) { call!("pursuerSetTarget"); }
    if own(w.witch) { call!("witchSetTarget"); }
    if own(w.ninja) { call!("ninjaSetTarget"); }
    if things.traces > 0 { step!("NinjaTrace.UpdateAll", il2::thunk!("call|TheOtherRoles.Objects.NinjaTrace|UpdateAll" => ())); }
    if own(w.ninja) || tor::Ninja::isInvisble() { step!("ninjaUpdate", ninja(&l, settle || beat % 5 == 0)); }
    if own(w.thief) { call!("thiefSetTarget"); }
    if things.silhouettes > 0 { step!("Silhouette.UpdateAll", il2::thunk!("call|TheOtherRoles.Objects.Silhouette|UpdateAll" => ())); }
    if more { call!("hackerUpdate"); call!("swapperUpdate"); call!("trapperUpdate"); }
    if things.baits > 0 { call!("baitUpdate"); }
    if things.bleeding > 0 { step!("bloodyUpdate", bleed()); }
    if l.am(w.mini) { call!("miniCooldownUpdate"); }
    if w.chameleons > 0 { step!("Chameleon.update", tor::Chameleon::update()); }
    step!("Bomb.update", bomb(&l));
    if tor::HideNSeek::isHideNSeekGM() { call!("hunterUpdate"); }
    if tor::PropHunt::isPropHuntGM() { step!("PropHunt.update", tor::PropHunt::update()); } else { step!("DangerMeter", no_danger_meter()); }
}

/// The path of the last seconds belongs to the Time Master, and to the angels of Hollowmere.
fn halloween() -> bool {
    static PATH: Thunk = Thunk::new("sget|UnknownsHalloween.HollowmereWorld|_positions");
    static THERE: MainCell<Cell<Option<bool>>> = MainCell::new(Cell::new(None));
    THERE.get().unwrap_or_else(|| { let t = guard(|| PATH.get()).is_ok(); THERE.set(Some(t)); t })
}

/// The role lines above the tasks: four times a second, and at once when the roles or the list itself change.
fn description(l: &Look) {
    static LAST: MainCell<Cell<(f32, u32, usize)>> = MainCell::new(Cell::new((0.0, 0, 0)));
    let list = || l.me.myTasks().iter().fold(l.me.0 as usize, |h, t| h.wrapping_mul(1_000_003).wrapping_add(t.0 as usize));
    let (now, (due, version, mark)) = (engine::real_time(), LAST.get());
    if now < due && now > due - 0.3 && version == l.version && list() == mark { return; }
    tor::Helpers::refreshRoleDescription(l.me);
    LAST.set((now + 0.25, l.version, list()));
}

/// impostorSetTarget: everybody who may not kill right now has no target. `setTarget` itself is asked over .NET, where the
/// shields and other mods have their say in it.
fn kill_target(l: &Look, beat: u32) {
    static SPARED: MainCell<RefCell<Option<tor::List_PlayerControl>>> = MainCell::new(RefCell::new(None));
    let flag = |at: *const u8| unsafe { *at != 0 };
    let Some(b) = now::hud().map(|h| h.KillButton()) else { return };
    if l.impostor && !l.dead && l.me.CanMove() {
        let w = &l.who;
        let one = |on: bool, p: PlayerControl| if on { p } else { PlayerControl::NULL };
        let spy = w.spy.alive() || flag(il2::addr!("addr|TheOtherRoles.Sidekick|wasSpy") as _) || flag(il2::addr!("addr|TheOtherRoles.Jackal|wasSpy") as _);
        let everybody = spy && flag(il2::addr!("addr|TheOtherRoles.Spy|impostorsCanKillAnyone") as _);
        let spared = if spy { [w.spy, one(w.sidekick_red != 0, w.sidekick), one(w.jackal_red != 0, w.jackal)] }
            else { [one(flag(il2::addr!("addr|TheOtherRoles.Sidekick|wasImpostor") as _), w.sidekick), one(flag(il2::addr!("addr|TheOtherRoles.Jackal|wasImpostor") as _), w.jackal), PlayerControl::NULL] };
        let target = if everybody { Tick::setTarget(false, true, &tor::List_PlayerControl::NULL, PlayerControl::NULL) } else {
            // Others add to the list: it is emptied every time
            let list = SPARED.borrow_mut().take().unwrap_or_else(tor::List_PlayerControl::new);
            list.clear();
            for p in spared { if !p.is_null() { list.add(&p); } }
            let t = Tick::setTarget(true, true, &list, PlayerControl::NULL);
            *SPARED.borrow_mut() = Some(list);
            t
        };
        return b.SetTarget(target);
    }
    if !b.currentTarget().is_null() || beat % 16 == 0 { b.SetTarget(PlayerControl::NULL); }
}

static COMPLETE: Field = Field::new(&C_TASK_INFO, "Complete\0");
static C_TASK_INFO: il2::meta::ClassRef = il2::meta::ClassRef::nested(&C_NetworkedPlayerInfo, "TaskInfo\0");
pub fn finished_tasks(p: PlayerControl) -> u32 {
    let Some(d) = now::data(p) else { return 0 };
    if d.Tasks().is_null() { return 0; }
    d.Tasks().iter().filter(|t| !t.0.is_null() && il2::obj::read::<u8>(t.0, COMPLETE.offset(), "TaskInfo.Complete") != 0).count() as u32
}

/// securityGuardSetTarget: the closest vent that can still be sealed.
fn vent_to_seal(me: PlayerControl) {
    let Some(ship) = ShipStatus::Instance().live() else { return };
    let (here, mut best, mut close) = (me.GetTruePosition(), Vent::NULL, f32::MAX);
    for v in ship.AllVents().iter() {
        if !v.alive() { continue; }
        let at = engine::position(v.transform().obj());
        let far = (v2(at.x, at.y) - here).magnitude();
        if far > v.UsableDistance() || far >= close { continue; }
        let name = v.gameObject().name();
        if ["JackInTheBoxVent_", "SealedVent_", "FutureSealedVent_"].iter().any(|s| starts_with(name, s)) { continue; }
        if v.Id() == 9 && il2::thunk!("get|TheOtherRoles.SubmergedCompatibility|IsSubmerged" => bool) { continue; }
        close = far;
        best = v;
    }
    il2::thunk!("sset|TheOtherRoles.SecurityGuard|ventTarget" => (), best => Vent);
}
fn starts_with(s: Str, with: &str) -> bool { s.units().len() >= with.len() && s.units().iter().copied().zip(with.encode_utf16()).all(|(a, b)| a == b) }

/// bountyHunterUpdate. The Other Roles draws from an empty list when nobody is left to hunt, and trips over its own arrow after the
/// hunter's death (AuditFixC_Targets.EmptyBountyPool).
fn bounty(l: &Look) {
    use tor::BountyHunter as B;
    let nobody = || {
        let partner = if l.me == l.who.lover1 { l.who.lover2 } else if l.me == l.who.lover2 { l.who.lover1 } else { PlayerControl::NULL };
        !PlayerControl::AllPlayerControls().iter().any(|p| now::data(p).is_some_and(|d| {
            !d.IsDead() && !d.Disconnected() && !d.Role().is_null() && !roles::impostor(d) && p != l.who.spy && p != partner
                && !(p == l.who.sidekick && l.who.sidekick_red != 0) && !(p == l.who.jackal && l.who.jackal_red != 0) && !(p == l.who.mini && !tor::Mini::isGrownUp())
        }))
    };
    let icons_off = || for (_, i) in tor::TORMapOptions::playerIcons().to_vec() { if i.alive() { write::active(i.gameObject(), false); } };
    if l.dead {
        if !B::arrow().is_null() { return il2::thunk!("call|TheOtherRoles.Patches.PlayerControlFixedUpdatePatch|bountyHunterUpdate" => ()); }
        if let Some(t) = B::cooldownText().live() { UObject::Destroy(t.gameObject()); B::set_cooldownText(TextMeshPro::NULL); }
        if !B::bounty().is_null() { B::set_bounty(PlayerControl::NULL); icons_off(); }
        return;
    }
    if (!B::bounty().alive() || B::bountyUpdateTimer() <= engine::fixed_delta_time()) && nobody() {
        B::set_bounty(PlayerControl::NULL);
        B::set_bountyUpdateTimer(0.0);
        if let Some(a) = B::arrow().some() { write::active(a.arrow(), false); }
        if let Some(t) = B::cooldownText().live() { write::active(t.gameObject(), false); }
        return icons_off();
    }
    il2::thunk!("call|TheOtherRoles.Patches.PlayerControlFixedUpdatePatch|bountyHunterUpdate" => ())
}

/// vultureUpdate searches the whole scene for bodies: ten times a second. In between the arrows only follow the camera.
fn vulture(search: bool) {
    static ARROWS: MainCell<RefCell<Vec<tor::Arrow>>> = MainCell::new(RefCell::new(Vec::new()));
    if !search { for a in ARROWS.borrow().iter() { a.Update(); } return; }
    il2::thunk!("call|TheOtherRoles.Patches.PlayerControlFixedUpdatePatch|vultureUpdate" => ());
    *ARROWS.borrow_mut() = il2::thunk!("sget|TheOtherRoles.Vulture|localArrows" => tor::List_Arrow).to_vec();
}
/// ninjaUpdate searches the scene as long as the marked player is dead.
fn ninja(l: &Look, search: bool) {
    let marked = tor::Ninja::ninjaMarked();
    if !search && l.am(l.who.ninja) && !tor::Ninja::isInvisble() && marked.alive() && now::dead(marked) { if let Some(a) = tor::Ninja::arrow().some() { a.Update(); } return; }
    il2::thunk!("call|TheOtherRoles.Patches.PlayerControlFixedUpdatePatch|ninjaUpdate" => ())
}

/// morphlingAndCamouflagerUpdate has nothing to do while no timer runs and no mixup was on.
fn looks() {
    let was_mixed = unsafe { *(il2::addr!("addr|TheOtherRoles.Patches.PlayerControlFixedUpdatePatch|mushroomSaboWasActive") as *const u8) != 0 };
    if tor::Camouflager::camouflageTimer() != 0.0 || tor::Morphling::morphTimer() != 0.0 || was_mixed || now::mushroom_mixup() {
        il2::thunk!("call|TheOtherRoles.Patches.PlayerControlFixedUpdatePatch|morphlingAndCamouflagerUpdate" => ())
    }
}

/// bloodyUpdate looks for a player who may have left the game.
fn bleed() {
    let active = tor::Bloody::active();
    for (id, _) in active.to_vec() { if now::player(id).is_none() { active.remove(&id); tor::Bloody::bloodyKillerMap().remove(&id); } }
    il2::thunk!("call|TheOtherRoles.Patches.PlayerControlFixedUpdatePatch|bloodyUpdate" => ())
}

fn bomb(l: &Look) {
    if !tor::Bomber::isActive() || l.in_meeting() {
        if tor::Bomber::isActive() && !tor::Bomber::bomb().is_null() { tor::Bomber::clearBomb(true); }
        if tor::Bomb::canDefuse() { tor::Bomb::set_canDefuse(false); }
        return;
    }
    tor::Bomb::update()
}

/// The meter of the game's Hide N Seek stays off in every other mode.
fn no_danger_meter() {
    static METER: Field = Field::new(&C_HudManager, "DangerMeter\0");
    let Some(h) = now::hud() else { return };
    let m: Component = il2::obj::read(h.0, METER.offset(), "HudManager.DangerMeter");
    if m.alive() { write::active(m.gameObject(), false); }
}
