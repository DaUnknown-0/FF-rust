//! In the Guesser mode a Vulture who guesses somebody has eaten them.
use crate::shared::*;
use ff_base::prelude::*;
use std::collections::HashSet;
use tor::{CustomOptionHolder, RPCProcedure, SoundEffectsManager, Vulture};

static ON: Opt = Opt::new();
static SOUND: Opt = Opt::new();
static COUNTED: MainCell<RefCell<Option<HashSet<u8>>>> = MainCell::new(RefCell::new(None));
pub fn create_options() {
    ON.on_off(1202, Kind::Neutral, "Vulture Counts Guessed Players As Eaten (Guesser Mode Only)", false, With { parent: Some(&CustomOptionHolder::vultureSpawnRate()), ..With::NONE });
    ON.title("uts.vultureguesseat.option_name");
    SOUND.on_off(1203, Kind::Neutral, "Play Eat Sound On Counted Guess", false, With { parent: Some(ON.opt()), ..With::NONE });
    SOUND.title("uts.vultureguesseat.sound_option");
    place_after(&CustomOptionHolder::vultureShowArrows(), &[&ON, &SOUND]);
}
fn reset() { *COUNTED.borrow_mut() = None; }
patch_tor! { RESET = RPCProcedure::M_resetVariables, (); postfix { reset(); } }
patch! { JOIN = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { reset(); } }

patch_tor! { SHOT = RPCProcedure::M_guesserShoot, (killer: u8, dying: u8, guessed: u8, role: u8);
    state (alive: bool);
    prefix @MAX { alive = ON.bool() && now::player(dying).is_some_and(net::alive); Run }
    postfix {
        let vulture = Vulture::vulture();
        if !alive || !ON.bool() || !living(vulture) || vulture.PlayerId() != killer { return; }
        // the shot must have killed: a shield or another patch may have stopped it
        if !now::player(dying).is_some_and(now::dead) || !COUNTED.borrow_mut().get_or_insert_default().insert(dying) { return; }
        let eaten = Vulture::eatenBodies() + 1;
        Vulture::set_eatenBodies(eaten);
        if SOUND.bool() && is_me(vulture) && !stream::mute_sound() { SoundEffectsManager::play("vultureEat", 0.8, false, false); }
        if eaten >= Vulture::vultureNumberToWin() { Vulture::set_triggerVultureWin(true); }
    }
}
