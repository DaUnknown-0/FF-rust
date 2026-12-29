//! `/size` out of range, and the clocks of Hide N Seek and Prop Hunt that a leaving hunter stops for good.
use ff_base::prelude::*;
use tor::{CustomOptionHolder, DynamicLobbies, HideNSeek, PropHunt, RPCProcedure};

/// 15, or what the host has allowed in TOR - Host Tools.
fn largest() -> i32 {
    if let Some(n) = ff_base::link::lobby_max() { return n.clamp(15, 25); }
    let f = host::data("HostTools.LobbySize.Max");
    if !f.is("System.Func{int}") { return 15; }
    guard(|| thunk!("call|System.Func{int}|Invoke" => i32, &f => &Managed)).map_or(15, |n| n.clamp(15, 25))
}
/// TOR takes every number from `/size` and only then says that it was wrong.
fn size(before: i32, after: i32, max: i32) -> i32 { if (4..=max).contains(&before) && !(4..=max).contains(&after) { before } else { after.clamp(4, max) } }
patch! { SEND = ChatController::M_SendChat, (this: ChatController); state (before: i32);
    prefix @FIRST { before = DynamicLobbies::LobbyLimit(); Run }
    postfix @LAST {
        let after = DynamicLobbies::LobbyLimit();
        if after == before && (4..=15).contains(&after) { return; }
        let right = size(before, after, largest());
        if right != after { DynamicLobbies::set_LobbyLimit(right); }
    }
}

/// How long a clock may stand still after the time it was made for.
const GRACE: f32 = 2.0;
/// When the clock should have started from (0 = not yet).
struct S { intro_over: Cell<f32>, dark: Cell<f32> }
static S: MainCell<S> = MainCell::new(S { intro_over: Cell::new(0.0), dark: Cell::new(0.0) });
fn overdue(since: f32, time: f32, now: f32) -> bool { since > 0.0 && now - since >= time + GRACE }

pub fn forget() { S.intro_over.set(0.0); S.dark.set(0.0); }
patch! { INTRO_OVER = IntroCutscene::M_OnDestroy, (this: IntroCutscene); postfix { S.intro_over.set(engine::real_time()); } }

pub fn in_round() {
    if now::me().is_none() { return; }
    let now = engine::real_time();
    if HideNSeek::isHideNSeekGM() && HideNSeek::isWaitingTimer() && overdue(S.intro_over.get(), HideNSeek::hunterWaitingTime(), now) {
        HideNSeek::set_isWaitingTimer(false);
        HideNSeek::set_timer(CustomOptionHolder::hideNSeekTimer().getFloat() * 60.0);
        warning!("[TorLobbyFixes/M49] isWaitingTimer was stuck past its deadline (likely a hunter disconnect mid-wait) - reset so the Hunted timeout win stays reachable.");
    }
    if PropHunt::isPropHuntGM() && !PropHunt::timerRunning() {
        if S.dark.get() == 0.0 && PropHunt::blackOutTimer() > 0.0 { S.dark.set(now); }
        if overdue(S.dark.get(), PropHunt::initialBlackoutTime() + 0.4, now) {
            RPCProcedure::propHuntStartTimer(false);
            warning!("[TorLobbyFixes/M48] timerRunning was stuck past the blackout deadline (likely a hunter disconnect mid-blackout) - armed so the Prop Hunt timeout win stays reachable.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lobby_sizes() {
        for (before, after, max, right) in [(10, 12, 15, 12), (10, 99, 15, 10), (10, 0, 15, 10), (15, 25, 25, 25), (15, 26, 25, 15), (0, 99, 15, 15), (0, 1, 15, 4), (20, 20, 15, 15)] {
            assert_eq!(size(before, after, max), right, "{before} -> {after} of {max}");
        }
    }
    #[test]
    fn clocks() {
        assert!(!overdue(0.0, 10.0, 1000.0));
        assert!(!overdue(100.0, 10.0, 111.9));
        assert!(overdue(100.0, 10.0, 112.0));
    }
}
