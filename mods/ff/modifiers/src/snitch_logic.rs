//! The reveal of the Snitch, when everybody has the mod: every living target is listed, also those whose room did not arrive,
//! and the dots on the map belong to living targets only. TOR's own part sees a mode without it for that moment.
use crate::shared::*;
use ff_base::prelude::*;
use tor::{Helpers, MapBehaviourPatch, MeetingHudPatch_StartMeetingPatch, RPCProcedure, RoleInfo, Snitch, Snitch_Mode as Mode, Snitch_Targets, TasksHandler};

/// `on`: as the lobby saw it last. `rooms`: where everybody was when the meeting began, 0 for nowhere.
struct State { on: Cell<bool>, rooms: RefCell<[u8; 256]> }
static S: MainCell<State> = MainCell::new(State { on: Cell::new(false), rooms: RefCell::new([0; 256]) });
pub fn lobby() { S.on.set(ports::everyone_has_mod()); }

patch_tor! { ROOM = RPCProcedure::M_shareRoom, (player: u8, room: u8); postfix { S.rooms.borrow_mut()[player as usize] = room; } }
fn forget() { *S.rooms.borrow_mut() = [0; 256]; }
patch! { EXILE = ExileController::M_Begin, (this: ExileController, init: ExileController_InitProperties); postfix { forget(); } }
patch_tor! { CLEAR = Snitch::M_clearAndReload, (); postfix { forget(); } }

fn living() -> Option<PlayerControl> { Snitch::snitch().live().filter(|s| S.on.get() && now::data(*s).is_some_and(|d| !d.IsDead())) }
fn tasks_done(s: PlayerControl) -> bool {
    let Some(d) = now::data(s) else { return false };
    let t = TasksHandler::taskInfo(d);
    thunk!("get|System.Tuple{int,int}|Item1" => i32, &t => &Managed) == thunk!("get|System.Tuple{int,int}|Item2" => i32, &t => &Managed)
}
/// Whom the Snitch finds, as long as they live.
fn targets() -> Vec<PlayerControl> {
    let evil = Snitch::targets() == Snitch_Targets::EvilPlayers;
    now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.IsDead()) && if evil { Helpers::isEvil(*p) } else { Helpers::isKiller(*p) }).collect()
}

// ---- chat, at the start of a meeting
patch_tor! { MEETING = MeetingHudPatch_StartMeetingPatch::M_Prefix, (this: PlayerControl, target: NetworkedPlayerInfo);
    state (mode: Option<Mode>);
    prefix {
        if Snitch::mode() != Mode::Map && living().is_some_and(|s| is_me(s) || now::me().is_some() && Helpers::shouldShowGhostInfo()) { mode = Some(Snitch::mode()); Snitch::set_mode(Mode::Map); }
        Run
    }
    finalizer |error| {
        let Some(m) = mode else { return false };
        Snitch::set_mode(m);
        if error.is_none() { tell(); }
        false
    }
}
fn tell() {
    let (Some(s), Some(hud)) = (living().filter(|s| tasks_done(*s)), now::hud()) else { return };
    let mut text = tr("uts.snitchlogic.reveal_header");
    // the rooms of the others are still on their way
    task::spawn_while(move || hud.alive(), async move {
        task::wait(0.4).await;
        for p in targets() {
            let room = S.rooms.borrow()[p.PlayerId() as usize];
            let room = if room == 0 { "open fields".into() } else { TranslationController::Instance().GetString(SystemTypes(room)).to_string() };
            text += &trf("uts.snitchlogic.reveal_line", &[&RoleInfo::GetRolesString(p, false, false, true), &room]);
        }
        say(s, &text);
    });
}

// ---- map
patch_tor! { MAP = MapBehaviourPatch::M_Postfix, (map: MapBehaviour);
    state (mode: Option<Mode>);
    prefix { if Snitch::mode() != Mode::Chat && living().is_some_and(is_me) { mode = Some(Snitch::mode()); Snitch::set_mode(Mode::Chat); } Run }
    finalizer |error| {
        let Some(m) = mode else { return false };
        Snitch::set_mode(m);
        if error.is_none() { if let Some(s) = living() { dots(map, s); } }
        false
    }
}
fn dots(map: MapBehaviour, s: PlayerControl) {
    if !tasks_done(s) || !map.alive() { return; }
    let (points, like) = (MapBehaviourPatch::herePoints(), map.HerePoint());
    let Some(ship) = ShipStatus::Instance().live().filter(|_| !points.is_null() && like.alive()) else { return };
    let show = if now::meeting() { Vec::new() } else { targets() };
    let mut there = points.to_vec();
    there.retain(|(id, dot)| {
        let keep = dot.alive() && show.iter().any(|p| p.PlayerId() == *id);
        if !keep { if dot.alive() { UObject::Destroy(dot.gameObject()); } points.remove(id); }
        keep
    });
    let (scale, flip) = (ship.MapScale(), if ship.transform().localScale().x < 0.0 { -1.0 } else { 1.0 });
    for p in show {
        let at = p.transform().position() / scale;
        let at = v3(at.x * flip, at.y, -2.1);
        if let Some((_, dot)) = there.iter().find(|t| t.0 == p.PlayerId()) { dot.transform().set_localPosition(at); continue; }
        let dot: SpriteRenderer = UObject::Instantiate_Object_Transform_Boolean(like, like.transform().parent(), true).cast();
        dot.transform().set_localPosition(at);
        dot.set_enabled(true);
        stream::hide(dot.gameObject());
        // everybody in the same colour
        let outfit = p.CurrentOutfit();
        let color = outfit.ColorId();
        outfit.set_ColorId(6);
        p.SetPlayerMaterialColors(dot);
        outfit.set_ColorId(color);
        points.set(&p.PlayerId(), &dot);
    }
}
