//! Our patches on TOR's kill check run through Harmony. The runtime may compile that method anew and then calls it without
//! the patches (tiered compilation, see DetourWatchdog). A canary shows whether they still run; if not, .NET sets the jump again.
use ff_base::prelude::*;
use tor::Helpers;

il2::cfg! { WATCH: bool = ("DetourWatchdog", "GuardKillCheck", true, "While an unbroken armor exists in a round: check every 10 seconds whether the patches on TOR's kill check still run, and set them again when they do not (the old jump is inspected first and left alone when the runtime has already moved on). Client-local."); }
static CALLS: MainCell<Cell<u32>> = MainCell::new(Cell::new(0));
patch_tor! { CANARY = Helpers::M_checkMuderAttempt, (); postfix @FIRST { CALLS.set(CALLS.get().wrapping_add(1)); } }

struct State { next_look: Cell<f32>, next_probe: Cell<f32>, retry: Cell<f32>, fails: Cell<u32>, heals: Cell<u32> }
static S: MainCell<State> = MainCell::new(State { next_look: Cell::new(0.0), next_probe: Cell::new(0.0), retry: Cell::new(0.0), fails: Cell::new(0), heals: Cell::new(0) });

every_frame! { LOOK @16; {
    let t = engine::real_time();
    if t < S.next_look.get() { return; }
    S.next_look.set(t + 1.0);
    if t < S.next_probe.get() || !WATCH.get() || !now::ship() || now::me().is_none() || !ports::any_whole_armor() { return; }
    S.next_probe.set(t + 10.0);
    ensure("the armor", false);
} }

/// Do the patches still run? None: the check itself failed, or there is no player yet.
fn alive() -> Option<bool> {
    let me = now::me()?;
    let before = CALLS.get();
    // without a killer the check has nothing to decide and changes nothing
    let ok = guard(|| Helpers::checkMuderAttempt(PlayerControl::NULL, me, false, false, false, false)).is_ok();
    if CALLS.get() != before { Some(true) } else if ok { Some(false) } else { None }
}
/// Heals the kill check when its patches are lost, with `always` also when that is unknown. True: it was set again.
pub fn ensure(who: &str, always: bool) -> bool {
    let t = engine::real_time();
    if !WATCH.get() || t < S.retry.get() { return false; }
    let before = alive();
    if before == Some(true) || before.is_none() && !always { return false; }
    let failed = || { S.fails.set(S.fails.get() + 1); S.retry.set(t + if S.fails.get() >= 5 { 60.0 } else { 2.0 }); };
    let old = match guard(|| thunk!("call|TorRust.Detours|Renew" => Str, Str::new(Helpers::M_checkMuderAttempt) => Str).to_string()) {
        Ok(s) => s,
        Err(e) => { failed(); warning!("[KillCheckGuard] refresh for {who} failed (attempt {}): {e}", S.fails.get()); return false; }
    };
    S.heals.set(S.heals.get() + 1);
    let after = alive();
    if after == Some(false) { failed(); } else { S.fails.set(0); }
    info!("[KillCheckGuard] detour on checkMuderAttempt was {}, set again for {who} (#{}), now {}; old detour: {old}",
        if before.is_some() { "dropped" } else { "unknown" }, S.heals.get(), match after { Some(true) => "alive", Some(false) => "still dropped", None => "unknown" });
    true
}
