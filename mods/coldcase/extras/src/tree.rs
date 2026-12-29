//! The Christmas tree of the lobby (C# WinterTree): a bare tree at the back wall. Everybody who walks to it and waits a moment hangs his bauble
//! in his colour; once every player in the lobby has one, the star lights up. All of it follows the players every client sees anyway, so
//! nothing goes over the network.
use crate::{art, info, name, notice, rnd, Frame};
use cc_base::art::Drawn;
use cc_base::prelude::*;
use season::sdf::{self, Paint};
use std::collections::BTreeMap;

const REACH: f32 = 1.0;
const HOLD: f32 = 0.7;
/// Height of the star.
const TREE_H: f32 = 2.3;
/// At the back wall of the lobby, in the gap between the two rows of places the players appear on: clear of the crates, the laptop, the
/// wardrobe and the ramp, and out of reach of every one of those places (nobody hangs a bauble just by joining).
const SPOT: Vector2 = Vector2::new(0.05, 2.25);

struct Bauble { go: Gc<GameObject>, born: f32, grown: bool }
struct Tree { root: Gc<GameObject>, glow: Gc<SpriteRenderer>, star: Gc<SpriteRenderer> }
#[derive(Default)]
struct State {
    tree: Option<Tree>,
    baubles: BTreeMap<u8, Bauble>, holds: BTreeMap<u8, f32>, sparks: Vec<(Gc<GameObject>, f32)>,
    complete: Option<f32>, dark: bool, next_spark: f32,
}
static S: MainCell<RefCell<Option<State>>> = MainCell::new(RefCell::new(None));
fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut s = S.borrow_mut().take().unwrap_or_default();
    let r = f(&mut s);
    *S.borrow_mut() = Some(s);
    r
}
fn log(text: impl AsRef<str>) { info(format!("tree: {}", text.as_ref())) }

pub(crate) fn tick(f: &Frame) {
    with(|s| {
        if !(options::TREE.bool() && f.lobby && SEASON.host_has()) {
            if s.tree.is_some() || !s.baubles.is_empty() { remove(s); }
            return;
        }
        if !s.tree.as_ref().is_some_and(|t| t.root.alive()) { remove(s); build(s); }
        let mut present = Vec::new();
        for p in f.players() {
            if s.baubles.contains_key(&p.id) && p.alive { present.push(p.id); continue; }
            if now::data(p.p).is_none_or(|d| d.Disconnected()) { continue; }
            present.push(p.id);
            if s.baubles.contains_key(&p.id) { continue; }
            let near = p.at.distance(SPOT) <= REACH;
            let held = if near { s.holds.get(&p.id).copied().unwrap_or(0.0) + f.dt } else { 0.0 };
            s.holds.insert(p.id, held);
            if held >= HOLD { hang(s, p.p); }
        }
        // whoever left takes his bauble along
        s.baubles.retain(|id, b| {
            if present.contains(id) { return true; }
            if let Some(go) = b.go.live() { UObject::Destroy(go); }
            false
        });
        let all = present.len() >= 2 && present.iter().all(|id| s.baubles.contains_key(id));
        if all && s.complete.is_none() {
            s.complete = Some(f.now);
            log(format!("complete with {} baubles", s.baubles.len()));
            notice("<color=#FFD966>The tree is done. Merry Christmas!</color>");
        } else if !all {
            // a newcomer has not hung his yet
            s.complete = None;
        }
        animate(s, f.now);
    });
}

fn build(s: &mut State) {
    let root = GameObject::named("ColdCase_LobbyTree");
    root.set_layer(11);
    if let Some(l) = LobbyBehaviour::Instance().live() { root.transform().SetParent_Transform_Boolean(l.transform(), false); }
    // the trunk stands on the spot; the tree is sorted like a player standing there
    root.transform().set_position(v3(SPOT.x, SPOT.y + 0.05, (SPOT.y + 0.05) / 1000.0 + 0.0004));
    art::child(root.transform(), "tree", tree_sprite(), Vector3::ZERO);
    let glow = art::child(root.transform(), "glow", glow_sprite(), v3(0.0, TREE_H, 0.0003));
    glow.set_color(Color::new(1.0, 0.9, 0.5, 0.0));
    let star = art::child(root.transform(), "star", star_sprite(), v3(0.0, TREE_H, -0.0003));
    star.set_color(Color::new(0.55, 0.55, 0.5, 1.0));
    s.tree = Some(Tree { root: Gc::new(root), glow: Gc::new(glow), star: Gc::new(star) });
    s.dark = true;
    log(format!("stands at {:.2},{:.2}", SPOT.x, SPOT.y));
}
fn hang(s: &mut State, p: PlayerControl) {
    let id = p.PlayerId();
    let Some(root) = s.tree.as_ref().and_then(|t| t.root.live()) else { return };
    let slot = slot(id);
    let go = GameObject::named("bauble");
    go.set_layer(11);
    go.transform().SetParent_Transform_Boolean(root.transform(), false);
    go.transform().set_localPosition(v3(slot.x, slot.y, -0.0001 - id as f32 * 0.000001));
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(bauble_sprite());
    let color = now::data(p).and_then(|d| d.DefaultOutfit().some()).and_then(|o| Palette::PlayerColors().slice().get(o.ColorId().max(0) as usize).copied());
    if let Some(c) = color { r.set_color(c.into()); }
    art::child(go.transform(), "shine", shine_sprite(), v3(0.0, 0.0, -0.00005));
    s.baubles.insert(id, Bauble { go: Gc::new(go), born: engine::time(), grown: false });
    log(format!("{} ({id}) hangs a bauble", name(p)));
}
/// 24 places on the branches, spread so that the first players fill the tree from the bottom up.
fn slot(id: u8) -> Vector2 {
    // rows: height above the trunk foot, half width of the branches there, places
    const ROWS: [(f32, f32, usize); 4] = [(0.62, 0.62, 7), (1.05, 0.48, 7), (1.45, 0.36, 6), (1.82, 0.22, 4)];
    const PICK: [usize; 24] = [3, 10, 0, 6, 7, 13, 2, 4, 16, 8, 12, 1, 5, 18, 9, 11, 14, 20, 15, 17, 19, 21, 22, 23];
    let mut k = PICK[id as usize % 24];
    for (h, w, n) in ROWS {
        if k >= n { k -= n; continue; }
        return v2(crate::lerp(-w, w, k as f32 / (n - 1) as f32), h + if k & 1 == 0 { 0.0 } else { 0.07 });
    }
    v2(0.0, 1.0)
}
fn animate(s: &mut State, now: f32) {
    for b in s.baubles.values_mut() {
        if b.grown { continue; }
        let Some(go) = b.go.live() else { continue };
        let k = ((now - b.born) / 0.35).clamp(0.0, 1.0);
        let pop = if k < 1.0 { (k * std::f32::consts::PI).sin() * 0.35 + k } else { 1.0 };
        go.transform().set_localScale(Vector3::ONE * pop);
        b.grown = k >= 1.0;
    }
    let Some(t) = &s.tree else { return };
    let (Some(root), Some(glow), Some(star)) = (t.root.live(), t.glow.live(), t.star.live()) else { return };
    const OFF: Color = Color::new(0.55, 0.55, 0.5, 1.0);
    if let Some(at) = s.complete {
        s.dark = false;
        let k = ((now - at) / 0.8).clamp(0.0, 1.0);
        star.set_color(OFF.lerp(Color::new(1.0, 0.86, 0.25, 1.0), k));
        let pulse = 0.75 + 0.25 * (now * 3.0).sin();
        glow.set_color(Color::new(1.0, 0.9, 0.5, k * 0.8 * pulse));
        glow.transform().set_localScale(Vector3::ONE * (0.9 + 0.15 * (now * 3.0).sin()));
        if now >= s.next_spark {
            s.next_spark = now + 0.18;
            let y = 0.3 + rnd(0.0, 1.8);
            let w = (TREE_H - y) / TREE_H * 0.75;
            let spark = art::child(root.transform(), "spark", spark_sprite(), v3(rnd(-w, w), y, -0.0002));
            s.sparks.push((Gc::new(spark.gameObject()), now));
        }
    } else if !s.dark {
        s.dark = true;
        star.set_color(OFF);
        glow.set_color(Color::new(1.0, 0.9, 0.5, 0.0));
    }
    s.sparks.retain(|(go, born)| {
        let k = (now - born) / 0.7;
        let Some(go) = go.live() else { return false };
        if k >= 1.0 { UObject::Destroy(go); return false; }
        go.transform().set_localScale(Vector3::ONE * (k * std::f32::consts::PI).sin());
        true
    });
}
fn remove(s: &mut State) {
    if let Some(root) = s.tree.take().and_then(|t| t.root.live()) { UObject::Destroy(root); }
    s.baubles.clear();
    s.holds.clear();
    s.sparks.clear();
    s.complete = None;
}

// ---------------------------------------------------------------------------------------------- pictures

static TREE: Drawn = Drawn::new("lobby_tree.png", 1.63, (0.5, 0.005), paint_tree);
static BAUBLE: Drawn = Drawn::new("tree_bauble.png", 0.2, (0.5, 0.42), paint_bauble);
static STAR: Drawn = Drawn::new("tree_star.png", 0.44, (0.5, 0.44), paint_star);
fn tree_sprite() -> Sprite { TREE.get() }
fn bauble_sprite() -> Sprite { BAUBLE.get() }
fn star_sprite() -> Sprite { STAR.get() }
fn paint_tree() -> Sprite {
    const LINE: Color = Color::rgb(0.07, 0.16, 0.10);
    const GREEN: Color = Color::rgb(0.20, 0.52, 0.30);
    const DARK: Color = Color::rgb(0.14, 0.40, 0.23);
    let mut c = Paint::new(1.8, TREE_H, 160.0, 0.9, 0.12);
    c.shape(|x, y| sdf::slab(x, y, 0.0, 0.1, (0.13, 0.18), 0.03), Color::rgb(0.45, 0.28, 0.15), Color::rgb(0.18, 0.1, 0.05), 0.02);
    // three tiers, the lower ones wider; each with a darker right side and a line of snow on its branches
    for (b, top, w) in [(0.25f32, 1.25f32, 0.8f32), (0.78, 1.70, 0.62), (1.25, 2.12, 0.45)] {
        let tri = move |x: f32, y: f32| sdf::tri(x, y, (-w, b + 0.05), (w, b + 0.05), (0.0, top)).min(sdf::ellipse(x, y, 0.0, b + 0.05, w * 0.98, 0.09));
        c.shape(tri, GREEN, LINE, 0.022);
        c.fill(|x, y| (tri(x, y) + 0.025).max(-x), DARK, 0.0);
        c.fill(|x, y| sdf::ellipse(x, y, 0.0, b + 0.06, w * 0.9, 0.075).max(-tri(x, y) - 0.1), Color::new(0.95, 0.98, 1.0, 0.95), 0.01);
    }
    c.sprite()
}
fn paint_bauble() -> Sprite {
    let mut c = Paint::new(0.24, 0.26, 300.0, 0.12, 0.11);
    c.shape(|x, y| sdf::slab(x, y, 0.0, 0.105, (0.03, 0.022), 0.008), Color::new(0.8, 0.8, 0.8, 1.0), Color::new(0.15, 0.15, 0.15, 1.0), 0.008);
    c.shape(|x, y| sdf::circle(x, y, 0.0, 0.0, 0.095), Color::WHITE, Color::rgb(0.12, 0.12, 0.16), 0.016);
    c.sprite()
}
fn shine_sprite() -> Sprite {
    art::made("cc_tree_shine", || {
        let mut c = Paint::new(0.24, 0.26, 300.0, 0.12, 0.11);
        c.fill(|x, y| sdf::ellipse(x, y, -0.03, 0.035, 0.028, 0.02), Color::new(1.0, 1.0, 1.0, 0.85), 0.006);
        c.sprite()
    })
}
fn paint_star() -> Sprite {
    let mut c = Paint::new(0.46, 0.46, 260.0, 0.23, 0.2);
    let star = |x: f32, y: f32| (0..5).fold(sdf::circle(x, y, 0.0, 0.0, 0.085), |d, i| {
        let a = std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 5.0;
        let tip = (a.cos() * 0.2, a.sin() * 0.2);
        let side = |off: f32| ((a + off).cos() * 0.08, (a + off).sin() * 0.08);
        d.min(sdf::tri(x, y, side(std::f32::consts::PI / 5.0), tip, side(-std::f32::consts::PI / 5.0)))
    });
    c.shape(star, Color::WHITE, Color::rgb(0.35, 0.25, 0.05), 0.018);
    c.sprite()
}
fn glow_sprite() -> Sprite {
    art::made("cc_tree_glow", || {
        let mut c = Paint::new(1.2, 1.2, 100.0, 0.6, 0.6);
        c.fill(|x, y| sdf::circle(x, y, 0.0, 0.0, 0.12), Color::new(1.0, 1.0, 1.0, 0.9), 0.45);
        c.sprite()
    })
}
fn spark_sprite() -> Sprite {
    art::made("cc_tree_spark", || {
        let mut c = Paint::new(0.16, 0.16, 300.0, 0.08, 0.08);
        c.fill(|x, y| sdf::slab(x, y, 0.0, 0.0, (0.07, 0.012), 0.01).min(sdf::slab(x, y, 0.0, 0.0, (0.012, 0.07), 0.01)), Color::new(1.0, 0.97, 0.75, 1.0), 0.0);
        c.sprite()
    })
}

il2::on_test! {
    // cxtree: what hangs
    "cxtree" => |_| {
        let b = S.borrow();
        let Some(s) = b.as_ref() else { return "no tree".into() };
        format!("standing {} baubles {:?} complete {} sparks {}", s.tree.as_ref().is_some_and(|t| t.root.alive()), s.baubles.keys().collect::<Vec<_>>(), s.complete.is_some(), s.sparks.len())
    };
}
