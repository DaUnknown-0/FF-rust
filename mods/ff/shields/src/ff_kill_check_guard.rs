//! The unbroken armor hangs on TOR's kill check: `common::kill_check` looks after it, here is the switch.
use ff_base::prelude::*;
pub use ff_base::kill_check::ensure;
use ff_base::kill_check;

il2::cfg! { WATCH: bool = ("DetourWatchdog", "GuardKillCheck", true, "While an unbroken armor exists in a round: check every 10 seconds whether the patches on TOR's kill check still run, and set them again when they do not (the old jump is inspected first and left alone when the runtime has already moved on). Client-local."); }
static NEXT: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
every_frame! { LOOK @16; {
    let t = engine::real_time();
    if t < NEXT.get() { return; }
    NEXT.set(t + 1.0);
    kill_check::allow(WATCH.get());
    if WATCH.get() && now::ship() && now::me().is_some() && ports::any_whole_armor() { kill_check::watch("the armor"); }
} }
