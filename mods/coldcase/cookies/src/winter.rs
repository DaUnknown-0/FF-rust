//! The effects only the Christmas box has (C# CookieWinter): the snowman disguise, the snowballs in the pocket, Frost Breath, Thin Ice,
//! the avalanche and the frozen pole. Hot Chocolate and the Naughty List are answered in `lib.rs`.
use crate::BOX;
use cc_base::art::Drawn;
use cc_base::prelude::*;
use season::sdf;
use season::treats::{Active, Fx, Treats};
use std::collections::{BTreeMap, BTreeSet};

/// Sub bytes on the module of Cold Case (C# SubFreeze 15 and SubSnowHit 16, on top of 40).
const SUB_FREEZE: u8 = 55;
const SUB_SNOW_HIT: u8 = 56;
const CAUSE_BREATH: u8 = 0;
const CAUSE_ICE: u8 = 1;
const TOUCH: f32 = 0.65;
const DISGUISE_AFTER: f32 = 2.0;
const ICE_AFTER: f32 = 3.0;
const SNOW_SLOW: f32 = 3.0;
const POLE_TIME: f32 = 4.0;
const AVALANCHE_AT: [f32; 3] = [5.0, 15.0, 25.0];
const AVALANCHE_FALL: f32 = 0.7;
const AVALANCHE_SLOW_TIME: f32 = 2.0;
const AVALANCHE_LENGTH: f32 = 30.0;

#[derive(Default)]
struct State {
    slow_until: BTreeMap<u8, f32>,
    snowmen: BTreeMap<u8, Gc<GameObject>>,
    ice: BTreeMap<u8, Gc<GameObject>>,
    next_puff: f32,
    ice_warned: f32,
}
static S: MainCell<RefCell<State>> = MainCell::new(RefCell::new(State { slow_until: BTreeMap::new(), snowmen: BTreeMap::new(), ice: BTreeMap::new(), next_puff: 0.0, ice_warned: 0.0 }));
fn with<R>(f: impl FnOnce(&mut State) -> R) -> R { f(&mut S.borrow_mut()) }

fn info(text: String) { SEASON.info(format!("[ColdCase/Cookies] {text}")) }
fn me_is(p: PlayerControl) -> bool { now::me().is_some_and(|m| m.same(p)) }
fn alive(p: PlayerControl) -> bool { common::net::alive(p) }

pub(crate) fn open() {
    module().on(SUB_FREEZE, on_freeze);
    module().on(SUB_SNOW_HIT, on_snow_hit);
}

pub(crate) fn on_start(t: &'static Treats, p: PlayerControl, a: Active) {
    match a.fx {
        Fx::SnowballPocket => {
            t.edit(a.id, |a| a.count = 3);
            if me_is(p) { t.hint(say("Rechtsklick wirft einen Schneeball (3)", "Right-click throws a snowball (3)"), true); }
        }
        Fx::SnowmanDisguise => {
            let at = p.GetTruePosition();
            t.edit(a.id, |a| { a.still = 0.0; a.last = (at.x, at.y); });
        }
        Fx::ThinIce => t.edit(a.id, |a| a.still = 0.0),
        Fx::Avalanche => t.edit(a.id, |a| a.count = 0),
        _ => {}
    }
}
pub(crate) fn on_end(a: &Active) { if a.fx == Fx::SnowmanDisguise { undisguise(a.owner); } }

pub(crate) fn slow(player: u8) -> f32 { with(|s| if s.slow_until.get(&player).is_some_and(|t| engine::time() < *t) { 0.7 } else { 1.0 }) }
pub(crate) fn avalanche_slow(t: &'static Treats, player: u8) -> bool {
    t.running_of(player).iter().any(|a| a.fx == Fx::Avalanche && { let e = AVALANCHE_LENGTH - a.left; AVALANCHE_AT.iter().any(|at| e >= *at && e < at + AVALANCHE_SLOW_TIME) })
}

// ------------------------------------------------------------------------------------------------ the snowballs

pub(crate) fn may_throw(p: PlayerControl) -> bool { alive(p) && !p.inVent() && BOX.get(p.PlayerId(), Fx::SnowballPocket).is_some_and(|a| a.count > 0) }
pub(crate) fn use_ball(player: u8) -> bool {
    let Some(a) = BOX.get(player, Fx::SnowballPocket).filter(|a| a.count > 0) else { return false };
    BOX.edit(a.id, |a| a.count -= 1);
    if a.count <= 1 { BOX.end(a.id, "pocket empty"); }
    true
}
pub(crate) fn ball_hit(hit: PlayerControl) {
    let mine = me_is(hit);
    if !mine && !now::free_play() { return; }
    snow_hit(hit.PlayerId());
    if mine { module().send(SUB_SNOW_HIT, |_| ()); }
}
fn snow_hit(player: u8) {
    let until = engine::time() + SNOW_SLOW;
    with(|s| s.slow_until.insert(player, until));
    ports::whiten(player, SNOW_SLOW);
}
fn on_snow_hit(_: u8, _: MessageReader, from: PlayerControl) {
    if !from.alive() || !BOX.running() || !season::place::in_round() || now::meeting_or_exile() || !alive(from) { return; }
    snow_hit(from.PlayerId());
}

// ------------------------------------------------------------------------------------------------ freezing

fn request_freeze(target: PlayerControl, cause: u8) {
    let Some(me) = now::me() else { return };
    let id = target.PlayerId();
    module().send(SUB_FREEZE, |w| { w.Write_Byte(id); w.Write_Byte(cause); });
    apply_freeze(me, target, cause);
}
fn apply_freeze(from: PlayerControl, target: PlayerControl, cause: u8) {
    if !from.alive() || !target.alive() || !alive(target) { return; }
    let (f, to) = (from.PlayerId(), target.PlayerId());
    match cause {
        CAUSE_BREATH => {
            let Some(a) = BOX.get(f, Fx::FrostBreath).filter(|_| f != to) else { return };
            BOX.end(a.id, "breath used");
        }
        CAUSE_ICE => {
            let Some(a) = BOX.get(f, Fx::ThinIce).filter(|_| f == to) else { return };
            BOX.edit(a.id, |a| a.still = 0.0);
        }
        _ => return,
    }
    freeze(target, 3.0);
    info(format!("{} froze {} ({}).", common::people::name(from), common::people::name(target), if cause == CAUSE_BREATH { "Frost Breath" } else { "Thin Ice" }));
}
fn freeze(target: PlayerControl, seconds: f32) {
    BOX.give(target, Fx::BrainFreeze, seconds);
    if me_is(target) {
        let _ = guard(|| if let Some(m) = Minigame::Instance().live() { if m.MyNormTask().alive() { m.ForceClose(); } });
    }
}
fn on_freeze(_: u8, r: MessageReader, from: PlayerControl) {
    let (tid, cause) = (r.ReadByte(), r.ReadByte());
    if !from.alive() || !season::place::in_round() || now::meeting_or_exile() || !alive(from) { return; }
    let Some(target) = now::player(tid) else { return };
    if cause == CAUSE_BREATH && (from.GetTruePosition() - target.GetTruePosition()).magnitude() > 3.0 { return; }
    apply_freeze(from, target, cause);
}
fn pole(p: PlayerControl, want_imp: bool) {
    if !p.alive() || !BOX.busy_any() { return; }
    let Some(a) = BOX.get(p.PlayerId(), Fx::FrozenPole).filter(|a| a.imp == want_imp && alive(p)) else { return };
    BOX.end(a.id, "stuck to the pole");
    freeze(p, POLE_TIME);
    if me_is(p) { BOX.hint(say("Festgefroren!", "Frozen to the spot!"), true); }
}
patch! { TASK_DONE = PlayerControl::M_CompleteTask, (this: PlayerControl, idx: u32); when { season::treats::any_open() } postfix { let _ = idx; pole(this, false); } }
patch! { KILL_DONE = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); when { season::treats::any_open() } postfix {
    if this.alive() && target.alive() && this.PlayerId() != target.PlayerId() && now::data(target).is_some_and(|d| d.IsDead()) { pole(this, true); }
} }

// ------------------------------------------------------------------------------------------------ every frame

pub(crate) fn tick(t: &'static Treats, meeting: bool, dt: f32) {
    if meeting { return clear(); }
    let now = engine::time();
    with(|s| s.slow_until.retain(|_, until| now < *until));
    if !t.busy_any() && with(|s| s.snowmen.is_empty() && s.ice.is_empty()) { return; }
    let puff = with(|s| now >= s.next_puff);
    let (mut snowmen, mut ice) = (BTreeSet::new(), BTreeSet::new());
    for p in now::players().into_iter().filter(|p| alive(*p)) {
        let id = p.PlayerId();
        let local = me_is(p);
        for a in t.running_of(id) {
            match a.fx {
                Fx::BrainFreeze => { ice.insert(id); }
                Fx::SnowmanDisguise => {
                    let at = p.GetTruePosition();
                    let moved = p.inVent() || (at - v2(a.last.0, a.last.1)).sqr_magnitude() > 0.0009;
                    let still = if moved { 0.0 } else { a.still + dt };
                    t.edit(a.id, |a| { if moved { a.last = (at.x, at.y); } a.still = still; });
                    // without a picture of a snowman nobody is hidden
                    if still >= DISGUISE_AFTER && ports::snowman().alive() { snowmen.insert(id); }
                }
                Fx::FrostBreath => {
                    if puff {
                        let flipped = p.cosmetics().live().is_some_and(|c| c.FlipX());
                        let at = p.transform().position().xy() + v2(if flipped { -0.42 } else { 0.42 }, 0.12);
                        ports::puff(at, 3, Color::new(0.55, 0.86, 1.0, 1.0), 0.7, 2.2);
                    }
                    if !local || p.inVent() { continue; }
                    let me = p.GetTruePosition();
                    let near = now::players().into_iter().filter(|o| !o.same(p) && alive(*o) && !o.inVent())
                        .map(|o| (o, (o.GetTruePosition() - me).magnitude())).filter(|o| o.1 <= TOUCH).min_by(|a, b| a.1.total_cmp(&b.1));
                    if let Some((o, _)) = near { request_freeze(o, CAUSE_BREATH); }
                }
                Fx::ThinIce => {
                    if !local { continue; }
                    let still = guard(|| p.MyPhysics().body().velocity().sqr_magnitude() < 0.01 && !p.inVent()).unwrap_or(false);
                    if !still || t.has(id, Fx::BrainFreeze) { t.edit(a.id, |a| a.still = 0.0); continue; }
                    let s = a.still + dt;
                    t.edit(a.id, |a| a.still = s);
                    if s >= ICE_AFTER - 1.1 && with(|x| now - x.ice_warned > 2.5) {
                        with(|x| x.ice_warned = now);
                        t.hint(say("Das Eis knackt ...", "The ice is cracking ..."), true);
                    }
                    if s >= ICE_AFTER { t.edit(a.id, |a| a.still = 0.0); request_freeze(p, CAUSE_ICE); }
                }
                Fx::Avalanche => {
                    let e = AVALANCHE_LENGTH - a.left;
                    let n = a.count as usize;
                    if n < AVALANCHE_AT.len() && e >= AVALANCHE_AT[n] - AVALANCHE_FALL {
                        ports::drop_snow(p, (AVALANCHE_AT[n] - e).max(0.15), AVALANCHE_SLOW_TIME);
                        t.edit(a.id, |a| a.count += 1);
                    }
                }
                _ => {}
            }
        }
    }
    if puff { with(|s| s.next_puff = now + 0.25); }
    sync_snowmen(&snowmen);
    sync_ice(&ice);
}

fn layer(parent: Transform, sprite: Sprite, color: Color, z: f32) {
    let go = GameObject::named("s");
    go.set_layer(11);
    go.transform().SetParent_Transform_Boolean(parent, false);
    go.transform().set_localPosition(v3(0.0, 0.0, z));
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(sprite);
    r.set_color(color);
}
fn sync_snowmen(want: &BTreeSet<u8>) {
    let gone: Vec<u8> = with(|s| s.snowmen.keys().copied().filter(|id| !want.contains(id)).collect());
    for id in gone { undisguise(id); }
    for id in want {
        let Some(p) = now::player(*id) else { continue };
        let go = with(|s| s.snowmen.get(id).and_then(|g| g.live())).unwrap_or_else(|| {
            let go = GameObject::named("ColdCase_DisguiseSnowman");
            go.set_layer(11);
            layer(go.transform(), ports::snowman(), Color::WHITE, 0.0);
            layer(go.transform(), ports::snowman_scarf(), Color::new(0.42, 0.5, 0.56, 1.0), -0.0001);
            go.transform().set_localScale(v3(0.82, 0.82, 1.0));
            with(|s| s.snowmen.insert(*id, Gc::new(go)));
            go
        });
        let feet = p.GetTruePosition();
        go.transform().set_position(v3(feet.x, feet.y - 0.1, feet.y / 1000.0));
        let _ = guard(|| if p.Visible() { p.set_Visible(false) });
    }
}
fn undisguise(id: u8) {
    let Some(go) = with(|s| s.snowmen.remove(&id)) else { return };
    if let Some(g) = go.live() { UObject::Destroy(g); }
    if let Some(p) = now::player(id) {
        let _ = guard(|| if now::data(p).is_some_and(|d| !d.IsDead()) && !p.inVent() { p.set_Visible(true) });
    }
}

static ICE: Drawn = Drawn::new("ice_block.png", 1.04, (0.5, 0.03), paint_ice);
/// The block of ice, painted while the package is not here.
fn paint_ice() -> Sprite {
    let mut p = sdf::Paint::new(1.1, 1.4, 200.0, 0.55, 0.06);
    let block = |x: f32, y: f32| sdf::slab(x, y, 0.0, 0.62, (0.44, 0.6), 0.12);
    p.fill(block, Color::new(0.66, 0.86, 1.0, 0.42), 0.0);
    p.fill(move |x, y| block(x, y).max(-(block(x, y) + 0.035)), Color::new(0.9, 0.97, 1.0, 0.9), 0.0);
    p.fill(|x, y| sdf::capsule(x, y, (-0.24, 0.95), (-0.08, 1.08), 0.022), Color::new(1.0, 1.0, 1.0, 0.75), 0.0);
    p.fill(|x, y| sdf::capsule(x, y, (-0.27, 0.7), (-0.02, 0.92), 0.014), Color::new(1.0, 1.0, 1.0, 0.55), 0.0);
    p.sprite()
}
fn sync_ice(want: &BTreeSet<u8>) {
    let gone: Vec<Gc<GameObject>> = with(|s| {
        let l: Vec<u8> = s.ice.keys().copied().filter(|id| !want.contains(id)).collect();
        l.into_iter().filter_map(|id| s.ice.remove(&id)).collect()
    });
    for g in gone { if let Some(g) = g.live() { UObject::Destroy(g); } }
    for id in want {
        let Some(p) = now::player(*id) else { continue };
        let go = with(|s| s.ice.get(id).and_then(|g| g.live())).unwrap_or_else(|| {
            let go = GameObject::named("ColdCase_Ice");
            go.set_layer(11);
            go.add::<SpriteRenderer>().set_sprite(ICE.get());
            with(|s| s.ice.insert(*id, Gc::new(go)));
            go
        });
        let feet = p.GetTruePosition();
        go.transform().set_position(v3(feet.x, feet.y - 0.12, p.transform().position().z - 0.0005));
    }
}
pub(crate) fn clear() {
    let ids: Vec<u8> = with(|s| s.snowmen.keys().copied().collect());
    for id in ids { undisguise(id); }
    let ice: Vec<Gc<GameObject>> = with(|s| { s.slow_until.clear(); std::mem::take(&mut s.ice).into_values().collect() });
    for g in ice { if let Some(g) = g.live() { UObject::Destroy(g); } }
}
