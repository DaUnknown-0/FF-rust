//! The Swapper may repair lights and communications.
use crate::shared::*;
use ff_base::prelude::*;
use tor::{CustomOptionHolder, Swapper};

static LIGHTS: Opt = Opt::new();
static COMMS: Opt = Opt::new();
pub fn create_options() {
    let rate = CustomOptionHolder::swapperSpawnRate();
    LIGHTS.on_off(1220, Kind::Crewmate, "Swapper Can Fix Lights", false, With { parent: Some(&rate), ..With::NONE });
    LIGHTS.title("uts.swapperlightsfix.lights_option");
    COMMS.on_off(1221, Kind::Crewmate, "Swapper Can Fix Comms", false, With { parent: Some(&rate), ..With::NONE });
    COMMS.title("uts.swapperlightsfix.comms_option");
    place_after(&CustomOptionHolder::swapperRechargeTasksNumber(), &[&LIGHTS, &COMMS]);
}

// TOR says no to every such console; this gives the game's own answer back.
patch! { CAN_USE = Console::M_CanUse, (this: Console, pc: NetworkedPlayerInfo, can: *mut bool, could: *mut bool) -> (distance: f32);
    postfix {
        let (lights, comms) = (LIGHTS.bool(), COMMS.bool());
        if !lights && !comms || !pc.alive() || !is_me(Swapper::swapper()) { return; }
        let me = pc.Object();
        if !is_me(me) || pc.IsDead() || !me.CanMove() { return; }
        let kinds = this.TaskTypes();
        if !kinds.iter().any(|t| lights && t == TaskTypes::FixLights || comms && t == TaskTypes::FixComms) || !this.FindTask(me).alive() { return; }
        let (from, to) = (me.GetTruePosition(), this.transform().position().xy());
        distance = (from - to).magnitude();
        unsafe {
            *could = true;
            *can = distance <= this.UsableDistance() && !(this.checkWalls() && PhysicsHelpers::AnythingBetween(from, to, Constants::ShadowMask(), false));
        }
    }
}

// TOR closes the minigame when its Begin sees that I am the Swapper: for that moment there is none.
fn hide(on: &Opt) -> Option<PlayerControl> {
    let s = Swapper::swapper();
    if !on.bool() || !is_me(s) { return None; }
    Swapper::set_swapper(PlayerControl::NULL);
    Some(s)
}
fn show(s: Option<PlayerControl>) -> bool { if let Some(s) = s { Swapper::set_swapper(s); } false }
patch_tor! { LIGHTS_BEGIN = "SwitchMinigame|Begin|PlayerTask", (this: SwitchMinigame, task: PlayerTask);
    state (held: Option<PlayerControl>); prefix @HIGH { held = hide(&LIGHTS); Run } finalizer |_e| { show(held) }
}
patch_tor! { COMMS_BEGIN = "TuneRadioMinigame|Begin|PlayerTask", (this: TuneRadioMinigame, task: PlayerTask);
    state (held: Option<PlayerControl>); prefix @HIGH { held = hide(&COMMS); Run } finalizer |_e| { show(held) }
}
