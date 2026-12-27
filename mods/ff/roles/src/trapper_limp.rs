//! Whoever was in a trap limps for a while, and the Trapper can pretend to limp.
use crate::shared::*;
use ff_base::prelude::*;
use tor::{CustomButton_ButtonPositions as Grid, CustomOptionHolder, RPCProcedure, Trapper};

pub static TRAPPED: Opt = Opt::new();
pub static SELF: Opt = Opt::new();
static SPEED: Opt = Opt::new();
static SECONDS: Opt = Opt::new();
static ICON: Icon = Icon::new(asset!("uts_selflimp.png"), 115.0);
static SOUND: Cue = Cue::new("uts_limp", asset!("uts_limp.ogg"));
static BUTTON: Kept = kept();
const RPC: u8 = 248;
/// 0.25 to 0.9 in steps of 0.05, as decimal numbers (adding up floats would show 0.35000002).
fn speeds() -> Vec<f32> { (0..14).map(|i| ((25 + 5 * i) as f64 / 100.0) as f32).collect() }
pub fn create_options() {
    let rate = CustomOptionHolder::trapperSpawnRate();
    let w = With { parent: Some(&rate), ..With::NONE };
    TRAPPED.on_off(1270, Kind::Crewmate, "Trapped Players Limp", false, w);
    TRAPPED.title("uts.trapperlimp.trapped_option");
    SELF.on_off(1271, Kind::Crewmate, "Trapper Can Self-Limp", false, w);
    SELF.title("uts.trapperlimp.self_option");
    SPEED.number_from(1272, Kind::Crewmate, "Limp Speed Multiplier", &speeds(), 5, w);
    SPEED.title("uts.trapperlimp.strength_option");
    SECONDS.number(1273, Kind::Crewmate, "Limp Duration After Freeze", 5.0, 1.0, 20.0, 1.0, w);
    SECONDS.title("uts.trapperlimp.duration_option");
    place_after(&CustomOptionHolder::trapperTrapDuration(), &[&TRAPPED, &SELF, &SPEED, &SECONDS]);
}

/// Player and the time the limp ends; `pretend`: the Trapper's own switch; `meeting`: when it began.
struct State { until: RefCell<Vec<(u8, f32)>>, pretend: Cell<bool>, meeting: Cell<Option<f32>> }
static S: MainCell<State> = MainCell::new(State { until: RefCell::new(Vec::new()), pretend: Cell::new(false), meeting: Cell::new(None) });
fn reset() { S.until.borrow_mut().clear(); S.pretend.set(false); }
/// Another player is the Trapper now.
pub fn reset_self_limp() { S.pretend.set(false); }
patch_tor! { RESET = RPCProcedure::M_resetVariables, (); postfix { reset(); } }
patch! { JOIN = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { reset(); } }

patch_tor! { TRAP = RPCProcedure::M_triggerTrap, (player: u8, trap: u8);
    postfix {
        if !TRAPPED.bool() { return; }
        let end = engine::time() + Trapper::trapDuration() + SECONDS.num();
        let mut l = S.until.borrow_mut();
        l.retain(|(id, _)| *id != player);
        l.push((player, end));
    }
}
// a meeting does not use up the time
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); postfix { S.meeting.set(Some(engine::time())); } }
patch! { MEETING_END = MeetingHud::M_Close, (this: MeetingHud);
    postfix {
        let Some(start) = S.meeting.take() else { return };
        let pause = engine::time() - start;
        S.until.borrow_mut().iter_mut().filter(|l| l.1 > start).for_each(|l| l.1 += pause);
    }
}

fn limps(id: u8) -> bool {
    let trapped = S.until.borrow().iter().any(|l| l.0 == id && engine::time() < l.1);
    trapped && TRAPPED.bool() && !Trapper::anonymousMap() || S.pretend.get() && SELF.bool() && { let t = Trapper::trapper(); t.alive() && t.PlayerId() == id }
}
fn slow(mine: bool, owner: bool, p: PlayerControl, body: Rigidbody2D) {
    if mine == owner && living(p) && together(true) && limps(p.PlayerId()) && p.CanMove() { body.set_velocity(body.velocity() * SPEED.num()); }
}
fn anybody() -> bool { S.pretend.get() || !S.until.borrow().is_empty() }
// my own steps are made by PlayerPhysics, those of the others by their network transform
patch! { WALK = PlayerPhysics::M_FixedUpdate, (this: PlayerPhysics); postfix { if anybody() { slow(this.AmOwner(), true, this.myPlayer(), this.body()); } } }
patch! { OTHERS = CustomNetworkTransform::M_FixedUpdate, (this: CustomNetworkTransform); postfix { if anybody() { slow(this.AmOwner(), false, this.myPlayer(), this.body()); } } }

fn receive(r: MessageReader, sender: PlayerControl) {
    let on = r.ReadByte() != 0;
    if net::require_owner_or_host(sender, Trapper::trapper(), "TrapperLimp.SelfLimp") { S.pretend.set(on); }
}
on_load! { rpc::register(RPC, receive); rpc::register_legacy(RPC, receive); }
fn toggle() {
    let on = !S.pretend.get();
    S.pretend.set(on);
    if let Some(b) = get(&BUTTON) { b.set_buttonText(tr(if on { "uts.trapperlimp.button_label_on" } else { "uts.trapperlimp.button_label" }).as_str()); }
    rpc::send_dual(RPC, RPC, |w| w.Write_Byte(on as u8));
    SOUND.play_private(0.6);
}
fn shown() -> bool { living_me(Trapper::trapper()) && SELF.bool() && together(true) }
patch! { HUD = HudManager::M_Start, (this: HudManager);
    postfix @LOW {
        let icon = ICON.get();
        let b = RoleButton {
            click: toggle, shown, usable: i_can_move, meeting_ends: nothing, icon: if icon.alive() { icon } else { Trapper::getButtonSprite() },
            at: Grid::lowerRowCenter(), key: KEY_H, text: &tr("uts.trapperlimp.button_label"),
        }.add(this);
        *BUTTON.borrow_mut() = Some(b);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn speeds() {
        let s = super::speeds();
        assert_eq!((s.len(), s[0], s[2], s[5], s[13]), (14, 0.25, 0.35, 0.5, 0.9));
    }
}
