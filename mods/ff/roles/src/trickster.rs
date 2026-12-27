//! The Trickster: a sabotage that exchanges the looks of all living players, and the number of his boxes.
use crate::shared::*;
use ff_base::prelude::*;
use il2::host::Managed;
use tor::{Camouflager, CustomButton, CustomButton_ButtonPositions as Grid, CustomOptionHolder, Helpers, HudManagerStartPatch, JackInTheBox, Morphling, RPCProcedure, SurveillanceMinigamePatch, Trickster};

pub static MIXUP: Opt = Opt::new();
pub static COOLDOWN: Opt = Opt::new();
pub static SECONDS: Opt = Opt::new();
/// The value for the next round is `BOXES.qty()`.
pub static BOXES: Opt = Opt::new();
static ICON: Icon = Icon::new(asset!("uts_mixup.png"), 115.0);
static SOUND: Cue = Cue::new("uts_mixup", asset!("uts_mixup.ogg"));
static BUTTON: Kept = kept();
const RPC: u8 = 246;
pub fn create_options() {
    let rate = CustomOptionHolder::tricksterSpawnRate();
    let w = With { parent: Some(&rate), ..With::NONE };
    MIXUP.on_off(1300, Kind::Impostor, "Trickster Avatar Mixup Sabotage", false, w);
    MIXUP.title("uts.tricksteravatarsabotage.option_name");
    COOLDOWN.number(1301, Kind::Impostor, "Avatar Mixup Sabotage Cooldown", 30.0, 10.0, 60.0, 5.0, w);
    COOLDOWN.title("uts.tricksteravatarsabotage.cooldown_option");
    SECONDS.number(1302, Kind::Impostor, "Avatar Mixup Sabotage Duration", 10.0, 3.0, 30.0, 1.0, w);
    SECONDS.title("uts.tricksteravatarsabotage.duration_option");
    place_after(&CustomOptionHolder::tricksterLightsOutDuration(), &[&MIXUP, &COOLDOWN, &SECONDS]);
    BOXES.choice_from(1303, Kind::Impostor, "Trickster Box Count", &["1", "2", "3", "4", "5"], 2, w);
    BOXES.title("uts.tricksterboxcount.option_name");
    place_after(&CustomOptionHolder::tricksterPlaceBoxCooldown(), &[&BOXES]);
}
// the boxes only become vents when all of them stand: everybody has to count to the same number
patch_tor! { RELOAD = Trickster::M_clearAndReload, (); postfix { JackInTheBox::set_JackInTheBoxLimit(if ports::everyone_has_mod() { BOXES.qty() } else { 3 }); } }

/// `looks`: (player, whose looks they have), `left`: seconds
struct State { looks: RefCell<Vec<(u8, u8)>>, left: Cell<f32>, next: Cell<f32>, camouflage: RefCell<Option<(CustomButton, Managed)>> }
static S: MainCell<State> = MainCell::new(State { looks: RefCell::new(Vec::new()), left: Cell::new(0.0), next: Cell::new(0.0), camouflage: RefCell::new(None) });
fn active() -> bool { S.left.get() > 0.0 }
provide! { mixup_active = active; }

/// Everybody has the looks of exactly one other player, and nobody keeps their own.
fn is_exchange(looks: &[(u8, u8)]) -> bool {
    looks.len() >= 2 && looks.iter().all(|(who, from)| who != from && looks.iter().filter(|l| l.1 == *who).count() == 1 && looks.iter().any(|l| l.0 == *from))
}
fn apply(looks: Vec<(u8, u8)>, seconds: f32) {
    if !(seconds > 0.0 && seconds <= 30.0) || !is_exchange(&looks) || looks.iter().any(|l| now::player(l.0).is_none()) { return; }
    *S.looks.borrow_mut() = looks;
    S.left.set(seconds);
    TICK.wake();
    dress_all();
    S.next.set(engine::time() + 0.1);
    SOUND.play(0.8);
}
fn dress(p: PlayerControl, like: PlayerControl) {
    let Some(d) = now::data(like) else { return };
    let o = d.DefaultOutfit();
    Helpers::setLook(p, d.PlayerName(), o.ColorId(), o.HatId(), o.VisorId(), o.SkinId(), o.PetId(), true);
}
fn dress_all() { for (who, from) in S.looks.borrow().clone() { if let (Some(p), Some(like)) = (now::player(who), now::player(from)) { dress(p, like); } } }
fn receive(r: MessageReader, sender: PlayerControl) {
    let mut looks: Vec<(u8, u8)> = Vec::new();
    for _ in 0..r.ReadByte() {
        let (who, from) = (r.ReadByte(), r.ReadByte());
        looks.retain(|l| l.0 != who);
        looks.push((who, from));
    }
    let seconds = r.ReadSingle();
    if net::require_owner_or_host(sender, Trickster::trickster(), "TricksterAvatarSabotage.Mixup") { apply(looks, seconds); }
}
// The old call id only: applied twice it would start the time again and play the sound twice.
on_load! { rpc::register_legacy(RPC, receive); }

/// The lights sabotage of the Trickster, when he has it.
fn lights() -> Option<CustomButton> { HudManagerStartPatch::lightsOutButton().some() }
fn restart(b: &CustomButton) { b.set_Timer(b.MaxTimer()); }
fn clicked() {
    let Some(b) = get(&BUTTON) else { return };
    b.set_EffectDuration(SECONDS.num());
    if let Err(e) = guard(start) { error!("[TricksterAvatarSabotage] TriggerMixup failed: {e}"); }
    b.set_HasEffect(active());
}
fn start() {
    let mut ids: Vec<u8> = now::players().into_iter().filter(|p| living(*p)).map(|p| p.PlayerId()).collect();
    if ids.len() < 2 { return; }
    for i in (1..ids.len()).rev() { ids.swap(i, Random::Range_Int32_Int32(0, i as i32 + 1) as usize); }
    let looks: Vec<(u8, u8)> = ids.iter().copied().zip(ids.iter().copied().cycle().skip(1)).collect();
    let seconds = SECONDS.num();
    rpc::send_raw(RPC, -1, |w| {
        w.Write_Byte(looks.len() as u8);
        for (who, from) in &looks { w.Write_Byte(*who); w.Write_Byte(*from); }
        w.Write_Single(seconds);
    });
    apply(looks, seconds);
    if let Some(l) = lights() { restart(&l); }
}
fn end() {
    S.left.set(0.0);
    S.looks.borrow_mut().clear();
    if is_me(Trickster::trickster()) {
        stop();
        for b in [get(&BUTTON), lights()].into_iter().flatten() { restart(&b); }
    }
    for p in now::players() { Helpers::setDefaultLook(p, true); }
    let (morphling, target) = (Morphling::morphling(), Morphling::morphTarget());
    if Morphling::morphTimer() > 0.0 && morphling.alive() && target.alive() && Camouflager::camouflageTimer() <= 0.0 { dress(morphling, target); }
}
every_frame! { TICK @4; {
    if !active() || now::me().is_none() { return; }
    stay();
    S.left.set(S.left.get() - engine::delta_time());
    if !active() || now::meeting() { end(); return; }
    let t = engine::time();
    if t >= S.next.get() { S.next.set(t + 0.1); dress_all(); }
} }
// TOR gives everybody their own looks back in these three
fn again() { if active() && now::started() { dress_all(); } }
patch_tor! { CAMOUFLAGE_END = Camouflager::M_resetCamouflage, (); postfix { again(); } }
patch_tor! { MORPH_END = Morphling::M_resetMorph, (); postfix { again(); } }
patch_tor! { NIGHT_VISION_END = SurveillanceMinigamePatch::M_resetNightVision, (); postfix { again(); } }
fn reset() { S.left.set(0.0); S.looks.borrow_mut().clear(); S.next.set(0.0); }
patch_tor! { RESET = RPCProcedure::M_resetVariables, (); postfix { reset(); if let Some(b) = get(&BUTTON) { b.set_MaxTimer(COOLDOWN.num()); restart(&b); } } }
patch! { JOIN = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { reset(); } }

fn stop() { if let Some(b) = get(&BUTTON) { if b.isEffectActive() { stop_effect(&b); } } }
fn shown() -> bool { living_me(Trickster::trickster()) && MIXUP.bool() && together(true) }
fn has(b: &CustomButton) -> bool { let f = b.HasButton(); !f.is_null() && guard(|| thunk!("call|System.Func{bool}|Invoke" => bool, &f => &Managed)).unwrap_or(false) }
fn usable() -> bool {
    i_can_move() && !active() && Camouflager::camouflageTimer() <= 0.0 && lights().is_none_or(|l| l.Timer() <= 0.0 && !l.isEffectActive() || !has(&l))
}
/// The Camouflager waits until the exchange is over.
fn may_camouflage() -> bool {
    if active() { return false; }
    S.camouflage.borrow().as_ref().is_none_or(|c| c.1.is_null() || thunk!("call|System.Func{bool}|Invoke" => bool, &c.1 => &Managed))
}
patch! { HUD = HudManager::M_Start, (this: HudManager);
    postfix @LOW {
        let icon = ICON.get();
        let b = CustomButton::new_Action_Func_Func_Action_Sprite_Vector3_HudManager_Nullable_Boolean_Single_Action_Boolean_String(
            &action(clicked), &question(shown), &question(usable), &action(stop), if icon.alive() { icon } else { Camouflager::getButtonSprite() },
            Grid::upperRowFarLeft(), this, Some(KEY_C), true, SECONDS.num(), &action(|| if let Some(b) = get(&BUTTON) { restart(&b) }), false, "");
        b.set_MaxTimer(COOLDOWN.num());
        restart(&b);
        stream::hide(b.actionButtonGameObject());
        *BUTTON.borrow_mut() = Some(b);
        let Some(c) = HudManagerStartPatch::camouflagerButton().some() else { return };
        if S.camouflage.borrow().as_ref().is_some_and(|w| w.0.same(&c)) { return; }
        let before = c.CouldUse();
        *S.camouflage.borrow_mut() = Some((c.clone(), before));
        c.set_CouldUse(&question(may_camouflage));
    }
}

#[cfg(test)]
mod tests {
    use super::is_exchange;
    #[test]
    fn exchange() {
        assert!(is_exchange(&[(1, 2), (2, 1)]) && is_exchange(&[(1, 2), (2, 3), (3, 1)]));
        for bad in [&[(1, 1)][..], &[(1, 2)], &[(1, 1), (2, 2)], &[(1, 2), (2, 3)], &[(1, 3), (2, 3), (3, 1)], &[(1, 2), (2, 1), (3, 3)]] { assert!(!is_exchange(bad), "{bad:?}"); }
    }
}
