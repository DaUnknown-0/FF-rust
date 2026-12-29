//! The gondola of Glacier Lodge (C# GlacierGondola): a ferry of Atlas with two cabins that hang at the two stations and pass each
//! other through the clouds, and what keeps it fair. Whoever rides cannot kill, cannot be killed, cannot report and does no tasks.
use atlas_base::{art, prelude::*, props, view};
use atlas_worlds::ferry::{self, Ferry, Route, Style};
use common::kill_check;
use std::rc::Rc;
use tor::{Helpers, MurderAttemptResult};

const NAME: &str = "gondola";
/// The middle of the cabin at the two stations, and where one gets in and out (the consoles are on the other side).
const CABIN_VALLEY: Vector2 = v2(-16.5, -7.55);
const CABIN_SUMMIT: Vector2 = v2(17.0, 12.63);
const PLAT_VALLEY: Vector2 = v2(-18.2, -7.9);
const PLAT_SUMMIT: Vector2 = v2(18.5, 12.2);
/// The middle of the cabin in the cloud bank (the map ends at 15), and the lower edge of the bank.
const CLOUD_Y: f32 = 16.1;
const CLOUD_BASE: f32 = 14.25;
const MAP_TOP: f32 = 15.0;
const MAP_SIDE: f32 = 22.0;
/// Platform to platform on foot (C# tools/gondola/measure.py), at the walking speed of 1.
const WALK_METRES: f32 = 46.3;
const BASE_WALK: f32 = 2.5;
const RIDE_SHARE: f32 = 0.65;
static CLACK: Cue = Cue::stored(&atlas_base::maps::STORE, "sfx_clack");

#[derive(Default)]
struct State {
    ferry: RefCell<Option<Rc<Ferry>>>,
    fronts: RefCell<Vec<Gc<SpriteRenderer>>>,
    fade: RefCell<Option<Gc<SpriteRenderer>>>,
    /// Below the parked cabins: valley, summit.
    blocks: RefCell<Vec<Gc<Collider2D>>>,
    blocking: Cell<bool>,
    camera: Cell<bool>,
    last_gap: Cell<f32>,
    top_z: Cell<f32>,
    /// Whose ride it is, and whether he lived the last time we looked.
    rider: Cell<Option<(u8, bool)>>,
    /// Who died on the way: id, side, until when his body is looked for.
    body: Cell<Option<(u8, usize, f32)>>,
}
static S: MainCell<State> = MainCell::new(State { ferry: RefCell::new(None), fronts: RefCell::new(Vec::new()), fade: RefCell::new(None), blocks: RefCell::new(Vec::new()), blocking: Cell::new(true), camera: Cell::new(false), last_gap: Cell::new(-1.0), top_z: Cell::new(-1.0), rider: Cell::new(None), body: Cell::new(None) });
/// The patches ask this often and first.
static RIDER: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(255);
fn riding_any() -> bool { RIDER.load(std::sync::atomic::Ordering::Relaxed) != 255 }
fn riding(p: PlayerControl) -> bool { p.alive() && p.PlayerId() == RIDER.load(std::sync::atomic::Ordering::Relaxed) }

static F: Feature = Feature::new("cc gondola", |d| d.key == crate::maps::GLACIER, built, gone);
pub fn start() { place::add(&F) }

/// "Runaway Gondola" is the reactor of this map: while it runs, the cabins stand.
fn blocked() -> Option<String> { sabotage::system::<ReactorSystemType>(SystemTypes::Reactor).filter(|s| s.IsActive()).map(|_| "STOPPED".into()) }

/// Speed of the cabin, seconds in the clouds, the whole ride and the way on foot, from the speed of the lobby.
fn timing() -> (f32, f32, f32, f32) {
    let mut mods = guard(|| GameOptionsManager::Instance().currentNormalGameOptions().PlayerSpeedMod()).unwrap_or(1.0);
    if !(0.25..=5.0).contains(&mods) { mods = 1.0; }
    let walk = WALK_METRES / (BASE_WALK * mods);
    let ride = RIDE_SHARE * walk;
    let gap = (ride * 0.2).max(1.4);
    let visible = (CLOUD_Y - CABIN_VALLEY.y) + (CLOUD_Y - CABIN_SUMMIT.y);
    let speed = (visible / (ride - 0.9 - gap).max(0.5)).clamp(1.2, 10.0);
    (speed, gap, visible / speed + gap + 0.9, walk)
}

/// A thing of the gondola, at a place in metres of the world.
fn put(name: &str, s: Sprite, at: Vector3, mat: Material, order: i32) -> SpriteRenderer {
    if !s.alive() { return SpriteRenderer::NULL; }
    let go = place::child(place::world(), &format!("ColdCase_Gondola_{name}"), place::SHORT);
    place::unscale(go.transform(), place::world().transform());
    go.transform().set_position(at);
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(s);
    if mat.alive() { r.set_sharedMaterial(mat); }
    r.set_sortingOrder(order);
    r
}
/// The lower wall of a cabin in front of its rider: a child, it follows by itself.
fn front(car: SpriteRenderer, s: Sprite) -> SpriteRenderer {
    if !car.alive() || !s.alive() { return SpriteRenderer::NULL; }
    let go = place::child(car.gameObject(), "Front", car.gameObject().layer());
    go.transform().set_localPosition(v3(0.0, 0.0, -0.0019));
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(s);
    r.set_sharedMaterial(car.sharedMaterial());
    r
}
/// Depth like a figure that stands there.
fn sort_z(y: f32) -> f32 { (y + 0.3636) / 1000.0 }

fn built() {
    RIDER.store(255, std::sync::atomic::Ordering::Relaxed);
    S.blocking.set(true);
    S.camera.set(false);
    S.last_gap.set(-1.0);
    S.rider.set(None);
    S.body.set(None);
    S.fade.take();
    // above the shadows of the camera: the clouds stay bright
    S.top_z.set(UObject::find_all::<ShadowCollab>(false).iter().find(|s| s.alive() && s.ShadowQuad().alive()).map_or(-1.0, |s| s.ShadowQuad().transform().position().z - 0.05));
    kill_check::ensure("the gondola (map build)", true);

    let (speed, gap, ride, walk) = timing();
    let f = ferry::add(Route {
        name: NAME, picture: "gondola_cabin.png",
        path: vec![CABIN_VALLEY, v2(CABIN_VALLEY.x, CLOUD_Y), v2(CABIN_SUMMIT.x, CLOUD_Y), CABIN_SUMMIT],
        ends: [PLAT_VALLEY, PLAT_SUMMIT], speed, call_speed: speed, rider: 0.7, icon: "gondola_button.png", sound: &CLACK,
        // the wheels above the rope, the feet behind the lower wall and the head in the window
        style: Style { ppu: 120.0, pivot: v2(0.53, 0.5), upright: true, seat: v2(0.0, -0.78), twin: true, gap: Some((1, gap)), blocked: Some(blocked), radius: 1.3, label: "RIDE" },
    });
    let mat = f.car().live().map_or(Material::NULL, |c| c.sharedMaterial());
    let wall = art::task("gondola_cabin_front.png", 120.0, v2(0.53, 0.5));
    let fronts = vec![Gc::new(front(f.car(), wall)), Gc::new(front(f.other_car(), wall))];
    S.fronts.replace(fronts);
    S.ferry.replace(Some(f));

    // cloud banks over both rope exits, in front of the shadows
    let cloud = art::task("gondola_clouds.png", 100.0, v2(0.5, 0.0));
    for x in [CABIN_VALLEY.x, CABIN_SUMMIT.x] { put("Clouds", cloud, v3(x, CLOUD_BASE, S.top_z.get()), Material::NULL, 50); }
    // patches of floor over the two cabins that are painted into the floor at the valley rope
    for (i, at) in [v2(-17.55, 5.05), v2(-17.55, 9.25)].into_iter().enumerate() {
        put(&format!("Patch{i}"), art::task(&format!("gondola_patch_{i}.png"), 112.0, v2(0.0, 1.0)), v3(at.x, at.y, 8.99), mat, -999);
    }
    // the platforms: a plate in the floor and a sign
    let plate = art::task("gondola_platform.png", 100.0, v2(0.5, 0.5));
    for p in [PLAT_VALLEY, PLAT_SUMMIT] { put("Platform", plate, v3(p.x, p.y - 0.15, 8.98), mat, -998); }
    for (name, file, at) in [("SignValley", "gondola_sign_up.png", v2(-19.0, -6.95)), ("SignSummit", "gondola_sign_down.png", v2(19.35, 13.5))] {
        put(name, art::task(file, 100.0, v2(0.5, 0.0)), v3(at.x, at.y, sort_z(at.y)), mat, 0);
    }
    // the painted prop of the summit station: the real cabin parks there now (its collider stays, under the cabin)
    let mut hidden = 0;
    for (_, r, _) in props::of_kind("gondel") { if r.alive() { r.set_enabled(false); hidden += 1; } }
    block();
    info!("[ColdCase/Gondola] ready: two cabins, {speed:.2} m/s, {gap:.1} s in the clouds, ride {ride:.1} s vs. walk {walk:.1} s ({:.0} %), painted prop hidden {hidden}, patches 2", ride / walk * 100.0);
    TICK.wake();
}

/// What stands under the parked cabins: at the summit the glass of the painted prop, at the valley one of our own.
fn block() {
    let probe = v2(CABIN_SUMMIT.x, CABIN_SUMMIT.y - 0.45);
    let summit = UObject::find_all::<PolygonCollider2D>(false).iter().find(|c| {
        if !c.alive() || c.gameObject().layer() != place::SHORT || !c.name().to_string().starts_with("Glass_") { return false; }
        let b = c.bounds();
        b.extents.x <= 1.1 && b.extents.y <= 0.8 && (probe.x - b.center.x).abs() <= b.extents.x && (probe.y - b.center.y).abs() <= b.extents.y
    });
    if summit.is_none() { warning!("[ColdCase/Gondola] no block found under the summit cabin"); }
    let go = place::child(place::world(), "ColdCase_Gondola_BlockValley", place::SHORT);
    place::unscale(go.transform(), place::world().transform());
    // the floor of the cabin: x -17.2 .. -15.95, y -8.45 .. -7.8
    go.transform().set_position(v3(CABIN_VALLEY.x - 0.075, CABIN_VALLEY.y - 0.575, 0.0));
    let b = go.add::<BoxCollider2D>();
    b.set_size(v2(1.25, 0.65));
    let blocks = vec![Gc::new(b.cast::<Collider2D>()), Gc::new(summit.map_or(Collider2D::NULL, |s| s.cast::<Collider2D>()))];
    S.blocks.replace(blocks);
}

fn gone() {
    RIDER.store(255, std::sync::atomic::Ordering::Relaxed);
    release_camera();
    let summit = S.blocks.borrow().get(1).map_or(Collider2D::NULL, |b| b.get());
    if summit.alive() { summit.set_enabled(true); }
    S.ferry.take();
    S.rider.set(None);
    S.body.set(None);
}

fn release_camera() {
    if !S.camera.replace(false) { return; }
    view::offset(Vector2::ZERO);
    let fade = fade_now();
    if fade.alive() { fade.set_enabled(false); }
}

fn fade_now() -> SpriteRenderer { S.fade.borrow().as_ref().map_or(SpriteRenderer::NULL, |f| f.get()) }

/// The camera of the rider stops at the edge of the map (the cabin leaves the picture into the clouds), the screen turns white for the
/// part nobody can see, and the camera jumps after him.
fn camera(mine: bool, gap: Option<f32>) {
    if !mine { release_camera(); S.last_gap.set(-1.0); return; }
    let (Some(me), Some(cam)) = (now::me(), Camera::main().live()) else { return };
    S.camera.set(true);
    let ortho = cam.orthographicSize();
    let half = ortho * cam.aspect();
    let p = me.transform().position().xy();
    view::offset(v2(p.x.clamp(-MAP_SIDE + half, (MAP_SIDE - half).max(-MAP_SIDE + half)) - p.x, p.y.min(MAP_TOP - ortho) - p.y));
    let gap = gap.unwrap_or(-1.0);
    let last = S.last_gap.replace(gap);
    if (0.0..0.5).contains(&last) && gap >= 0.5 { if let Some(c) = now::hud().and_then(|h| h.PlayerCam().live()) { c.SnapToTarget(); } }
    // up in the first quarter of the gap, full in the middle, gone in the last
    let a = if gap < 0.0 { 0.0 } else if gap < 0.25 { gap / 0.25 } else if gap > 0.75 { (1.0 - gap) / 0.25 } else { 1.0 };
    let mut fade = fade_now();
    if !fade.alive() {
        if a <= 0.0 { return; }
        fade = put("Fade", white(), Vector3::ZERO, Material::NULL, 32000);
        if !fade.alive() { return; }
        S.fade.replace(Some(Gc::new(fade)));
    }
    fade.set_enabled(a > 0.001);
    if a <= 0.001 { return; }
    let at = cam.transform().position();
    fade.transform().set_position(v3(at.x, at.y, S.top_z.get() - 0.2));
    let world = place::world().transform().lossyScale();
    fade.transform().set_localScale(v3((half * 2.0 + 2.0) / world.x.abs().max(0.0001), (ortho * 2.0 + 2.0) / world.y.abs().max(0.0001), 1.0));
    let a = a.clamp(0.0, 1.0);
    fade.set_color(Color::new(0.93, 0.96, 1.0, a * a * (3.0 - 2.0 * a)));
}

/// One white unit square.
fn white() -> Sprite {
    cc_base::SEASON.made("cc_winter_white", || {
        let t = common::ui::paint_colors(4, 4, |_, _| Color::WHITE);
        Some(art::cut(t, art::whole(t), v2(0.5, 0.5), 4.0))
    })
}

fn in_station(p: Vector2) -> bool { p.x > -21.0 && p.x < -12.0 && p.y > -14.0 && p.y < -6.6 || p.x > 13.0 && p.x < 21.0 && p.y > 6.0 && p.y < 13.9 }

/// Who dies on the way does not lie over the rock: every computer puts the body to the next platform.
fn body(rider: Option<u8>) {
    match rider.and_then(|id| frame::all().iter().find(|s| s.id == id).map(|s| (id, s.dead, s.who))) {
        Some((id, dead, who)) => {
            if dead && S.rider.get() == Some((id, true)) {
                // the side by the place where he died: the valley rope is left of the middle
                let side = usize::from(who.transform().position().x >= 0.0);
                S.body.set(Some((id, side, engine::time() + 4.0)));
                info!("[ColdCase/Gondola] rider {id} died on the way, the body goes to the {} platform", if side == 0 { "valley" } else { "summit" });
            }
            S.rider.set(Some((id, !dead)));
        }
        None => S.rider.set(None),
    }
    let Some((id, side, until)) = S.body.get() else { return };
    if engine::time() > until { return S.body.set(None); }
    for b in UObject::find_all::<DeadBody>(false).iter().filter(|b| b.alive() && b.ParentId() == id) {
        let at = b.transform().position().xy();
        if in_station(at) { continue; }
        let to = [PLAT_VALLEY + v2(-0.6, -0.5), PLAT_SUMMIT + v2(0.6, -0.5)][side];
        b.transform().set_position(v3(to.x, to.y, to.y / 1000.0));
        info!("[ColdCase/Gondola] body of {id} moved from {:.1},{:.1} to the platform", at.x, at.y);
    }
}

every_frame! { TICK @8; while { F.live() } {
    stay();
    let Some(f) = S.ferry.borrow().clone() else { return };
    let rider = f.rider();
    RIDER.store(rider.unwrap_or(255), std::sync::atomic::Ordering::Relaxed);
    if rider.is_some() { kill_check::watch("the gondola (ride)"); }
    for (i, car) in [f.car(), f.other_car()].into_iter().enumerate() {
        let front = S.fronts.borrow().get(i).map_or(SpriteRenderer::NULL, |f| f.get());
        if front.alive() { let on = car.alive() && car.enabled(); if front.enabled() != on { front.set_enabled(on); } }
    }
    camera(f.mine(), f.gap());
    body(rider);
    // the parked cabins block, while they are under way the floor is free
    let parked = !f.running();
    if S.blocking.replace(parked) != parked {
        let blocks: Vec<Collider2D> = S.blocks.borrow().iter().map(|b| b.get()).collect();
        for b in blocks { if b.alive() { b.set_enabled(parked); } }
    }
} }

// ---- what a rider may not do, and what may not be done to him
// `while`, not `when`: `when` is asked once at load, and then nobody rides

patch_tor! { ATTEMPT = Helpers::M_checkMuderAttempt, (killer: PlayerControl, target: PlayerControl, block_rewind: bool, ignore_blank: bool, ignore_dead: bool, ignore_medic: bool) -> (result: MurderAttemptResult); while { riding_any() } postfix @LAST {
    if killer.alive() && target.alive() && killer.PlayerId() == target.PlayerId() { return; }
    if riding(killer) || riding(target) { result = MurderAttemptResult::SuppressKill; }
} }
/// The patches on the kill check can get lost: then the button has no target.
fn click(b: KillButton) {
    if !b.alive() { return; }
    let target = b.currentTarget();
    if target.alive() && (now::me().is_some_and(riding) || riding(target)) { b.set_currentTarget(PlayerControl::NULL); }
}
patch! { KILL = KillButton::M_DoClick, (this: KillButton); while { riding_any() } prefix @FIRST { click(this); Run } }
patch! { REPORT = PlayerControl::M_CmdReportDeadBody, (this: PlayerControl, target: NetworkedPlayerInfo); while { riding_any() } prefix @FIRST { if riding(this) { Skip } else { Run } } }
patch! { REPORT_BUTTON = ReportButton::M_DoClick, (this: ReportButton); while { riding_any() } prefix @FIRST { if now::me().is_some_and(riding) { Skip } else { Run } } }
