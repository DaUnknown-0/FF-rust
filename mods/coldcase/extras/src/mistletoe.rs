//! Mistletoe Truce (C# WinterMistletoe): a mistletoe sprig hangs above a spot; inside its ring nobody can be killed, neither the victim nor
//! the killer may stand there. It comes down with every meeting and moves on after a while. The host picks the spot; every client draws it and
//! checks its own kill attempts (TOR's kill check), the same way shields work.
use crate::{art, consoles, enclosed, info, name, notice, onto_floor, rndi, Frame};
use cc_base::art::Drawn;
use cc_base::prelude::*;
use common::net;
use common::kill_check;
use season::sdf::{self, Paint};
use tor::{Helpers, MurderAttemptResult};

const HANG: u8 = 33;
const DOWN: u8 = 34;
const RADIUS: f32 = 1.35;
const FIRST_DELAY: f32 = 8.0;
const MIN_HOP: f32 = 5.0;

#[derive(Default)]
struct State { root: Gc<GameObject>, sprig: Gc<Transform>, ring: Gc<SpriteRenderer>, shown: f32, tint: Color, can_move_since: Option<f32>, next_move: f32, meeting: bool }
static S: MainCell<RefCell<Option<State>>> = MainCell::new(RefCell::new(None));
/// Where it hangs. The kill check reads this.
static SPOT: MainCell<Cell<Option<Vector2>>> = MainCell::new(Cell::new(None));
static REFUSED: MainCell<Cell<u32>> = MainCell::new(Cell::new(0));
/// Self test: the host does not hang it by itself.
static NO_HOST: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut s = S.borrow_mut().take().unwrap_or_default();
    let r = f(&mut s);
    *S.borrow_mut() = Some(s);
    r
}
fn log(text: impl AsRef<str>) { info(format!("mistletoe: {}", text.as_ref())) }
/// This player stands under the mistletoe (inside the ring).
pub(crate) fn covers(p: PlayerControl) -> bool { SPOT.get().is_some_and(|at| p.alive() && p.GetTruePosition().distance(at) <= RADIUS) }

pub(crate) fn start() {
    module().on(HANG, |_, r, sender| {
        let at = v2(r.ReadSingle(), r.ReadSingle());
        if !net::require_host(sender, "mistletoe hang") || !at.x.is_finite() || !at.y.is_finite() || !season::place::in_round() || now::meeting() { return; }
        with(|s| hang(s, at));
    });
    module().on(DOWN, |_, _r, sender| {
        if net::require_host(sender, "mistletoe gone") { with(take); }
    });
}

pub(crate) fn tick(f: &Frame) {
    with(|s| {
        if !f.round {
            if SPOT.get().is_some() || s.can_move_since.is_some() || s.meeting { take(s); (s.can_move_since, s.meeting) = (None, false); }
            return;
        }
        if f.meeting {
            // it comes down with every meeting on every screen; the host hangs it again afterwards
            take(s);
            (s.can_move_since, s.meeting) = (None, true);
            return;
        }
        s.meeting = false;
        if f.host && !NO_HOST.get() { host_tick(s, f); }
        // the detour on TOR's kill check can get lost: while the sprig hangs, the shared guard looks every 10 s
        if SPOT.get().is_some() { kill_check::watch("the mistletoe"); }
        animate(s, f.now);
    });
}
fn host_tick(s: &mut State, f: &Frame) {
    if !(options::MISTLETOE.bool() && SEASON.host_has()) {
        if SPOT.get().is_some() {
            take(s);
            module().send(DOWN, |_| {});
            log("taken down (option off)");
        }
        s.can_move_since = None;
        return;
    }
    if s.can_move_since.is_none() {
        if !f.me.is_some_and(|p| p.CanMove()) { return; }
        s.can_move_since = Some(f.now);
    }
    if SPOT.get().is_none() {
        if f.now - s.can_move_since.unwrap_or(f.now) >= FIRST_DELAY { host_hang(s, pick_spot()); }
    } else if f.now >= s.next_move {
        host_hang(s, pick_spot());
    }
}
fn host_hang(s: &mut State, at: Vector2) {
    s.next_move = engine::time() + options::MISTLETOE_TIME.num();
    log(format!("hangs at {:.1},{:.1}", at.x, at.y));
    hang(s, at);
    module().send(HANG, |w| { w.Write_Single(at.x); w.Write_Single(at.y); });
}
/// Above a task console some way from where it hangs now.
fn pick_spot() -> Vector2 {
    let now_at = SPOT.get();
    let mut cands: Vec<Vector2> = consoles().into_iter().filter(|p| now_at.is_none_or(|s| p.distance(s) >= MIN_HOP))
        .map(|p| onto_floor(p, &[0.9, 0.6])).filter(|q| enclosed(*q)).collect();
    if cands.is_empty() {
        if let Some(ship) = ShipStatus::Instance().live() { cands = ship.AllVents().iter().filter(|v| v.alive()).map(|v| v.transform().position().xy()).collect(); }
    }
    if cands.is_empty() { return now::me().map_or(Vector2::ZERO, |p| p.GetTruePosition()); }
    cands[rndi(0, cands.len() as i32) as usize % cands.len()]
}

fn hang(s: &mut State, at: Vector2) {
    SPOT.set(Some(at));
    kill_check::ensure("the mistletoe (hung)", false);
    s.shown = engine::time();
    if !s.root.alive() { build(s); }
    let (Some(root), Some(ring), Some(sprig)) = (s.root.live(), s.ring.live(), s.sprig.live()) else { return };
    root.transform().set_position(v3(at.x, at.y, 0.0));
    // the ring lies on the floor behind everybody standing in it, the sprig hangs in front of them
    ring.transform().set_position(v3(at.x, at.y, at.y / 1000.0 + 0.003));
    sprig.set_position(v3(at.x, at.y + 1.15, -0.5));
    root.SetActive(true);
}
fn take(s: &mut State) {
    if SPOT.replace(None).is_some() { if let Some(root) = s.root.live() { root.SetActive(false); } }
}
fn animate(s: &State, now: f32) {
    let (Some(at), Some(sprig), Some(ring)) = (SPOT.get(), s.sprig.live(), s.ring.live()) else { return };
    let t = now - s.shown;
    let k = (t / 0.6).clamp(0.0, 1.0);
    // drops in from above, then sways a little
    sprig.set_position(v3(at.x, at.y + 1.15 + (1.0 - k) * (1.0 - k) * 1.2, -0.5));
    sprig.set_localEulerAngles(v3(0.0, 0.0, (t * 1.7).sin() * 5.0));
    ring.set_color(s.tint.alpha(s.tint.a * k * (0.75 + 0.25 * (t * 2.4).sin())));
}
fn build(s: &mut State) {
    let root = art::lasting("ColdCase_Mistletoe", 8);
    let ring = art::child(root.transform(), "ring", ring_sprite(), Vector3::ZERO);
    let sprig = art::child(root.transform(), "sprig", sprig_sprite(), Vector3::ZERO);
    sprig.transform().set_localScale(Vector3::ONE * 1.4);
    s.tint = ring.color();
    (s.root, s.ring, s.sprig) = (Gc::new(root), Gc::new(ring), Gc::new(sprig.transform()));
}

// ---------------------------------------------------------------------------------------------- the kill rule

patch_tor! { TRUCE = Helpers::M_checkMuderAttempt, (killer: PlayerControl, target: PlayerControl, block_rewind: bool, ignore_blank: bool, ignore_dead: bool, ignore_medic: bool) -> (result: MurderAttemptResult); when { true } postfix {
    if result != MurderAttemptResult::PerformKill || SPOT.get().is_none() || !(covers(target) || covers(killer)) { return; }
    result = MurderAttemptResult::SuppressKill;
    REFUSED.set(REFUSED.get() + 1);
    let who = |p: PlayerControl| if p.alive() { name(p) } else { "?".into() };
    log(format!("kill of {} by {} refused", who(target), who(killer)));
    if killer.alive() && killer.AmOwner() { notice("<color=#9CE6A0>No kills under the mistletoe!</color>"); }
} }

// ---------------------------------------------------------------------------------------------- pictures

const LINE: Color = Color::rgb(0.10, 0.16, 0.08);
fn ring_sprite() -> Sprite {
    art::made("cc_mistletoe_ring", || {
        let r = RADIUS;
        let mut c = Paint::new(r * 2.0 + 0.2, r * 2.0 + 0.2, 70.0, r + 0.1, r + 0.1);
        c.fill(|x, y| sdf::circle(x, y, 0.0, 0.0, r), Color::new(0.75, 1.0, 0.78, 0.13), 0.25);
        c.fill(|x, y| sdf::circle(x, y, 0.0, 0.0, r - 0.05).abs() - 0.035, Color::new(0.86, 1.0, 0.86, 0.55), 0.03);
        // a few small leaves around the edge, like a wreath
        for i in 0..12 {
            let a = i as f32 * std::f32::consts::TAU / 12.0;
            let (cx, cy) = (a.cos() * (r - 0.05), a.sin() * (r - 0.05));
            let (sa, ca) = (a + 0.9).sin_cos();
            c.fill(move |x, y| {
                let (dx, dy) = (x - cx, y - cy);
                sdf::ellipse(dx * ca + dy * sa, -dx * sa + dy * ca, 0.0, 0.0, 0.11, 0.05)
            }, Color::new(0.42, 0.72, 0.38, 0.7), 0.0);
        }
        c.sprite()
    })
}
static SPRIG: Drawn = Drawn::new("mistletoe.png", 0.86, (0.5, 0.36), paint_sprig);
fn sprig_sprite() -> Sprite { SPRIG.get() }
fn paint_sprig() -> Sprite {
    const LEAF: Color = Color::rgb(0.36, 0.66, 0.30);
    const DARK: Color = Color::rgb(0.25, 0.50, 0.22);
    const RED: Color = Color::rgb(0.82, 0.13, 0.15);
    let mut c = Paint::new(0.9, 1.0, 220.0, 0.45, 0.32);
    c.fill(|x, y| sdf::capsule(x, y, (0.0, 0.25), (0.0, 0.68), 0.012), Color::rgb(0.85, 0.75, 0.55), 0.0);
    for (angle, len, col) in [(-150.0f32, 0.42f32, DARK), (-30.0, 0.42, DARK), (-120.0, 0.38, LEAF), (-60.0, 0.38, LEAF)] {
        let (sa, ca) = angle.to_radians().sin_cos();
        let (cx, cy) = (ca * len * 0.55, 0.05 + sa * len * 0.55);
        c.shape(move |x, y| {
            let (dx, dy) = (x - cx, y - cy);
            sdf::ellipse(dx * ca + dy * sa, -dx * sa + dy * ca, 0.0, 0.0, len * 0.5, len * 0.2)
        }, col, LINE, 0.014);
    }
    for (bx, by) in [(-0.06f32, 0.01f32), (0.06, 0.02), (0.0, -0.06), (0.0, 0.07)] {
        c.shape(|x, y| sdf::circle(x, y, bx, by, 0.05), Color::rgb(0.96, 0.97, 0.92), LINE, 0.012);
    }
    c.shape(|x, y| sdf::ellipse(x, y, -0.09, 0.2, 0.09, 0.055).min(sdf::ellipse(x, y, 0.09, 0.2, 0.09, 0.055)), RED, LINE, 0.014);
    c.shape(|x, y| sdf::capsule(x, y, (-0.02, 0.18), (-0.08, 0.06), 0.022).min(sdf::capsule(x, y, (0.02, 0.18), (0.08, 0.06), 0.022)), RED, LINE, 0.012);
    c.shape(|x, y| sdf::circle(x, y, 0.0, 0.2, 0.035), Color::rgb(0.65, 0.08, 0.1), LINE, 0.012);
    c.sprite()
}

il2::on_test! {
    // cxmistle [hang <x> <y> | here | off | host on|off]
    "cxmistle" => |a| {
        let n = |i: usize| a.get(i).and_then(|v| v.parse::<f32>().ok());
        match a.first().copied() {
            Some("hang") => if let (Some(x), Some(y)) = (n(1), n(2)) { NO_HOST.set(true); with(|s| host_hang(s, v2(x, y))); },
            Some("here") => if let Some(me) = now::me() { NO_HOST.set(true); let p = me.GetTruePosition(); with(|s| host_hang(s, p)); },
            Some("off") => { NO_HOST.set(true); with(take); module().send(DOWN, |_| {}); }
            Some("host") => NO_HOST.set(a.get(1).copied() == Some("off")),
            _ => (),
        }
        let covered: Vec<u8> = now::players().into_iter().filter(|p| covers(*p)).map(|p| p.PlayerId()).collect();
        format!("spot {:?} covered {:?} refused {}", SPOT.get().map(|p| (p.x, p.y)), covered, REFUSED.get())
    };
}
