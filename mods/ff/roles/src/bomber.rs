//! The Bomber can take the bomb back, and his own armor does not get in the way when he plants it.
use crate::shared::*;
use ff_base::prelude::*;
use tor::{Bomb, Bomber, CustomButton_ButtonPositions as Grid, CustomOptionHolder, Helpers, HudManagerStartPatch, MurderAttemptResult};

pub static CANCEL: Opt = Opt::new();
static ICON: Icon = Icon::new(asset!("uts_bombcancel.png"), 115.0);
static SOUND: Cue = Cue::new("uts_bombcancel", asset!("uts_bombcancel.ogg"));
const RPC: u8 = 252;
pub fn create_options() {
    CANCEL.on_off(1217, Kind::Impostor, "Bomber Can Cancel Bomb", false, With { parent: Some(&CustomOptionHolder::bomberSpawnRate()), ..With::NONE });
    CANCEL.title("uts.bombercancel.option_name");
    place_after(&CustomOptionHolder::bomberBombActiveAfter(), &[&CANCEL]);
}

fn receive(_: MessageReader, sender: PlayerControl) { if net::require_owner_or_host(sender, Bomber::bomber(), "BomberCancel.Cancel") { Bomber::clearBomb(true); } }
on_load! { rpc::register(RPC, receive); rpc::register_legacy(RPC, receive); }

fn cancel() {
    rpc::send_dual(RPC, RPC, |_| ());
    Bomber::clearBomb(true);
    // the plant button still counts down to the explosion that will not come
    if let Some(b) = HudManagerStartPatch::bomberButton().some() { stop_effect(&b); }
    SOUND.play_private(0.7);
}
fn shown() -> bool { living_me(Bomber::bomber()) && CANCEL.bool() && together(false) }
patch! { HUD = HudManager::M_Start, (this: HudManager);
    postfix @LOW {
        let icon = ICON.get();
        RoleButton {
            click: cancel, shown, usable: || !Bomber::bomb().is_null() && i_can_move(), meeting_ends: nothing,
            icon: if icon.alive() { icon } else { Bomb::getDefuseSprite() }, at: Grid::lowerRowLeft(), key: KEY_G, text: "",
        }.add(this);
    }
}
patch! { INTRO = IntroCutscene::M_OnDestroy, (this: IntroCutscene);
    postfix { if CANCEL.bool() && !together(false) { info!("[BomberCancel] not every player has the mod - no cancel button this round."); } }
}

// Planting asks TOR "may the Bomber kill the Bomber": an armored one would lose the armor to that question.
static SELF_CHECK: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
provide! { armor_self_check = || SELF_CHECK.get(); }
patch_tor! { ATTEMPT = Helpers::M_checkMuderAttempt, (killer: PlayerControl, target: PlayerControl, block_rewind: bool, ignore_blank: bool, ignore_dead: bool, ignore_medic: bool) -> (result: MurderAttemptResult);
    prefix { SELF_CHECK.set(killer.alive() && target.alive() && killer.PlayerId() == target.PlayerId()); Run }
    finalizer |_e| { SELF_CHECK.set(false); false }
}
patch_tor! { ARMOR = Helpers::M_checkArmored, (target: PlayerControl, break_shield: bool, show_shield: bool, condition: bool) -> (result: bool);
    prefix { if SELF_CHECK.get() { result = false; return Skip; } Run }
}
