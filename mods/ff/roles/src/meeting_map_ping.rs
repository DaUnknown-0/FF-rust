//! A click on the map in a meeting shows everybody where: the player's dot with a red rim for ten seconds.
use crate::{map_language, shared::*};
use ff_base::prelude::*;

static ON: Opt = Opt::new();
const RPC: u8 = 254;
const SHOWN: f32 = 10.0;
const PAUSE: f32 = 2.0;
/// What a client accepts, a bit less than what it sends: messages do not travel equally fast.
const PAUSE_OF_OTHERS: f32 = 1.8;
const POP: f32 = 0.35;
const RING: f32 = 0.55;
pub fn create_options() {
    ON.on_off(1360, Kind::General, "Meeting Map Ping (Click On Map)", true, With::NONE);
    ON.title("uts.mapping.option_name");
    ON.always();
}

/// `at`: below the parent of HerePoint, `shown`: where the dot stands already, `popped`: since when it is bigger.
struct Ping { player: u8, at: Vector2, placed: f32, dot: Gc<SpriteRenderer>, shown: Option<Vector2>, scale: Vector3, popped: Option<f32> }
struct Ring { dot: Gc<SpriteRenderer>, start: f32, scale: Vector3 }
struct State { pings: RefCell<Vec<Ping>>, rings: RefCell<Vec<Ring>>, handled: Cell<i32>, next: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { pings: RefCell::new(Vec::new()), rings: RefCell::new(Vec::new()), handled: Cell::new(-1), next: Cell::new(0.0) });
fn put(player: u8, at: Vector2) {
    let placed = engine::unscaled_time();
    let mut l = S.pings.borrow_mut();
    match l.iter_mut().find(|p| p.player == player) {
        Some(p) => { p.at = at; p.placed = placed; }
        None => l.push(Ping { player, at, placed, dot: Gc::default(), shown: None, scale: Vector3::ONE, popped: None }),
    }
}
fn receive(r: MessageReader, sender: PlayerControl) {
    let at = v2(r.ReadSingle(), r.ReadSingle());
    if !ON.bool() || !living(sender) { return; }
    let id = sender.PlayerId();
    let wait = S.pings.borrow().iter().any(|p| p.player == id && engine::unscaled_time() - p.placed < PAUSE_OF_OTHERS);
    if !wait { put(id, at); }
}
on_load! { rpc::register(RPC, receive); rpc::register_legacy(RPC, receive); }

pub fn skip_click() { S.handled.set(map_language::last_click().0); }
// after map_language, which may have taken the click
patch! { MAP = MapBehaviour::M_FixedUpdate, (this: MapBehaviour);
    postfix @LOW { if !now::meeting() || !ON.bool() { clear(); } else { click(this); draw(this); } }
}
fn click(map: MapBehaviour) {
    let (frame, at) = map_language::last_click();
    if frame < 0 || S.handled.replace(frame) == frame { return; }
    let t = engine::unscaled_time();
    let Some(me) = now::me().filter(|p| living(*p)) else { return };
    if t < S.next.get() { return; }
    let Some(camera) = map_language::camera_of(map.gameObject().layer()) else { return };
    // the upper edge belongs to the buttons of the meeting
    if camera.ScreenToViewportPoint(at).y > 0.85 || map_language::takes_click() { return; }
    let p = map.HerePoint().transform().parent().InverseTransformPoint(camera.ScreenToWorldPoint(at)).xy();
    S.next.set(t + PAUSE);
    put(me.PlayerId(), p);
    rpc::send_dual(RPC, RPC, |w| { w.Write_Single(p.x); w.Write_Single(p.y); });
}
fn destroy(r: SpriteRenderer) { if r.alive() { UObject::Destroy(r.gameObject()); } }
fn clear() {
    if S.pings.borrow().is_empty() && S.rings.borrow().is_empty() { return; }
    for p in S.pings.take() { destroy(*p.dot); }
    for r in S.rings.take() { destroy(*r.dot); }
}
fn draw(map: MapBehaviour) {
    let t = engine::unscaled_time();
    let (mut pings, mut rings) = (S.pings.take(), S.rings.take());
    pings.retain(|p| { let on = t - p.placed <= SHOWN; if !on { destroy(*p.dot); } on });
    for p in &mut pings {
        if !p.dot.alive() {
            p.dot = Gc::new(dot(map, &format!("UsefulMapPing_{}", p.player)));
            p.dot.set_sortingOrder(map.HerePoint().sortingOrder() + 2);
            p.scale = p.dot.transform().localScale();
            p.shown = None;
            if let Some(who) = now::player(p.player) { who.SetPlayerMaterialColors(*p.dot); }
            let m = p.dot.material();
            m.SetFloat("_Outline", 1.0);
            m.SetColor("_OutlineColor", Color::rgb(0.95, 0.08, 0.08));
            p.dot.gameObject().SetActive(true);
        }
        if p.shown.is_none_or(|s| (s - p.at).sqr_magnitude() > 0.0001) {
            p.shown = Some(p.at);
            p.popped = Some(t);
            p.dot.transform().set_localPosition(v3(p.at.x, p.at.y, -2.1));
            let ring = instantiate(*p.dot, p.dot.transform().parent());
            ring.set_name("UsefulMapPing_pulse");
            ring.transform().set_localPosition(v3(p.at.x, p.at.y, -2.05));
            rings.push(Ring { dot: Gc::new(ring), start: t, scale: p.dot.transform().localScale() });
        }
        if let Some(since) = p.popped {
            let left = (1.0 - (t - since) / POP).max(0.0);
            p.dot.transform().set_localScale(p.scale * (1.0 + 0.6 * left * left));
            if left == 0.0 { p.popped = None; }
        }
    }
    rings.retain(|r| {
        let age = (t - r.start) / RING;
        if !r.dot.alive() || age >= 1.0 { destroy(*r.dot); return false; }
        r.dot.transform().set_localScale(r.scale * (1.0 + 2.4 * age));
        let c = r.dot.color();
        r.dot.set_color(Color::new(c.r, c.g, c.b, 0.7 * (1.0 - age)));
        true
    });
    *S.pings.borrow_mut() = pings;
    *S.rings.borrow_mut() = rings;
}
