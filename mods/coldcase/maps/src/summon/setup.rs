//! What the circle needs outside its world (C# WinterSummonSetup.cs): Perchta's shield at the kill check and the kill button, the deaths by
//! the spirits in the role line, and the commands of the self test.
use super::{beings, shielded_target, use_shield};
use cc_base::prelude::*;
use common::kill_check;
use season::cause;
use tor::MurderAttemptResult as Attempt;

struct State {
    shield: Cell<bool>, victims: RefCell<Vec<(u8, u8)>>,
    /// Self test: the face Perchta shows, players the spirits leave alone, this computer pretends to be a client.
    face: Cell<i8>, spared: RefCell<Vec<u8>>, as_client: Cell<bool>,
}
static S: MainCell<State> = MainCell::new(State { shield: Cell::new(false), victims: RefCell::new(Vec::new()), face: Cell::new(-1), spared: RefCell::new(Vec::new()), as_client: Cell::new(false) });

pub fn shield() -> bool { S.shield.get() }
pub fn set_shield(on: bool) { S.shield.set(on) }
/// A new world or lobby: nobody was taken yet.
pub fn fresh() {
    S.victims.borrow_mut().clear();
    S.shield.set(false);
}
/// The list lasts until the next world, for the end screen.
pub fn victim(id: u8, being: u8) {
    let mut v = S.victims.borrow_mut();
    v.retain(|x| x.0 != id);
    v.push((id, being));
}
fn death(id: u8) -> Option<u8> { S.victims.borrow().iter().find(|x| x.0 == id).map(|x| x.1) }

pub fn forced_face() -> Option<u8> { u8::try_from(S.face.get()).ok() }
pub fn spared(id: u8) -> bool { S.spared.borrow().contains(&id) }
pub fn as_client() -> bool { S.as_client.get() }
pub fn testing() -> bool { S.face.get() >= 0 || !S.spared.borrow().is_empty() }
pub fn no_tests() {
    S.face.set(-1);
    S.spared.borrow_mut().clear();
    S.as_client.set(false);
}

pub fn start() {
    cause::doom(|id| death(id).map(|b| format!("<color=#9FD8FF>{}</color>", beings::DEATHS[b as usize])));
}

patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, game: Str); while { S.shield.get() || !S.victims.borrow().is_empty() } postfix { fresh(); } }

/// Self test: stand at a candle or the book.
fn go(at: Vector2) { if let Some(n) = now::me().and_then(|m| m.NetTransform().live()) { n.RpcSnapTo(at); } }
/// Self test: light the next candle of the order (`right`) or another one.
fn light(right: bool) -> String {
    let Some(order) = super::S.order.get() else { return "nobody has read the book".into() };
    let step = super::S.lit.get().count_ones() as usize;
    let Some(&next) = order.get(step) else { return "all five burn".into() };
    let k = if right { next } else { (0..5).find(|&k| k != next && super::S.lit.get() & (1 << k) == 0).unwrap_or(next) };
    go(super::candle_at(k as usize));
    super::request_light(k);
    format!("candle {k} (step {}), {}", step + 1, super::report())
}

// the shield: the attack on somebody of the crew fails (runs on the killer's computer)
patch_tor! { ATTEMPT = tor::Helpers::M_checkMuderAttempt, (killer: PlayerControl, target: PlayerControl, block_rewind: bool, ignore_blank: bool, ignore_dead: bool, ignore_medic: bool) -> (result: Attempt);
    while { S.shield.get() } postfix {
    if result != Attempt::PerformKill || !killer.alive() || !target.alive() || killer.PlayerId() == target.PlayerId() || !shielded_target(target) { return; }
    use_shield(target);
    result = Attempt::BlankKill;
} }
/// The kill button when the patch above is lost and cannot be set again.
fn click(b: KillButton) {
    if !season::kill_gate::click_counts(b) { return; }
    let (Some(me), Some(target)) = (now::me(), b.currentTarget().live()) else { return };
    if target.PlayerId() == me.PlayerId() || !shielded_target(target) { return; }
    kill_check::ensure("Perchta's shield (kill button)", false);
    if !kill_check::lost() || season::kill_gate::tor_stops_kill(me, target) { return; }
    use_shield(target);
    b.set_currentTarget(PlayerControl::NULL);
    me.SetKillTimer(GameOptionsManager::Instance().currentNormalGameOptions().KillCooldown());
}
patch! { CLICK = KillButton::M_DoClick, (this: KillButton); while { S.shield.get() } prefix @FIRST { click(this); Run } }

il2::on_test! {
    // `do tormods ccsum state|light <k>|read|call <b>|book|next|wrong|solve|use|press|order|face <0|1|-1>|spare <id>..|client <0|1>|path <x> <y>|die <by> <who>`
    "ccsum" => |a| {
        let n = a.get(1).and_then(|x| x.parse::<i32>().ok()).unwrap_or(0);
        match a.first().copied() {
            Some("light") => { super::request_light(n as u8); "asked".into() }
            Some("book") => { go(super::BOOK_SPOT + v2(0.0, -0.35)); super::request_read(); "asked".into() }
            Some("next") => light(true),
            Some("wrong") => light(false),
            Some("solve") => {
                go(super::BOOK_SPOT + v2(0.0, -0.35));
                super::request_read();
                (0..5).map(|_| light(true)).last().unwrap_or_default()
            }
            // the use button of the game, as a click
            Some("use") => match now::hud().and_then(|h| h.UseButton().live()).and_then(|b| b.get::<PassiveButton>().live()) { Some(b) => { b.OnClick().Invoke(); "clicked".into() } None => "no button".into() }
            Some("read") => { super::request_read(); "asked".into() }
            Some("call") => { super::request_call(n as u8); "asked".into() }
            Some("press") => { super::press_circle(); "pressed".into() }
            Some("order") => format!("{:?}", super::S.order.get()),
            Some("face") => { S.face.set(n as i8); format!("face {n}") }
            Some("spare") => { *S.spared.borrow_mut() = a.iter().skip(1).filter_map(|x| x.parse().ok()).collect(); format!("spared {:?}", S.spared.borrow()) }
            Some("client") => { S.as_client.set(n != 0); format!("as client {}", n != 0) }
            Some("path") => {
                let (x, y) = (a.get(1).and_then(|x| x.parse().ok()).unwrap_or(0.0), a.get(2).and_then(|x| x.parse().ok()).unwrap_or(0.0));
                let Some(me) = now::me() else { return "no player".into() };
                format!("way {:.1} m", super::path::length(me.GetTruePosition(), v2(x, y)))
            }
            // a death that asks no kill check, in C# The Other Roles and in Rust alike
            Some("die") => { tor::RPCProcedure::uncheckedMurderPlayer(n as u8, a.get(2).and_then(|x| x.parse().ok()).unwrap_or(0), 1); "called".into() }
            Some("floor") => super::view::floor_state(),
            _ => super::report(),
        }
    };
}
