//! The life of the winter manor (C# WinterManorWorld): snow outdoors, breath, the frost on the screen while the cold snap (the O2
//! sabotage) lasts, and the one task that has no console. The summoning circle hangs on it (`summon`).
use crate::outdoor::{self, Box4, Breath, Flake, Snow};
use atlas_base::art;
use atlas_base::prelude::*;
use atlas_base::sabotage;
use cc_base::SEASON;

/// Indoors in metres of the world (villa_layout: house 0-34 x 0-24, greenhouse 40-50 x 2-12, crypt 44-50 x 28-36).
const INDOOR: [Box4; 3] = [Box4(-17.2, -10.2, 17.2, 14.2), Box4(22.8, 1.8, 33.2, 12.2), Box4(26.8, -22.2, 33.2, -13.8)];

/// Under a roof of Hollowmere Winter (the extras ask: footprints, New Year rockets).
pub(crate) fn indoor(p: Vector2) -> bool { outdoor::any(&INDOOR, p.x, p.y) }

const SNOW: Snow = Snow { count: 240, max_size: 0.13, tint: Color::WHITE, alpha: (0.55, 0.9), fall: (0.55, 1.25), drift: (-0.35, 0.15) };

#[derive(Default)]
struct World { root: Gc<GameObject>, flakes: Vec<Flake>, breath: Breath, trimmed: bool, frost: Gc<SpriteRenderer>, frost_alpha: f32, frost_shown: bool, cold: bool, cold_check: f32, hidden: bool }
static S: MainCell<RefCell<Option<World>>> = MainCell::new(RefCell::new(None));

static F: Feature = Feature::new("winter manor", |d| d.key == crate::maps::MANOR, built, gone).sees(crate::summon::vision);
pub fn start() { place::add(&F) }

fn built() {
    let root = place::child(place::world(), "ColdCase_WinterManor", place::EFFECTS);
    let mut w = World { root: Gc::new(root), flakes: outdoor::flakes(root, &SNOW), ..Default::default() };
    trim_tasks(&mut w);
    info!("[ColdCase/Manor] winter world built: {} snowflakes", SNOW.count);
    *S.borrow_mut() = Some(w);
    if let Err(e) = guard(|| crate::summon::build(place::world())) { warning!("[ColdCase/Manor] summoning circle failed: {e}"); }
}
fn gone() {
    if let Err(e) = guard(crate::summon::destroy) { warning!("[ColdCase/Manor] summoning circle: {e}"); }
    let Some(w) = S.take() else { return };
    if w.root.alive() { UObject::Destroy(w.root.get()); }
    if w.frost.alive() { UObject::Destroy(w.frost.gameObject()); }
}

/// Without AlignEngine consoles "Align Engine Output" could not be done and the crew could not win by tasks: it leaves the lists of the
/// ship before the host hands the tasks out (at the build and at the first tick, both harmless).
fn trim_tasks(w: &mut World) {
    if w.trimmed { return; }
    let Some(ship) = ShipStatus::Instance().live() else { return };
    w.trimmed = true;
    let mut removed = 0;
    let mut without = |a: Arr<NormalPlayerTask>, set: &dyn Fn(Arr<NormalPlayerTask>)| {
        if a.is_null() { return; }
        let keep: Vec<NormalPlayerTask> = a.iter().filter(|t| t.is_null() || t.TaskType() != TaskTypes::AlignEngineOutput).collect();
        if keep.len() < a.len() { removed += a.len() - keep.len(); set(Arr::refs(&keep)); }
    };
    without(ship.CommonTasks(), &|a| ship.set_CommonTasks(a));
    without(ship.ShortTasks(), &|a| ship.set_ShortTasks(a));
    without(ship.LongTasks(), &|a| ship.set_LongTasks(a));
    if removed > 0 { info!("[ColdCase/Manor] removed {removed} task(s) without console (Align Engine Output)"); }
}

/// The frost at the rim: the middle free, the edge white and blue with needles of ice.
fn frost_sprite() -> Sprite {
    SEASON.made("cc_manor_frost", || {
        let rnd = RefCell::new(season::dice::Seeded::new(7));
        // the rows of C# go from the bottom up, `paint_colors` as well
        let t = common::ui::paint_colors(256, 144, |x, y| {
            let (u, v) = (x / 256.0 * 2.0 - 1.0, y / 144.0 * 2.0 - 1.0);
            let a = ((u.abs().max(v.abs()) - 0.62) / 0.38).clamp(0.0, 1.0);
            let a = a * a * (0.75 + 0.25 * rnd.borrow_mut().unit() as f32);
            Color::new(214.0 / 255.0, 232.0 / 255.0, 1.0, 235.0 / 255.0 * a)
        });
        Some(art::cut(t, art::whole(t), v2(0.5, 0.5), 100.0))
    })
}

every_frame! { TICK; while { F.live() } {
    let Some(mut w) = S.take() else { return };
    let dt = engine::delta_time();
    trim_tasks(&mut w);
    // the circle runs in a meeting too, to clear up
    crate::summon::tick(dt);
    tick(&mut w, dt);
    if F.live() { *S.borrow_mut() = Some(w); }
} }
fn tick(w: &mut World, dt: f32) {
    if !w.root.alive() { return; }
    let Some(cam) = Camera::main().live() else { return };
    let Some((c, half_w, half_h)) = outdoor::camera() else { return };
    let cutscene = frame::meeting();
    if w.hidden != cutscene { w.hidden = cutscene; w.root.SetActive(!cutscene); }
    if cutscene { return; }
    let t = engine::time();
    for f in &mut w.flakes {
        f.at.y -= f.fall * dt;
        f.at.x += (f.drift + (t * 0.9 + f.phase).sin() * 0.25) * dt;
        if f.at.y < c.y - half_h { f.at.y = c.y + half_h; f.at.x = c.x + outdoor::range(-half_w, half_w); }
        if f.at.x < c.x - half_w { f.at.x += 2.0 * half_w; } else if f.at.x > c.x + half_w { f.at.x -= 2.0 * half_w; }
        if f.at.y > c.y + half_h { f.at.y -= 2.0 * half_h; }
        f.show(&INDOOR);
    }
    w.breath.tick(w.root.get(), &INDOOR, t, dt, 0.0);
    // the cold snap: looked at ten times a second, the fading runs every frame
    if t >= w.cold_check || t < w.cold_check - 1.0 {
        w.cold_check = t + 0.1;
        w.cold = sabotage::system::<LifeSuppSystemType>(SystemTypes::LifeSupp).is_some_and(|s| s.IsActive());
    }
    let to = if w.cold { 0.85 + 0.1 * (t * 1.7).sin() } else { 0.0 };
    w.frost_alpha = if to > w.frost_alpha { (w.frost_alpha + dt * 0.6).min(to) } else { (w.frost_alpha - dt * 0.6).max(to) };
    if w.frost_alpha > 0.0 && !w.frost.alive() {
        let go = place::child(cam.gameObject(), "ColdCase_Frost", place::UI);
        go.transform().set_localPosition(v3(0.0, 0.0, -29.0));
        let r = go.add::<SpriteRenderer>();
        r.set_sprite(frost_sprite());
        w.frost = Gc::new(r);
    }
    if w.frost.alive() && (w.frost_alpha > 0.0 || w.frost_shown) {
        // after fading out it is written once more, then it rests
        w.frost_shown = w.frost_alpha > 0.0;
        let scale = w.frost.transform().parent().live().map_or(1.0, |p| p.lossyScale().y).max(0.01);
        let h = cam.orthographicSize() * 2.0 / scale;
        w.frost.transform().set_localScale(v3(h * cam.aspect() / 2.56, h / 1.44, 1.0));
        w.frost.set_color(Color::new(1.0, 1.0, 1.0, w.frost_alpha));
    }
}
