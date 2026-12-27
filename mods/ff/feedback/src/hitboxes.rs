//! Shows where the walls really are: the outlines of all solid colliders around the player.
use ff_base::prelude::*;
use il2::obj::type_of;

const RADIUS: f32 = 9.0;
const SCAN_EVERY: f32 = 2.0;
const DRAW_EVERY: f32 = 0.1;
const WIDTH: f32 = 0.035;
const Z: f32 = -8.0;
const STEPS: i32 = 18;
const COLOR: Color = Color::new(1.0, 0.25, 0.85, 0.9);

struct Line { renderer: Gc<LineRenderer>, points: Vec<Vector2>, closed: bool, on: bool }
#[derive(Default)]
struct State { on: Cell<bool>, solid: RefCell<Vec<Gc<Collider2D>>>, lines: RefCell<Vec<Line>>, root: RefCell<Option<(Gc<GameObject>, Gc<Material>)>>, next_scan: Cell<f32> }
static S: MainCell<std::cell::LazyCell<State>> = MainCell::new(std::cell::LazyCell::new(State::default));

pub fn on() -> bool { S.on.get() }
pub fn toggle() {
    S.on.set(!on());
    S.next_scan.set(0.0);
    info!("[Feedback] hitbox view {}", if on() { "on" } else { "off" });
    if !on() { return hide_from(0); }
    // Two quick clicks must not leave two of them
    static RUN: MainCell<Cell<u32>> = MainCell::new(Cell::new(0));
    let me = RUN.get() + 1;
    RUN.set(me);
    task::spawn(async move { while on() && RUN.get() == me { if let Err(e) = guard(tick) { warning!("[Feedback] hitbox view failed: {e}"); } task::wait(DRAW_EVERY).await; } });
}
fn tick() {
    let Some(me) = now::me().filter(|_| !now::meeting()) else { return hide_from(0) };
    let now = engine::unscaled_time();
    if now >= S.next_scan.get() {
        S.next_scan.set(now + SCAN_EVERY);
        *S.solid.borrow_mut() = UObject::find_all::<Collider2D>(false).iter().filter(|c| stands(*c) && !c.isTrigger() && !c.GetComponentInParent(type_of::<PlayerControl>(), false).alive()).map(Gc::new).collect();
    }
    let (centre, mut used) = (me.GetTruePosition(), 0);
    for c in S.solid.borrow().iter() {
        let c = c.get();
        if !stands(c) { continue; }
        let b = c.bounds();
        let away = |c: f32, half: f32, p: f32| ((p - c).abs() - half).max(0.0);
        if away(b.center.x, b.extents.x, centre.x).hypot(away(b.center.y, b.extents.y, centre.y)) > RADIUS { continue; }
        let _ = guard(|| outline(c, b, &mut |points, closed| if points.len() > 1 { draw(used, points, closed); used += 1; }));
    }
    hide_from(used);
}
fn stands(c: Collider2D) -> bool { c.alive() && c.enabled() && c.gameObject().activeInHierarchy() }
fn outline(c: Collider2D, b: Bounds, line: &mut dyn FnMut(Vec<Vector2>, bool)) {
    let (t, o) = (c.transform(), c.offset());
    let at = |x: f32, y: f32| t.TransformPoint(v3(o.x + x, o.y + y, 0.0)).xy();
    let corners = |f: &dyn Fn(f32, f32) -> Vector2| [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().map(|(x, y)| f(*x, *y)).collect::<Vec<_>>();
    let any = c.obj();
    if any.is::<BoxCollider2D>() { let h = any.cast::<BoxCollider2D>().size() * 0.5; line(corners(&|x, y| at(h.x * x, h.y * y)), true); }
    else if any.is::<CircleCollider2D>() {
        let (m, s) = (at(0.0, 0.0), t.lossyScale());
        let r = any.cast::<CircleCollider2D>().radius() * s.x.abs().max(s.y.abs());
        line((0..STEPS).map(|i| { let (sin, cos) = (i as f32 * core::f32::consts::TAU / STEPS as f32).sin_cos(); v2(m.x + cos * r, m.y + sin * r) }).collect(), true);
    }
    else if any.is::<PolygonCollider2D>() { let p = any.cast::<PolygonCollider2D>(); for i in 0..p.pathCount() { line(p.GetPath(i).iter().map(|v| at(v.x, v.y)).collect(), true); } }
    else if any.is::<EdgeCollider2D>() { line(any.cast::<EdgeCollider2D>().points().iter().map(|v| at(v.x, v.y)).collect(), false); }
    // Capsules and composites: their bounds are close enough
    else { line(corners(&|x, y| v2(b.center.x + b.extents.x * x, b.center.y + b.extents.y * y)), true); }
}
fn draw(i: usize, points: Vec<Vector2>, closed: bool) {
    let mut lines = S.lines.borrow_mut();
    if lines.get(i).is_none_or(|l| !l.renderer.get().alive()) {
        let l = Line { renderer: Gc::new(renderer()), points: Vec::new(), closed: false, on: true };
        if i < lines.len() { lines[i] = l; } else { lines.push(l); }
    }
    let l = &mut lines[i];
    let r = l.renderer.get();
    if !l.on { r.gameObject().SetActive(true); l.on = true; }
    // Walls rarely move: only what is new goes to the engine
    if l.closed == closed && l.points == points { return; }
    r.set_loop(closed);
    r.set_positionCount(points.len() as i32);
    for (i, p) in points.iter().enumerate() { r.SetPosition(i as i32, v3(p.x, p.y, Z)); }
    (l.points, l.closed) = (points, closed);
}
fn renderer() -> LineRenderer {
    let mut root = S.root.borrow_mut();
    if root.as_ref().is_none_or(|r| !r.0.get().alive()) {
        let go = GameObject::named("UTS_FeedbackHitboxes");
        go.set_layer(11);
        UObject::DontDestroyOnLoad(go);
        let m = Material::new(Shader::Find("Sprites/Default"));
        m.set_hideFlags(HideFlags::HideAndDontSave);
        *root = Some((Gc::new(go), Gc::new(m)));
    }
    let Some((parent, material)) = root.as_ref() else { return LineRenderer::NULL };
    let go = GameObject::named("hitbox");
    go.set_layer(11);
    go.transform().SetParent_Transform_Boolean(parent.get().transform(), false);
    let r = go.add::<LineRenderer>();
    r.set_useWorldSpace(true);
    r.set_sharedMaterial(material.get());
    r.set_startWidth(WIDTH);
    r.set_endWidth(WIDTH);
    r.set_startColor(COLOR);
    r.set_endColor(COLOR);
    r.set_numCapVertices(0);
    r.set_sortingOrder(32000);
    r
}
fn hide_from(used: usize) { for l in S.lines.borrow_mut().iter_mut().skip(used).filter(|l| l.on) { l.on = false; if l.renderer.get().alive() { l.renderer.get().gameObject().SetActive(false); } } }
