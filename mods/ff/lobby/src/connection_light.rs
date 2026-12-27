//! A traffic light per player for the host: whose connection is shaky BEFORE he drops out of a round. The game sends everything over
//! the server, so the host cannot see another player's ping, but he can time a round trip himself (module 229): every 5 s [0][number]
//! to everybody, the answer [1][number] to him alone. That is his own ping plus the player's, so the limits are about twice what one
//! would call a bad ping. Nothing here changes the game. The panel for it belongs to TOR - Host Tools.
use crate::leave_log::why;
use ff_base::prelude::*;

const MODULE: u8 = 229;
const PING: u8 = 0;
const PONG: u8 = 1;
const PING_EVERY: f32 = 5.0;
const LOST_AFTER: f32 = 4.0;
/// Answers that count: two minutes, and the last half minute of them
const WINDOW: usize = 24;
const RECENT: usize = 6;
/// A ping without an answer
const LOST: f32 = -1.0;

/// Grey: has never answered, an older version of this mod.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level { Grey, Green, Yellow, Red }
/// Times in milliseconds, -1 when there are none. `drops`: how often he was cut off tonight.
#[derive(PartialEq, Debug)]
pub struct Row { pub name: String, pub level: Level, pub median: i32, pub worst: i32, pub lost: usize, pub asked: usize, pub drops: i32 }

struct State {
    /// Per client the times of the last answers
    times: RefCell<Vec<(i32, Vec<f32>)>>, answered: RefCell<Vec<i32>>,
    /// Per player, so a rejoin counts as the same person
    drops: RefCell<Vec<(String, i32)>>,
    waiting: RefCell<Vec<i32>>, number: Cell<u8>, sent: Cell<Option<f32>>, next: Cell<f32>,
}
static S: MainCell<State> = MainCell::new(State { times: RefCell::new(Vec::new()), answered: RefCell::new(Vec::new()), drops: RefCell::new(Vec::new()), waiting: RefCell::new(Vec::new()), number: Cell::new(0), sent: Cell::new(None), next: Cell::new(0.0) });

fn hosting() -> bool { now::am_host() && !now::free_play() }
fn receive(r: MessageReader, sender: PlayerControl) {
    let (kind, number) = (r.ReadByte(), r.ReadByte());
    match kind {
        PING => if net::require_host(sender, "ConnectionLight.Ping") && rpc::can_send() && !now::am_host() { rpc::send_to(net::client_id(sender), MODULE, |w| { w.Write_Byte(PONG); w.Write_Byte(number) }) },
        PONG => {
            let Some(sent) = S.sent.get().filter(|_| hosting() && number == S.number.get()) else { return };
            let id = net::client_id(sender);
            let mut w = S.waiting.borrow_mut();
            let Some(i) = w.iter().position(|x| *x == id) else { return }; // answered already, or was not asked
            w.remove(i);
            add(id, (engine::real_time() - sent) * 1000.0);
        }
        _ => {}
    }
}
on_load! { rpc::register(MODULE, receive); }
fn add(client: i32, ms: f32) {
    let mut t = S.times.borrow_mut();
    if !t.iter().any(|x| x.0 == client) { t.push((client, Vec::with_capacity(WINDOW + 1))); }
    if let Some((_, l)) = t.iter_mut().find(|x| x.0 == client) { l.push(ms); if l.len() > WINDOW { l.remove(0); } }
    if ms != LOST && !S.answered.borrow().contains(&client) { S.answered.borrow_mut().push(client); }
}
every_frame! { TICK @4; {
    let now = engine::real_time();
    let late = !S.waiting.borrow().is_empty() && S.sent.get().is_some_and(|t| now - t >= LOST_AFTER);
    if (now < S.next.get() && !late) || now::hud().is_none() { return; }
    if !hosting() || !rpc::can_send() { S.next.set(now + PING_EVERY); S.waiting.borrow_mut().clear(); S.sent.set(None); return; }
    if late { for id in S.waiting.take() { add(id, LOST); } }
    if now < S.next.get() { return; }
    S.next.set(now + PING_EVERY);
    let Some(c) = now::client() else { return };
    let mut w = S.waiting.borrow_mut();
    w.clear();
    w.extend(c.allClients().iter().filter(|x| !x.is_null() && x.Id() != c.ClientId() && x.Character().alive()).map(|x| x.Id()));
    if w.is_empty() { S.sent.set(None); return; }
    drop(w);
    let number = S.number.get().wrapping_add(1);
    S.number.set(number);
    S.sent.set(Some(now));
    rpc::send(MODULE, |w| { w.Write_Byte(PING); w.Write_Byte(number) });
} }
fn forget(client: i32) { S.times.borrow_mut().retain(|x| x.0 != client); S.answered.borrow_mut().retain(|x| *x != client); S.waiting.borrow_mut().retain(|x| *x != client); }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { S.times.borrow_mut().clear(); S.answered.borrow_mut().clear(); S.waiting.borrow_mut().clear(); S.sent.set(None); } }
patch! { LEFT = GameData::M_HandleDisconnect_PlayerControl_DisconnectReasons, (this: GameData, player: PlayerControl, reason: DisconnectReasons); postfix {
    if !player.alive() { return; }
    forget(player.OwnerId());
    if !hosting() || reason == DisconnectReasons::ExitGame { return; }
    let key = people::key(player);
    if key.is_empty() { return; }
    let mut d = S.drops.borrow_mut();
    let n = match d.iter_mut().find(|x| x.0 == key) { Some(x) => { x.1 += 1; x.1 } None => { d.push((key, 1)); 1 } };
    info!("[ConnectionLight] {} dropped ({}), {n} time(s) tonight.", people::name(player), why(reason));
} }

fn judge(name: String, times: &[f32], answered: bool, drops: i32) -> Row {
    let mut ok: Vec<f32> = times.iter().copied().filter(|t| *t >= 0.0).collect();
    ok.sort_by(f32::total_cmp);
    let ms = |t: Option<&f32>| t.map_or(-1, |t| t.round_ties_even() as i32);
    let (median, worst, lost) = (ms(ok.get(ok.len() / 2)), ms(ok.last()), times.len() - ok.len());
    let lost_lately = times.iter().rev().take(RECENT).filter(|t| **t < 0.0).count();
    let level = if drops >= 2 || (answered && (lost_lately >= 2 || median >= 700)) { Level::Red }
        else if drops == 1 || (answered && (lost >= 1 || median >= 350 || worst >= 900)) { Level::Yellow }
        else if answered { Level::Green } else { Level::Grey };
    Row { name, level, median, worst, lost, asked: times.len(), drops }
}
/// Everybody else in the lobby or the round, the worst first.
pub fn rows() -> Vec<Row> {
    let Some(c) = now::client() else { return Vec::new() };
    let mut l: Vec<(String, Row)> = c.allClients().iter().filter(|x| !x.is_null() && x.Id() != c.ClientId() && x.Character().alive()).map(|x| {
        let name = now::data(x.Character()).map_or(x.PlayerName(), |d| d.PlayerName());
        let name = if name.is_null() { "?".into() } else { name.to_string() };
        let key = people::key(x.Character());
        let drops = S.drops.borrow().iter().find(|d| d.0 == key).map_or(0, |d| d.1);
        let times = S.times.borrow();
        let times = times.iter().find(|t| t.0 == x.Id()).map_or(&[][..], |t| &t.1);
        (name.to_uppercase(), judge(name, times, S.answered.borrow().contains(&x.Id()), drops))
    }).collect();
    let rank = |l: Level| match l { Level::Red => 0, Level::Yellow => 1, Level::Grey => 2, Level::Green => 3 };
    l.sort_by(|a, b| rank(a.1.level).cmp(&rank(b.1.level)).then_with(|| a.0.cmp(&b.0)));
    l.into_iter().map(|x| x.1).collect()
}
/// For the class `ConnectionLight` of the loader: a line per player, name, level, median, worst, lost, asked, drops, with tabs between.
pub fn lines() -> String { rows().iter().map(|r| format!("{}\t{:?}\t{}\t{}\t{}\t{}\t{}", people::no_control(&r.name), r.level, r.median, r.worst, r.lost, r.asked, r.drops)).collect::<Vec<_>>().join("\n") }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colours() {
        let of = |t: &[f32], answered, drops| { let r = judge(String::new(), t, answered, drops); (r.level, r.median, r.worst, r.lost) };
        assert_eq!(of(&[], false, 0), (Level::Grey, -1, -1, 0));
        assert_eq!(of(&[LOST, LOST, LOST], false, 0), (Level::Grey, -1, -1, 3));
        assert_eq!((of(&[], false, 1).0, of(&[], false, 2).0), (Level::Yellow, Level::Red));
        assert_eq!(of(&[100.0, 120.4, 90.0, 80.0], true, 0), (Level::Green, 100, 120, 0));
        assert_eq!(of(&[100.0, 900.0, 90.0], true, 0).0, Level::Yellow);
        assert_eq!(of(&[LOST, 100.0, 100.0, 100.0, 100.0, 100.0, 100.0, LOST], true, 0).0, Level::Yellow);
        assert_eq!(of(&[100.0, LOST, 100.0, LOST], true, 0).0, Level::Red);
        assert_eq!(of(&[700.0], true, 0).0, Level::Red);
    }
}
