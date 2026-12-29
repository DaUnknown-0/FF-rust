//! The boots of St. Nicholas: in the first round everybody finds his own beside him. Standing at it for a moment opens it, the host draws what is
//! inside, and the effect runs like that of a cookie (`ports::boot_gift`). With the first meeting they are gone.
use cc_base::ports::BootGift;
use cc_base::prelude::*;
use season::{sdf, spots};
use std::collections::{BTreeMap, BTreeSet};

/// A guest has opened his: no content, the sender is the owner.
const SUB_OPEN: u8 = 54;
const REACH: f32 = 0.5;
const HOLD: f32 = 0.6;
const AWAY: f32 = 0.85;
/// So long after the start boots are still put down for those who arrive later.
const LATE: f32 = 40.0;
const LINE: Color = Color::rgb(0.17, 0.09, 0.05);

struct Boot { at: Vector2, go: Gc<GameObject>, picture: Gc<SpriteRenderer>, arrow: Gc<Transform>, open: Cell<bool> }
#[derive(Default)]
struct State { boots: BTreeMap<u8, std::rc::Rc<Boot>>, opened: BTreeSet<u8>, started: Option<f32>, over: bool, can_move: Option<f32>, hold: f32, grown: f32, asked: Option<f32>, next: Option<BootGift> }
static S: MainCell<RefCell<Option<State>>> = MainCell::new(RefCell::new(None));
fn with<R>(f: impl FnOnce(&mut State) -> R) -> R { f(S.borrow_mut().get_or_insert_default()) }

pub fn start() { module().on(SUB_OPEN, |_, _, from| host_open(from)); }
pub fn wanted() -> bool { options::BOOTS.bool() && (now::free_play() || SEASON.host_has()) }
fn remove() { let old = with(|s| { s.hold = 0.0; s.grown = 0.0; core::mem::take(&mut s.boots) }); for b in old.into_values() { if b.go.alive() { UObject::Destroy(*b.go); } } }

every_frame! { TICK; {
    if !season::place::in_round() {
        if with(|s| s.started.is_some() || s.over || !s.boots.is_empty() || !s.opened.is_empty() || s.can_move.is_some()) { remove(); let next = with(|s| s.next); *S.borrow_mut() = Some(State { next, ..State::default() }); }
        return;
    }
    if with(|s| s.over) || !wanted() { if with(|s| !s.boots.is_empty()) { remove(); } return; }
    if now::meeting() { with(|s| s.over = true); return remove(); }
    let Some(me) = now::me() else { return };
    let time = engine::time();
    let Some(begun) = with(|s| s.started) else {
        if !me.CanMove() { with(|s| s.can_move = None); return; }
        let since = with(|s| *s.can_move.get_or_insert(time));
        if time - since >= 0.4 { with(|s| s.started = Some(time)); }
        return;
    };
    if time - begun < LATE {
        for p in now::players().into_iter().filter(|p| common::net::alive(*p) && !with(|s| s.boots.contains_key(&p.PlayerId())) && !choosing(*p)) { place(p, p.same(me)); }
    }
    let Some(own) = with(|s| s.boots.get(&me.PlayerId()).cloned()).filter(|b| !b.open.get() && b.go.alive()) else { return };
    let near = (me.GetTruePosition() - own.at).magnitude();
    if near < 6.0 { stay(); }
    let stands = !now::i_am_dead() && near <= REACH && me.CanMove();
    let (hold, old) = with(|s| { s.hold = if stands { s.hold + engine::delta_time() } else { 0.0 }; let k = (s.hold / HOLD).min(1.0); (k, core::mem::replace(&mut s.grown, k)) });
    if hold != old { let s = 1.0 + 0.16 * hold; own.go.transform().set_localScale(v3(s, s, s)); }
    if own.arrow.alive() { own.arrow.set_localPosition(v3(0.0, 0.62 + 0.05 * (time * 4.0).sin(), -0.0002)); }
    if hold >= 1.0 && with(|s| s.asked.is_none_or(|a| time - a > 3.0)) {
        with(|s| s.asked = Some(time));
        if now::am_host() || now::free_play() { host_open(me); } else { module().send(SUB_OPEN, |_| ()); }
    }
} }
/// He is still picking where he lands (Airship), or waits there.
fn choosing(p: PlayerControl) -> bool { p.AmOwner() && Minigame::Instance().live().is_some_and(|m| m.is::<SpawnInMinigame>()) || (p.transform().position().xy() - v2(-25.0, 40.0)).magnitude() < 3.0 }

/// Away from the place where all begin, where nothing stands in the way.
fn place(p: PlayerControl, own: bool) {
    let feet = p.GetTruePosition();
    let out = ShipStatus::Instance().live().map_or(Vector2::ZERO, |s| feet - s.InitialSpawnCenter());
    let dir = if out.magnitude() > 0.1 { out / out.magnitude() } else { v2(0.0, -1.0) };
    let taken: Vec<Vector2> = with(|s| s.boots.values().map(|b| b.at).collect());
    let at = [0f32, 50.0, -50.0, 100.0, -100.0, 150.0, -150.0, 180.0].into_iter().map(|a| { let (s, c) = a.to_radians().sin_cos(); feet + v2(dir.x * c - dir.y * s, dir.x * s + dir.y * c) * AWAY })
        .find(|c| !spots::blocked(*c, 0.22) && spots::clear(feet, *c) && !taken.iter().any(|t| (*t - *c).magnitude() < 0.45)).unwrap_or(feet + v2(0.45, -0.05));
    let make = |name: &str, parent: Option<Transform>, at: Vector3, s: Sprite| {
        let go = GameObject::named(name);
        go.set_layer(11);
        match parent { Some(t) => { go.transform().SetParent_Transform_Boolean(t, false); go.transform().set_localPosition(at) } None => go.transform().set_position(at) }
        let r = go.add::<SpriteRenderer>();
        r.set_sprite(s);
        r
    };
    let picture = make("ColdCase_Boot", None, v3(at.x, at.y, at.y / 1000.0 + 0.0001), picture("boot_full", 0.6));
    let tag = make("tag", Some(picture.transform()), v3(-0.016, 0.26, -0.0001), tag());
    tag.set_color(now::data(p).and_then(|d| d.DefaultOutfit().some()).and_then(|o| Palette::PlayerColors().slice().get(o.ColorId().max(0) as usize).copied()).map_or(Color::WHITE, Color::from));
    let arrow = if own { Gc::new(make("mark", Some(picture.transform()), v3(0.0, 0.62, -0.0002), arrow()).transform()) } else { Gc::default() };
    let b = Boot { at, go: Gc::new(picture.gameObject()), picture: Gc::new(picture), arrow, open: Cell::new(false) };
    with(|s| s.boots.insert(p.PlayerId(), std::rc::Rc::new(b)));
}
fn host_open(p: PlayerControl) {
    if !now::am_host() && !now::free_play() || !wanted() || with(|s| s.over) || now::meeting() || !common::net::alive(p) || !with(|s| s.opened.insert(p.PlayerId())) { return; }
    let luck = Random::value();
    let gift = with(|s| s.next.take()).unwrap_or(if luck < 0.35 { BootGift::CinnamonStick } else if luck < 0.65 { BootGift::PeekAPop } else { BootGift::Rod });
    SEASON.info(format!("[ColdCase/Extras] boot of player {}: {gift:?}", p.PlayerId()));
    ports::boot_gift(p, gift);
}
/// The gift has been resolved: on every client.
pub fn opened(player: u8) {
    let Some(b) = with(|s| s.boots.get(&player).cloned()).filter(|b| !b.open.replace(true)) else { return };
    if b.picture.alive() { b.picture.set_sprite(picture("boot_empty", 0.6)); }
    if b.go.alive() { b.go.transform().set_localScale(Vector3::ONE); }
    if b.arrow.alive() { UObject::Destroy(b.arrow.gameObject()); }
}
pub fn card(rod: bool) -> Sprite { picture(if rod { "boot_rod" } else { "boot_gift" }, 0.5) }
fn picture(file: &str, width: f32) -> Sprite { SEASON.sprite(&format!("cookies.{file}.png"), width, v2(0.5, 0.09)) }
fn tag() -> Sprite {
    SEASON.made("cc_boot_tag", || { let mut c = sdf::Paint::new(0.16, 0.16, 400.0, 0.08, 0.08); c.shape(|x, y| sdf::circle(x, y, 0.0, 0.0, 0.062), Color::WHITE, LINE, 0.018); Some(c.sprite()) })
}
fn arrow() -> Sprite {
    SEASON.made("cc_boot_mark", || { let mut c = sdf::Paint::new(0.3, 0.26, 300.0, 0.15, 0.13); c.shape(|x, y| sdf::tri(x, y, (-0.1, 0.08), (0.1, 0.08), (0.0, -0.09)) - 0.02, Color::WHITE, LINE, 0.024); Some(c.sprite()) })
}
il2::on_test! {
    // boots: whose stand where; boots next gift|peek|rod; boots stand: this player goes to his own
    "boots" => |a| {
        match (a.first().copied(), a.get(1).copied()) {
            (Some("next"), g) => { let g = match g { Some("gift") => BootGift::CinnamonStick, Some("peek") => BootGift::PeekAPop, _ => BootGift::Rod }; with(|s| s.next = Some(g)); }
            (Some("stand"), _) => { let at = now::me().and_then(|m| with(|s| s.boots.get(&m.PlayerId()).map(|b| b.at)).map(|at| (m, at))); if let Some((m, at)) = at { let off = m.transform().position().xy() - m.GetTruePosition(); m.NetTransform().SnapTo(at + off); } }
            _ => (),
        }
        with(|s| format!("wanted {} started {} over {} opened {:?} {}", wanted(), s.started.is_some(), s.over, s.opened, s.boots.iter().map(|(p, b)| format!("{p}:{:.1},{:.1}{}", b.at.x, b.at.y, if b.open.get() { " open" } else { "" })).collect::<Vec<_>>().join(" ")))
    };
}
