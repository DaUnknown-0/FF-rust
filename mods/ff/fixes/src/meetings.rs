//! Around a meeting: the rewind of the Time Master, the rooms for the Snitch, and TOR's copy of the systems of the ship.
use crate::repaired;
use ff_base::prelude::*;
use il2::meta::{ClassRef, Field};
use tor::{Dict_SystemTypes_Obj, Dict_u8_u8, MapUtilities, Snitch, TimeMaster};

patch! { CALLED = PlayerControl::M_StartMeeting, (this: PlayerControl, about: NetworkedPlayerInfo); prefix @FIRST { TimeMaster::set_isRewinding(false); Run } }
patch! { OPENED = MeetingHud::M_Start, (this: MeetingHud); postfix {
    if !TimeMaster::isRewinding() { return; }
    TimeMaster::set_isRewinding(false);
    if let Some(me) = now::me() { me.set_moveable(true); }
    repaired("M9", "a Time Master rewind was still running at meeting start, ended it");
} }

static C_ROOM: ClassRef = ClassRef::new("Assembly-CSharp.dll\0", "\0", "PlainShipRoom\0");
static ROOM_ID: Field = Field::new(&C_ROOM, "RoomId\0");
/// The room I stand in, 0 for none.
fn my_room(hud: HudManager) -> Option<u8> {
    let room = hud.roomTracker().live()?.LastRoom();
    Some(if UObject(room.0).alive() { unsafe { *(room.0 as *const u8).add(ROOM_ID.offset()) } } else { 0 })
}
// TOR swaps the list here; what other players have already reported would be lost with the old one
patch_tor! { ROOMS = "TheOtherRoles.Patches.MeetingHudPatch+StartMeetingPatch|Prefix", (caller: PlayerControl, about: NetworkedPlayerInfo); state (known: Option<Dict_u8_u8>);
    prefix {
        known = Snitch::playerRoomMap().some();
        if let (Some(map), Some(me), Some(room)) = (&known, now::me(), now::hud().and_then(my_room)) { map.set(&me.PlayerId(), &room); }
        Run
    }
    postfix {
        let Some(known) = known else { return };
        let map = Snitch::playerRoomMap().some().unwrap_or_else(|| { let m = Dict_u8_u8::new(); Snitch::set_playerRoomMap(&m); m });
        if !map.same(&known) { for (id, room) in known.to_vec() { if !map.has(&id) { map.set(&id, &room); } } }
    }
}

// TOR keeps the systems of the first ship that had any. Asked several times per frame.
static OF: MainCell<Held<ShipStatus>> = MainCell::new(Held::new(ShipStatus::NULL));
thread_local! { static COPY: Dict_SystemTypes_Obj = MapUtilities::_systems(); }
patch_tor! { SYSTEMS = MapUtilities::M_Systems, () -> (systems: Dict_SystemTypes_Obj); prefix {
    let ship = ShipStatus::Instance();
    COPY.with(|copy| if !ship.alive() || OF.get() != ship || MapUtilities::CachedShipStatus() != ship || copy.len() != ship.Systems().iter().count() {
        copy.clear();
        OF.set(ship);
        MapUtilities::set_CachedShipStatus(ship);
    });
    Run
} }
patch_tor! { SHIP_GONE = MapUtilities::M_MapDestroyed, (); postfix { MapUtilities::set_CachedShipStatus(ShipStatus::NULL); } }
