//! While the Sheriff (or the Hunter of Unknown's Collection) lives, impostors and jackals do not win just by being half of the
//! players.
use crate::shared::*;
use ff_base::collection;
use ff_base::prelude::*;
use tor::{CheckEndCriteriaPatch, CustomOptionHolder, Jackal, PlayerStatistics, Sidekick, TheOtherRoles_Sheriff as Sheriff};

static ON: Opt = Opt::new();
static SCOPE: Opt = Opt::new();
pub fn create_options() {
    ON.on_off(1200, Kind::Crewmate, "Sheriff Prevents Killer Parity Win", false, With { parent: Some(&CustomOptionHolder::sheriffSpawnRate()), ..With::NONE });
    ON.title("uts.sheriffparitywin.option_name");
    SCOPE.choice(1201, Kind::Crewmate, "Parity Win Block Mode", &["At Exact Parity Only", "Always While Sheriff Alive"], With { parent: Some(ON.opt()), ..With::NONE });
    SCOPE.title("uts.sheriffparitywin.scope_option");
    SCOPE.values(&["uts.sheriffparitywin.scope_sel_exact", "uts.sheriffparitywin.scope_sel_always"]);
    place_after(&CustomOptionHolder::sheriffCanKillNeutrals(), &[&ON, &SCOPE]);
}

/// Of the Collection in C#
static HUNTER: Optional = Optional::new("sget|UnknownsCollection.Hunter|hunter");
fn hunter_alive() -> bool {
    if collection::here() { return collection::holder("hunter").is_some_and(net::alive); }
    HUNTER.there() && thunk!("sget|UnknownsCollection.Hunter|active" => bool) && net::alive(thunk!("sget|UnknownsCollection.Hunter|hunter" => PlayerControl))
}
/// More killers than others win anyway, unless the mode is "always".
fn stays_open(always: bool, alive: i32, killers: i32) -> bool { always || killers <= alive - killers }
fn blocked(killer: impl Fn(NetworkedPlayerInfo) -> bool) -> bool {
    if !ON.bool() || !(net::alive(Sheriff::sheriff()) || hunter_alive()) { return false; }
    let (mut alive, mut killers) = (0, 0);
    for d in GameData::Instance().AllPlayers().iter().filter(|d| d.alive() && !d.Disconnected() && !d.IsDead()) {
        alive += 1;
        killers += killer(d) as i32;
    }
    stays_open(SCOPE.sel() == 1, alive, killers)
}
fn id(p: PlayerControl) -> i32 { if p.alive() { p.PlayerId() as i32 } else { -1 } }

patch_tor! { IMPOSTORS = CheckEndCriteriaPatch::M_CheckAndEndGameForImpostorWin, (ship: ShipStatus, statistics: PlayerStatistics) -> (result: bool);
    prefix { if blocked(|d| d.Role().live().is_some_and(|r| r.IsImpostor())) { result = false; return Skip; } Run }
}
patch_tor! { JACKALS = CheckEndCriteriaPatch::M_CheckAndEndGameForJackalWin, (ship: ShipStatus, statistics: PlayerStatistics) -> (result: bool);
    prefix {
        if !ON.bool() { return Run; }
        let team = [id(Jackal::jackal()), id(Sidekick::sidekick())];
        // nobody in the team: the original has nothing to look for either, so nobody needs to be counted
        if team == [-1, -1] { return Run; }
        if blocked(|d| team.contains(&(d.PlayerId() as i32))) { result = false; return Skip; }
        Run
    }
}

il2::on_test! { "parity" => |_| format!("hunter alive {}", hunter_alive()); }

#[cfg(test)]
mod tests {
    use super::stays_open;
    #[test]
    fn parity() {
        // 2 of 4 is parity, 2 of 3 is more than that
        assert!(stays_open(false, 4, 2) && !stays_open(false, 3, 2) && stays_open(true, 3, 2) && stays_open(false, 5, 1));
    }
}
