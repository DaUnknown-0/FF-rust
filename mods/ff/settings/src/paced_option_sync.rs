//! The Other Roles sends all options again for every single player who joins. This sends them once for a wave of joining players and
//! spread over a moment, and lets the start of the round wait until everybody has them.
use crate::{option_codec::pack, options, owners};
use ff_base::prelude::*;
use tor::AmongUsClientOnPlayerJoinedPatch;

/// Silence after the last join, the longest wait for it, the time between two messages and before a second attempt.
const QUIET: f32 = 1.0;
const MAX_WAIT: f32 = 4.0;
const GAP: f32 = 0.15;
const RETRY: f32 = 1.0;
const MOST: usize = 200;
const BYTES: usize = 900;
const SHARE: u8 = tor::CustomRPC::ShareOptions.0 as u8;

il2::cfg! { ENABLED: bool = ("Network", "PacedOptionSync", true,
    "As host, send the mod options once per wave of joining players and spread over a moment, instead of all options again for every single player at once (helps players with weak connections; only the host's setting counts)."); }

/// Options that wait: owner (see `owners::group`) and id.
type Queue = Vec<(i32, i32)>;
struct State {
    lobby: Cell<Option<(i32, i32)>>, pending: Cell<bool>, joins: Cell<i32>, first: Cell<f32>, last: Cell<f32>, next: Cell<f32>,
    queue: RefCell<Option<Queue>>, sent: Cell<(usize, i32)>, again: Cell<bool>, start: Held<GameStartManager>, refused: Cell<bool>,
}
static S: MainCell<State> = MainCell::new(State {
    lobby: Cell::new(None), pending: Cell::new(false), joins: Cell::new(0), first: Cell::new(0.0), last: Cell::new(0.0), next: Cell::new(0.0),
    queue: RefCell::new(None), sent: Cell::new((0, 0)), again: Cell::new(false), start: Held::new(GameStartManager::NULL), refused: Cell::new(false),
});
provide! { queue_full_sync = queue_full_sync; }

/// Everything goes out, to everybody.
pub fn queue_full_sync() {
    if !can_send() { return; }
    ensure_lobby();
    owners::resolve();
    queue(options::all().iter().map(|(_, o)| o.id).collect());
}
/// These options go out. How many messages that takes with what is waiting already, 0 when nobody is there to get them.
pub fn send_paced(ids: &[i32]) -> i32 {
    let mut new: Vec<i32> = Vec::new();
    for id in ids { if *id != 0 && !new.contains(id) { new.push(*id); } }
    if new.is_empty() || !can_send() { return 0; }
    ensure_lobby();
    owners::resolve();
    let count = new.len();
    let old = S.queue.take();
    if old.is_none() { S.sent.set((0, 0)); S.next.set(S.next.get().max(engine::real_time())); }
    let mut all: Vec<i32> = old.unwrap_or_default().into_iter().map(|x| x.1).collect();
    new.retain(|id| !all.contains(id));
    all.extend(new);
    queue(all);
    let (o, q) = (options::all(), S.queue.borrow());
    let (mut left, mut packets) = (q.as_deref().unwrap_or_default(), 0);
    while !left.is_empty() { left = &left[packet(left, |id| value(&o, id)).1..]; packets += 1; }
    info!("[PacedOptionSync] {count} changed option(s) queued, {packets} packet(s).");
    packets
}
pub fn sending() -> bool { S.pending.get() || S.queue.borrow().is_some() }
/// The host has pressed start, the round begins when everything is sent.
pub fn start_waits() -> bool { S.start.get().alive() }
/// The Other Roles does not let this start through (somebody has another version).
pub fn start_refused() { S.refused.set(true) }

fn queue(ids: Vec<i32>) {
    let mut q: Queue = ids.into_iter().map(|id| (owners::group(id), id)).collect();
    q.sort_by_key(|x| x.0);
    *S.queue.borrow_mut() = Some(q);
    TICK.wake();
}
fn value(all: &options::All, id: i32) -> u32 { all.get(id).map_or(0, |o| ports::selection_for_sync(&o.opt)) as u32 }
/// The next message, and how many options are in it: [count][id][value].. An option of a mod that somebody does not have makes
/// him drop the whole message, so one message never mixes the options of two mods.
fn packet(q: &[(i32, i32)], value: impl Fn(i32) -> u32) -> (Vec<u8>, usize) {
    let mut b = vec![0];
    let mut n = 0;
    for (group, id) in q.iter().take(MOST) {
        let end = b.len();
        if *group != q[0].0 { break; }
        pack(&mut b, *id as u32);
        pack(&mut b, value(*id));
        if b.len() > BYTES && n > 0 { b.truncate(end); break; }
        n += 1;
    }
    b[0] = n as u8;
    (b, n)
}
fn can_send() -> bool { now::am_host() && now::me().is_some() && PlayerControl::AllPlayerControls().len() > 1 }
fn ensure_lobby() {
    let here = now::client().map(|c| (c.GameId(), c.HostId()));
    if here.is_some() && S.lobby.get() == here { return; }
    reset();
    if here.is_some() { S.lobby.set(here); }
}
fn reset() {
    S.pending.set(false);
    S.again.set(false);
    *S.queue.borrow_mut() = None;
    S.start.set(GameStartManager::NULL);
    S.sent.set((0, 0));
    S.joins.set(0);
    S.next.set(0.0);
}
/// The wave of joins is over: everything goes out.
fn start_sync() {
    S.pending.set(false);
    if !can_send() { *S.queue.borrow_mut() = None; return; }
    let _ = guard(|| GameManager::Instance().LogicOptions().SyncOptions());
    queue_full_sync();
    S.sent.set((0, 0));
    S.next.set(S.next.get().max(engine::real_time()));
    info!("[PacedOptionSync] {} spawn(s) bundled into one sync of {} option(s).", S.joins.get(), S.queue.borrow().as_ref().map_or(0, Vec::len));
}
fn send_packet() {
    let q = S.queue.borrow().clone().unwrap_or_default();
    if q.is_empty() || !can_send() { *S.queue.borrow_mut() = None; return; }
    let all = options::all();
    let (b, n) = packet(&q, |id| value(&all, id));
    rpc::send_raw(SHARE, -1, |w| w.Write_Array(bytes(&b)));
    let (options, packets) = S.sent.get();
    S.sent.set((options + n, packets + 1));
    let left = q[n..].to_vec();
    if left.is_empty() {
        S.again.set(false);
        info!("[PacedOptionSync] sent {} option(s) in {} packet(s).", options + n, packets + 1);
    }
    *S.queue.borrow_mut() = if left.is_empty() { None } else { Some(left) };
}
fn failed(e: String, t: f32) {
    warning!("[PacedOptionSync] send failed{}: {e}", if S.again.get() { " again" } else { ", queueing everything once more" });
    if !S.again.get() {
        if let Err(e) = guard(queue_full_sync) { warning!("[PacedOptionSync] requeue failed: {e}"); }
        else if S.queue.borrow().is_some() {
            S.again.set(true);
            S.pending.set(false);
            S.sent.set((0, 0));
            S.next.set(t + RETRY);
            return;
        }
    }
    reset();
    toast::show(&tr("uts.optionsync.failed"), ui::WARN, 10.0);
}
fn start_under_way() -> bool { now::started() || now::lobby_screen().is_some_and(|l| l.startState() == GameStartManager_StartingStates::Countdown) }

every_frame! { TICK @16; {
    if !sending() && S.start.get().is_null() { return; }
    stay();
    ensure_lobby();
    if !can_send() { reset(); return; }
    let t = engine::real_time();
    let sent = guard(|| {
        if S.pending.get() && (t - S.last.get() >= QUIET || t - S.first.get() >= MAX_WAIT || start_under_way()) { start_sync(); }
        if S.queue.borrow().is_some() && t >= S.next.get() { send_packet(); S.next.set(t + GAP); }
    });
    if let Err(e) = sent { failed(e, t); return; }
    if sending() || t < S.next.get() { return; }
    match S.start.get().live() { Some(start) => if let Err(e) = guard(|| start.BeginGame()) { reset(); warning!("[PacedOptionSync] send failed: {e}"); }, None => S.start.set(GameStartManager::NULL) }
} }

// What The Other Roles does for every player who appears: ours comes instead.
patch_tor! { pub TOR_SYNC = AmongUsClientOnPlayerJoinedPatch::M_Postfix, (); when { ENABLED.get() && crate::ready() } prefix { Skip } }
/// Called once, by `crate::late`.
pub fn log_state() { if ENABLED.get() { info!("[PacedOptionSync] TOR's per-spawn option sync replaced by a bundled, paced one."); } else { info!("[PacedOptionSync] off by config - TOR syncs on every spawn as before."); } }
patch! { SPAWN = PlayerPhysics::M_CoSpawnPlayer, (this: PlayerPhysics, lobby: LobbyBehaviour) -> (r: Obj); when { ENABLED.get() } postfix {
    if !now::am_host() || now::me().is_none() { return; }
    ensure_lobby();
    let t = engine::real_time();
    if !S.pending.replace(true) { S.first.set(t); S.joins.set(0); }
    S.joins.set(S.joins.get() + 1);
    S.last.set(t);
    TICK.wake();
} }
patch! { BEGIN = GameStartManager::M_BeginGame, (this: GameStartManager); prefix @LAST {
    // Refused by one of the prefixes before: a start that waited is off.
    if S.refused.take() || panels::blocking() || (now::am_host() && locked()) { S.start.set(GameStartManager::NULL); return Skip; }
    ensure_lobby();
    if S.pending.get() { start_sync(); }
    if S.queue.borrow().is_none() { S.start.set(GameStartManager::NULL); return Run; }
    S.start.set(this);
    TICK.wake();
    Skip
} }
/// The password window of the host stands in the way.
fn locked() -> bool { let u = host::data("LobbyPasswordGate.Unlocked"); !u.is_null() && !u.as_bool() }
patch! { CANCELLED = GameStartManager::M_ResetStartState, (this: GameStartManager); postfix { S.start.set(GameStartManager::NULL); } }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { reset(); S.lobby.set(None); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bytes_on_the_wire() {
        let q = [(-1, 5), (-1, 300), (0, 7)];
        assert_eq!(packet(&q, |id| if id == 300 { 200 } else { 3 }), (vec![2, 5, 3, 0xAC, 2, 0xC8, 1], 2));
        assert_eq!(packet(&q[2..], |_| 0), (vec![1, 7, 0], 1));
    }
    #[test]
    fn limits() {
        let q: Vec<_> = (1..=250).map(|i| (3, i)).collect();
        assert_eq!(packet(&q, |_| 1).1, 200);
        // four bytes each: the count and 224 options would be 897 bytes, but 200 is the end
        let far: Vec<_> = (0..250).map(|i| (3, 70_000 + i)).collect();
        let (b, n) = packet(&far, |_| 300);
        assert_eq!((b.len(), n, b[0]), (896, 179, 179));
    }
}
