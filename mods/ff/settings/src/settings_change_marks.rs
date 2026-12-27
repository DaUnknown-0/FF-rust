//! What did the host change since the last round began? The options at the start of the round are kept while the lobby lives.
use crate::options;
use ff_base::prelude::*;
use std::collections::HashMap;

struct State { round: RefCell<Option<HashMap<i32, i32>>>, game: Cell<i32>, any: Cell<Option<bool>>, until: Cell<f32>, serial: Cell<u32> }
static S: MainCell<State> = MainCell::new(State { round: RefCell::new(None), game: Cell::new(i32::MIN), any: Cell::new(None), until: Cell::new(0.0), serial: Cell::new(0) });
/// `any_changed` stays true to life without a call of `touch` too, only later.
const KEEP: f32 = 3.0;

/// The option has another value than in the last round.
pub fn changed(id: i32, chosen: i32) -> bool { S.round.borrow().as_ref().is_some_and(|r| r.get(&id).is_some_and(|b| *b != chosen)) }
/// Every changed option (id) with its value of the last round.
pub fn differences() -> Vec<(i32, i32)> {
    touch();
    if S.round.borrow().is_none() { return Vec::new(); }
    let (all, chosen) = options::chosen();
    let r = S.round.borrow();
    let Some(r) = &*r else { return Vec::new() };
    all.iter().filter(|(_, o)| !o.is_preset()).filter_map(|(i, o)| { let b = *r.get(&o.id)?; (b != chosen[i] && b >= 0 && (b as usize) < o.size()).then_some((o.id, b)) }).collect()
}
/// One of the options that can be seen in the menu has changed. Asked by the lobby menu all the time.
pub fn any_changed() -> bool {
    if S.round.borrow().is_none() { return false; }
    let t = engine::real_time();
    if let Some(a) = S.any.get().filter(|_| t < S.until.get()) { return a; }
    let (all, chosen) = options::chosen();
    let any = all.iter().any(|(i, o)| !o.is_preset() && changed(o.id, chosen[i]) && all.visible(i, &chosen));
    S.any.set(Some(any));
    S.until.set(t + KEEP);
    any
}
/// An option has got another value.
pub fn touch() { S.any.set(None) }
/// Grows when there is another last round to compare with.
pub fn serial() -> u32 { S.serial.get() }
fn new_round(r: Option<HashMap<i32, i32>>) { *S.round.borrow_mut() = r; S.serial.set(S.serial.get() + 1); touch(); }

fn snapshot() {
    let (all, chosen) = options::chosen();
    new_round(Some(all.iter().filter(|(_, o)| !o.is_preset()).map(|(i, o)| (o.id, chosen[i])).collect()));
    if let Some(c) = now::client() { S.game.set(c.GameId()); }
}
patch! { ROUND = IntroCutscene::M_OnDestroy, (this: IntroCutscene); postfix { snapshot(); } }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { if this.GameId() != S.game.get() { new_round(None); } } }
