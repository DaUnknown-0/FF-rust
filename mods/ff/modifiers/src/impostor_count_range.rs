//! Option "Random Impostor Count": the host rolls the number when the round starts, and nobody learns it. The game's own setting
//! shows the maximum meanwhile. Also: whether the Jackal can make a Sidekick this round.
use crate::shared::*;
use ff_base::prelude::*;
use tor::{CustomOptionHolder, Jackal, RoleId, RoleManagerSelectRolesPatch as Assign, RoleManagerSelectRolesPatch_RoleAssignmentData as Data};

static ON: Opt = Opt::new();
static MIN: Opt = Opt::new();
static MAX: Opt = Opt::new();
static REFILL: Opt = Opt::new();
static MORE: Opt = Opt::new();
static SIDEKICK: Opt = Opt::new();
/// The settings of the game itself end here.
const GAME_MAX: i32 = 3;
pub fn create_options() {
    ON.on_off(1370, Kind::General, "Random Impostor Count", false, With::NONE);
    let below = With { parent: Some(ON.opt()), ..With::NONE };
    MIN.number(1371, Kind::General, "Minimum Impostors", 1.0, 1.0, 5.0, 1.0, below);
    MAX.number(1372, Kind::General, "Maximum Impostors", 2.0, 1.0, 5.0, 1.0, below);
    REFILL.on_off(1373, Kind::General, "Sidekick Only Fills A Missing Impostor (Min < Max)", false, below);
    MORE.on_off(1377, Kind::General, "Allow More Impostors Than Vanilla", false, below);
    let can = CustomOptionHolder::jackalCanCreateSidekick();
    SIDEKICK.number(1374, Kind::Neutral, "Chance That The Jackal Can Create A Sidekick", 100.0, 0.0, 100.0, 10.0, With { parent: Some(&can), ..With::NONE });
    ON.title("uts.impcount.enable_option");
    MIN.title("uts.impcount.min_option");
    MAX.title("uts.impcount.max_option");
    REFILL.title("uts.impcount.refill_option");
    MORE.title("uts.impcount.allow_more_option");
    SIDEKICK.title("uts.impcount.sidekick_chance_option");
    place_after(&CustomOptionHolder::crewmateRolesFill(), &[&ON, &MIN, &MAX, &MORE, &REFILL]);
    place_after(&can, &[&SIDEKICK]);
}
fn on() -> bool { ON.bool() && now::normal_tor_game() }
fn range(min: f32, max: f32) -> (i32, i32) { let max = (max.round() as i32).clamp(1, 5); ((min.round() as i32).clamp(1, max), max) }
fn bounds() -> (i32, i32) { range(MIN.num(), MAX.num()) }
/// Without the option for more: as many as the game itself allows, and one more each from 16 and 21 players on.
fn cap(players: usize) -> i32 { match players { 0..=6 => 1, 7..=8 => 2, 9..=15 => 3, 16..=20 => 4, _ => 5 } }

/// `rolled`: the number for the assignment that runs right now. `original`: the game's setting before this option changed it.
struct State { rolled: Cell<Option<i32>>, original: Cell<Option<i32>> }
static S: MainCell<State> = MainCell::new(State { rolled: Cell::new(None), original: Cell::new(None) });

pub fn roll() {
    S.rolled.set(None);
    if !now::am_host() || !on() { return; }
    let (min, max) = bounds();
    let mut n = Random::Range_Int32_Int32(min, max + 1);
    if !MORE.bool() {
        let players = now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected())).count();
        if n > cap(players) {
            rlog!("[ImpostorCountRange] rolled {n}, capped to {} for {players} players.", cap(players));
            n = cap(players);
        }
    }
    S.rolled.set(Some(n));
}
patch! { COUNT = IGameOptionsExtensions::M_GetAdjustedNumImpostors, (options: IGameOptions, players: i32) -> (count: i32); postfix @LOW { if let Some(n) = S.rolled.get() { count = n; } } }

/// The roles are given out: may the Jackal have a Sidekick?
pub fn assigned() {
    S.rolled.set(None);
    if !now::am_host() || !now::normal_tor_game() || CustomOptionHolder::jackalSpawnRate().getSelection() == 0 || !CustomOptionHolder::jackalCanCreateSidekick().getBool() { return; }
    let (min, max) = bounds();
    let allowed = if on() && REFILL.bool() && min < max { (now::players().into_iter().filter(|p| impostor(*p)).count() as i32) < max } else {
        let percent = SIDEKICK.num().round() as i32;
        if percent >= 100 { return; }
        chance(percent)
    };
    if !ports::everyone_has_mod() { toast::info(&tr("uts.impostorcount.sidekick_inactive")); return; }
    rpc::send_dual(RPC, RPC, |w| w.Write_Byte(allowed as u8));
    allow(allowed);
}
const RPC: u8 = 244;
fn allow(on: bool) { Jackal::set_canCreateSidekick(on && CustomOptionHolder::jackalCanCreateSidekick().getBool()); }
fn receive(r: MessageReader, from: PlayerControl) { if net::require_host(from, "ImpostorCountRange.SidekickAllowed") { allow(r.ReadByte() != 0); } }
on_load! { rpc::register(RPC, receive); rpc::register_legacy(RPC, receive); }

// ---- the game's own setting in the lobby
fn options() -> Option<IGameOptions> { let m = GameOptionsManager::Instance(); if m.is_null() || m.CurrentGameOptions().is_null() { None } else { Some(m.CurrentGameOptions()) } }
fn set(o: IGameOptions, n: i32) -> bool {
    if o.NumImpostors() == n { return false; }
    o.SetInt(Int32OptionNames::NumImpostors, n);
    if let Some(l) = GameManager::Instance().live().map(|g| g.LogicOptions()).filter(|l| !l.is_null()) { l.SyncOptions(); }
    true
}
pub fn lobby() {
    if !now::am_host() { return; }
    let Some(o) = options() else { return };
    if !on() { restore(o); return; }
    if S.original.get().is_none() { S.original.set(Some(o.NumImpostors())); }
    let max = bounds().1.min(GAME_MAX);
    if set(o, max) { info!("[ImpostorCountRange] Vanilla impostor count set to max ({max})."); }
}
fn restore(o: IGameOptions) { if let Some(n) = S.original.take() { if set(o, n) { info!("[ImpostorCountRange] Feature off - restored vanilla impostor count to {n}."); } } }
pub fn joined() {
    if now::am_host() { if let Some(o) = options() { restore(o); } }
    S.original.set(None);
}

// ---- what would tell the number
/// "x impostors remain" gives it away.
pub fn secret() -> bool { let (min, max) = bounds(); min < max && on() }
fn spy_possible() -> bool { on() && bounds().1 >= 2 && CustomOptionHolder::spySpawnRate().getSelection() > 0 }
// TOR gives out no Spy when there is only one Impostor.
patch_tor! { ROLES = Assign::M_getRoleAssignmentData, () -> (data: Data);
    postfix {
        if data.is_null() || !spy_possible() || data.impostors().len() != 1 { return; }
        let (crew, spy) = (data.crewSettings(), RoleId::Spy.0 as u8);
        if !crew.is_null() && !crew.has(&spy) { crew.set(&spy, &CustomOptionHolder::spySpawnRate().getSelection()); }
    }
}
/// The intro shows an Impostor alone when one of the others could be the Spy. The list is made for the intro: it can be changed.
fn alone(team: List<PlayerControl>) {
    let Some(me) = now::me().filter(|_| !team.0.is_null() && spy_possible()) else { return };
    if team.0 == PlayerControl::AllPlayerControls().0 { warning!("[ImpostorCountRange] the intro shows the list of all players: left as it is."); return; }
    team.clear();
    team.add(me);
}
patch! { INTRO_CREW = IntroCutscene::M_BeginCrewmate, (this: IntroCutscene, team: List<PlayerControl>); prefix @LOW { alone(team); Run } }
patch! { INTRO_IMPOSTOR = IntroCutscene::M_BeginImpostor, (this: IntroCutscene, team: List<PlayerControl>); prefix @LOW { alone(team); Run } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers() {
        assert_eq!([range(1.0, 2.0), range(4.0, 2.0), range(5.0, 5.0), range(0.0, 0.0)], [(1, 2), (2, 2), (5, 5), (1, 1)]);
        assert_eq!([4, 6, 7, 8, 9, 15, 16, 20, 21].map(cap), [1, 1, 2, 2, 3, 3, 4, 4, 5]);
    }
}
