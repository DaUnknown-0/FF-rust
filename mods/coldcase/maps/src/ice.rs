//! The ice rink of the Glacier Lodge (C# GlacierIce): on the room "rink" the own player slides. The velocity the game wants from the
//! stick becomes a push, the body keeps its momentum and bounces off the boards.
use atlas_base::map::inside;
use atlas_base::prelude::*;

/// Push along the stick (units per second squared), air resistance (1/s), bounce off the boards, top speed as a share of walking.
const ACCEL: f32 = 2.4;
const DRAG: f32 = 0.12;
const BOUNCE: f32 = 0.35;
const TOP: f32 = 1.3;

struct Ice { area: Vec<Vector2>, min: Vector2, max: Vector2 }
struct State { ice: RefCell<Option<Ice>>, on: Cell<bool>, announced: Cell<bool>, v: Cell<Vector2>, last: Cell<Vector2> }
static S: MainCell<State> = MainCell::new(State { ice: RefCell::new(None), on: Cell::new(false), announced: Cell::new(false), v: Cell::new(Vector2::ZERO), last: Cell::new(Vector2::ZERO) });

static F: Feature = Feature::new("glacier ice", |d| d.key == crate::maps::GLACIER, built, || { S.ice.take(); S.on.set(false); });
pub fn start() { place::add(&F) }

fn built() {
    S.on.set(false);
    S.v.set(Vector2::ZERO);
    let d = place::map();
    let Some(area) = d.rooms.iter().find(|r| r.key == "rink" && r.area.len() >= 3).map(|r| r.area.clone()) else {
        warning!("[ColdCase/Ice] no room 'rink' in the map data, the ice stays rough");
        return;
    };
    let min = area.iter().fold(v2(f32::MAX, f32::MAX), |a, p| v2(a.x.min(p.x), a.y.min(p.y)));
    let max = area.iter().fold(v2(f32::MIN, f32::MIN), |a, p| v2(a.x.max(p.x), a.y.max(p.y)));
    *S.ice.borrow_mut() = Some(Ice { area, min, max });
}
pub(crate) fn on_ice(p: Vector2) -> bool {
    S.ice.borrow().as_ref().is_some_and(|i| p.x >= i.min.x && p.y >= i.min.y && p.x <= i.max.x && p.y <= i.max.y && inside(&i.area, p))
}

patch! { SLIDE = PlayerPhysics::M_FixedUpdate, (this: PlayerPhysics); while { F.live() } postfix @LAST {
    if this.AmOwner() { if let Err(e) = guard(|| step(this)) { warning!("[ColdCase/Ice] {e}"); S.on.set(false); } }
} }
fn step(ph: PlayerPhysics) {
    let Some(pc) = ph.myPlayer().live() else { return S.on.set(false) };
    if now::me().is_none_or(|me| !me.same(pc)) { return; }
    let Some(body) = ph.body().live() else { return S.on.set(false) };
    // the position first: almost every step of a round is off the ice
    let can = on_ice(pc.GetTruePosition()) && pc.Data().live().is_some_and(|d| !d.IsDead()) && pc.CanMove() && !pc.inVent();
    // no gliding on leaving: the usual walking takes over at once
    if !can { return S.on.set(false); }
    let dt = engine::fixed_delta_time();
    let want = body.velocity();
    let at = body.position();
    let mut v = S.v.get();
    if !S.on.replace(true) {
        // with the momentum of walking onto the ice
        v = want;
        if !S.announced.replace(true) { info!("[ColdCase/Ice] on the ice (first time this round)"); }
    } else {
        // what the physics really allowed: at the boards the movement towards them stays stuck
        let last = S.last.get();
        let mut got = v2((at.x - last.x) / dt, (at.y - last.y) / dt);
        // a jump (teleport, ladder) is no crash
        if got.x * got.x + got.y * got.y > 100.0 { got = v; }
        if v.x.abs() > 0.4 && got.x.abs() < 0.25 * v.x.abs() { v.x = -BOUNCE * v.x; }
        if v.y.abs() > 0.4 && got.y.abs() < 0.25 * v.y.abs() { v.y = -BOUNCE * v.y; }
    }
    let v = glide(v, want, ph.TrueSpeed().max(0.5), dt);
    body.set_velocity(v);
    S.v.set(v);
    S.last.set(at);
}
/// One step of the ice: the stick pushes, the air slows, the top speed holds.
fn glide(mut v: Vector2, want: Vector2, walk: f32, dt: f32) -> Vector2 {
    let want_sq = want.x * want.x + want.y * want.y;
    let want_len = want_sq.sqrt();
    let top = TOP * walk.max(want_len);
    if want_sq > 0.0004 {
        let push = ACCEL * walk / 2.5 * dt / want_len;
        v.x += want.x * push;
        v.y += want.y * push;
    }
    let keep = (-DRAG * dt).exp();
    v.x *= keep;
    v.y *= keep;
    let len = (v.x * v.x + v.y * v.y).sqrt();
    if len > top { v.x *= top / len; v.y *= top / len; }
    if len.min(top).powi(2) < 0.0025 && want_sq < 0.0004 { v = Vector2::ZERO; }
    v
}

il2::on_test! {
    // ice: what the rink does right now
    "ice" => |_| format!("on ice {}, v {:.2},{:.2}, rink {}", S.on.get(), S.v.get().x, S.v.get().y, S.ice.borrow().is_some());
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_slides() {
        // without a push it keeps going and slows, with one it speeds up to the top and no further
        let v = glide(v2(2.0, 0.0), Vector2::ZERO, 2.5, 0.02);
        assert!(v.x < 2.0 && v.x > 1.99);
        let mut v = Vector2::ZERO;
        for _ in 0..2000 { v = glide(v, v2(2.5, 0.0), 2.5, 0.02); }
        assert!((v.x - TOP * 2.5).abs() < 0.01);
    }
}
