//! New Year (C# WinterNewYear): around midnight of the local clock. Fireworks over the lobby and over the winter maps (never indoors), more of
//! them the closer it gets, a countdown from ten and the greeting. Every client runs on its own clock; only the lobby rockets take their places
//! from the time slot, so players with the same clock see the same ones. Nothing goes over the network.
//! `UC_COLDCASE_NEWYEAR=<seconds before midnight>` (also negative: after it) shifts the clock, for tests.
use crate::{info, Frame};
use cc_base::prelude::*;
use kit::Clock;
use season::dice::Seeded;

const DAY: f64 = 86400.0;
const GREETING: f64 = 12.0;
/// Roofs, as x0, y0, x1, y1.
const GLACIER_ROOFS: [(f32, f32, f32, f32); 8] = [
    (4.7, 7.7, 21.3, 14.3), (-14.3, -0.8, -7.7, 4.8), (-7.3, -4.8, 5.3, 4.8), (5.7, -5.3, 13.3, 4.8),
    (14.2, -4.8, 21.3, 4.8), (-21.3, -14.3, -11.7, -6.2), (-11.3, -9.7, -4.7, -6.2), (-11.3, -14.9, -4.7, -11.6),
];
const MARKET_ROOFS: [(f32, f32, f32, f32); 10] = [
    (-21.7, 7.1, -11.7, 14.7), (-8.3, 10.1, 6.3, 14.7), (7.2, 8.5, 13.3, 14.7), (13.9, 7.1, 21.7, 14.7),
    (10.7, -3.8, 21.7, 4.8), (10.3, -8.8, 21.7, -4.2), (8.7, -14.7, 21.7, -8.9), (-5.3, -14.8, 5.3, -10.2),
    (-14.9, -14.8, -7.3, -9.2), (-21.7, -1.9, -11.7, 6.7),
];
const COLORS: [Color; 6] = [
    Color::rgb(1.0, 0.35, 0.4), Color::rgb(0.45, 0.8, 1.0), Color::rgb(1.0, 0.85, 0.35),
    Color::rgb(0.6, 1.0, 0.5), Color::rgb(0.9, 0.5, 1.0), Color::rgb(1.0, 0.6, 0.25),
];

struct Shot { at: f32, to: Vector2, size: f32, volume: f32, rise: f32, tint: Color }
#[derive(Default)]
struct State {
    /// Far away outside the two days.
    next_look: f32,
    last_slot: Option<i64>, waiting: Vec<Shot>,
    /// Seconds since midnight of New Year (negative before it).
    secs: f64, year: i32, announced: bool,
    text: Gc<TextMeshPro>, shown: Option<i32>,
    shift: Option<f64>, launched: u32, refused: u32,
}
static S: MainCell<RefCell<Option<State>>> = MainCell::new(RefCell::new(None));
fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut s = S.borrow_mut().take().unwrap_or_default();
    let r = f(&mut s);
    *S.borrow_mut() = Some(s);
    r
}
fn log(text: impl AsRef<str>) { info(format!("new year: {}", text.as_ref())) }

fn seconds(c: Clock) -> f64 { c.seconds() as f64 + c.milli as f64 / 1000.0 }
fn midnight(year: i32) -> f64 { Clock { year: year as u16, month: 1, day: 1, hour: 0, minute: 0, second: 0, milli: 0 }.seconds() as f64 }
/// The shift that puts the clock so many seconds before the coming midnight of New Year.
fn shift_to(before: f64) -> f64 { let now = Clock::now(); midnight(now.year as i32 + 1) - before - seconds(now) }
fn read_shift() -> f64 {
    std::env::var("UC_COLDCASE_NEWYEAR").ok().and_then(|v| v.trim().parse::<f64>().ok()).filter(|d| (-DAY..=DAY).contains(d)).map_or(0.0, shift_to)
}

pub(crate) fn tick(f: &Frame) {
    let tick = engine::real_time();
    if S.borrow().as_ref().is_some_and(|s| tick < s.next_look) { return; }
    with(|s| look(s, f, tick));
}
fn look(s: &mut State, f: &Frame, tick: f32) {
    let shift = *s.shift.get_or_insert_with(read_shift);
    let now = seconds(Clock::now()) + shift;
    let date = Clock::at(now as i64);
    s.year = date.year as i32 + if date.month >= 7 { 1 } else { 0 };
    s.secs = now - midnight(s.year);
    if s.secs < -DAY || s.secs >= DAY {
        // any other day of the year: one look every 20 seconds
        s.next_look = tick + 20.0;
        s.waiting.clear();
        hide(s);
        return;
    }
    // countdown and greeting move, the rest has time
    let words = s.secs >= -10.5 && s.secs < GREETING + 0.5;
    if !words { s.next_look = tick + 0.1; }
    let map = if f.lobby || !f.round { None } else { winter_map() };
    if !f.lobby && map.is_none() || !options::FIREWORKS.bool() || !SEASON.host_has() {
        s.waiting.clear();
        hide(s);
        return;
    }
    if !std::mem::replace(&mut s.announced, true) { log(format!("{:.0} s from midnight, {}", s.secs, map.as_deref().unwrap_or("lobby"))); }
    if words { say_words(s, f); } else { hide(s); }
    if f.meeting { s.waiting.clear(); return; }
    let mut i = 0;
    while i < s.waiting.len() {
        if tick < s.waiting[i].at { i += 1; continue; }
        let shot = s.waiting.remove(i);
        if atlas_worlds::fireworks::rocket(shot.to, shot.size, Some(shot.tint), shot.volume, shot.rise, true) { s.launched += 1; } else { s.refused += 1; }
    }
    let gap = gap(s.secs, f.lobby);
    if gap <= 0.0 { return; }
    let slot = ((seconds(Clock::utc()) + shift) / gap).floor() as i64;
    if s.last_slot == Some(slot) { return; }
    let first = s.last_slot.is_none();
    s.last_slot = Some(slot);
    if !first { volley(s, f, map.as_deref(), slot, tick); }
}
fn winter_map() -> Option<String> {
    let k = common::maps::atlas()?.to_lowercase();
    matches!(k.as_str(), "glacier" | "krampusmarket" | "polarwinter" | "wintermanor").then_some(k)
}
/// Seconds between two volleys, 0 = silence before midnight.
fn gap(secs: f64, lobby: bool) -> f64 {
    if (-11.0..0.0).contains(&secs) { return 0.0; }
    if (0.0..75.0).contains(&secs) { return if season::calm::on() { 1.6 } else if lobby { 0.45 } else { 0.9 }; }
    let g = if secs < -6.0 * 3600.0 { 40.0 } else if secs < -600.0 { 14.0 } else if secs < 0.0 { 7.0 }
        else if secs < 600.0 { 3.0 } else if secs < 3600.0 { 8.0 } else if secs < 6.0 * 3600.0 { 20.0 } else { 40.0 };
    // a round has something else to look at
    if lobby { g } else { g * 1.7 }
}
fn volley(s: &mut State, f: &Frame, map: Option<&str>, slot: i64, tick: f32) {
    let (big, calm) = (s.secs >= 0.0 && s.secs < 75.0, season::calm::on());
    // the lobby: the same numbers on every screen
    let mut rng = Seeded::new(if f.lobby { (slot.wrapping_mul(7919) as i32) ^ s.year } else { crate::rndi(1, i32::MAX) });
    let range = |rng: &mut Seeded, a: f32, b: f32| a + rng.unit() as f32 * (b - a);
    let n = if big || rng.below(10) < 6 { 1 } else { 2 + rng.below(2) };
    for i in 0..n {
        let (to, size, rise);
        if f.lobby {
            let x = range(&mut rng, -4.4, 4.4);
            let y = range(&mut rng, 2.5, 4.5);
            rise = range(&mut rng, 2.6, 4.2);
            size = if big && !calm { range(&mut rng, 1.4, 2.6) } else { range(&mut rng, 0.9, 1.5) };
            to = v2(x, y);
        } else {
            size = if big && !calm { range(&mut rng, 1.4, 2.2) } else { range(&mut rng, 0.9, 1.4) };
            rise = range(&mut rng, 1.8, 3.0);
            let Some(at) = sky(f, map.unwrap_or_default(), size, &mut rng) else { return };
            to = at;
        }
        let volume = if !f.lobby { 0.06 } else if big { 0.09 } else { 0.12 };
        let tint = COLORS[rng.below(COLORS.len()).min(COLORS.len() - 1)];
        s.waiting.push(Shot { at: tick + i as f32 * 0.42, to, size, rise, volume, tint });
    }
}
/// A place under the open sky in the picture, clear of the own crewmate. None while standing under a roof (the train is the
/// exception: the winter night lies on both sides of it).
fn sky(f: &Frame, map: &str, size: f32, rng: &mut Seeded) -> Option<Vector2> {
    let me = f.me?.GetTruePosition();
    let cam = Camera::main().live()?;
    if map != "polarwinter" && roof(map, me) { return None; }
    let c = cam.transform().position();
    let h = cam.orthographicSize().min(6.0);
    let w = h * cam.aspect();
    for _ in 0..12 {
        let x = c.x + (rng.unit() as f32 * 2.0 - 1.0) * w * 0.92;
        let y = c.y + h * (-0.3 + rng.unit() as f32 * 1.22);
        let at = v2(x, y);
        if at.distance(me) < size + 0.7 || roof(map, at) { continue; }
        return Some(at);
    }
    None
}
fn roof(map: &str, p: Vector2) -> bool {
    let inside = |l: &[(f32, f32, f32, f32)]| l.iter().any(|b| p.x >= b.0 && p.x <= b.2 && p.y >= b.1 && p.y <= b.3);
    match map { "glacier" => inside(&GLACIER_ROOFS), "krampusmarket" => inside(&MARKET_ROOFS), "polarwinter" => ports::train_indoor(p), _ => ports::manor_indoor(p) }
}

// ---------------------------------------------------------------------------------------------- countdown and greeting

fn say_words(s: &mut State, f: &Frame) {
    let want = if s.secs < 0.0 { (-s.secs).ceil() as i32 } else if s.secs < GREETING { 0 } else { -1 };
    let cam = season::hud::camera();
    let (Some(cam), false) = (cam, !(0..=10).contains(&want) || f.meeting) else { return hide(s) };
    if !s.text.alive() {
        s.shown = None;
        let Some(t) = season::hud::text("ColdCaseNewYear") else { return };
        t.set_alignment(TextAlignmentOptions::Center);
        t.rectTransform().set_pivot(v2(0.5, 0.5));
        t.rectTransform().set_sizeDelta(v2(12.0, 3.0));
        t.set_sortingOrder(300);
        s.text = Gc::new(t);
    }
    let Some(text) = s.text.live() else { return };
    if s.shown != Some(want) {
        if s.shown.is_none() { text.gameObject().SetActive(true); }
        s.shown = Some(want);
        let line = if want > 0 { format!("<color=#FFE08A>{want}</color>") }
            else if de() { format!("<color=#FFE08A>Frohes neues Jahr {}!</color>", s.year) }
            else { format!("<color=#FFE08A>Happy New Year {}!</color>", s.year) };
        text.set_text(line.as_str());
        if want == 0 { log(format!("happy new year {}", s.year)); }
    }
    // seconds this text has been up
    let age = if want > 0 { (1.0 - (-s.secs - (want - 1) as f64)) as f32 } else { s.secs as f32 };
    let pop = if season::calm::on() { 1.0 } else { 1.0 + 0.45 * (-6.0 * age).exp() };
    // an open task: small at the top edge, not across it
    let task = Minigame::Instance().alive();
    let size = if task { 0.5 } else { (if want > 0 { 1.9 } else { 0.9 }) * if f.lobby { 1.0 } else { 0.75 } } * pop;
    // in a round below the own crewmate: the task list and the buttons take the upper half
    let at = cam.ViewportToWorldPoint(v3(0.5, if task { 0.955 } else if f.lobby { 0.74 } else { 0.24 }, 10.0));
    let t = text.transform();
    t.set_position(v3(at.x, at.y, -60.0));
    t.set_localScale(v3(size, size, 1.0));
    text.set_alpha(if want > 0 { (1.6 - age).clamp(0.0, 1.0) } else { ((GREETING as f32 - age) / 1.5).clamp(0.0, 1.0) });
}
fn hide(s: &mut State) {
    if s.shown.take().is_none() { return; }
    if let Some(t) = s.text.live() { t.gameObject().SetActive(false); }
}

il2::on_test! {
    // cxnewyear [<seconds before midnight> | off]
    "cxnewyear" => |a| {
        with(|s| {
            match a.first().copied() {
                Some("off") => (s.shift, s.next_look, s.last_slot) = (Some(0.0), 0.0, None),
                Some(v) => if let Ok(v) = v.parse::<f64>() { (s.shift, s.next_look, s.last_slot, s.announced) = (Some(shift_to(v)), 0.0, None, false); },
                None => (),
            }
            format!("seconds {:.0} year {} shown {:?} waiting {} launched {} refused {}", s.secs, s.year, s.shown, s.waiting.len(), s.launched, s.refused)
        })
    };
}
