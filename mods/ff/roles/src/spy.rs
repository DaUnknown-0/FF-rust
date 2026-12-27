//! The Spy: really uses vents, dies with the flash of an impostor as a VIP, and does not hand the role to a Shifter.
use crate::shared::*;
use ff_base::prelude::*;
use tor::{CustomButton, CustomOptionHolder, DeadPlayer_CustomDeathReason, GameHistory, Helpers, RPCProcedure, Seer, Shifter, Spy, Vip};

static FULL_VENT: Opt = Opt::new();
static FLASH: Opt = Opt::new();
static TRUE_FLASH: Opt = Opt::new();
/// 0 the shift succeeds, 1 the Shifter dies, 2 nothing happens
static SHIFTER: Opt = Opt::new();
static GIVE_BACK: Opt = Opt::new();
pub fn create_options() {
    let vents = CustomOptionHolder::spyCanEnterVents();
    FULL_VENT.on_off(1250, Kind::Crewmate, "Spy Can Fully Vent", false, With { parent: Some(&vents), ..With::NONE });
    FULL_VENT.title("uts.spyfullvent.option_name");
    place_after(&vents, &[&FULL_VENT]);

    let rate = CustomOptionHolder::spySpawnRate();
    FLASH.on_off(1320, Kind::Crewmate, "Evil Flash on Death (VIP Spy Only)", false, With { parent: Some(&rate), ..With::NONE });
    FLASH.title("uts.spyextras.death_flash_option");
    TRUE_FLASH.on_off(1321, Kind::Crewmate, "Seer Sees True Flash", false, With { parent: Some(FLASH.opt()), ..With::NONE });
    TRUE_FLASH.title("uts.spyextras.seer_true_flash_option");
    SHIFTER.choice(1322, Kind::Crewmate, "Shifter Interaction", &["Shift Succeeds", "Shifter Dies", "Shift Cancelled"], With { parent: Some(&rate), ..With::NONE });
    SHIFTER.title("uts.spyextras.shifter_interaction_option");
    SHIFTER.values(&["uts.spyextras.shifter_mode_succeeds", "uts.spyextras.shifter_mode_dies", "uts.spyextras.shifter_mode_cancelled"]);
    GIVE_BACK.on_off(1323, Kind::Crewmate, "Shifter Gets Shift Back", false, With { parent: Some(SHIFTER.opt()), ..With::NONE });
    GIVE_BACK.title("uts.spyextras.shifter_giveback_option");
    place_after(&CustomOptionHolder::spyHasImpostorVision(), &[&FLASH, &TRUE_FLASH, &SHIFTER, &GIVE_BACK]);
}

fn full_vent() -> bool { FULL_VENT.bool() && CustomOptionHolder::spyCanEnterVents().getBool() }
patch_tor! { RELOAD = Spy::M_clearAndReload, (); postfix { if full_vent() { Spy::set_canEnterVents(true); } } }
/// While the vent is used: am I going in? TOR shows the arrows of a vent to impostors only.
static ENTERS: MainCell<Cell<Option<bool>>> = MainCell::new(Cell::new(None));
patch! { USE = Vent::M_Use, (this: Vent);
    prefix @FIRST { if is_me(Spy::spy()) && full_vent() { ENTERS.set(Some(!Spy::spy().inVent())); } Run }
    postfix { ENTERS.set(None); }
}
patch! { ARROWS = Vent::M_SetButtons, (this: Vent, enabled: bool); prefix { if let Some(e) = ENTERS.get() { enabled = e; } Run } }

patch! { MURDER = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, flags: MurderResultFlags);
    postfix {
        if !FLASH.bool() || !target.alive() || !target.same(Spy::spy()) || !now::dead(target) { return; }
        if !Vip::vip().to_vec().iter().any(|p| p.alive() && p.PlayerId() == target.PlayerId()) { return; }
        let Some(me) = now::me().filter(|p| living(*p)) else { return };
        let true_flash = me.same(Seer::seer()) && TRUE_FLASH.bool() && Vip::showColor();
        Helpers::showFlash(if true_flash { Color::WHITE } else { Spy::color() }, 1.5, "");
    }
}

patch_tor! { SHIFT = RPCProcedure::M_shifterShift, (target: u8);
    prefix {
        let mode = SHIFTER.sel();
        if mode == 0 { return Run; }
        if !ports::everyone_has_mod() {
            warning!("[SpyExtras] Shifter/Spy interaction skipped: not every client has this mod (vanilla shift applies, so the lobby stays in agreement).");
            return Run;
        }
        let Some(spy) = now::player(target).filter(|p| p.same(Spy::spy())) else { return Run };
        let shifter = Shifter::shifter();
        Shifter::set_futureShift(PlayerControl::NULL);
        if mode == 2 && GIVE_BACK.bool() {
            Shifter::set_currentTarget(PlayerControl::NULL);
            if is_me(shifter) { CustomButton::ResetAllCooldowns(); }
            return Skip;
        }
        Shifter::clearAndReload();
        if mode == 1 && living(shifter) {
            shifter.Exiled();
            GameHistory::overrideDeathReasonAndKiller(shifter, DeadPlayer_CustomDeathReason::Shift, spy);
        }
        Skip
    }
}
