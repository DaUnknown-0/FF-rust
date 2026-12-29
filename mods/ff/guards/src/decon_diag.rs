//! Writes down what the decontamination rooms, their doors, the minigames and the meetings do. Off unless somebody looks for a bug.
use ff_base::prelude::*;
use il2::cfg;

cfg! { TRACE: bool = ("Diagnostics", "DeconTrace", false,
    "Log decontamination system / door state transitions, minigame open/close and meeting starts, to pin down why the Polus decon door and the emergency meeting misbehave. Read-only; switch on again only if the symptom comes back."); }

struct Room { system: Gc<DeconSystem>, name: &'static str, state: Option<DeconSystem_States>, open: [Option<bool>; 2] }
struct S { rooms: RefCell<Option<Vec<Room>>>, next: Cell<f32>, game: RefCell<String>, meeting: Cell<bool> }
static S: MainCell<S> = MainCell::new(S { rooms: RefCell::new(None), next: Cell::new(0.0), game: RefCell::new(String::new()), meeting: Cell::new(false) });
macro_rules! say { ($($a:tt)*) => { info!("[DeconDiag] {}", format!($($a)*)) }; }

every_frame! { POLL @16; when { TRACE.get() } {
    if !TRACE.get() { return; }
    if !now::ship() || !now::client().is_some_and(|c| c.IsGameStarted()) { S.rooms.take(); S.game.take(); S.meeting.set(false); return; }
    if engine::real_time() < S.next.get() { return; }
    S.next.set(engine::real_time() + 0.25);
    if let Err(e) = guard(poll) { warning!("[DeconDiag] poll failed, tracer off: {e}"); TRACE.set(false); }
} }
fn poll() {
    let mut rooms = S.rooms.borrow_mut();
    let rooms = rooms.get_or_insert_with(round_starts);
    for r in rooms { let s = r.system.get(); if !s.is_null() { look(r, s); } }

    let game = Minigame::Instance().live().map_or(String::new(), |m| m.obj().class_name());
    let last = S.game.replace(game.clone());
    if last != game {
        if !last.is_empty() { say!("minigame closed: {last}"); }
        if !game.is_empty() { say!("minigame open: {game}"); }
    }
    let meeting = now::meeting();
    if S.meeting.replace(meeting) != meeting { say!("MeetingHud {}.", if meeting { "appeared" } else { "gone" }); }
}
fn round_starts() -> Vec<Room> {
    let ship = ShipStatus::Instance();
    if let Some(c) = now::client() {
        say!("round start: GameState={}, IsGameStarted={}, AmHost={}, GameStartManager={}, map={}", c.GameState().name().unwrap_or("?"), c.IsGameStarted(), now::am_host(),
            if GameStartManager::InstanceRaw().alive() { "ALIVE (leak)" } else { "gone" }, ship.name());
    }
    let rooms: Vec<Room> = ship.Systems().iter().filter_map(|(key, s)| Some(Room { system: Gc::new(s.cast::<DeconSystem>().some()?), name: key.name().unwrap_or("?"), state: None, open: [None; 2] })).collect();
    say!("{} decontamination system(s) on this map{}", rooms.len(), if rooms.is_empty() { "." } else { " - state transitions will be logged." });
    rooms
}
/// By its collider: the doors of Polus have no state of their own.
fn open(door: SomeKindaDoor) -> Option<bool> {
    let door = door.live()?;
    if let Some(c) = door.obj().cast::<ManualDoor>().some().and_then(|d| d.myCollider().live()) { return Some(!c.enabled()); }
    Some(!door.all_in_children::<Collider2D>(false).iter().any(|c| c.alive() && !c.isTrigger() && c.enabled()))
}
fn look(r: &mut Room, s: DeconSystem) {
    let (state, now) = (s.CurState(), [open(s.UpperDoor()), open(s.LowerDoor())]);
    let word = |o: Option<bool>| match o { None => "?", Some(true) => "open", Some(false) => "closed" };
    if r.state.replace(state) != Some(state) {
        say!("{}: CurState={}, timer={:.2}, upperDoor={}, lowerDoor={}", r.name, state.name().map_or(state.0.to_string(), str::to_string), s.timer(), word(now[0]), word(now[1]));
    }
    for (i, side) in ["upper", "lower"].iter().enumerate() {
        if now[i].is_none() || now[i] == r.open[i] { continue; }
        if r.open[i].is_some() { say!("{}: {side} door -> {}", r.name, if now[i] == Some(true) { "OPEN" } else { "CLOSED" }); }
        r.open[i] = now[i];
    }
}
