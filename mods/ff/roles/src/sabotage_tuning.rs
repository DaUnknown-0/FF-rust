//! Every sabotage has its own cooldown, which gets shorter with every use, and the deadly ones their own time.
//! Every client counts for itself: a sabotage that starts and ends is seen by all.
use crate::shared::*;
use ff_base::prelude::*;
use tor::{Helpers, SubmergedCompatibility};

/// The kinds, in the order of the lists below.
const REACTOR: usize = 0;
const OXYGEN: usize = 1;
const COMMS: usize = 2;
const LIGHTS: usize = 3;
const HELI: usize = 4;
const MIXUP: usize = 5;
const N: usize = 6;
static ON: Opt = Opt::new();
static FLOOR: Opt = Opt::new();
static SECONDS: Opt = Opt::new();
static OWN_TIMES: Opt = Opt::new();
static COOLDOWN: [Opt; N] = [const { Opt::new() }; N];
static LESS: [Opt; N] = [const { Opt::new() }; N];
/// Reactor, oxygen and the falling airship, by kind; the others have no time.
static TIME: [Opt; N] = [const { Opt::new() }; N];
pub fn create_options() {
    ON.on_off(1330, Kind::General, "Sabotage Tuning", false, With { header: true, ..With::NONE });
    ON.title("uts.sabotagetuning.enabled");
    let number = |o: &Opt, id: i32, name: &str, [default, min, max, step]: [f32; 4], parent: &Opt, title: &'static str| {
        o.number(id, Kind::General, name, default, min, max, step, With { parent: Some(parent.opt()), ..With::NONE });
        o.title(title);
    };
    number(&FLOOR, 1344, "Minimum Cooldown (Reduction Floor)", [10.0, 0.0, 30.0, 2.5], &ON, "uts.sabotagetuning.min_cooldown");
    SECONDS.on_off(1345, Kind::General, "Show Sabotage Cooldown Seconds", false, With { parent: Some(ON.opt()), ..With::NONE });
    SECONDS.title("uts.sabotagetuning.show_cooldown_seconds");
    OWN_TIMES.on_off(1329, Kind::General, "Override Sabotage Durations (All Maps)", false, With { parent: Some(ON.opt()), ..With::NONE });
    OWN_TIMES.title("uts.sabotagetuning.override_durations");
    let (wait, less, time) = ([30.0, 10.0, 60.0, 2.5], [0.0, 0.0, 15.0, 0.5], [30.0, 10.0, 90.0, 5.0]);
    number(&COOLDOWN[REACTOR], 1331, "Reactor/Meltdown Cooldown", wait, &ON, "uts.sabotagetuning.reactor_cooldown");
    number(&LESS[REACTOR], 1332, "Reactor/Meltdown Cooldown Reduction per Use", less, &ON, "uts.sabotagetuning.reactor_cooldown_reduction");
    number(&TIME[REACTOR], 1333, "Reactor/Meltdown Duration", time, &OWN_TIMES, "uts.sabotagetuning.reactor_duration");
    number(&COOLDOWN[OXYGEN], 1334, "Oxygen Cooldown", wait, &ON, "uts.sabotagetuning.oxygen_cooldown");
    number(&LESS[OXYGEN], 1335, "Oxygen Cooldown Reduction per Use", less, &ON, "uts.sabotagetuning.oxygen_cooldown_reduction");
    number(&TIME[OXYGEN], 1336, "Oxygen Duration", time, &OWN_TIMES, "uts.sabotagetuning.oxygen_duration");
    number(&COOLDOWN[COMMS], 1337, "Communications Cooldown", wait, &ON, "uts.sabotagetuning.comms_cooldown");
    number(&LESS[COMMS], 1338, "Communications Cooldown Reduction per Use", less, &ON, "uts.sabotagetuning.comms_cooldown_reduction");
    number(&COOLDOWN[LIGHTS], 1339, "Lights Cooldown", wait, &ON, "uts.sabotagetuning.lights_cooldown");
    number(&LESS[LIGHTS], 1340, "Lights Cooldown Reduction per Use", less, &ON, "uts.sabotagetuning.lights_cooldown_reduction");
    number(&COOLDOWN[HELI], 1341, "Airship Crash Cooldown", wait, &ON, "uts.sabotagetuning.heli_cooldown");
    number(&LESS[HELI], 1342, "Airship Crash Cooldown Reduction per Use", less, &ON, "uts.sabotagetuning.heli_cooldown_reduction");
    number(&TIME[HELI], 1343, "Airship Crash Duration", [90.0, 10.0, 120.0, 5.0], &OWN_TIMES, "uts.sabotagetuning.heli_duration");
    number(&COOLDOWN[MIXUP], 1348, "Mushroom Mixup Cooldown", wait, &ON, "uts.sabotagetuning.mixup_cooldown");
    number(&LESS[MIXUP], 1349, "Mushroom Mixup Cooldown Reduction per Use", less, &ON, "uts.sabotagetuning.mixup_cooldown_reduction");
}

/// `left`: seconds until each kind is ready. `running`: a sabotage is on. `crew`: when to look next whether all Impostors have
/// the mod, and the answer. `rooms`: kinds of rooms that have another name than their sabotage. `labels`: the text at a button
/// of the map and the seconds it shows, -1 when hidden.
struct State {
    left: Cell<[f32; N]>, uses: Cell<[i32; N]>, running: Cell<bool>, started: Cell<bool>, warned: Cell<bool>, crew: Cell<(f32, bool)>,
    rooms: RefCell<Vec<(Gc<MapRoom>, Option<usize>)>>, labels: RefCell<Vec<(Gc<MapRoom>, Gc<TextMeshPro>, i32)>>,
}
static S: MainCell<State> = MainCell::new(State {
    left: Cell::new([0.0; N]), uses: Cell::new([0; N]), running: Cell::new(false), started: Cell::new(false), warned: Cell::new(false), crew: Cell::new((0.0, true)),
    rooms: RefCell::new(Vec::new()), labels: RefCell::new(Vec::new()),
});
fn seconds(base: f32, less: f32, floor: f32, uses: i32) -> f32 { (base - uses as f32 * less).max(floor.min(base)) }
fn cooldown(kind: usize) -> f32 { seconds(COOLDOWN[kind].num(), LESS[kind].num(), FLOOR.num(), S.uses.get()[kind]) }
fn refill() { S.left.set(core::array::from_fn(cooldown)); }
fn reset() { S.uses.set([0; N]); refill(); }
/// The Siphoner of Unknown's Collection stops all sabotage for a while: the seconds left.
fn siphoned() -> Option<f32> { host::data("TORMods.SiphonerSabotageBlockUntil").as_float().map(|until| until - engine::time()).filter(|left| *left > 0.0) }

fn system<T: Typed>(ship: ShipStatus, room: SystemTypes) -> Option<T> { ship.Systems().iter().find(|s| s.0 == room).and_then(|s| s.1.cast::<T>().some()) }
fn reactor(ship: ShipStatus) -> Option<ReactorSystemType> {
    let own = ship.Systems().iter().any(|s| s.0 == SystemTypes::Reactor);
    system(ship, if own { SystemTypes::Reactor } else { SystemTypes::Laboratory })
}
/// The oxygen of Submerged is a system of its own, while it is failing. (An object of the game, its class is only written in .NET.)
fn submerged_oxygen() -> Option<Obj> {
    static THERE: Optional = Optional::new("sget|Submerged.Systems.Oxygen.SubmarineOxygenSystem|Instance");
    if !SubmergedCompatibility::IsSubmerged() || !THERE.there() { return None; }
    let o = thunk!("sget|Submerged.Systems.Oxygen.SubmarineOxygenSystem|Instance" => Obj);
    (!o.is_null() && thunk!("get|Submerged.Systems.Oxygen.SubmarineOxygenSystem|IsActive" => bool, o => Obj)).then_some(o)
}
fn count_use(ship: ShipStatus) {
    let on = [
        reactor(ship).is_some_and(|s| s.IsActive()),
        system::<LifeSuppSystemType>(ship, SystemTypes::LifeSupp).is_some_and(|s| s.IsActive()) || submerged_oxygen().is_some(),
        system::<HudOverrideSystemType>(ship, SystemTypes::Comms).is_some_and(|s| s.IsActive()) || system::<HqHudSystemType>(ship, SystemTypes::Comms).is_some_and(|s| s.IsActive()),
        system::<SwitchSystem>(ship, SystemTypes::Electrical).is_some_and(|s| s.IsActive()),
        system::<HeliSabotageSystem>(ship, SystemTypes::HeliSabotage).is_some_and(|s| s.IsActive()),
        system::<MushroomMixupSabotageSystem>(ship, SystemTypes::MushroomMixupSabotage).is_some_and(|s| s.IsActive()),
    ];
    let mut uses = S.uses.get();
    for k in 0..N { uses[k] += on[k] as i32; }
    S.uses.set(uses);
}
/// The host gives the time, the systems send it to everybody.
fn set_times(ship: ShipStatus) {
    if !OWN_TIMES.bool() { return; }
    if let Some(s) = reactor(ship).filter(|s| s.IsActive()) { s.set_Countdown(TIME[REACTOR].num()); }
    if let Some(s) = system::<LifeSuppSystemType>(ship, SystemTypes::LifeSupp).filter(|s| s.IsActive()) { s.set_Countdown(TIME[OXYGEN].num()); }
    if let Some(o) = submerged_oxygen() {
        thunk!("set|Submerged.Systems.Oxygen.SubmarineOxygenSystem|countdown" => (), o => Obj, TIME[OXYGEN].num() => f32);
        thunk!("set|Submerged.Systems.Oxygen.SubmarineOxygenSystem|IsDirty" => (), o => Obj, true => bool);
    }
    if let Some(s) = system::<HeliSabotageSystem>(ship, SystemTypes::HeliSabotage).filter(|s| s.IsActive()) { s.set_Countdown(TIME[HELI].num()); }
}
/// An Impostor without the mod only knows the game's own cooldown: then it stays.
fn impostors_have_mod() -> bool {
    let (next, answer) = S.crew.get();
    let t = engine::unscaled_time();
    if t < next { return answer; }
    let other = |p: &PlayerControl| !is_me(*p) && now::data(*p).is_some_and(|d| !d.Disconnected() && d.Role().alive() && d.Role().IsImpostor());
    let all = now::client().is_none_or(|c| now::players().into_iter().filter(other).all(|p| c.GetClientFromCharacter(p).some().is_some_and(|c| ports::client_has_mod(c.Id()))));
    S.crew.set((t + 2.0, all));
    all
}
patch! { TICK = ShipStatus::M_FixedUpdate, (this: ShipStatus);
    postfix {
        if !ON.bool() { return; }
        let Some(sabotage) = system::<SabotageSystemType>(this, SystemTypes::Sabotage) else { return };
        if !S.started.replace(true) { S.rooms.borrow_mut().clear(); reset(); }
        let running = sabotage.AnyActive() || submerged_oxygen().is_some();
        let before = S.running.replace(running);
        if running {
            if !before { count_use(this); if now::am_host() { set_times(this); } }
            return;
        }
        // the game's common cooldown is gone, except while the Siphoner blocks
        if now::am_host() && impostors_have_mod() { sabotage.set_Timer(siphoned().map_or(-1.0, |left| left.max(0.1))); }
        if before { refill(); } else { let dt = engine::fixed_delta_time(); S.left.set(S.left.get().map(|s| (s - dt).max(0.0))); }
    }
}
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); postfix { if ON.bool() { reset(); } } }

fn ready(kind: usize) -> Flow { if siphoned().is_some() || ON.bool() && S.left.get()[kind] > 0.0 { Skip } else { Run } }
patch! { USE_REACTOR = MapRoom::M_SabotageReactor, (this: MapRoom); prefix { ready(REACTOR) } }
patch! { USE_OXYGEN = MapRoom::M_SabotageOxygen, (this: MapRoom); prefix { ready(OXYGEN) } }
patch! { USE_COMMS = MapRoom::M_SabotageComms, (this: MapRoom); prefix { ready(COMMS) } }
patch! { USE_LIGHTS = MapRoom::M_SabotageLights, (this: MapRoom); prefix { ready(LIGHTS) } }
patch! { USE_HELI = MapRoom::M_SabotageHeli, (this: MapRoom); prefix { ready(HELI) } }
patch! { USE_MIXUP = MapRoom::M_SabotageMushroomMixup, (this: MapRoom); prefix { ready(MIXUP) } }
patch! { CAN_USE = InfectedOverlay::M_CanUseSabotage, (this: InfectedOverlay) -> (can: bool);
    postfix {
        if !ON.bool() { return; }
        let s = this.sabSystem();
        if !s.is_null() { can = !s.AnyActive() && submerged_oxygen().is_none() && !this.DoorsPreventingSabotage() && siphoned().is_none(); }
    }
}
// the Jackal's own button for the lights
patch_tor! { JACKAL_LIGHTS = Helpers::M_canUseSabotage, () -> (can: bool); postfix { if can && ON.bool() && S.left.get()[LIGHTS] > 0.0 { can = false; } } }

/// What the button of a room starts. Maps of other mods have rooms with other names: there the button itself says it.
fn kind_of(r: MapRoom) -> Option<usize> {
    match r.room() {
        SystemTypes::Reactor | SystemTypes::Laboratory => return Some(REACTOR),
        SystemTypes::LifeSupp => return Some(OXYGEN),
        SystemTypes::Comms => return Some(COMMS),
        SystemTypes::Electrical => return Some(LIGHTS),
        SystemTypes::HeliSabotage => return Some(HELI),
        SystemTypes::MushroomMixupSabotage => return Some(MIXUP),
        _ => {}
    }
    let known = S.rooms.borrow().iter().find(|k| *k.0 == r).map(|k| k.1);
    if let Some(k) = known { return k; }
    let b: ButtonBehavior = r.special().get();
    let kind = b.live().and_then(|b| {
        let click = b.OnClick();
        (0..click.GetPersistentEventCount()).find_map(|i| match click.GetPersistentMethodName(i).to_string().as_str() {
            "SabotageReactor" => Some(REACTOR),
            "SabotageOxygen" => Some(OXYGEN),
            "SabotageComms" => Some(COMMS),
            "SabotageLights" => Some(LIGHTS),
            "SabotageHeli" => Some(HELI),
            "SabotageMushroomMixup" => Some(MIXUP),
            _ => None,
        })
    });
    S.rooms.borrow_mut().push((Gc::new(r), kind));
    kind
}
patch! { MAP = InfectedOverlay::M_Update, (this: InfectedOverlay);
    postfix {
        if !ON.bool() { return; }
        let numbers = SECONDS.bool();
        for r in this.rooms().iter().filter(|r| r.alive() && r.special().alive()) {
            let Some(kind) = kind_of(r) else { continue };
            let (left, full) = (S.left.get()[kind], cooldown(kind));
            r.SetSpecialActive(if full <= 0.0 { 0.0 } else { (left / full).clamp(0.0, 1.0) });
            label(r, if numbers && left > 0.0 { left.ceil() as i32 } else { -1 });
        }
    }
}
/// `seconds`: -1 hides the text.
fn label(r: MapRoom, seconds: i32) {
    let known = S.labels.borrow().iter().find(|l| l.0 == r).map(|l| (*l.1, l.2));
    let (mut text, mut shown) = known.unwrap_or((TextMeshPro::NULL.into(), -1));
    if !text.alive() {
        if seconds < 0 { return; }
        let icon = r.special();
        text = world_text(icon.transform(), "UTSSabCooldownText", v3(0.0, -0.5, -0.02), 2.2, icon, 1).into();
        stream::hide(text.gameObject());
        shown = 0;
    }
    if shown == seconds { return; }
    if shown < 0 || seconds < 0 { text.gameObject().SetActive(seconds >= 0); }
    if seconds >= 0 { text.set_text(format!("{seconds}s").as_str()); }
    let mut labels = S.labels.borrow_mut();
    labels.retain(|l| l.0 != r);
    labels.push((r.into(), text.into(), seconds));
}

// The Chance modifier can set the common cooldown too: both together would fight.
static CHANCE: Optional = Optional::new("sget|TOR_ChanceModifier.Chance|sabotageEnabled");
every_frame! { NO_CHANCE @16; {
    if !ON.bool() || !CHANCE.there() || !thunk!("sget|TOR_ChanceModifier.Chance|sabotageEnabled" => bool) { return; }
    thunk!("sset|TOR_ChanceModifier.Chance|sabotageEnabled" => (), false => bool);
    if !S.warned.replace(true) { warning!("[SabotageTuning] Sabotage Tuning is enabled -> disabling the Chance modifier's sabotage cooldown override (mutually exclusive; Sabotage Tuning takes precedence)."); }
} }
fn over() { S.started.set(false); S.running.set(false); S.warned.set(false); }
patch! { END = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); postfix { over(); } }
patch! { JOIN = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { over(); S.uses.set([0; N]); S.rooms.borrow_mut().clear(); S.labels.borrow_mut().clear(); } }

#[cfg(test)]
mod tests {
    use super::seconds;
    #[test]
    fn shorter_with_every_use() {
        assert_eq!([0, 1, 9].map(|uses| seconds(30.0, 5.0, 10.0, uses)), [30.0, 25.0, 10.0]);
        // a floor above the cooldown does not make it longer
        assert_eq!(seconds(10.0, 5.0, 30.0, 3), 10.0);
    }
}
