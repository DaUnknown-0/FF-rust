//! Black ice (C# WinterBlackIce): a few frozen puddles lie in the corridors in front of task consoles; a new set after every meeting.
//! Walking over one glides like on the rink: the walking velocity only pushes a little. The host places the patches and sends them; every
//! client draws them and slides only itself, so there is no desync.
use crate::{art, consoles, crosses, enclosed, info, onto_floor, rnd, rndi, Frame};
use cc_base::prelude::*;
use common::net;
use season::sdf::{self, Paint};
use std::panic::AssertUnwindSafe;

const PLACE: u8 = 39;
const FIRST_DELAY: f32 = 2.0;
const MIN_APART: f32 = 5.0;
const ACCEL: f32 = 2.6;
const DRAG: f32 = 0.25;
const TOP_SPEED: f32 = 1.25;
/// Pixels per unit of a sheet.
const PPU: f32 = 70.0;
/// Largest colour step between two neighbouring floor pixels, and from the floor's own colour.
const MAX_STEP: i32 = 14;
const MAX_OFF: i32 = 48;
const ART_ALPHA: f32 = 0.6;

#[derive(Clone, Copy)]
struct Patch { c: Vector2, rx: f32, ry: f32 }
struct View { go: Gc<GameObject>, sheet: Gc<Sprite> }
#[derive(Default)]
struct State {
    views: Vec<Option<View>>, photo: Option<Vec<Color32>>,
    art: Option<std::rc::Rc<(Vec<Color32>, usize, usize)>>, art_tried: bool,
    can_move_since: Option<f32>, placed: bool,
}
static S: MainCell<RefCell<Option<State>>> = MainCell::new(RefCell::new(None));
/// Where the ice lies. The slide reads this.
static PATCHES: MainCell<RefCell<Vec<Patch>>> = MainCell::new(RefCell::new(Vec::new()));
/// Gliding, and the velocity of the glide.
static ON: MainCell<Cell<Option<Vector2>>> = MainCell::new(Cell::new(None));
/// Self test: no host placement, and a push on the stick.
static NO_HOST: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
static PUSH: MainCell<Cell<Option<Vector2>>> = MainCell::new(Cell::new(None));

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut s = S.borrow_mut().take().unwrap_or_default();
    let r = f(&mut s);
    *S.borrow_mut() = Some(s);
    r
}
fn log(text: impl AsRef<str>) { info(format!("black ice: {}", text.as_ref())) }
fn any() -> bool { !PATCHES.borrow().is_empty() }
fn on_ice(p: Vector2) -> bool {
    PATCHES.borrow().iter().any(|q| { let (dx, dy) = ((p.x - q.c.x) / q.rx, (p.y - q.c.y) / q.ry); dx * dx + dy * dy <= 1.0 })
}

pub(crate) fn start() {
    module().on(PLACE, |_, r, sender| {
        let n = r.ReadByte();
        let mut list = Vec::new();
        for _ in 0..n {
            let v = [r.ReadSingle(), r.ReadSingle(), r.ReadSingle(), r.ReadSingle()];
            if v.iter().any(|x| !x.is_finite()) { return; }
            list.push(Patch { c: v2(v[0], v[1]), rx: v[2].clamp(0.3, 4.0), ry: v[3].clamp(0.3, 4.0) });
        }
        if !net::require_host(sender, "black ice") || !season::place::in_round() || now::meeting() { return; }
        with(|s| place(s, list));
    });
}

pub(crate) fn tick(f: &Frame) {
    with(|s| {
        if !f.round {
            if any() || s.can_move_since.is_some() { thaw(s); (s.can_move_since, s.placed) = (None, false); }
            return;
        }
        if f.meeting {
            if any() { thaw(s); }
            (s.can_move_since, s.placed) = (None, false);
            return;
        }
        draw_next(s);
        if f.host && !NO_HOST.get() { host_tick(s, f); }
    });
}
fn host_tick(s: &mut State, f: &Frame) {
    if !(options::BLACK_ICE.bool() && SEASON.host_has()) {
        if any() {
            thaw(s);
            send(&[]);
            log("thawed (option off)");
        }
        (s.can_move_since, s.placed) = (None, false);
        return;
    }
    if s.can_move_since.is_none() {
        if !f.me.is_some_and(|p| p.CanMove()) { return; }
        s.can_move_since = Some(f.now);
    }
    if s.placed || f.now - s.can_move_since.unwrap_or(f.now) < FIRST_DELAY { return; }
    host_place(s);
}
/// Spread the patches over the map, in front of task consoles, apart from each other.
fn host_place(s: &mut State) {
    let n = (options::BLACK_ICE_COUNT.num().round() as i32).clamp(1, 12) as usize;
    let mut cands: Vec<Vector2> = consoles().into_iter().map(|p| onto_floor(p, &[1.8, 1.4, 1.1])).collect();
    let mut list: Vec<Patch> = Vec::new();
    for _ in 0..200 {
        if list.len() >= n || cands.is_empty() { break; }
        let at = cands.remove(rndi(0, cands.len() as i32) as usize % cands.len().max(1));
        if list.iter().any(|q| q.c.distance(at) < MIN_APART) || !enclosed(at) { continue; }
        let rx = rnd(1.4, 2.2);
        if let Some(q) = fit(Patch { c: at, rx, ry: rx * rnd(0.55, 0.7) }) { list.push(q); }
    }
    place_and_tell(s, list);
}
fn place_and_tell(s: &mut State, want: Vec<Patch>) {
    // the furniture and walls are painted into the floor picture on most maps: a patch must not reach over them,
    // so each one is shrunk until its rim lies on free, reachable floor (or dropped)
    let list: Vec<Patch> = want.into_iter().filter_map(fit).collect();
    s.placed = true;
    log(format!("places {} patches{}", list.len(), list.iter().map(|q| format!(" {:.1},{:.1}", q.c.x, q.c.y)).collect::<String>()));
    send(&list);
    place(s, list);
}
fn send(list: &[Patch]) {
    module().send(PLACE, |w| {
        w.Write_Byte(list.len().min(255) as u8);
        for q in list.iter().take(255) { for v in [q.c.x, q.c.y, q.rx, q.ry] { w.Write_Single(v); } }
    });
}
fn fit(q: Patch) -> Option<Patch> {
    for k in [1.0f32, 0.85, 0.7, 0.58, 0.48] {
        if q.rx * k < 0.7 { break; }
        let free = (0..16).all(|i| {
            let a = i as f32 * std::f32::consts::TAU / 16.0;
            let rim = q.c + v2(a.cos() * q.rx * k, a.sin() * q.ry * k);
            // colliders sit at the foot of the painted walls and furniture, the pictures reach further: keep some room
            // around every rim point, and on the upper half also above it (walls are painted upwards)
            !season::spots::blocked(rim, 0.12) && !crosses(q.c, rim) && !(rim.y > q.c.y && crosses(q.c, rim + v2(0.0, 0.8)))
        });
        if free { return Some(Patch { c: q.c, rx: q.rx * k, ry: q.ry * k }); }
    }
    None
}

fn place(s: &mut State, list: Vec<Patch>) {
    thaw(s);
    PATCHES.borrow_mut().extend(list);
}
fn thaw(s: &mut State) {
    PATCHES.borrow_mut().clear();
    s.photo = None;
    for v in s.views.drain(..).flatten() {
        art::destroy(v.go);
        if let Some(sheet) = v.sheet.live() {
            if let Some(t) = sheet.texture().live() { UObject::Destroy(t); }
            UObject::Destroy(sheet);
        }
    }
    ON.set(None);
}
/// Behind everybody who can stand on the patch (players sit at y / 1000), in front of the floor.
fn lie_z(q: &Patch) -> f32 { (q.c.y + q.ry) / 1000.0 + 0.02 }
fn sheet_size(q: &Patch) -> (i32, i32) { ((2.1 * q.rx * PPU).ceil() as i32, (2.1 * q.ry * PPU).ceil() as i32) }
/// One piece of work per frame until every patch has its picture: first the photo of the floor, in the next frame the
/// drawing. All of them in one frame made a visible hitch.
fn draw_next(s: &mut State) {
    let next = PATCHES.borrow().get(s.views.len()).copied();
    let Some(q) = next else { return };
    let Some(shot) = s.photo.take() else {
        let (w, h) = sheet_size(&q);
        match guard(|| photo(q.c, w, h)) {
            Ok(p) => s.photo = Some(p),
            // the whole ellipse then
            Err(e) => { SEASON.error(format!("[ColdCase/Extras] black ice photo: {e}")); s.photo = Some(Vec::new()); }
        }
        return;
    };
    let view = guard(AssertUnwindSafe(|| {
        let sheet = sheet(s, &q, &shot);
        let go = art::lasting("ColdCase_BlackIce", 8);
        go.add::<SpriteRenderer>().set_sprite(sheet);
        go.transform().set_position(v3(q.c.x, q.c.y, lie_z(&q)));
        View { go: Gc::new(go), sheet: Gc::new(sheet) }
    }));
    // also a failed one counts: the next patch is due
    s.views.push(view.map_err(|e| SEASON.error(format!("[ColdCase/Extras] black ice picture: {e}"))).ok());
}
/// The map as painted under this spot, rows from the bottom: no interface, players or shadows.
fn photo(c: Vector2, w: i32, h: i32) -> Vec<Color32> {
    let go = GameObject::named("ColdCase_IceCamera");
    let before = RenderTexture::active();
    let cam = go.add::<Camera>();
    cam.set_enabled(false);
    cam.set_orthographic(true);
    cam.set_orthographicSize(h as f32 / PPU / 2.0);
    cam.set_aspect(w as f32 / h as f32);
    cam.set_nearClipPlane(0.1);
    cam.set_farClipPlane(200.0);
    cam.set_clearFlags(CameraClearFlags::SolidColor);
    cam.set_backgroundColor(Color::BLACK);
    cam.set_allowMSAA(false);
    cam.set_allowHDR(false);
    // layers left out: UI 5, players 8, shadows 10, ghosts 14, UI colliders 15, map 16
    cam.set_cullingMask(!((1 << 5) | (1 << 8) | (1 << 10) | (1 << 14) | (1 << 15) | (1 << 16)));
    go.transform().set_position(v3(c.x, c.y, -50.0));
    let rt = RenderTexture::GetTemporary_Int32_Int32_Int32_RenderTextureFormat(w, h, 16, RenderTextureFormat::ARGB32);
    let shot = guard(|| {
        cam.set_targetTexture(rt);
        cam.Render();
        cam.set_targetTexture(RenderTexture::NULL);
        RenderTexture::set_active(rt);
        let tex = Texture2D::new_Int32_Int32_TextureFormat_Boolean(w, h, TextureFormat::RGBA32, false);
        tex.ReadPixels(Rect::new(0.0, 0.0, w as f32, h as f32), 0, 0);
        tex.Apply_Boolean(false);
        let px: Vec<Color32> = tex.GetPixels32().iter().collect();
        UObject::Destroy(tex);
        px
    });
    RenderTexture::set_active(before);
    RenderTexture::ReleaseTemporary(rt);
    UObject::Destroy(go);
    shot.unwrap_or_default()
}
fn apart(a: Color32, b: Color32) -> i32 {
    (a.r as i32 - b.r as i32).abs().max((a.g as i32 - b.g as i32).abs()).max((a.b as i32 - b.b as i32).abs())
}
/// 1 where the patch may show (floor), 0 over furniture and walls, one value per pixel.
fn floor_mask(q: &Patch, px: &[Color32], w: usize, h: usize) -> Vec<f32> {
    // spots to flood from: free to stand on, and nothing solid just below (walls and furniture are painted upwards
    // from their colliders)
    let mut spots = Vec::new();
    let mut dy = -q.ry;
    while dy <= q.ry {
        let mut dx = -q.rx;
        while dx <= q.rx {
            if dx * dx / (q.rx * q.rx) + dy * dy / (q.ry * q.ry) <= 1.0 {
                let at = q.c + v2(dx, dy);
                if !season::spots::blocked(at, 0.15) && !crosses(at, at + v2(0.0, -0.8)) {
                    let i = ((dx * PPU + w as f32 * 0.5) as i32).clamp(0, w as i32 - 1) as usize;
                    let j = ((dy * PPU + h as f32 * 0.5) as i32).clamp(0, h as i32 - 1) as usize;
                    spots.push(j * w + i);
                }
            }
            dx += 0.15;
        }
        dy += 0.15;
    }
    let mut floor = vec![false; w * h];
    if !spots.is_empty() {
        // the floor's colour: the middle value of all those spots
        let middle = |f: fn(&Color32) -> u8| { let mut v: Vec<u8> = spots.iter().map(|k| f(&px[*k])).collect(); v.sort_unstable(); v[v.len() / 2] };
        let own = Color32 { r: middle(|c| c.r), g: middle(|c| c.g), b: middle(|c| c.b), a: 255 };
        let mut open = Vec::new();
        for &k in &spots { if !floor[k] && apart(px[k], own) <= MAX_OFF { floor[k] = true; open.push(k); } }
        while let Some(k) = open.pop() {
            let (x, y) = (k % w, k / w);
            let around = [(x > 0).then(|| k - 1), (x < w - 1).then(|| k + 1), (y > 0).then(|| k - w), (y < h - 1).then(|| k + w)];
            for to in around.into_iter().flatten() {
                if floor[to] || apart(px[to], px[k]) > MAX_STEP || apart(px[to], own) > MAX_OFF { continue; }
                floor[to] = true;
                open.push(to);
            }
        }
    }
    // close seams and specks in the floor (grow, then shrink), one pixel more for the soft edge of the outlines
    let floor = grow(grow(grow(floor, w, h, true, 3), w, h, false, 3), w, h, true, 1);
    let mut soft = vec![0.0; w * h];
    for y in 0..h {
        for x in 0..w {
            let (mut sum, mut n) = (0, 0);
            for v in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for u in x.saturating_sub(1)..=(x + 1).min(w - 1) { n += 1; if floor[v * w + u] { sum += 1; } }
            }
            soft[y * w + x] = sum as f32 / n as f32;
        }
    }
    soft
}
/// Grows (or shrinks) the area by so many pixels.
fn grow(mut a: Vec<bool>, w: usize, h: usize, to: bool, steps: usize) -> Vec<bool> {
    for _ in 0..steps {
        let mut o = a.clone();
        for y in 0..h {
            for x in 0..w {
                let k = y * w + x;
                if a[k] == to { continue; }
                if x > 0 && a[k - 1] == to || x < w - 1 && a[k + 1] == to || y > 0 && a[k - w] == to || y < h - 1 && a[k + w] == to { o[k] = to; }
            }
        }
        a = o;
    }
    a
}
fn sheet(s: &mut State, q: &Patch, photo: &[Color32]) -> Sprite {
    let (w, h) = sheet_size(q);
    let (w, h) = (w as usize, h as usize);
    let mut c = Paint::new((w as f32 - 0.5) / PPU, (h as f32 - 0.5) / PPU, PPU, w as f32 * 0.5 / PPU, h as f32 * 0.5 / PPU);
    // the drawn puddle of the picture package, read once
    if s.art.is_none() && !s.art_tried {
        s.art = cc_base::art::pixels("black_ice.png").map(std::rc::Rc::new);
        s.art_tried = s.art.is_some() || cc_base::art::ready();
    }
    let (rx, ry) = (q.rx, q.ry);
    if let Some(a) = &s.art {
        // stretched to this patch and thin enough that the floor shows through
        c.blit(&a.0, a.1, a.2, ART_ALPHA);
    } else {
        // the shapes are those of a round patch, stretched to this one
        let mut fill = |sdf: &dyn Fn(f32, f32) -> f32, color: Color, soft: f32| c.fill(|x, y| sdf(x / rx, y / ry), color, soft);
        // the sheen: pale blue, thicker towards the middle, with a frosty rim
        fill(&|x, y| sdf::circle(x, y, 0.0, 0.0, 1.0), Color::new(0.70, 0.86, 1.0, 0.42), 0.12);
        fill(&|x, y| sdf::circle(x, y, 0.0, 0.0, 0.72), Color::new(0.80, 0.92, 1.0, 0.22), 0.3);
        fill(&|x, y| sdf::circle(x, y, 0.0, 0.0, 0.96).abs() - 0.03, Color::new(0.93, 0.98, 1.0, 0.55), 0.04);
        // glossy streaks
        fill(&|x, y| sdf::capsule(x, y, (-0.55, 0.15), (-0.1, 0.5), 0.05), Color::new(1.0, 1.0, 1.0, 0.55), 0.05);
        fill(&|x, y| sdf::capsule(x, y, (-0.35, -0.05), (-0.15, 0.12), 0.035), Color::new(1.0, 1.0, 1.0, 0.45), 0.04);
        fill(&|x, y| sdf::capsule(x, y, (0.25, -0.45), (0.6, -0.2), 0.03), Color::new(1.0, 1.0, 1.0, 0.35), 0.04);
        // a few hairline cracks
        let crack = Color::new(0.55, 0.72, 0.9, 0.5);
        fill(&|x, y| sdf::capsule(x, y, (0.1, 0.05), (0.45, 0.3), 0.008).min(sdf::capsule(x, y, (0.45, 0.3), (0.62, 0.22), 0.008)), crack, 0.01);
        fill(&|x, y| sdf::capsule(x, y, (0.1, 0.05), (0.2, -0.25), 0.008), crack, 0.01);
    }
    if photo.len() == w * h { c.mask(&floor_mask(q, photo, w, h)); }
    c.sprite()
}

// the own player only, after the other speed patches: the wanted walking velocity from the stick becomes the gliding one
patch! { SLIDE = PlayerPhysics::M_FixedUpdate, (this: PlayerPhysics); while { any() || PUSH.get().is_some() } postfix @LAST {
    if !this.alive() || !this.AmOwner() { return; }
    if let (Some(push), Some(body)) = (PUSH.get(), this.body().live()) { body.set_velocity(push * this.TrueSpeed()); }
    if !any() { return ON.set(None); }
    step(this);
} }
fn step(ph: PlayerPhysics) {
    let (Some(p), Some(body)) = (ph.myPlayer().live(), ph.body().live()) else { return ON.set(None) };
    let pos = p.GetTruePosition();
    if !on_ice(pos) || now::data(p).is_none_or(|d| d.IsDead()) || !p.CanMove() || p.inVent() { return ON.set(None); }
    // the rink of Glacier Lodge has its own rule
    if ports::on_rink(pos) { return ON.set(None); }
    let dt = engine::fixed_delta_time();
    let want = body.velocity();
    let mut v = ON.get().unwrap_or(want);
    let walk = ph.TrueSpeed().max(0.5);
    let top = TOP_SPEED * walk.max(want.magnitude());
    if want.sqr_magnitude() > 0.0004 { v = v + want / want.magnitude() * (ACCEL * walk / 2.5 * dt); }
    v = v * (-DRAG * dt).exp();
    if v.magnitude() > top { v = v / v.magnitude() * top; }
    if v.sqr_magnitude() < 0.0025 && want.sqr_magnitude() < 0.0004 { v = Vector2::ZERO; }
    ON.set(Some(v));
    body.set_velocity(v);
}

il2::on_test! {
    // cxice [put <x> <y> [rx] | here | off | push <x> <y> | host on|off]
    "cxice" => |a| {
        let n = |i: usize| a.get(i).and_then(|v| v.parse::<f32>().ok());
        match a.first().copied() {
            Some("put") => if let (Some(x), Some(y)) = (n(1), n(2)) { NO_HOST.set(true); let rx = n(3).unwrap_or(1.8); with(|s| place_and_tell(s, vec![Patch { c: v2(x, y), rx, ry: rx * 0.62 }])); },
            Some("here") => if let Some(me) = now::me() { NO_HOST.set(true); let c = me.GetTruePosition(); with(|s| { send(&[Patch { c, rx: 1.8, ry: 1.1 }]); place(s, vec![Patch { c, rx: 1.8, ry: 1.1 }]); }); },
            Some("off") => { NO_HOST.set(true); with(thaw); send(&[]); }
            Some("push") => PUSH.set(match (n(1), n(2)) { (Some(x), Some(y)) if x != 0.0 || y != 0.0 => Some(v2(x, y)), _ => None }),
            Some("host") => NO_HOST.set(a.get(1).copied() == Some("off")),
            _ => (),
        }
        let patches: Vec<(f32, f32, f32)> = PATCHES.borrow().iter().map(|q| (q.c.x, q.c.y, q.rx)).collect();
        let (views, art) = S.borrow().as_ref().map_or((0, false), |s| (s.views.iter().filter(|v| v.is_some()).count(), s.art.is_some()));
        let speed = now::me().and_then(|p| p.MyPhysics().live()).and_then(|p| p.body().live()).map_or(0.0, |b| b.velocity().magnitude());
        format!("patches {patches:?} drawn {views} art {art} gliding {} speed {speed:.2} on ice {}", ON.get().is_some(), now::me().is_some_and(|p| on_ice(p.GetTruePosition())))
    };
}
