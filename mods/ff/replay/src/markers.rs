//! Fixed points on the map with a value per player (0 to 1) that another mod shows through the AppDomain: a small diamond with one
//! bar per player. "UTS.ReplayMarkers.Layout" is asked once per round, "UTS.ReplayMarkers.Values" with every sample.
use crate::record::{Now, REC};
use crate::view::Map;
use crate::{boxed, edged, show, Last};
use ff_base::prelude::*;
use il2::host::Thunk;

#[derive(Debug, Default, PartialEq)]
struct Layout { title: String, stages: Vec<f32>, points: Vec<Vector2> }
/// Line 1: "title|stage|stage..", then "name|x|y" for each point.
fn layout(text: &str) -> Layout {
    let number = |s: &str| s.trim().parse::<f32>().ok();
    let mut lines = text.split('\n');
    let mut head = lines.next().unwrap_or("").split('|');
    Layout {
        title: head.next().unwrap_or("").into(),
        stages: head.filter_map(number).map(|s| s.clamp(0.0, 1.0)).collect(),
        points: lines.filter_map(|l| { let mut f = l.split('|').skip(1); Some(v2(number(f.next()?)?, number(f.next()?)?)) }).collect(),
    }
}
/// The value of a bar from this sample on
#[derive(Clone, Copy)]
struct Change { sample: u16, track: u8, point: u8, value: u8 }
struct State { layout: RefCell<Layout>, ask: RefCell<Managed>, now: RefCell<Vec<u8>>, log: RefCell<Vec<Change>> }
static S: MainCell<State> = MainCell::new(State { layout: RefCell::new(Layout { title: String::new(), stages: Vec::new(), points: Vec::new() }), ask: RefCell::new(Managed::NULL), now: RefCell::new(Vec::new()), log: RefCell::new(Vec::new()) });

pub fn begin() {
    S.now.borrow_mut().clear();
    S.log.borrow_mut().clear();
    S.layout.replace(Layout::default());
    S.ask.replace(Managed::NULL);
    let f = host::data("UTS.ReplayMarkers.Layout");
    if !f.is("System.Func{string}") { return; }
    let text = guard(|| { let s = thunk!("call|System.Func{string}|Invoke" => Str, &f => &Managed); if s.is_null() { String::new() } else { s.to_string() } }).unwrap_or_else(|e| { warning!("[RoundReplay] marker layout failed: {e}"); String::new() });
    let l = layout(&text);
    if l.points.is_empty() { return; }
    info!("[RoundReplay] {} marker(s) from another mod: {}", l.points.len(), l.title);
    S.layout.replace(l);
    let ask = host::data("UTS.ReplayMarkers.Values");
    if ask.is("System.Func{byte,float[]}") { S.ask.replace(ask); }
}
fn ask(f: &Managed, id: u8) -> Vec<f32> {
    static ALL: Thunk = Thunk::new("all|float[]");
    let v = thunk!("call|System.Func{byte,float[]}|Invoke" => Managed, f => &Managed, id => u8);
    if v.is_null() { return Vec::new(); }
    let v = tor::copy_all::<f32>(ALL.get(), v.raw());
    ALL.check();
    v
}
pub fn sample(l: &[Now]) {
    let n = S.layout.borrow().points.len();
    let f = S.ask.borrow().clone();
    if n == 0 || f.is_null() { return; }
    let sample = (REC.samples.get() - 1) as u16;
    for (i, p) in l.iter().enumerate() {
        let v = if p.f.here() { guard(|| ask(&f, p.p.PlayerId())).unwrap_or_default() } else { Vec::new() };
        let mut now = S.now.borrow_mut();
        if now.len() < (i + 1) * n { now.resize((i + 1) * n, 0); }
        for k in 0..n {
            let value = v.get(k).map_or(0, |v| (v * 255.0).round_ties_even() as u8);
            let old = &mut now[i * n + k];
            if *old != value { *old = value; S.log.borrow_mut().push(Change { sample, track: i as u8, point: k as u8, value }); }
        }
    }
}
/// All bars at a sample, `points` per track.
fn values(log: &[Change], tracks: usize, points: usize, sample: usize) -> Vec<u8> {
    let mut v = vec![0; tracks * points];
    for c in log.iter().take_while(|c| c.sample as usize <= sample) { v[c.track as usize * points + c.point as usize] = c.value; }
    v
}

// ---- on the map ----
const HEIGHT: f32 = 30.0;
const WIDTH: f32 = 5.0;
const WIDE: f32 = 9.0;
struct Bars { bars: Vec<Gc<RectTransform>>, percent: Gc<TextMeshProUGUI> }
/// The points on the map, and what they show: sample and player.
pub struct Shown { points: Vec<Bars>, of: Last<(usize, Option<usize>)> }

pub fn build(map: &Map) -> Shown {
    let l = S.layout.borrow();
    let colors: Vec<Color> = REC.tracks.borrow().iter().map(|t| t.color).collect();
    let corner = |pivot| [Vector2::ZERO, Vector2::ZERO, pivot];
    let points = l.points.iter().map(|p| {
        let at = map.at(*p);
        let d = boxed(*map.area, Vector2::ZERO, Vector2::ZERO, Color::new(0.82, 0.84, 0.9, 0.95)).gameObject();
        ui::place(d, corner(v2(0.5, 0.5)), at, v2(10.0, 10.0)).set_localRotation(Quaternion::euler_z(45.0));
        let holder = ui::child(*map.area, "Bars");
        ui::place(holder, corner(v2(0.0, 0.5)), at + v2(9.0, 6.0), v2(1.0, HEIGHT));
        for s in &l.stages {
            let line = boxed(holder, Vector2::ZERO, Vector2::ZERO, Color::new(1.0, 1.0, 1.0, 0.35)).gameObject();
            ui::place(line, [v2(0.0, 0.0), v2(1.0, 0.0), v2(0.0, 0.5)], v2(0.0, s * HEIGHT), v2(0.0, 1.0));
        }
        let bars = colors.iter().map(|c| {
            let b = boxed(holder, Vector2::ZERO, Vector2::ZERO, *c).gameObject();
            b.SetActive(false);
            Gc::new(ui::rect(b, corner(Vector2::ZERO)))
        }).collect();
        let t = ui::label(holder, "", 12.0, Color::WHITE, corner(v2(0.0, 0.5)), v2(WIDE + 3.0, HEIGHT / 2.0), v2(60.0, 16.0), TextAlignmentOptions::Left);
        Bars { bars, percent: Gc::new(edged(t, 0.25)) }
    }).collect();
    if !l.points.is_empty() && !l.title.is_empty() {
        edged(ui::label(*map.area, &format!("\u{25C6} {}", l.title), 13.0, Color::rgb(0.9, 0.92, 1.0), ui::TOP_LEFT, v2(6.0, -4.0), v2(360.0, 18.0), TextAlignmentOptions::TopLeft), 0.25);
    }
    Shown { points, of: Last::new() }
}
/// With a player chosen only his bars.
pub fn animate(s: &Shown, sample: usize, of: Option<usize>) {
    let n = s.points.len();
    if n == 0 || !s.of.changed((sample, of)) { return; }
    let v = values(&S.log.borrow(), s.points[0].bars.len(), n, sample);
    for (k, p) in s.points.iter().enumerate() {
        let mut x = 0.0;
        for (i, bar) in p.bars.iter().enumerate() {
            let value = v[i * n + k] as f32 / 255.0;
            let on = of.map_or(value > 0.0, |o| o == i);
            show(bar.gameObject(), on);
            if !on { continue; }
            let w = if of.is_some() { WIDE } else { WIDTH };
            bar.set_anchoredPosition(v2(x, 0.0));
            bar.set_sizeDelta(v2(w, (value * HEIGHT).max(1.0)));
            x += w + 1.0;
        }
        let text = of.and_then(|o| v.get(o * n + k)).map_or(String::new(), |v| format!("{} %", (*v as f32 / 255.0 * 100.0).round_ties_even()));
        ui::set_text(*p.percent, &text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layouts() {
        assert_eq!(layout("Frost|0.5|2|x\nA|1.5|-2\nB|1\nC|a|3\nD|7|8|9"), Layout { title: "Frost".into(), stages: vec![0.5, 1.0], points: vec![v2(1.5, -2.0), v2(7.0, 8.0)] });
        assert_eq!(layout(""), Layout::default());
    }
    #[test]
    fn bars_over_time() {
        let c = |sample, track, point, value| Change { sample, track, point, value };
        let log = [c(0, 0, 1, 9), c(4, 1, 0, 100), c(8, 0, 1, 0)];
        assert_eq!([0, 3, 4, 9].map(|s| values(&log, 2, 2, s)), [vec![0, 9, 0, 0], vec![0, 9, 0, 0], vec![0, 9, 100, 0], vec![0, 0, 100, 0]]);
    }
}
