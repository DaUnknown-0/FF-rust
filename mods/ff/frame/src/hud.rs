//! `HudManager.Update`: names, the game's own buttons and the timers of the roles, in the order of The Other Roles.
use super::roles::{held, Beat, Look, Seen};
use super::*;
use il2::meta::Field;

static BEAT: Beat = Beat::new();

pub fn frame(hud: HudManager) {
    let beat = BEAT.next();
    step!("EventUtility.Update", event(beat));
    // Over .NET: Forgotten Fixes and others listen to it there
    step!("CustomButton.HudUpdate", tor::CustomButton::HudUpdate());
    let Some(l) = Look::take() else { return };
    let w = &l.who;
    step!("names", tags::write(&l));
    if held(w.shielded) && (now::dead(w.shielded) || !held(w.medic) || now::dead(w.medic)) { tor::Medic::set_shielded(PlayerControl::NULL); }
    let cuffs = tor::TheOtherRoles_Deputy::handcuffedKnows();
    let known = cuffs.len() > 0;
    let me = l.me.PlayerId();
    let cuffed = || known && cuffs.get(&me).is_some_and(|t| t > 0.0);
    step!("updateImpostorKillButton", if l.impostor {
        let no = l.in_meeting() || l.am(w.vampire) || (l.am(w.mafioso) && held(w.godfather) && !now::dead(w.godfather)) || l.am(w.janitor) || cuffed();
        show(hud.KillButton(), !no);
    });
    step!("timerUpdate", timers(known.then_some(&cuffs)));
    let away = l.in_meeting() || cuffed();
    step!("updateReportButton", show(hud.ReportButton(), !away));
    step!("updateVentButton", vent(&l, hud, away));
    step!("updateSabotageButton", sabotage(&l, hud));
    if l.in_meeting() { step!("updateUseButton", show(hud.UseButton(), false)); }
    if l.am(w.trapper) { step!("updateMapButton", map(hud)); }
    // Unity calls it as long as the button is there. A hidden one comes back through The Other Roles' addition to it, which
    // shows the dead their button when their tasks are done.
    if l.dead && !l.in_meeting() && beat % 8 == 0 { if let Some(b) = hud.AbilityButton().live() { if !b.gameObject().activeInHierarchy() { step!("AbilityButton.Update", b.Update()); } } }
    step!("pets", pets(&l));
}
/// ActionButton.Show and Hide switch the object, nothing else.
fn show(b: impl Is<ActionButton>, on: bool) { let b: ActionButton = b.up(); if engine::active_self(b.gameObject()) != on { if on { b.Show() } else { b.Hide() } } }

/// The April event of The Other Roles; the guard is TOR's own, which it left commented out.
fn event(beat: u32) {
    static ON: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
    if beat % 256 == 1 { ON.set(tor::EventUtility::isEnabled()); }
    if ON.get() && !IntroCutscene::Instance().alive() { tor::EventUtility::Update(); }
}
fn timers(cuffs: Option<&tor::Dict_u8_f32>) {
    let dt = engine::delta_time();
    tor::Hacker::set_hackerTimer(tor::Hacker::hackerTimer() - dt);
    tor::Trickster::set_lightsOutTimer(tor::Trickster::lightsOutTimer() - dt);
    let corpses = il2::addr!("addr|TheOtherRoles.Tracker|corpsesTrackingTimer") as *mut f32;
    unsafe { *corpses -= dt; }
    tor::Ninja::set_invisibleTimer(tor::Ninja::invisibleTimer() - dt);
    tor::HideNSeek::set_timer(tor::HideNSeek::timer() - dt);
    if let Some(c) = cuffs { for (id, t) in c.to_vec() { c.set(&id, &(t - dt)); } }
}

/// Helpers.roleCanUseVents runs through the patches of all role mods: ten times a second, and at once when a role changed.
fn can_vent(l: &Look) -> bool {
    static SEEN: Seen = Seen::new();
    static LAST: MainCell<Cell<(f32, bool)>> = MainCell::new(Cell::new((0.0, false)));
    let (now, (due, can)) = (engine::real_time(), LAST.get());
    if !SEEN.is_new(l.version) && now < due && now > due - 0.2 { return can; }
    let can = tor::Helpers::roleCanUseVents(l.me);
    LAST.set((now + 0.1, can));
    can
}
const USE_VENT: i32 = 50;
fn vent(l: &Look, hud: HudManager, away: bool) {
    let b = hud.ImpostorVentButton();
    let can = can_vent(l);
    if away { show(b, false); } else if can { show(b, true); }
    // Impostors have the key from the game itself
    if can && !l.impostor && vent_key() { b.DoClick(); }
}
fn vent_key() -> bool {
    static PLAYER: MainCell<Held<Obj>> = MainCell::new(Held::new(Obj::NULL));
    if PLAYER.get().is_null() { PLAYER.set(il2::thunk!("call|Rewired.ReInput+PlayerHelper|GetPlayer|int" => Obj, il2::thunk!("sget|Rewired.ReInput|players" => Obj) => Obj, 0 => i32)); }
    il2::thunk!("call|Rewired.Player|GetButtonDown|int" => bool, PLAYER.get() => Obj, USE_VENT => i32)
}
fn sabotage(l: &Look, hud: HudManager) {
    let b = hud.SabotageButton();
    if !engine::active_self(b.gameObject()) { return; }
    let mode = tor::TORMapOptions::gameMode();
    if l.in_meeting() || mode == tor::CustomGamemodes::HideNSeek || mode == tor::CustomGamemodes::PropHunt || (l.dead && tor::CustomOptionHolder::deadImpsBlockSabotage().getBool()) { b.Hide(); }
}
/// The Trapper's map button glows while somebody stands in a trap.
fn map(hud: HudManager) {
    static HELD: Field = Field::new(&C_PassiveButton, "HeldButtonSprite\0");
    let r: SpriteRenderer = il2::obj::read(hud.MapButton().0, HELD.offset(), "PassiveButton.HeldButtonSprite");
    if r.alive() { write::color(r, if tor::Trapper::playersOnMap().len() > 0 { tor::Trapper::color() } else { Color::WHITE }); }
}
/// The pets of the dead are seen by the dead only.
fn pets(l: &Look) {
    for p in PlayerControl::AllPlayerControls().iter() {
        if !p.alive() { continue; }
        let Some(pet) = p.cosmetics().currentPet().live() else { continue };
        let on = !p.inVent() && (l.dead || !now::dead(p));
        let drawn = pet.renderers().iter().next().filter(|r| r.alive()).map_or(on, |r| r.enabled());
        if pet.visible() != on || drawn != on { pet.set_Visible(on); }
    }
}
