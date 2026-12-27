//! Exceptions inside The Other Roles that would leave the round broken: no roles, no screens, a crash at the end of the game.
use ff_base::prelude::*;
use tor::{Arrow, CustomButton, CustomHatManager, FootprintHolder, IntroPatch_SetUpRoleTextPatch as RoleTextPatch, TheOtherRoles_Deputy as Deputy, Tracker};

// Handcuffed again before the first time was over: TOR adds the player to a dictionary that has him already.
patch_tor! { pub CUFFED_AGAIN = Deputy::M_setHandcuffedKnows, (active: bool, player: u8); when { crate::ready() } prefix {
    let id = if player == u8::MAX { now::me().map(|p| p.PlayerId()) } else { Some(player) };
    if let (true, Some(id), Some(known)) = (active, id, Deputy::handcuffedKnows().some()) { known.remove(&id); }
    Run
} }

/// Buttons that TOR must not look up now, with the key they really want.
static NO_KEY: MainCell<RefCell<Vec<(CustomButton, Option<i32>)>>> = MainCell::new(RefCell::new(Vec::new()));
/// Kill (Q) and ability (F) take the keys set in the game. When one of them has none, TOR throws in the middle of `resetVariables` and
/// nobody gets a role. The buttons without a key are hidden from it meanwhile and keep the key they had.
pub fn hide_missing_keys() {
    let Err(e) = guard(CustomButton::ReloadHotkeys) else { return };
    let (kill, ability) = (KeyCode::Q.0, KeyCode::F.0);
    let buttons = CustomButton::buttons().to_vec();
    for keys in [&[kill][..], &[ability], &[kill, ability]] {
        show_keys();
        for b in buttons.iter().filter(|b| !b.is_null()) {
            let key = b.originalHotkey();
            if key.is_some_and(|k| keys.contains(&k)) { b.set_originalHotkey(None); NO_KEY.borrow_mut().push((b.clone(), key)); }
        }
        if guard(CustomButton::ReloadHotkeys).is_ok() { return warning!("[TorCrashGuards] ReloadHotkeys skipped {} button(s) (unbound key?): {e}", NO_KEY.borrow().len()); }
    }
    show_keys();
    error!("[TorCrashGuards] ReloadHotkeys fails with every key, TOR's own may abort resetVariables before assignRoles: {e}");
}
pub fn show_keys() { for (b, key) in NO_KEY.take() { b.set_originalHotkey(key); } }

/// TOR draws the role in every frame of a second. Without a role (event mode while the player is not there yet) it throws: no text then.
static LOGGED_FOR: MainCell<Cell<i32>> = MainCell::new(Cell::new(-1));
patch_tor! { ROLE_TEXTS = RoleTextPatch::M_SetRoleTexts, (intro: IntroCutscene); finalizer |e| {
    let Some(e) = e else { return false };
    if let Some(text) = intro.live().and_then(|i| i.RoleBlurbText().live()) { text.set_text(""); }
    let round = RoleTextPatch::seed();
    if LOGGED_FOR.replace(round) != round { warning!("[TorCrashGuards] SetRoleTexts threw, no role text in this intro: {e}"); }
    true
} }

/// TOR reads the colour of the player for every footprint and stops at the first one without a player, for the rest of the round.
/// A footprint whose time is over is put away by TOR itself.
fn footprints_of(player: NetworkedPlayerInfo) {
    let holder = FootprintHolder::_instance();
    if holder.is_null() { return; }
    let his: Vec<_> = holder._activeFootprints().to_vec().into_iter().filter(|f| !f.is_null() && f.Data().same(player)).collect();
    for f in &his { f.set_Lifetime(0.0); }
    if !his.is_empty() { info!("[TorCrashGuards] dropped {} footprint(s) of a player who has left, before FootprintUpdate could throw on them every tick.", his.len()); }
}
patch! { PLAYER_GONE = InnerNetObject::M_OnDestroy, (this: InnerNetObject); prefix {
    if now::in_round() { let info = this.obj().cast::<NetworkedPlayerInfo>(); if !info.is_null() { footprints_of(info); } }
    Run
} }

// Prop Hunt lets a prop press the button again while the first time still runs, and adds it to a dictionary that has it already.
static PROP_HUNT: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
patch_tor! { INVISIBLE_AGAIN = "TheOtherRoles.RPCProcedure|propHuntSetInvis|byte", (player: u8); when { PROP_HUNT.get() } prefix { again(tor::PropHunt::invisPlayers(), player); Run } }
patch_tor! { FAST_AGAIN = "TheOtherRoles.RPCProcedure|propHuntSetSpeedboost|byte", (player: u8); when { PROP_HUNT.get() } prefix { again(tor::PropHunt::speedboostActive(), player); Run } }
fn again(running: tor::Dict_u8_f32, player: u8) { if !running.is_null() { running.remove(&player); } }
/// Only somebody who plays the mode needs these two.
pub fn prop_hunt_begins() {
    if tor::TORMapOptions::gameMode() != tor::CustomGamemodes::PropHunt || PROP_HUNT.replace(true) { return; }
    host::batch(true);
    INVISIBLE_AGAIN.install();
    FAST_AGAIN.install();
    host::batch(false);
}

// TOR copies the danger meter of the HUD for the Tracker, and tries it again in every tick when there is none
patch_tor! { pub NO_METER = Arrow::M_UpdateProximity, (at: Vector3); when { crate::ready() } prefix {
    if Tracker::DangerMeterParent().alive() || GameObject::Find("ImpostorDetector").alive() { Run } else { Skip }
} }

/// A player who changes from a hat of the game to one of TOR: TOR drops the loaded hat without giving it back, and the collector does
/// it on the wrong thread at the next change of scene. The process dies there.
fn give_back_hat(on: HatParent) {
    if !on.alive() || on.viewAsset().is_null() { return; }
    let hat = on.Hat();
    if hat.is_null() || !CustomHatManager::ViewDataCache().has(&hat.name()) { return; }
    on.UnloadAsset();
    static LOGGED: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
    if !LOGGED.replace(true) { info!("[TorCrashGuards] hat asset guard: released the hat asset TOR would drop (now wearing {})", hat.name()); }
}
patch! { HAT = HatParent::M_SetHat, (this: HatParent, color: i32); prefix @FIRST { give_back_hat(this); Run } }
patch! { HAT_IDLE = HatParent::M_SetIdleAnim, (this: HatParent, color: i32); prefix @FIRST { give_back_hat(this); Run } }

// Only tells who it was: the first patch that throws here takes all later ones along, and with them the right winners.
patch_tor! { GAME_END = "AmongUsClient|OnGameEnd|EndGameResult", (this: AmongUsClient, end: EndGameResult); finalizer |e| {
    if let Some(e) = e { error!("[TorCrashGuards] the OnGameEnd patch chain threw - every patch after the thrower was skipped this round: {e}"); }
    false
} }
