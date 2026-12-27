//! Tells a shielded player at the start of the round what the shield is and how long it lasts, once per shield and round.
use crate::shield::Ids;
use crate::{early_death_shield, newcomer_shield};
use ff_base::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Newcomer, EarlyDeath }
#[derive(Clone, Copy, PartialEq)]
enum Step { No, At(f32), Shown }
type Steps = Cell<[Step; 2]>;
static STEPS: MainCell<Steps> = MainCell::new(Cell::new([Step::No; 2]));
fn set(k: Kind, s: Step) { let mut l = STEPS.get(); l[k as usize] = s; STEPS.set(l); }
pub fn reset() { STEPS.set([Step::No; 2]) }

/// Lists that arrive in the lobby are only a preview.
pub fn arrived(kind: Kind, ids: Ids) {
    if STEPS.get()[kind as usize] == Step::No && now::me().is_some_and(|me| ids.has(me.PlayerId())) && now::ship() && !now::lobby() { set(kind, Step::At(engine::real_time() + 1.5)); }
}
every_frame! { SHOW @8; {
    let steps = STEPS.get();
    if !steps.iter().any(|s| matches!(s, Step::At(_))) { return; }
    let t = engine::real_time();
    let Some(kind) = [Kind::Newcomer, Kind::EarlyDeath].into_iter().find(|k| matches!(steps[*k as usize], Step::At(at) if t >= at)) else { return };
    set(kind, Step::No);
    let Some(me) = now::me().filter(|p| now::data(*p).is_some_and(|d| !d.IsDead())) else { return };
    if !now::ship() || now::lobby() { return; }
    let id = me.PlayerId();
    let (has, survives, meetings, key) = match kind {
        Kind::Newcomer => (newcomer_shield::LIST.has(id), newcomer_shield::survives_meeting(), 1, "uts.shieldnotice.newcomer"),
        Kind::EarlyDeath => (early_death_shield::LIST.has(id), early_death_shield::survives_meeting(), early_death_shield::meetings_for(id), "uts.shieldnotice.earlydeath"),
    };
    if !has { return; }
    set(kind, Step::Shown);
    let until = trf(if survives { "uts.shieldnotice.until_over" } else { "uts.shieldnotice.until_begins" }, &[&meetings]);
    tor::CustomMessage::new(trf(key, &[&until]), 9.0);
    info!("[ShieldNotice] {kind:?} shield explained to the local player.");
} }
