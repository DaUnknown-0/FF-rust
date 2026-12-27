//! The Medic can give the shield to somebody else, or again after the first one died. And a Medic by shift does not inherit a
//! shield that was promised but never placed.
use crate::shared::*;
use ff_base::prelude::*;
use tor::{CustomButton, CustomButton_ButtonPositions as Grid, CustomOptionHolder, HudManagerStartPatch, Medic, RPCProcedure};

static ON: Opt = Opt::new();
/// 0: any number
static CHARGES: Opt = Opt::new();
static COOLDOWN: Opt = Opt::new();
static ICON: Icon = Icon::new(asset!("uts_unshield.png"), 115.0);
static SOUND: Cue = Cue::new("uts_reshield", asset!("uts_reshield.ogg"));
const RPC: u8 = 249;
pub fn create_options() {
    ON.on_off(1230, Kind::Crewmate, "Medic Can Reshield", false, With { parent: Some(&CustomOptionHolder::medicSpawnRate()), ..With::NONE });
    ON.title("uts.medicreshield.option_name");
    CHARGES.choice_from(1231, Kind::Crewmate, "Shield Charges", &["∞", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10"], 3, With { parent: Some(ON.opt()), ..With::NONE });
    CHARGES.title("uts.medicreshield.charges_option");
    COOLDOWN.number(1232, Kind::Crewmate, "Reshield Cooldown", 15.0, 0.0, 60.0, 2.5, With { parent: Some(ON.opt()), ..With::NONE });
    COOLDOWN.title("uts.medicreshield.cooldown_option");
    place_after(&CustomOptionHolder::medicShowAttemptToMedic(), &[&ON, &CHARGES, &COOLDOWN]);
}

struct State {
    placed: Cell<i32>, was_used: Cell<bool>,
    /// The shielded player whose death already gave the shield back.
    seen_dead: Cell<Option<u8>>,
    /// Whom the numbers belong to: a Medic by shift starts anew.
    medic: Held<PlayerControl>,
    /// What the shield button shows: left, max, language.
    text: Cell<Option<(i32, i32, i32)>>, on: RefCell<Option<CustomButton>>,
}
static S: MainCell<State> = MainCell::new(State { placed: Cell::new(0), was_used: Cell::new(false), seen_dead: Cell::new(None), medic: Held::new(PlayerControl::NULL), text: Cell::new(None), on: RefCell::new(None) });
fn reset() { S.placed.set(0); S.was_used.set(false); S.seen_dead.set(None); S.medic.set(PlayerControl::NULL); S.text.set(None); }

fn free_shield() {
    if !together(false) { return; }
    Medic::set_shielded(PlayerControl::NULL);
    Medic::set_futureShielded(PlayerControl::NULL);
    Medic::set_usedShield(false);
}
fn send_free_shield() { if together(false) { rpc::send_dual(RPC, RPC, |_| ()); free_shield(); } }
fn receive(_: MessageReader, sender: PlayerControl) { if net::require_owner_or_host(sender, Medic::medic(), "MedicReshield.Reset") { free_shield(); } }
on_load! { rpc::register(RPC, receive); rpc::register_legacy(RPC, receive); }

patch_tor! { RESET = RPCProcedure::M_resetVariables, (); postfix { reset(); } }
patch! { INTRO = IntroCutscene::M_OnDestroy, (this: IntroCutscene);
    prefix @FIRST { reset(); if !together(false) && ON.bool() { toast::info(&tr("uts.medicreshield.inactive")); } Run }
}
patch! { JOIN = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { S.text.set(None); *S.on.borrow_mut() = None; } }

fn charge_left() -> bool { let max = CHARGES.sel(); max == 0 || S.placed.get() < max }
fn clicked() {
    send_free_shield();
    SOUND.play_private(0.7);
    let wait = COOLDOWN.num();
    if wait > 0.0 { if let Some(b) = HudManagerStartPatch::medicShieldButton().some() { b.set_Timer(wait); } }
}
fn shown() -> bool { living_me(Medic::medic()) && ON.bool() && together(false) && Medic::usedShield() && charge_left() }
patch! { HUD = HudManager::M_Start, (this: HudManager);
    postfix @LOW {
        let icon = ICON.get();
        RoleButton {
            click: clicked, shown, usable: i_can_move, meeting_ends: nothing, icon: if icon.alive() { icon } else { Medic::getButtonSprite() },
            at: Grid::lowerRowLeft(), key: KEY_G, text: &tr("uts.medicreshield.button_label"),
        }.add(this);
    }
}
// after TOR has updated its buttons: it switches the text of the shield button off again and again
patch_tor! { TICK = CustomButton::M_HudUpdate, ();
    postfix {
        if !together(false) || !ON.bool() || !living_me(Medic::medic()) { return; }
        let (me, used, max) = (Medic::medic(), Medic::usedShield(), CHARGES.sel());
        if !S.medic.get().same(me) { S.medic.set(me); S.was_used.set(used); S.placed.set(0); S.seen_dead.set(None); }
        if used && !S.was_used.get() { S.placed.set(S.placed.get() + 1); S.seen_dead.set(None); }
        S.was_used.set(used);
        let shielded = Medic::shielded();
        if shielded.alive() && now::dead(shielded) && S.seen_dead.get() != Some(shielded.PlayerId()) {
            S.seen_dead.set(Some(shielded.PlayerId()));
            if charge_left() { send_free_shield(); }
        }
        let button = HudManagerStartPatch::medicShieldButton();
        if button.is_null() || !button.actionButton().alive() { return; }
        if !S.on.borrow().as_ref().is_some_and(|b| b.same(&button)) { S.text.set(None); *S.on.borrow_mut() = Some(button.clone()); }
        let now = (if max == 0 { 0 } else { (max - S.placed.get()).max(0) }, max, loc::epoch());
        if S.text.replace(Some(now)) != Some(now) {
            button.actionButton().OverrideText(if max == 0 { tr("uts.medicreshield.charges_infinite") } else { trf("uts.medicreshield.charge_counter", &[&now.0, &max]) }.as_str());
        }
        if let Some(l) = button.actionButtonLabelText().live() { if !l.enabled() { l.set_enabled(true); } }
    }
}

patch_tor! { SHIFT = RPCProcedure::M_shifterShift, (target: u8);
    state (before: Option<PlayerControl>);
    prefix { before = Medic::medic().live(); Run }
    postfix {
        let (medic, queued) = (Medic::medic(), Medic::futureShielded());
        if !medic.alive() || before.is_some_and(|b| b.same(medic)) || !queued.alive() { return; }
        Medic::set_futureShielded(PlayerControl::NULL);
        Medic::set_usedShield(false);
        rlog!("[MedicShiftShield] The previous medic died with a shield still queued for {}, so it was never placed. Charge returned to the new medic and the stale target cleared.", people::name(queued));
    }
}
