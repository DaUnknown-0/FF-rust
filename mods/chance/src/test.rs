//! Commands of the test plans, debug builds only.
use crate::options::effects;
use crate::prelude::*;
use crate::{chance, chaos, crates, events, gate, handshake, twists};
use tor::{Helpers, RoleInfo};

fn number<T: std::str::FromStr>(a: &[&str], at: usize) -> Option<T> { a.get(at).and_then(|s| s.parse().ok()) }
fn me_at(a: &[&str]) -> Option<Vector2> { now::me().map(|me| me.GetTruePosition() + v2(number(a, 0).unwrap_or(0.0), number(a, 1).unwrap_or(0.0))) }

/// Who is a Chance and with what, and the switches of the round.
fn values() -> String {
    let r = chance::ranges();
    let list: Vec<String> = chance::ids().iter().map(|&id| match chance::value(id) {
        Some(v) => format!("{id}: speed {:.2} cd {:.1} vision {:.2} tasks {} sabo {:.1} dist {:.2} votes {} vent {}", v.speed, v.cooldown, v.vision, v.tasks, v.sabotage_cd, v.kill_distance, v.votes, v.vent),
        None => format!("{id}: no values"),
    }).collect();
    format!("active={} sabotage={} on=[speed {} cd {} kill {} report {} vision {} vent {} votes {} dist {} tasks {}] | {}", chance::is_active(), chance::sabotage_on(),
        r.speed_on, r.cooldown_on, r.kill_success_on, r.report_on, r.vision_on, r.vent_on, r.votes_on, r.distance_on, r.tasks_on, list.join(" | "))
}
/// What the game shows of a player right now.
fn measured(p: PlayerControl) -> String {
    let data = now::data(p);
    let radius = data.and_then(|d| ShipStatus::Instance().live().map(|s| s.CalculateLightRadius(d))).unwrap_or(-1.0);
    let roles: Vec<String> = RoleInfo::getRoleInfoForPlayer(p, true).to_vec().iter().filter(|r| !r.is_null()).map(|r| r.name().to_string()).collect();
    let tasks = data.filter(|d| !d.Tasks().is_null()).map_or(0, |d| d.Tasks().len());
    let button = now::hud().and_then(|h| h.ImpostorVentButton().live()).is_some_and(|b| b.isActiveAndEnabled());
    let at = p.GetTruePosition();
    format!("roles=[{}] vision={radius:.2} tasks={tasks} killTimer={:.1} canVent={} ventButton={button} at={:.2}/{:.2} desc=[{}]", roles.join(", "), p.killTimer(),
        Helpers::roleCanUseVents(p), at.x, at.y, chance::short_description(p.PlayerId()))
}
fn votes_of_meeting() -> String {
    let Some(meeting) = meeting_hud() else { return "no meeting".into() };
    let cast: Vec<String> = meeting.playerStates().iter().map(|a| format!("{}>{}", a.TargetPlayerId(), a.VotedFor())).collect();
    let counted: Vec<String> = tor::MeetingHudPatch_MeetingCalculateVotesPatch::CalculateVotes(meeting).to_vec().iter().map(|(k, n)| format!("{k}:{n}")).collect();
    let plates: Vec<String> = meeting.playerStates().iter().map(|a| { let at = a.transform().localPosition(); format!("{}={:.2}/{:.2}[{}]", a.TargetPlayerId(), at.x, at.y, a.NameText().text().to_string()) }).collect();
    format!("votes {} | count {} | timer {:.1} | plates {}", cast.join(" "), counted.join(" "), meeting.discussionTimer(), plates.join(" "))
}

il2::on_test! {
    // chance: the list, the values and the switches
    "chance" => |_| values();
    // chancesee <player>: what the game shows of him
    "chancesee" => |a| { let Some(p) = number(a, 0).and_then(now::player).or_else(now::me) else { return "no player".into() }; measured(p) };
    "chanceactivate" => |_| format!("activated={} {}", chance::try_activate(), values());
    // chancereroll <player>: new values from the host
    "chancereroll" => |a| { let Some(p) = number(a, 0).and_then(now::player) else { return "no player".into() }; chance::send_values(p, false); values() };
    "chancenote" => |_| chance::no_effect_note();
    "chanceeffects" => |_| effects().iter().map(|o| format!("{}:{}", o.id(), o.sel())).collect::<Vec<_>>().join(" ");
    // chanceopts: the choice of every option of this mod
    "chanceopts" => |_| (1110..=1155).filter_map(common::opt::by_id).map(|o| format!("{}:{}", o.id(), o.sel())).collect::<Vec<_>>().join(" ");
    "chanceevent" => |a| { events::host_roll(number(a, 0).unwrap_or(0)); format!("event {}", events::current()) };
    "chanceeventstate" => |_| format!("event {} {} pending {}", events::current(), events::NAMES[events::current() as usize], events::pending());
    "chancetwist" => |a| { twists::disarm(); twists::host_roll(number(a, 0).unwrap_or(0)); format!("twist rolled, now {}", twists::current()) };
    "chancetwiststate" => |_| format!("twist {} {} anonymous {} | {}", twists::current(), twists::NAMES[twists::current() as usize], GameManager::Instance().LogicOptions().GetAnonymousVotes(), votes_of_meeting());
    // chancecrate [dx dy]: at this place next to the player, without numbers at a vent
    "chancecrate" => |a| { crates::host_spawn(if a.is_empty() { None } else { me_at(a) }); crates::state() };
    "chanceprize" => |a| { crates::force(number(a, 0).unwrap_or(0)); crates::state() };
    "chancecratestate" => |_| crates::state();
    // chancetouch: the player walks onto the crate
    "chancetouch" => |_| { let Some(me) = now::me() else { return "no player".into() }; me.NetTransform().RpcSnapTo(crate::extras::feet_to_transform(me, crates::position())); crates::state() };
    // chancefail <player> <times>: how often a kill of the local player at him fails
    "chancefail" => |a| {
        let (Some(me), Some(target)) = (now::me(), number(a, 0).and_then(now::player)) else { return "chancefail <player> <times>".into() };
        let n: u32 = number(a, 1).unwrap_or(100);
        let failed = (0..n).filter(|_| Helpers::checkMuderAttempt(me, target, false, false, false, false) == tor::MurderAttemptResult::BlankKill).count();
        format!("{failed} of {n} failed")
    };
    "chancevotes" => |_| votes_of_meeting();
    // chancespeed: how fast the game lets the local player walk to the right, and how fast it would be without any mod
    "chancespeed" => |_| {
        let (Some(me), Some(stick)) = (now::me(), UObject::find::<KeyboardJoystick>(false).live()) else { return "no player or no keyboard".into() };
        let (body, before) = (me.MyPhysics(), stick.del());
        stick.set_del(v2(1.0, 0.0));
        body.FixedUpdate();
        stick.set_del(before);
        let v = body.body().velocity();
        body.body().set_velocity(Vector2::ZERO);
        format!("speed {:.3} of {:.3} times {:.3} canMove={}", v.x, body.TrueSpeed(), v.x / body.TrueSpeed(), me.CanMove())
    };
    // chancereach <player>: how far away he may stand to be the target of the kill button, in steps of 0.05
    "chancereach" => |a| {
        let (Some(me), Some(target)) = (now::me(), number(a, 0).and_then(now::player)) else { return "chancereach <player>".into() };
        let (home, at) = (target.transform().position(), me.transform().position());
        for p in now::players() { if !p.same(me) && !p.same(target) { p.transform().set_position(at + v3(0.0, 40.0, 0.0)); } }
        let mut reach = 0.0;
        for n in 1..80 {
            let d = n as f32 * 0.05;
            target.transform().set_position(at + v3(d, 0.0, 0.0));
            Physics2D::SyncTransforms();
            tor::PlayerControlFixedUpdatePatch::impostorSetTarget();
            if now::hud().is_some_and(|h| h.KillButton().currentTarget().live().is_some_and(|t| t.same(target))) { reach = d; }
        }
        target.transform().set_position(home);
        format!("reach {reach:.2}")
    };
    // chancereport: a meeting without a body
    "chancereport" => |_| { let Some(me) = now::me() else { return "no player".into() }; me.CmdReportDeadBody(NetworkedPlayerInfo::NULL); "reported".into() };
    // chancevote <target>: everybody alive votes for him, 253 skips
    "chancevote" => |a| { let Some(meeting) = meeting_hud() else { return "no meeting".into() }; let to = number(a, 0).unwrap_or(253u8); for p in now::players().into_iter().filter(|p| !now::dead(*p)) { meeting.CastVote(p.PlayerId(), to); } "voted".into() };
    "chanceproceed" => |_| { let Some(meeting) = meeting_hud() else { return "no meeting".into() }; meeting.HandleProceed(); "proceeding".into() };
    "chancehistory" => |_| { let Some(me) = now::me() else { return "no player".into() }; now::players().iter().map(|p| format!("{}: {}", p.PlayerId(), tor::RoleInfo::GetRolesString(*p, true, true, true).to_string())).collect::<Vec<_>>().join(" | ") + &format!(" (local {})", me.PlayerId()) };
    // chancegate [nobody | type <text>]
    "chancegate" => gate::test;
    "chancehands" => |_| format!("any={} {}", handshake::any(), now::players().iter().map(|p| format!("{}:{}", p.PlayerId(), handshake::has_my_version(p.OwnerId()))).collect::<Vec<_>>().join(" "));
    "chancechaos" => |a| { let (Some(player), Some(role)) = (number(a, 0), number(a, 1)) else { return "chancechaos <player> <role>".into() }; chaos::apply_reassign(player, role); "reassigned".into() };
}
