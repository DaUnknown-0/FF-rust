//! `PlayerControlFixedUpdatePatch.setTarget`: who stands close enough. Asked by every role with a kill or a target.
use super::roles::impostor;
use ff_base::prelude::*;
use il2::api::MethodInfo;
use il2::meta::{Field, Method};

static BETWEEN: Method = Method::named(&C_PhysicsHelpers, "AnyNonTriggersBetween\0", 4);
fn wall_between(from: Vector2, way: Vector2, distance: f32, mask: i32) -> bool {
    type F = unsafe extern "C-unwind" fn(<Vector2 as Abi>::Raw, <Vector2 as Abi>::Raw, f32, i32, *const MethodInfo) -> u8;
    let m = BETWEEN.get();
    unsafe { core::mem::transmute::<_, F>((*m).ptr)(from.to_raw(), way.to_raw(), distance, mask, m) != 0 }
}
static KILL_DISTANCE: Field = Field::new(&C_NormalGameOptionsV08, "KillDistance\0");
/// How far the kill distance of the lobby reaches.
fn reach() -> f32 {
    let all = GameOptionsData::KillDistances();
    let o = GameOptionsManager::Instance().currentNormalGameOptions();
    if o.is_null() { return all.slice()[1]; }
    let at = unsafe { *(o.0.cast::<u8>().add(KILL_DISTANCE.offset()) as *const i32) }.max(0) as usize;
    all.slice()[at.min(all.slice().len() - 1)]
}

pub fn nearest(crew_only: bool, in_vents: bool, spared: &tor::List_PlayerControl, from: PlayerControl) -> PlayerControl {
    if !now::ship() { return PlayerControl::NULL; }
    let from = if from.alive() { from } else { PlayerControl::LocalPlayer() };
    let data = from.Data();
    if data.IsDead() { return PlayerControl::NULL; }
    let (mut best, mut reach) = (PlayerControl::NULL, reach());
    let (here, own, mask) = (from.GetTruePosition(), from.PlayerId(), Constants::ShipAndObjectsMask());
    let mut spared_ones: Option<Vec<PlayerControl>> = None;
    for d in GameData::Instance().AllPlayers().iter() {
        if d.Disconnected() || d.PlayerId() == own || d.IsDead() || (crew_only && impostor(d)) { continue; }
        let p = d.Object();
        if !p.alive() || (p.inVent() && !in_vents) { continue; }
        let way = p.GetTruePosition() - here;
        let far = way.magnitude();
        if far > reach { continue; }
        // The list lies in .NET: read once, and only when somebody is near at all
        if spared_ones.get_or_insert_with(|| spared.to_vec()).contains(&p) { continue; }
        let straight = if far > 1e-5 { way / far } else { Vector2::ZERO };
        if !wall_between(here, straight, far, mask) { best = p; reach = far; }
    }
    best
}
