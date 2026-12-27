//! A key shows arrows around the player to his open tasks for a few seconds, when the host allows it.
use crate::{meeting_plates::chat_open, Held};
use ff_base::prelude::*;

static ON: Opt = Opt::new();
pub fn create_options() {
    ON.on_off(2352, Kind::General, "Task Compass", false, With::HEADER);
    ON.title("uts.taskcompass.option_name");
}
il2::cfg! {
    KEY: KeyCode = ("TaskCompass", "Key", KeyCode::X, "Key that shows arrows to your unfinished tasks for a few seconds (if the host allows the Task Compass).");
    SECONDS: f32 = ("TaskCompass", "Seconds", 4.0, "How long the arrows stay (1-15).");
}
const COLOR: Color = Color::rgb(1.0, 0.9, 0.15);
/// Distance from the middle of the player.
const RING: f32 = 1.25;
/// Closer than this, the arrow hangs over the console.
const NEAR: f32 = 1.9;

/// `aim_at`: when to look for the nearest console again.
struct Pointer { image: Gc<SpriteRenderer>, task: Gc<PlayerTask>, target: Vector3, aim_at: f32 }
/// `root` holds all arrows.
struct State { root: Held<GameObject>, arrows: RefCell<Vec<Pointer>>, hide_at: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { root: Held::new(GameObject::NULL), arrows: RefCell::new(Vec::new()), hide_at: Cell::new(0.0) });

fn why_not() -> Option<&'static str> {
    if now::me().is_none() || !now::ship() { return Some("no round"); }
    if now::meeting_or_exile() { return Some("meeting"); }
    if now::lobby() { return Some("lobby"); }
    if Minigame::Instance().alive() { return Some("minigame"); }
    if MapBehaviour::Instance().live().is_some_and(|m| m.IsOpen()) { return Some("map open"); }
    if chat_open() { return Some("chat open"); }
    if ON.created() && !ON.bool() { return Some("switched off by the host"); }
    None
}
/// The nearest console of the next step, else the nearest place the task names.
fn target(task: PlayerTask, from: Vector2) -> Option<Vector3> {
    let nearest = |l: Vec<Vector3>| l.into_iter().min_by(|a, b| (a.xy() - from).sqr_magnitude().total_cmp(&(b.xy() - from).sqr_magnitude()));
    let consoles = guard(|| task.FindConsoles().iter().filter(|c| c.alive()).map(|c| c.transform().position()).collect()).unwrap_or_default();
    nearest(consoles).or_else(|| nearest(guard(|| task.Locations().iter().map(Vector2::xy0).collect()).unwrap_or_default()))
}
fn hide() {
    S.arrows.borrow_mut().clear();
    let root = S.root.take();
    if root.alive() { UObject::Destroy(root); }
}
fn show() {
    hide();
    if let Some(why) = why_not() { return info!("[TaskCompass] not shown: {why}"); }
    let Some(me) = now::me() else { return };
    let (from, t) = (me.GetTruePosition(), engine::time());
    let root = GameObject::named("UTS_CompassArrow");
    S.root.set(root);
    stream::hide(root);
    // sabotage tasks and the note of the impostors have no place
    let open = |t: &PlayerTask| t.alive() && !t.IsComplete() && !t.obj().is::<SabotageTask>() && !t.obj().is::<ImportantTextTask>();
    let arrows: Vec<Pointer> = me.myTasks().iter().filter(open).filter_map(|task| {
        let target = target(task, from)?;
        let go = GameObject::named("UTS_CompassArrow");
        go.set_layer(5);
        go.transform().SetParent_Transform_Boolean(root.transform(), false);
        go.transform().set_localScale(Vector3::ONE * 0.6);
        let image = go.add::<SpriteRenderer>();
        image.set_sprite(tor::Arrow::getSprite());
        Some(Pointer { image: Gc::new(image), task: Gc::new(task), target, aim_at: t + 0.25 })
    }).collect();
    info!("[TaskCompass] {} arrow(s)", arrows.len());
    S.hide_at.set(t + SECONDS.get().clamp(1.0, 15.0));
    S.arrows.replace(arrows);
}

every_frame! { KEY_AND_ARROWS; {
    if S.root.get().is_null() && !now::ship() { return; }
    let key = KEY.get();
    if key != KeyCode::None && Input::GetKeyDown(key) && !chat_open() { show(); }
    if S.root.get().is_null() { return; }
    let t = engine::time();
    let Some(me) = now::me().filter(|_| t <= S.hide_at.get() && why_not().is_none()) else { return hide() };
    let from = me.GetTruePosition();
    let mut l = S.arrows.take();
    // a finished step moves the task to its next console, a finished task has no arrow any more
    l.retain_mut(|a| {
        let (image, task) = (a.image.get(), a.task.get());
        let mut keep = image.alive() && task.alive() && !task.IsComplete();
        if keep && t >= a.aim_at {
            a.aim_at = t + 0.25;
            match target(task, from) { Some(p) => a.target = p, None => keep = false }
        }
        if !keep && image.alive() { UObject::Destroy(image.gameObject()); }
        keep
    });
    let center = me.transform().position();
    let color = Color { a: ((S.hide_at.get() - t) / 0.6).clamp(0.0, 1.0), ..COLOR };
    for (i, a) in l.iter().enumerate() {
        let to = |a: &Pointer| a.target.xy() - center.xy();
        // arrows in nearly the same direction stand in a row
        let stack = l[..i].iter().filter(|b| to(b).magnitude() >= NEAR && angle(to(a), to(b)) < 14.0).count();
        let (at, turn) = place(to(a), stack as f32, (t * 6.0).sin() * 0.06);
        let tr = a.image.get().transform();
        tr.set_position(v3(center.x + at.x, center.y + at.y, center.z - 1.0));
        tr.set_rotation(Quaternion::euler_z(turn));
        a.image.get().set_color(color);
    }
    S.arrows.replace(l);
} }
fn angle(a: Vector2, b: Vector2) -> f32 { (a.dot(b) / (a.magnitude() * b.magnitude()).max(1e-15)).clamp(-1.0, 1.0).acos().to_degrees() }
/// Where the arrow stands, seen from the player, and where it points.
fn place(to: Vector2, stack: f32, bob: f32) -> (Vector2, f32) {
    if to.magnitude() < NEAR { return (to + v2(0.0, 0.75 + bob), -90.0); }
    let d = to.normalized();
    (d * (RING + 0.5 * stack + bob), d.y.atan2(d.x).to_degrees())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arrows() {
        assert_eq!(place(v2(0.0, 5.0), 2.0, 0.0), (v2(0.0, 2.25), 90.0));
        assert_eq!(place(v2(1.0, 0.0), 2.0, 0.25), (v2(1.0, 1.0), -90.0));
        assert!((angle(v2(3.0, 0.0), v2(2.0, 2.0)) - 45.0).abs() < 0.01);
    }
}
