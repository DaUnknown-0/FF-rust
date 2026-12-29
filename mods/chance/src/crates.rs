//! ChanceCrates.cs: a crate at a vent; whoever touches it first gets a surprise. The host decides who and what.
use crate::extras::{feet_to_transform, Slot};
use crate::net::{self, EXTRA_CRATE};
use crate::options::{CRATES, CRATE_DELAY};
use crate::prelude::*;

pub const PRIZES: [&str; 6] = ["", "Sprint", "Night Owl", "Blink", "Confetti", "Snail"];
const BLURBS: [&str; 6] = ["", "fast for 10 s", "wide view for 15 s", "off to a random vent", "nothing, but what a party", "slow for 8 s"];
const REACH: f32 = 0.75;
const SPAWN: u8 = 0;
const CLAIM: u8 = 1;
const OPEN: u8 = 2;

struct State {
    up: RefCell<Option<Gc<GameObject>>>, id: Cell<u8>, at: Cell<Vector2>, claimed_at: Cell<f32>, opened: Cell<bool>,
    /// Below 0: none is due.
    spawn_at: Cell<f32>, next_id: Cell<u8>,
    speed: Cell<(f32, f32)>, vision: Cell<(f32, f32)>,
    last: Cell<(u8, u8)>, forced: Cell<u8>, picture: RefCell<Option<Gc<Sprite>>>,
}
static S: MainCell<State> = MainCell::new(State {
    up: RefCell::new(None), id: Cell::new(0), at: Cell::new(Vector2::ZERO), claimed_at: Cell::new(0.0), opened: Cell::new(false), spawn_at: Cell::new(-1.0), next_id: Cell::new(1),
    speed: Cell::new((1.0, 0.0)), vision: Cell::new((1.0, 0.0)), last: Cell::new((0, 255)), forced: Cell::new(0), picture: RefCell::new(None),
});
static NOTE: Slot = Slot::new();

fn crate_object() -> Option<GameObject> { S.up.borrow().as_ref().and_then(|g| g.get().live()) }
fn factor((mul, until): (f32, f32)) -> f32 { if engine::time() < until { mul } else { 1.0 } }
pub fn speed() -> f32 { factor(S.speed.get()) }
pub fn vision() -> f32 { factor(S.vision.get()) }
/// What the test plans ask for.
pub fn state() -> String {
    let (prize, winner) = S.last.get();
    let at = S.at.get();
    format!("up={} id={} at={:.2}/{:.2} spawn_in={:.1} prize={prize} winner={winner} speed={:.2} vision={:.2}", crate_object().is_some(), S.id.get(), at.x, at.y,
        if S.spawn_at.get() > 0.0 { S.spawn_at.get() - engine::time() } else { -1.0 }, speed(), vision())
}
/// The next crates hold this prize (test plans); 0: chance again.
#[cfg(debug_assertions)]
pub fn force(prize: u8) { S.forced.set(prize); }
pub fn position() -> Vector2 { S.at.get() }

fn vent_spot() -> Option<Vector2> {
    let ship = ShipStatus::Instance().live()?;
    let vents: Vec<Vent> = ship.AllVents().iter().filter(|v| v.alive()).collect();
    if vents.is_empty() { return None; }
    let at = vents[below(vents.len() as i32) as usize].transform().position();
    Some(v2(at.x, at.y))
}
fn send(op: u8, id: u8, write: impl FnOnce(MessageWriter)) {
    if let Err(e) = guard(|| net::send_extra(EXTRA_CRATE, |w| { w.Write_Byte(op); w.Write_Byte(id); write(w) })) { info!("[ChanceCrates] send failed: {e}"); }
}
/// `at`: None takes a vent.
pub fn host_spawn(at: Option<Vector2>) {
    if !now::am_host() || !ShipStatus::Instance().alive() { return; }
    let Some(at) = at.or_else(vent_spot) else { return };
    let id = S.next_id.get();
    S.next_id.set(id.checked_add(1).unwrap_or(1));
    send(SPAWN, id, |w| { w.Write_Single(at.x); w.Write_Single(at.y); });
    S.opened.set(false);
    spawn(id, at);
}
fn host_claim(who: PlayerControl, id: u8) {
    if crate_object().is_none() || id != S.id.get() || S.opened.get() { return; }
    if !common::net::near(who, S.at.get(), REACH, 2.0) { info!("[ChanceCrates] claim by {} refused (too far)", if who.alive() { who.PlayerId().to_string() } else { String::new() }); return; }
    S.opened.set(true);
    let mut prize = between(1, PRIZES.len() as i32) as u8;
    if S.forced.get() != 0 { prize = S.forced.get(); }
    let player = who.PlayerId();
    send(OPEN, id, |w| { w.Write_Byte(player); w.Write_Byte(prize); });
    open(id, player, prize);
}
pub fn receive(r: MessageReader, sender: PlayerControl) {
    let op = r.ReadByte();
    let id = r.ReadByte();
    if op == CLAIM {
        if now::am_host() { host_claim(sender, id); }
        return;
    }
    if !common::net::is_host(sender) { info!("[ChanceCrates] rejected crate op {op} from non-host {}", if sender.alive() { sender.PlayerId().to_string() } else { String::new() }); return; }
    if op == SPAWN {
        let x = r.ReadSingle();
        spawn(id, v2(x, r.ReadSingle()));
    } else if op == OPEN {
        let player = r.ReadByte();
        let prize = r.ReadByte();
        if prize >= 1 && (prize as usize) < PRIZES.len() { open(id, player, prize); }
    }
}

// ---------------------------------------------------------------------------------------------- picture

const SIZE: i32 = 160;
/// One pixel of the crate; x from the left, y from below.
fn pixel(x: f32, y: f32) -> Color {
    let s = SIZE as f32;
    let (half, r, border, ribbon) = (s * 0.36, s * 0.08, s * 0.035, s * 0.075);
    let (top, bottom) = (Color::rgb(0.62, 0.32, 0.95), Color::rgb(0.36, 0.14, 0.62));
    let (edge, gold) = (Color::rgb(0.12, 0.05, 0.20), Color::rgb(1.0, 0.82, 0.22));
    let (cx, cy) = (x - s / 2.0, y - s / 2.0 + s * 0.04);
    let (qx, qy) = (cx.abs() - (half - r), cy.abs() - (half - r));
    let outside = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
    let (bx, by) = (cx.abs() - s * 0.11, cy - half - s * 0.06);
    let bow = (bx * bx) / (s * s * 0.010) + (by * by) / (s * s * 0.0045) < 1.0;
    if outside < 0.5 {
        let t = ((cy + half) / (2.0 * half)).clamp(0.0, 1.0);
        let mut c = Color::rgb(bottom.r + (top.r - bottom.r) * t, bottom.g + (top.g - bottom.g) * t, bottom.b + (top.b - bottom.b) * t);
        if cx.abs() < ribbon || (cy - half * 0.35).abs() < ribbon * 0.8 { c = gold; }
        let (qcx, qcy) = (cx - half * 0.5, cy + half * 0.38);
        let d = qcx.hypot(qcy - s * 0.03);
        let ring = d > s * 0.045 && d < s * 0.085 && !(qcy < 0.0 && qcx < 0.0);
        let stem = qcx.abs() < s * 0.02 && qcy < -s * 0.04 && qcy > -s * 0.09;
        let dot = qcx.hypot(qcy + s * 0.13) < s * 0.022;
        if ring || stem || dot { c = Color::WHITE; }
        if outside > -border { c = edge; }
        return c.alpha((0.5 - outside).clamp(0.0, 1.0));
    }
    if bow { return gold; }
    if outside < s * 0.03 { return Color::new(0.0, 0.0, 0.0, 0.35 * (1.0 - outside / (s * 0.03))); }
    Color::new(0.0, 0.0, 0.0, 0.0)
}
fn picture() -> Sprite {
    if let Some(p) = S.picture.borrow().as_ref().and_then(|p| p.get().live()) { return p; }
    // the painter counts y from above
    let texture = ui::paint_colors(SIZE, SIZE, |x, y| pixel(x, SIZE as f32 - y));
    keep(texture);
    let sprite = Sprite::Create_Texture2D_Rect_Vector2_Single(texture, Rect::new(0.0, 0.0, SIZE as f32, SIZE as f32), v2(0.5, 0.5), 200.0);
    keep(sprite);
    *S.picture.borrow_mut() = Some(Gc::new(sprite));
    sprite
}
fn build(at: Vector2) -> GameObject {
    let sprite = picture();
    let root = GameObject::named("ChanceCrate");
    root.set_layer(11);
    root.transform().set_position(v3(at.x, at.y + 0.15, at.y / 1000.0 + 0.0005));
    root.add::<SpriteRenderer>().set_sprite(sprite);
    let glow = GameObject::named("Glow");
    glow.set_layer(11);
    glow.transform().SetParent_Transform_Boolean(root.transform(), false);
    glow.transform().set_localPosition(v3(0.0, 0.0, 0.001));
    glow.transform().set_localScale(Vector3::ONE * 1.35);
    let halo = glow.add::<SpriteRenderer>();
    halo.set_sprite(sprite);
    halo.set_color(Color::new(1.0, 0.85, 0.2, 0.35));
    root
}

// ---------------------------------------------------------------------------------------------- round

fn note(text: String, hold: f32) {
    let Some(hud) = now::hud() else { return };
    if let Err(e) = guard(|| { NOTE.show(hud.transform(), "ChanceCrateNote", v3(0.0, -1.3, -60.0), 2.6, 0.0, hold, 0.5, &text); }) { info!("[ChanceCrates] note: {e}"); }
}
fn despawn() {
    let old = S.up.borrow_mut().take();
    if let Some(g) = old.and_then(|g| g.get().live()) { UObject::Destroy(g); }
}
fn spawn(id: u8, at: Vector2) {
    despawn();
    S.id.set(id);
    S.at.set(at);
    S.claimed_at.set(0.0);
    match guard(|| build(at)) { Ok(g) => *S.up.borrow_mut() = Some(Gc::new(g)), Err(e) => warning!("[ChanceCrates] spawn visual: {e}") }
    info!("[ChanceCrates] crate {id} at {:.1}/{:.1}", at.x, at.y);
    note("<color=#FFD23F>A Chance Crate appeared somewhere!</color>".into(), 3.0);
}
fn open(id: u8, player: u8, prize: u8) {
    if id != S.id.get() { return; }
    despawn();
    S.last.set((prize, player));
    let who = now::player(player);
    let name = who.and_then(now::data).map_or_else(|| "Someone".to_string(), |d| d.PlayerName().to_string());
    let (title, blurb) = (PRIZES[prize as usize], BLURBS[prize as usize]);
    info!("[ChanceCrates] crate {id} opened by {player}: {title}");
    if let Err(e) = guard(|| crate::sounds::CHAOS.play(0.5)) { warning!("[ChanceCrates] sound: {e}"); }
    note(format!("<color=#FFD23F>{name}</color> opened a Chance Crate: <color=#FF8C00>{title}!</color>\n<size=70%>{blurb}</size>"), 3.5);
    if let Some(me) = who.filter(|p| now::mine(*p)) { give(me, prize); }
}
fn give(me: PlayerControl, prize: u8) {
    match prize {
        1 => S.speed.set((1.5, engine::time() + 10.0)),
        2 => S.vision.set((1.8, engine::time() + 15.0)),
        3 => if let Some(at) = vent_spot() { if !me.inVent() { me.NetTransform().RpcSnapTo(feet_to_transform(me, at)); } },
        5 => S.speed.set((0.6, engine::time() + 8.0)),
        _ => {}
    }
}
fn reset_prizes() { S.speed.set((1.0, 0.0)); S.vision.set((1.0, 0.0)); }
fn reset() { despawn(); reset_prizes(); S.spawn_at.set(-1.0); }

fn tick() {
    NOTE.tick();
    let up = crate_object();
    if up.is_none() && S.spawn_at.get() <= 0.0 { return; }
    let (t, at) = (engine::time(), S.at.get());
    if let Some(g) = up {
        g.transform().set_position(v3(at.x, at.y + 0.15 + (t * 3.0).sin() * 0.06, at.y / 1000.0 + 0.0005));
        g.transform().set_localScale(Vector3::ONE * (1.0 + (t * 5.0).sin() * 0.04));
    }
    let Some(me) = now::me() else { return };
    if up.is_some() && now::data(me).is_some_and(|d| !d.IsDead()) && !me.inVent() && !now::meeting()
        && (me.GetTruePosition() - at).magnitude() < REACH && t - S.claimed_at.get() > 1.0 {
        S.claimed_at.set(t);
        if now::am_host() { host_claim(me, S.id.get()); } else { send(CLAIM, S.id.get(), |_| ()); }
    }
    if S.spawn_at.get() > 0.0 && now::am_host() && CRATES.sel() > 0 {
        let playing = ShipStatus::Instance().alive() && !now::meeting() && !now::exile() && !now::intro();
        if playing && t >= S.spawn_at.get() { S.spawn_at.set(-1.0); host_spawn(None); }
    }
}

patch! { HUD = HudManager::M_Update, (this: HudManager); postfix {
    if let Err(e) = guard(tick) { info!("[ChanceCrates] tick: {e}"); }
} }
patch! { SPEED = PlayerPhysics::M_FixedUpdate, (this: PlayerPhysics); while { S.speed.get().1 > 0.0 } postfix @LAST {
    if engine::time() >= S.speed.get().1 || !now::mine(this) || this.body().is_null() || this.myPlayer().is_null() { return; }
    if now::me().is_none_or(|me| !me.same(this.myPlayer())) || !this.myPlayer().CanMove() { return; }
    this.body().set_velocity(this.body().velocity() * S.speed.get().0);
} }
patch! { VISION = ShipStatus::M_CalculateLightRadius, (this: ShipStatus, player: NetworkedPlayerInfo) -> (radius: f32); while { S.vision.get().1 > 0.0 } postfix @LAST {
    if engine::time() >= S.vision.get().1 { return; }
    let Some(info) = player.live() else { return };
    if now::me().is_some_and(|me| me.PlayerId() == info.PlayerId()) { radius *= vision(); }
} }
patch! { INTRO = IntroCutscene::M_OnDestroy, (this: IntroCutscene); postfix { S.spawn_at.set(engine::time() + CRATE_DELAY.num()); } }
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); postfix {
    despawn();
    reset_prizes();
    S.spawn_at.set(engine::time() + CRATE_DELAY.num() + 12.0);
} }
patch_tor! { RESET = tor::RPCProcedure::M_resetVariables, (); postfix { reset(); } }
patch! { END = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); postfix { reset(); } }
