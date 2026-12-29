//! ChanceEvents.cs: a chaos event for everybody, rolled by the host at the start of a round.
use crate::extras::{feet_to_transform, Kept, Slot};
use crate::net::{self, EXTRA_EVENT};
use crate::options::{EVENTS, EVENT_CHANCE};
use crate::prelude::*;

pub const NAMES: [&str; 7] = ["", "Sugar Rush", "Slow Motion", "Thick Fog", "Floodlights", "Musical Chairs", "Masquerade"];
const BLURBS: [&str; 7] = ["", "everyone runs faster", "everyone moves in slow motion", "the lights feel very far away", "everyone sees much farther", "in 3 seconds everyone swaps places", "nobody wears a name tag this round"];
const CHAIRS: u8 = 5;
const MASQUERADE: u8 = 6;

struct State {
    current: Cell<u8>, pending: Cell<bool>, roll_at: Cell<f32>,
    /// Musical Chairs: where to, when it began, the number shown last.
    chairs: RefCell<Option<(Vec<(u8, Vector2)>, f32, u8)>>,
}
static S: MainCell<State> = MainCell::new(State { current: Cell::new(0), pending: Cell::new(false), roll_at: Cell::new(0.0), chairs: RefCell::new(None) });
static BANNER: Slot = Slot::new();
static REMINDER: Kept = Kept::new();

pub fn current() -> u8 { S.current.get() }
pub fn pending() -> bool { S.pending.get() }
fn speed(event: u8) -> f32 { match event { 1 => 1.4, 2 => 0.65, _ => 1.0 } }
fn vision(event: u8) -> f32 { match event { 3 => 0.5, 4 => 1.75, _ => 1.0 } }

fn alive(p: PlayerControl) -> bool { now::data(p).is_some_and(|d| !d.IsDead()) }
fn standing(p: PlayerControl) -> bool { !p.inVent() && !p.onLadder() && !p.inMovingPlat() }

/// `force` 0: by the options; otherwise that event.
pub fn host_roll(force: u8) {
    if !now::am_host() || now::me().is_none() { return; }
    let mut event = force;
    if event == 0 {
        if EVENTS.sel() == 0 { return; }
        let chance = EVENT_CHANCE.num();
        if unit() * 100.0 >= chance as f64 { info!("[ChanceEvents] no event this round (chance {chance:.0}%)"); return; }
        event = between(1, NAMES.len() as i32) as u8;
    }
    let mut spots = Vec::new();
    if event == CHAIRS {
        let mut free: Vec<PlayerControl> = PlayerControl::AllPlayerControls().iter()
            .filter(|p| p.alive() && now::data(*p).is_some_and(|d| !d.IsDead() && !d.Disconnected()) && standing(*p)).collect();
        if free.len() < 2 { event = 1; } else {
            shuffle(&mut free);
            for (i, p) in free.iter().enumerate() { spots.push((p.PlayerId(), free[(i + 1) % free.len()].GetTruePosition())); }
        }
    }
    if let Err(e) = guard(|| net::send_extra(EXTRA_EVENT, |w| {
        w.Write_Byte(event);
        w.Write_Byte(spots.len() as u8);
        for (id, at) in &spots { w.Write_Byte(*id); w.Write_Single(at.x); w.Write_Single(at.y); }
    })) { warning!("[ChanceEvents] send failed: {e}"); }
    apply(event, spots);
}
pub fn receive(r: MessageReader, sender: PlayerControl) {
    if !common::net::is_host(sender) { info!("[ChanceEvents] rejected event from non-host {}", if sender.alive() { sender.PlayerId().to_string() } else { String::new() }); return; }
    let event = r.ReadByte();
    let n = r.ReadByte();
    let spots: Vec<(u8, Vector2)> = (0..n).map(|_| { let id = r.ReadByte(); let x = r.ReadSingle(); (id, v2(x, r.ReadSingle())) }).collect();
    if event < 1 || event as usize >= NAMES.len() { return; }
    apply(event, spots);
}
fn apply(event: u8, spots: Vec<(u8, Vector2)>) {
    clear();
    S.current.set(event);
    let name = NAMES[event as usize];
    info!("[ChanceEvents] event {event} {name} ({} spots)", spots.len());
    if let Err(e) = guard(|| crate::sounds::CHAOS.play(0.6)) { warning!("[ChanceEvents] sound: {e}"); }
    let Some(hud) = now::hud() else { return };
    if let Err(e) = guard(|| {
        BANNER.show(hud.transform(), "ChanceEventBanner", v3(0.0, 1.2, -60.0), 5.0, 0.25, 3.2, 0.5,
            &format!("<size=55%><color=#FF8C00>CHAOS EVENT</color></size>\n<color=#FFD23F>{name}</color>\n<size=45%>{}</size>", BLURBS[event as usize]));
        REMINDER.show(hud.transform(), "ChanceEventReminder", v3(0.0, -1.95, -60.0), 2.2, &format!("<color=#FF8C00>Chaos:</color> <color=#FFD23F>{name}</color>"));
    }) { warning!("[ChanceEvents] banner: {e}"); }
    if event == CHAIRS { *S.chairs.borrow_mut() = Some((spots, engine::time(), 0)); }
}
pub fn clear() {
    if S.current.get() == MASQUERADE { show_names(true); }
    S.current.set(0);
    *S.chairs.borrow_mut() = None;
    REMINDER.clear();
}
fn show_names(show: bool) {
    for p in PlayerControl::AllPlayerControls().iter() {
        if !p.alive() { continue; }
        let Some(name) = p.cosmetics().live().and_then(|c| c.nameText().live()) else { continue };
        let tag = name.gameObject();
        if tag.activeSelf() != show { tag.SetActive(show); }
    }
}
/// Three, two, one, then everybody takes his new place: each client moves only its own player (the host also the dummies of freeplay).
fn chairs() {
    let step = {
        let mut slot = S.chairs.borrow_mut();
        let Some((_, began, shown)) = slot.as_mut() else { return };
        let passed = (engine::time() - *began) as u8;
        if passed < 3 { let n = 3 - passed; if *shown == n { return; } *shown = n; Some(n) } else { None }
    };
    if S.current.get() != CHAIRS { *S.chairs.borrow_mut() = None; return; }
    if let Some(n) = step {
        if let Some(t) = REMINDER.text() { t.set_text(format!("<color=#FF8C00>Chaos:</color> <color=#FFD23F>Musical Chairs</color> in {n}")); }
        return;
    }
    let Some((spots, _, _)) = S.chairs.borrow_mut().take() else { return };
    if now::meeting() { return; }
    if let Some(t) = REMINDER.text() { t.set_text("<color=#FF8C00>Chaos:</color> <color=#FFD23F>Musical Chairs</color>"); }
    let mut moved = 0;
    for (id, at) in spots {
        let Some(p) = now::player(id) else { continue };
        let dummy = p.isDummy() && now::am_host();
        if (!now::mine(p) && !dummy) || !alive(p) || !standing(p) { continue; }
        let r = guard(|| {
            if now::mine(p) { if let Some(game) = Minigame::Instance().live() { game.Close(); } }
            let to = feet_to_transform(p, at);
            // Whoever has not moved since the last spawn is up to 3 steps ahead on the other screens, and those drop a jump that is not
            // newer. The jump here first counts 2 more, so the message is 5 ahead (the game and the C# version: 3).
            p.NetTransform().SnapTo(to);
            if !dummy { p.NetTransform().RpcSnapTo(to); }
        });
        match r { Ok(()) => moved += 1, Err(e) => warning!("[ChanceEvents] snap {id}: {e}") }
    }
    info!("[ChanceEvents] musical chairs: moved {moved}");
}

fn tick() {
    if S.current.get() == MASQUERADE && !now::meeting() { show_names(false); }
    BANNER.tick();
    chairs();
    if !S.pending.get() || !now::am_host() { return; }
    let playing = ShipStatus::Instance().alive() && now::me().is_some_and(|me| !now::meeting() && !now::exile() && !now::intro() && me.CanMove());
    if !playing { S.roll_at.set(engine::time() + 2.0); return; }
    if engine::time() < S.roll_at.get() { return; }
    S.pending.set(false);
    host_roll(0);
}
fn arm() { S.pending.set(true); S.roll_at.set(engine::time() + 2.0); }
fn reset() { clear(); S.pending.set(false); }

patch! { HUD = HudManager::M_Update, (this: HudManager); postfix @LAST {
    if let Err(e) = guard(tick) { S.pending.set(false); warning!("[ChanceEvents] tick: {e}"); }
} }
patch! { INTRO = IntroCutscene::M_OnDestroy, (this: IntroCutscene); postfix { arm(); } }
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); postfix {
    let had = S.current.get() != 0;
    clear();
    if had { info!("[ChanceEvents] meeting ends the event"); }
    arm();
} }
patch_tor! { RESET = tor::RPCProcedure::M_resetVariables, (); postfix { reset(); } }
patch! { END = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); postfix { reset(); } }
patch! { SPEED = PlayerPhysics::M_FixedUpdate, (this: PlayerPhysics); while { matches!(S.current.get(), 1 | 2) } postfix @LAST {
    if !now::mine(this) || this.body().is_null() || this.myPlayer().is_null() { return; }
    if !this.myPlayer().CanMove() || !alive(this.myPlayer()) { return; }
    this.body().set_velocity(this.body().velocity() * speed(S.current.get()));
} }
patch! { VISION = ShipStatus::M_CalculateLightRadius, (this: ShipStatus, player: NetworkedPlayerInfo) -> (radius: f32); while { matches!(S.current.get(), 3 | 4) } postfix @LAST {
    let Some(info) = player.live().filter(|p| !p.IsDead()) else { return };
    if now::me().is_some_and(|me| me.PlayerId() == info.PlayerId()) { radius *= vision(S.current.get()); }
} }
