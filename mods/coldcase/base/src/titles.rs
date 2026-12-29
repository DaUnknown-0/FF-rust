//! Titles of the evening: `cookie_eaten`, `sacked`, `snowball_hit`. Hits in the lobby count when the next round has run for five seconds, because the
//! statistics of an evening begin with a round.
use crate::prelude::*;
use season::titles::{self, Title};

static ALL: [&Title; 3] = [
    &Title { id: "cc.cookies", order: 110, name: || say("Krümelmonster", "Cookie Monster").into(), value: |n| if de() { format!("{n} Plätzchen gegessen") } else { format!("{n} {} eaten", if n == 1 { "cookie" } else { "cookies" }) } },
    &Title { id: "cc.snowballs", order: 111, name: || say("Schneeball-Champion", "Snowball Champion").into(), value: |n| if de() { format!("{n} Schneebälle getroffen") } else { format!("{n} snowball {}", if n == 1 { "hit" } else { "hits" }) } },
    &Title { id: "cc.krampus", order: 112, name: || "Naughty List".into(), value: |n| if de() { format!("{n}x beim Krampus im Sack") } else { format!("sacked by the Krampus {n}x") } },
];
pub(crate) fn start() { titles::add(&SEASON, &ALL) }
pub fn cookie_eaten(player: u8) { titles::count("cc.cookies", player, 1) }
pub fn sacked(player: u8) { titles::count("cc.krampus", player, 1) }
static WAITING: MainCell<RefCell<Vec<(Gc<PlayerControl>, i32)>>> = MainCell::new(RefCell::new(Vec::new()));
static ROUND: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
pub fn snowball_hit(thrower: u8, lobby: bool) {
    if !lobby { return titles::count("cc.snowballs", thrower, 1); }
    let mut l = WAITING.borrow_mut();
    if let Some(w) = l.iter_mut().find(|w| w.0.get().live().is_some_and(|p| p.PlayerId() == thrower)) { w.1 += 1; return; }
    if let Some(p) = now::player(thrower) { l.push((Gc::new(p), 1)); }
}
every_frame! { SETTLE @8; while { !WAITING.borrow().is_empty() } {
    let t = engine::time();
    if !season::place::in_round() { ROUND.set(t); return; }
    if t - ROUND.get() < 5.0 { return; }
    for (p, n) in WAITING.take() { if let Some(p) = p.get().live() { titles::count("cc.snowballs", p.PlayerId(), n); } }
} }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { WAITING.borrow_mut().clear(); } }
