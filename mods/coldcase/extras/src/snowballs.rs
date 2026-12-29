//! Snowballs (C# WinterSnowballs): in the lobby (right click throws one at the pointer), in a round out of a snow pile (cc-cookies), and the
//! one of the Avalanche Cookie out of the sky (`drop_snow`). The network only carries the throw; flight and hits every client computes alike
//! from the real positions, so a hit looks the same everywhere. A hit does nothing but leave snow on the figure for three seconds and count
//! for the titles; in a round it also pins down (`ports::ball_hit`, decided by the host).
use crate::{art, info, lerp, rnd, rndi, Frame};
use cc_base::art::Drawn;
use cc_base::prelude::*;
use season::sdf::{self, Paint};
use std::collections::BTreeMap;

const SNOWBALL: u8 = 10;
const RANGE: f32 = 7.0;
const COOLDOWN: f32 = 0.55;
const SPEED: f32 = 8.5;
const HIT_RADIUS: f32 = 0.42;
const WHITE_TIME: f32 = 3.0;
/// Against spam from over the network.
const MOST_PER_THROWER: usize = 4;
const LINE: Color = Color::rgb(0.10, 0.13, 0.20);
const SNOW: Color = Color::rgb(0.96, 0.98, 1.0);

struct Ball { root: Gc<GameObject>, pic: Gc<Transform>, shadow: Gc<SpriteRenderer>, thrower: u8, from: Vector2, to: Vector2, t: f32, life: f32, arc: f32 }
/// A loose flake of the burst on impact, or the print left on the floor.
struct Bit { r: Gc<SpriteRenderer>, vel: Vector2, t: f32, life: f32, size: f32, flat: bool, drift: bool, tint: Color }
struct Lump { until: f32, big: bool, snow: Gc<SpriteRenderer> }
/// The Avalanche Cookie: a ball of snow that falls on one head.
struct Drop { root: Gc<GameObject>, pic: Gc<Transform>, shadow: Gc<SpriteRenderer>, target: u8, age: f32, life: f32, white: f32 }
#[derive(Default)]
struct State { balls: Vec<Ball>, bits: Vec<Bit>, drops: Vec<Drop>, lumps: BTreeMap<u8, Lump>, next: f32, hint: bool, thrown: u32, hits: u32, sounds: Option<Sounds> }
static S: MainCell<RefCell<Option<State>>> = MainCell::new(RefCell::new(None));
fn with<R>(f: impl FnOnce(&mut State) -> R) -> R { f(S.borrow_mut().get_or_insert_default()) }

fn lobby_mode(lobby: bool) -> bool { options::LOBBY_SNOWBALLS.bool() && lobby && SEASON.host_has() }
fn round_mode() -> bool { ports::cookies_running() && season::place::in_round() && !now::meeting_or_exile() }

pub(crate) fn start() {
    module().on(SNOWBALL, |_, r, sender| {
        let to = v2(r.ReadSingle(), r.ReadSingle());
        if !to.x.is_finite() || !to.y.is_finite() || !sender.alive() { return; }
        if lobby_mode(now::me().is_some() && !now::ship() && now::lobby()) { return spawn(sender, to); }
        // in a round the ball comes out of the host's count (a snow pile)
        if round_mode() && ports::use_ball(sender.PlayerId()) { spawn(sender, to); }
    });
}

pub(crate) fn tick(f: &Frame) {
    let lobby = lobby_mode(f.lobby);
    let round = !lobby && f.round && !f.meeting && ports::cookies_running();
    if !lobby && !round {
        if with(|s| !s.balls.is_empty() || !s.bits.is_empty() || !s.lumps.is_empty() || !s.drops.is_empty()) { clear(); }
        return;
    }
    let Some(me) = f.me else { return };
    load_sounds();
    if lobby && !with(|s| std::mem::replace(&mut s.hint, true)) {
        crate::notice(say("Schneeballschlacht: Rechtsklick wirft einen Schneeball.", "Snowball fight: right-click throws a snowball."));
    }
    if Input::GetMouseButtonDown(1) && f.now >= with(|s| s.next) && can_throw() {
        if let Some(cam) = Camera::main().live() {
            let target = cam.ScreenToWorldPoint(Input::mousePosition()).xy();
            if lobby { throw(me, target, f.now); } else { throw_in_round(f, me, target); }
        }
    }
    fly(f, round);
    drops(f);
    bits(f);
    whiten_figures(f);
}

fn throw(me: PlayerControl, target: Vector2, now: f32) {
    with(|s| s.next = now + COOLDOWN);
    spawn(me, target);
    module().send(SNOWBALL, |w| { w.Write_Single(target.x); w.Write_Single(target.y); });
}
/// In a round a ball comes out of the pile: whoever has none, throws none.
fn throw_in_round(f: &Frame, me: PlayerControl, target: Vector2) {
    if !ports::may_throw(me) || v2(me.transform().position().x, me.transform().position().y + 0.15).distance(target) < 0.3 { return; }
    throw(me, target, f.now);
    ports::use_ball(me.PlayerId());
}
fn can_throw() -> bool {
    now::me().and_then(now::data).is_some()
        && Minigame::Instance().live().is_none()
        && !now::hud().and_then(|h| h.Chat().live()).is_some_and(|c| c.IsOpenOrOpening())
        && UObject::find::<GameSettingMenu>(false).live().is_none()
        && UObject::find::<PlayerCustomizationMenu>(false).live().is_none()
}

fn spawn(thrower: PlayerControl, mut to: Vector2) {
    let id = thrower.PlayerId();
    if with(|s| s.balls.iter().filter(|b| b.thrower == id).count()) >= MOST_PER_THROWER { return; }
    let p = thrower.transform().position();
    let from = v2(p.x, p.y + 0.15);
    let d = to.distance(from);
    if d < 0.3 { return; }
    if d > RANGE { to = from + (to - from) * (RANGE / d); }
    let d = from.distance(to);
    let root = GameObject::named("ColdCase_Snowball");
    root.set_layer(11);
    let shadow = art::child(root.transform(), "shadow", shadow_sprite(), Vector3::ZERO);
    shadow.set_color(Color::new(0.0, 0.0, 0.0, 0.3));
    let pic = art::child(root.transform(), "ball", ball_sprite(), Vector3::ZERO);
    let ball = Ball { root: Gc::new(root), pic: Gc::new(pic.transform()), shadow: Gc::new(shadow), thrower: id, from, to, t: 0.0, life: (d / SPEED).clamp(0.25, 0.95), arc: 0.45 + 0.13 * d };
    place(&ball, 0.0);
    with(|s| { s.balls.push(ball); s.thrown += 1; });
    throw_sound(from);
}
/// The height above the floor: up and back down, starting at the hand.
fn height(b: &Ball, k: f32) -> f32 { (k * std::f32::consts::PI).sin() * b.arc + 0.35 * (1.0 - k) }
fn ground(b: &Ball, k: f32) -> Vector2 { Vector2::lerp(b.from, b.to, k) }
fn place(b: &Ball, k: f32) {
    let g = ground(b, k);
    let h = height(b, k);
    if let Some(shadow) = b.shadow.live() {
        let t = shadow.transform();
        t.set_position(v3(g.x, g.y - 0.3, g.y / 1000.0 + 0.0005));
        let s = lerp(1.0, 0.6, (h / 1.4).clamp(0.0, 1.0));
        t.set_localScale(v3(s, s, 1.0));
    }
    if let Some(pic) = b.pic.live() {
        pic.set_position(v3(g.x, g.y + h, -1.0));
        pic.set_localEulerAngles(v3(0.0, 0.0, b.t * 420.0));
    }
}

fn fly(f: &Frame, round: bool) {
    // out of the cell while a hit calls into cookies and titles
    let balls = with(|s| std::mem::take(&mut s.balls));
    let mut kept = Vec::new();
    for mut b in balls {
        if !b.root.alive() { continue; }
        b.t += f.dt;
        let k = (b.t / b.life).clamp(0.0, 1.0);
        let g = ground(&b, k);
        // the ball hits whoever stands under it, as long as it is low enough
        let mut hit: Option<PlayerControl> = None;
        if height(&b, k) < 0.6 && k > 0.12 {
            hit = f.players().iter().find(|p| p.alive && p.id != b.thrower && !(round && p.in_vent)
                && p.at.distance(g) <= HIT_RADIUS + 1.5 && p.p.transform().position().xy().distance(g) <= HIT_RADIUS).map(|p| p.p);
        }
        if hit.is_none() && k < 1.0 { place(&b, k); kept.push(b); continue; }
        let at = match hit { Some(p) => p.transform().position().xy() + v2(0.0, 0.1), None => b.to + v2(0.0, -0.25) };
        art::destroy(b.root);
        burst(at, hit.is_some());
        if let Some(p) = hit {
            stick(p.PlayerId(), WHITE_TIME, false);
            with(|s| s.hits += 1);
            ouch_sound(at);
            if round { ports::ball_hit(p); }
            cc_base::titles::snowball_hit(b.thrower, !round);
        }
    }
    with(|s| { kept.append(&mut s.balls); s.balls = kept; });
}

fn burst(at: Vector2, on_player: bool) {
    let n = if on_player { 12 } else { 7 };
    for _ in 0..n {
        let a = rnd(0.0, std::f32::consts::TAU);
        let v = rnd(0.8, 2.4);
        bit(at, v2(a.cos(), a.sin() * 0.8 + 0.6) * v, rnd(0.35, 0.6), rnd(0.12, 0.26), false, false, Color::WHITE, puff_sprite());
    }
    if on_player { return; }
    // a splat stays on the floor for a moment
    let r = art::free("ColdCase_Snowsplat", 11, splat_sprite());
    r.transform().set_position(v3(at.x, at.y, at.y / 1000.0 + 0.0004));
    r.transform().set_localEulerAngles(v3(0.0, 0.0, rnd(0.0, 360.0)));
    let s = rnd(0.8, 1.1);
    r.transform().set_localScale(v3(s, s * 0.6, 1.0));
    with(|st| st.bits.push(Bit { r: Gc::new(r), vel: v2(0.0, 0.0), t: 0.0, life: 4.0, size: 1.0, flat: true, drift: false, tint: Color::WHITE }));
}
#[allow(clippy::too_many_arguments)]
fn bit(at: Vector2, vel: Vector2, life: f32, size: f32, flat: bool, drift: bool, tint: Color, sprite: Sprite) {
    let r = art::free("ColdCase_Snowbit", 11, sprite);
    r.set_color(tint);
    r.transform().set_position(v3(at.x, at.y, -1.0));
    r.transform().set_localScale(v3(size, size, 1.0));
    with(|s| s.bits.push(Bit { r: Gc::new(r), vel, t: 0.0, life, size, flat, drift, tint }));
}
fn bits(f: &Frame) {
    let mut all = with(|s| std::mem::take(&mut s.bits));
    all.retain_mut(|p| {
        let Some(r) = p.r.live() else { return false };
        p.t += f.dt;
        let k = p.t / p.life;
        if k >= 1.0 { UObject::Destroy(r.gameObject()); return false; }
        if p.flat { r.set_color(Color::new(1.0, 1.0, 1.0, 0.9 * (1.0 - k * k))); return true; }
        if !p.drift { p.vel.y -= 5.0 * f.dt; }
        let t = r.transform();
        let at = t.position();
        t.set_position(v3(at.x + p.vel.x * f.dt, at.y + p.vel.y * f.dt, at.z));
        let s = p.size * (1.0 - 0.6 * k);
        t.set_localScale(v3(s, s, 1.0));
        r.set_color(p.tint.alpha(1.0 - k));
        true
    });
    with(|s| s.bits.append(&mut all));
}

// ------------------------------------------------------------------------------------------ what a cookie asks of this

/// The Avalanche Cookie: the ball falls on the head and leaves snow there.
pub(crate) fn drop_snow(on: PlayerControl, fall: f32, white: f32) {
    if !on.alive() { return; }
    let root = GameObject::named("ColdCase_SnowDrop");
    root.set_layer(11);
    let shadow = art::child(root.transform(), "shadow", shadow_sprite(), Vector3::ZERO);
    shadow.set_color(Color::new(0.0, 0.0, 0.0, 0.3));
    let pic = art::child(root.transform(), "ball", ball_sprite(), Vector3::ZERO);
    pic.transform().set_localScale(v3(1.9, 1.9, 1.0));
    let p = on.transform().position();
    pic.transform().set_position(v3(p.x, p.y + 3.7, -1.2));
    with(|s| s.drops.push(Drop { root: Gc::new(root), pic: Gc::new(pic.transform()), shadow: Gc::new(shadow), target: on.PlayerId(), age: 0.0, life: fall.max(0.3), white }));
}
fn drops(f: &Frame) {
    let mut all = with(|s| std::mem::take(&mut s.drops));
    all.retain_mut(|d| {
        let target = f.find(d.target);
        let (Some(t), true) = (target.filter(|t| !t.dead), d.root.alive()) else { art::destroy(&d.root); return false };
        d.age += f.dt;
        let k = (d.age / d.life).clamp(0.0, 1.0);
        let at = t.p.transform().position();
        if k >= 1.0 {
            art::destroy(&d.root);
            let hit = at.xy() + v2(0.0, 0.1);
            burst(hit, true);
            stick(d.target, d.white, true);
            with(|s| s.hits += 1);
            ouch_sound(hit);
            return false;
        }
        if let Some(shadow) = d.shadow.live() {
            let s = lerp(0.5, 1.5, k);
            shadow.transform().set_position(v3(at.x, at.y - 0.3, at.y / 1000.0 + 0.0005));
            shadow.transform().set_localScale(v3(s, s, 1.0));
        }
        if let Some(pic) = d.pic.live() {
            pic.set_position(v3(at.x, at.y + 0.3 + 3.4 * (1.0 - k * k), -1.2));
            pic.set_localEulerAngles(v3(0.0, 0.0, d.age * 300.0));
        }
        true
    });
    with(|s| { all.append(&mut s.drops); s.drops = all; });
}
pub(crate) fn puff(at: Vector2, n: i32, tint: Color, life: f32, scale: f32) {
    for _ in 0..n {
        bit(at, v2(rnd(-0.3, 0.3), rnd(0.15, 0.5)), life, rnd(0.1, 0.2) * scale, false, true, tint, puff_sprite());
    }
}

// ------------------------------------------------------------------------------------------ snow on a figure

/// The Snowman Disguise: snow on a figure for a while.
pub(crate) fn whiten(player: u8, seconds: f32) { stick(player, seconds, false) }
fn stick(player: u8, seconds: f32, big: bool) {
    let until = engine::time() + seconds;
    with(|s| {
        let w = s.lumps.entry(player).or_insert(Lump { until: 0.0, big: false, snow: Gc::default() });
        w.until = w.until.max(until);
        w.big |= big;
    });
}
fn whiten_figures(f: &Frame) {
    let ids: Vec<u8> = with(|s| s.lumps.keys().copied().collect());
    for id in ids {
        let Some((left, big, have)) = with(|s| s.lumps.get(&id).map(|w| (w.until - f.now, w.big, w.snow.alive()))) else { continue };
        let p = f.find(id).filter(|p| p.alive);
        let (Some(p), true) = (p, left > 0.0) else { remove(id); continue };
        if !have { lump_on(id, p.p, big); }
        let body = p.p.cosmetics().live().and_then(|c| c.currentBodySprite().BodySprite().live());
        let visible = !p.in_vent && p.p.Visible() && body.is_none_or(|b| b.enabled());
        let a = (left / 0.5).clamp(0.0, 1.0);
        if let Some(r) = with(|s| s.lumps.get(&id).and_then(|w| w.snow.live())) { r.set_enabled(visible); r.set_color(Color::new(1.0, 1.0, 1.0, a)); }
    }
}
/// A lump of snow somewhere on the body; the big one on the head.
fn lump_on(id: u8, p: PlayerControl, big: bool) {
    let r = art::child(p.transform(), "ColdCase_Snowlump", splat_sprite(), Vector3::ZERO);
    let (t, s) = (r.transform(), if big { 0.62 } else { rnd(0.3, 0.38) });
    t.set_localScale(v3(s, s * if big { 0.55 } else { 0.8 }, 1.0));
    t.set_localPosition(if big { v3(0.0, 0.52, -0.002) } else { v3(rnd(-0.16, 0.16), rnd(-0.02, 0.24), -0.002) });
    t.set_localEulerAngles(v3(0.0, 0.0, if big { 0.0 } else { rnd(0.0, 360.0) }));
    with(|st| if let Some(w) = st.lumps.get_mut(&id) { w.snow = Gc::new(r) });
}
fn remove(id: u8) {
    if let Some(r) = with(|s| s.lumps.remove(&id)).and_then(|w| w.snow.live()) { UObject::Destroy(r.gameObject()); }
}

fn clear() {
    let Some((balls, bits, drops, lumps)) = S.borrow_mut().as_mut().map(|s| {
        s.next = 0.0;
        (std::mem::take(&mut s.balls), std::mem::take(&mut s.bits), std::mem::take(&mut s.drops), std::mem::take(&mut s.lumps))
    }) else { return };
    for b in balls { art::destroy(b.root); }
    for d in drops { art::destroy(d.root); }
    for b in bits { if let Some(r) = b.r.live() { UObject::Destroy(r.gameObject()); } }
    for w in lumps.into_values() { if let Some(r) = w.snow.live() { UObject::Destroy(r.gameObject()); } }
}

// ------------------------------------------------------------------------------------------ pictures

static BALL: Drawn = Drawn::new("snowball.png", 0.27, (0.5, 0.5), paint_ball);
static SPLAT: Drawn = Drawn::new("snow_splat.png", 0.74, (0.5, 0.5), paint_splat);
fn ball_sprite() -> Sprite { BALL.get() }
fn splat_sprite() -> Sprite { SPLAT.get() }
fn shadow_sprite() -> Sprite {
    art::made("cc_snow_shadow", || {
        let mut c = Paint::new(0.4, 0.2, 128.0, 0.2, 0.1);
        c.fill(|x, y| sdf::ellipse(x, y, 0.0, 0.0, 0.13, 0.045), Color::WHITE, 0.05);
        c.sprite()
    })
}
fn puff_sprite() -> Sprite {
    art::made("cc_snow_puff", || {
        let mut c = Paint::new(1.0, 1.0, 64.0, 0.5, 0.5);
        c.fill(|x, y| sdf::circle(x, y, 0.0, 0.0, 0.36), SNOW, 0.12);
        c.sprite()
    })
}
fn paint_ball() -> Sprite {
    let mut c = Paint::new(0.32, 0.32, 256.0, 0.16, 0.16);
    c.shape(|x, y| sdf::circle(x, y, 0.0, 0.0, 0.13), SNOW, LINE, 0.024);
    c.fill(|x, y| sdf::circle(x, y, 0.0, 0.0, 0.106).max(-sdf::circle(x, y, -0.03, 0.03, 0.115)), Color::rgb(0.74, 0.83, 0.93), 0.0);
    c.sprite()
}
/// A blob of lumps: the splat on the floor and the snow that sticks to a figure.
fn paint_splat() -> Sprite {
    let mut c = Paint::new(0.8, 0.8, 160.0, 0.4, 0.4);
    let mut rng = season::dice::Seeded::new(11);
    let mut parts = vec![(0.0f32, 0.0f32, 0.17f32)];
    for i in 0..9 {
        let a = i as f32 / 9.0 * std::f32::consts::TAU + rng.unit() as f32 * 0.5;
        let d = 0.13 + rng.unit() as f32 * 0.12;
        parts.push((a.cos() * d, a.sin() * d, 0.05 + rng.unit() as f32 * 0.06));
    }
    let field = |x: f32, y: f32| parts.iter().fold(9.0f32, |d, p| d.min(sdf::circle(x, y, p.0, p.1, p.2)));
    c.fill(|x, y| field(x, y) - 0.012, Color::new(0.62, 0.72, 0.84, 0.9), 0.0);
    c.fill(field, SNOW, 0.0);
    c.sprite()
}

// ------------------------------------------------------------------------------------------ sounds (option 2239, per player)

struct Sounds { throw: Gc<AudioClip>, ouch: Vec<Gc<AudioClip>>, last: usize }
fn load_sounds() {
    if !options::SNOWBALL_SOUNDS.bool() || with(|s| s.sounds.is_some()) || !cc_base::art::ready() { return; }
    let throw = wav("snowball_throw");
    let ouch: Vec<Gc<AudioClip>> = (1..=3).filter_map(|i| wav(&format!("snowball_ouch_{i}"))).collect();
    info(format!("Snowball sounds ready (throw {}, {} ouch)", if throw.is_some() { "ok" } else { "missing" }, ouch.len()));
    with(|s| s.sounds = Some(Sounds { throw: throw.unwrap_or_default(), ouch, last: usize::MAX }));
}
fn wav(name: &str) -> Option<Gc<AudioClip>> {
    let data = SEASON.read(&format!("extras.{name}.wav"))?;
    let Some(pcm) = pcm16(&data) else { info(format!("sound {name}: not a 16 bit PCM wav")); return None };
    Some(Gc::new(common::assets::clip(&format!("cc_{name}"), &pcm)))
}
/// 16 bit PCM WAV to mono, written by hand: the game has no WAV loader for bytes.
fn pcm16(data: &[u8]) -> Option<kit::sound::Pcm> {
    if data.len() < 44 || &data[..4] != b"RIFF" || &data[8..12] != b"WAVE" { return None; }
    let word = |i: usize| data.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let long = |i: usize| data.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let (mut channels, mut rate, mut bits) = (0usize, 0u32, 0u16);
    let mut pos = 12;
    while pos + 8 <= data.len() {
        let size = long(pos + 4)? as usize;
        match &data[pos..pos + 4] {
            b"fmt " => {
                if word(pos + 8)? != 1 { return None; }
                channels = word(pos + 10)? as usize;
                rate = long(pos + 12)?;
                bits = word(pos + 22)?;
            }
            b"data" => {
                if bits != 16 || channels < 1 || rate < 8000 { return None; }
                let n = size.min(data.len() - pos - 8) / (2 * channels);
                let samples = (0..n).map(|i| (0..channels).map(|c| word(pos + 8 + (i * channels + c) * 2).unwrap_or(0) as i16 as f32 / 32768.0).sum::<f32>() / channels as f32).collect();
                return (n > 0).then_some(kit::sound::Pcm { samples, channels: 1, rate });
            }
            _ => (),
        }
        pos += 8 + size + (size & 1);
    }
    None
}
/// Louder near by, panned to the side it came from.
fn play(clip: AudioClip, at: Vector2, vol: f32) {
    let Some(me) = now::me() else { return };
    let lp = me.GetTruePosition();
    let k = 1.0 - at.distance(lp) / 9.0;
    if k <= 0.02 { return; }
    let Some(clip) = clip.live() else { return };
    season::hud::play(clip, vol * k, ((at.x - lp.x) / 9.0).clamp(-0.6, 0.6));
}
fn throw_sound(at: Vector2) {
    if !options::SNOWBALL_SOUNDS.bool() { return; }
    if let Some(c) = with(|s| s.sounds.as_ref().map(|s| s.throw.get())) { play(c, at, 0.55); }
}
fn ouch_sound(at: Vector2) {
    if !options::SNOWBALL_SOUNDS.bool() { return; }
    let clip = with(|s| {
        let s = s.sounds.as_mut()?;
        if s.ouch.is_empty() { return None; }
        // never the same one twice in a row
        let mut i = rndi(0, s.ouch.len() as i32) as usize;
        if s.ouch.len() > 1 && i == s.last { i = (i + 1) % s.ouch.len(); }
        s.last = i;
        Some(s.ouch[i].get())
    });
    if let Some(c) = clip { play(c, at, 0.8); }
}

il2::on_test! {
    // cxsnow state: balls, hits, lumps, sounds
    "cxsnow" => |a| {
        // cxsnow throw <x> <y> | at <id>: throw at a world point or a player, lobby or round, the same way as a click
        let n = |i: usize| a.get(i).and_then(|v| v.parse::<f32>().ok());
        let target = match a.first().copied() {
            Some("throw") => n(1).zip(n(2)).map(|(x, y)| v2(x, y)),
            Some("at") => n(1).and_then(|id| now::player(id as u8)).map(|p| p.transform().position().xy() + v2(0.0, 0.15)),
            _ => None,
        };
        if let (Some(me), Some(to)) = (now::me(), target) {
            let f = Frame::read();
            if lobby_mode(f.lobby) { throw(me, to, f.now); } else if round_mode() { throw_in_round(&f, me, to); } else { return "off".into() }
        }
        with(|s| format!("thrown {} hits {} balls {} bits {} lumps {:?} sounds {}", s.thrown, s.hits, s.balls.len(), s.bits.len(), s.lumps.keys().collect::<Vec<_>>(),
            s.sounds.as_ref().map_or("none".into(), |x| format!("throw {} ouch {}", x.throw.alive(), x.ouch.len()))))
    };
}
