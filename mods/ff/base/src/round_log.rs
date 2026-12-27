//! Log lines that would tell a secret (roles, who just died) wait until the round is over. Freeplay counts as "no round".
use super::now;
use il2::prelude::*;

const LIMIT: usize = 3000;
static KEPT: MainCell<RefCell<(Vec<String>, u32)>> = MainCell::new(RefCell::new((Vec::new(), 0)));

/// `rlog!("...")`: like `info!`, but held back while a round runs.
#[macro_export]
macro_rules! rlog { ($($a:tt)*) => { $crate::round_log::info(format!($($a)*)) }; }
pub fn info(text: String) {
    if !(now::started() && !now::free_play()) { flush(); info!("{text}"); return; }
    let mut k = KEPT.borrow_mut();
    if k.0.len() >= LIMIT { k.1 += 1; return; }
    let at = kit::Clock::now().time();
    k.0.push(format!("({at}) {text}"));
}
/// Writes what was kept. Called where the round ends; the next line outside a round does it as well.
pub fn flush() {
    let (lines, lost) = KEPT.take();
    for l in lines { info!("{l}"); }
    if lost > 0 { info!("({lost} more lines of the last round were not kept)"); }
}
