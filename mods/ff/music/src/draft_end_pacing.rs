//! When the last pick of the Role Draft is in, TOR assigns role targets, guessers and modifiers on the host in one frame, each
//! with its own messages to everybody. Players with a weak connection were dropped by the server right there. The host sends
//! the three 0.3 s apart instead, still inside the 3 seconds that TOR fades afterwards. When the draft ends early, or the intro
//! does, what is left runs at once.
use ff_base::prelude::*;
use std::collections::VecDeque;
use tor::{RoleManagerSelectRolesPatch as Assign, RoleManagerSelectRolesPatch_RoleAssignmentData as Data};

const STEP: f32 = 0.3;
il2::cfg! { PACED: bool = ("Network", "PacedDraftEnd", true, "As host, send the role targets, guesser and modifier assignment at the end of the Role Draft a moment apart instead of in one burst (helps players with weak connections; only the host's setting counts)."); }

enum Call { Targets(Data), Guessers, Modifiers }
/// `skipping`: the call that runs now was held back, for postfixes on these methods.
struct State { held: RefCell<VecDeque<(Call, f32)>>, replaying: Cell<bool>, skipping: Cell<bool> }
static S: MainCell<State> = MainCell::new(State { held: RefCell::new(VecDeque::new()), replaying: Cell::new(false), skipping: Cell::new(false) });
provide! { draft_skipping = || S.skipping.get(); }

fn hold(call: impl FnOnce() -> Call) -> Flow {
    S.skipping.set(false);
    if S.replaying.get() || !now::am_host() || !ports::draft_running() { return Run; }
    let mut held = S.held.borrow_mut();
    let at = engine::real_time() + STEP * (held.len() + 1) as f32;
    held.push_back((call(), at));
    S.skipping.set(true);
    Skip
}
patch_tor! { TARGETS = Assign::M_assignRoleTargets, (data: Data); when { PACED.get() } prefix @FIRST { hold(|| Call::Targets(data.clone())) } }
patch_tor! { GUESSERS = Assign::M_assignGuesserGamemode, (); when { PACED.get() } prefix @FIRST { hold(|| Call::Guessers) } }
patch_tor! { MODIFIERS = Assign::M_assignModifiers, (); when { PACED.get() } prefix @FIRST { hold(|| Call::Modifiers) } }

fn run_first() {
    let Some((call, _)) = S.held.borrow_mut().pop_front() else { return };
    S.replaying.set(true);
    let done = guard(|| match &call { Call::Targets(d) => Assign::assignRoleTargets(d), Call::Guessers => Assign::assignGuesserGamemode(), Call::Modifiers => Assign::assignModifiers() });
    S.replaying.set(false);
    S.skipping.set(false);
    if let Err(e) = done { warning!("[DraftEndPacing] held back assignment failed: {e}"); }
}
every_frame! { TICK @4; {
    let Some(at) = S.held.borrow().front().map(|h| h.1) else { return };
    stay();
    S.skipping.set(false);
    // No longer the host, or no game: nothing left to assign.
    if !now::am_host() || !now::started() { S.held.borrow_mut().clear(); return; }
    if at <= engine::real_time() || !ports::draft_running() { run_first(); }
} }
patch! { INTRO_ENDS = IntroCutscene::M_OnDestroy, (this: IntroCutscene); prefix @FIRST { while !S.held.borrow().is_empty() { run_first(); } Run } }
