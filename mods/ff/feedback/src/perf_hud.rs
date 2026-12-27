//! A measuring stick on the screen: frame times now and since it was switched on, with the slowest hundredth and the number of
//! long frames, because a hitch hides in an average. Measures nothing until its key is pressed.
use crate::module::key_named;
use crate::text::tenth;
use ff_base::prelude::*;

il2::cfg! {
    ENABLED: bool = ("PerfHud", "Enabled", true, "Make the performance HUD available. It stays hidden and measures nothing until the toggle key is pressed; this only decides whether that key does anything.");
    ON_START: bool = ("PerfHud", "ShowOnStart", false, "Show the HUD from launch instead of waiting for the toggle key.");
    TOGGLE: String = ("PerfHud", "ToggleKey", "F10", "Key that shows/hides the HUD. Hold shift with it to reset the run statistics and write a summary line to the log. Any UnityEngine.KeyCode name.");
}
const WINDOW: f32 = 0.5;
/// Longer ones are a load, not a frame: they are counted, but stay out of the numbers.
const STALL: f32 = 200.0;
const BUCKET: f32 = 0.25;
const BUCKETS: usize = 400;

/// A stretch of time: when it began, and what .NET had allocated and collected by then.
#[derive(Clone, Copy, Default)]
struct Mark { time: f32, bytes: i64, gen0: i32 }
impl Mark {
    fn now() -> Mark { Mark { time: engine::real_time(), bytes: guard(|| thunk!("call|System.GC|GetAllocatedBytesForCurrentThread" => i64)).unwrap_or(0), gen0: guard(|| thunk!("call|System.GC|CollectionCount" => i32, 0 => i32)).unwrap_or(0) } }
    /// Seconds, MB per second, collections per second since `from`.
    fn since(&self, from: Mark) -> [f32; 3] { let s = (self.time - from.time).max(0.0001); [s, ((self.bytes - from.bytes) as f64 / 1048576.0 / s as f64) as f32, (self.gen0 - from.gen0) as f32 / s] }
}
struct Run { start: Mark, frames: u32, sum: f64, over20: u32, stalls: u32, counts: [u32; BUCKETS], window: Mark, window_frames: u32, window_sum: f32, window_max: f32, shown: (f32, f32) }
impl Run {
    fn new(m: Mark) -> Run { Run { start: m, frames: 0, sum: 0.0, over20: 0, stalls: 0, counts: [0; BUCKETS], window: m, window_frames: 0, window_sum: 0.0, window_max: 0.0, shown: (0.0, 0.0) } }
    fn frame(&mut self, ms: f32) {
        if ms >= STALL { self.stalls += 1; return; }
        self.window_frames += 1;
        self.window_sum += ms;
        self.window_max = self.window_max.max(ms);
        self.frames += 1;
        self.sum += ms as f64;
        if ms > 20.0 { self.over20 += 1; }
        if let Some(c) = self.counts.get_mut((ms / BUCKET) as usize) { *c += 1; }
    }
    fn average(&self) -> f32 { if self.frames > 0 { (self.sum / self.frames as f64) as f32 } else { 0.0 } }
    /// The time 99 of 100 frames stay below, None above the 100 ms that are counted.
    fn slowest(&self) -> Option<f32> {
        if self.frames == 0 { return Some(0.0); }
        let (want, mut seen) = ((self.frames as f64 * 0.99) as u32, 0);
        self.counts.iter().position(|c| { seen += c; seen >= want }).map(|i| (i + 1) as f32 * BUCKET)
    }
    fn long(&self) -> f32 { if self.frames > 0 { 100.0 * self.over20 as f32 / self.frames as f32 } else { 0.0 } }
}
fn fps(ms: f32) -> f32 { if ms > 0.0 { 1000.0 / ms } else { 0.0 } }
fn minutes(s: f32) -> String { let s = s.max(0.0) as i32; format!("{:02}:{:02}", s / 60, s % 60) }
/// Numbers compare only between equal scenes.
fn scene() -> String {
    let n = GameData::Instance().live().map_or(0, |d| d.PlayerCount());
    if now::started() { format!("round {n}p") } else if now::in_lobby_screen() { format!("lobby {n}p") } else { "menu".into() }
}

struct State { key: Cell<Option<KeyCode>>, run: RefCell<Option<Box<Run>>>, view: RefCell<Option<(Gc<GameObject>, Gc<TextMeshProUGUI>)>> }
static S: MainCell<State> = MainCell::new(State { key: Cell::new(None), run: RefCell::new(None), view: RefCell::new(None) });
fn visible() -> bool { S.run.borrow().is_some() }

/// Every frame. While somebody types into one of our windows the engine answers no.
#[inline]
pub fn keys() {
    if !ENABLED.get() { return; }
    let key = S.key.get().unwrap_or_else(first);
    if Input::GetKeyDown(key) { pressed(); }
}
#[cold]
fn first() -> KeyCode { let k = key_named(&TOGGLE.get(), KeyCode::F10); S.key.set(Some(k)); if ON_START.get() { show(); } k }
#[cold]
fn pressed() {
    let shift = Input::GetKey(KeyCode::LeftShift) || Input::GetKey(KeyCode::RightShift);
    match (visible(), shift) { (false, _) => show(), (true, true) => { summary("reset"); reset(); } (true, false) => { summary("off"); hide(); } }
}
fn reset() { *S.run.borrow_mut() = Some(Box::new(Run::new(Mark::now()))); }
fn hide() { *S.run.borrow_mut() = None; if let Some((r, _)) = S.view.borrow().as_ref() { if r.get().alive() { r.get().SetActive(false); } } }
fn show() {
    if !S.view.borrow().as_ref().is_some_and(|v| v.0.get().alive()) { match guard(build) { Ok(v) => *S.view.borrow_mut() = Some(v), Err(e) => return warning!("[PerfHud] build failed: {e}") } }
    if let Some((r, _)) = S.view.borrow().as_ref() { r.get().SetActive(true); }
    reset();
    MEASURE.wake();
}
fn build() -> (Gc<GameObject>, Gc<TextMeshProUGUI>) {
    let root = ui::canvas("UTSPerfHud", 9800, false);
    let panel = ui::image(root, "Panel", ui::solid(), Color::new(0.0, 0.0, 0.0, 0.72)).gameObject();
    ui::place(panel, ui::TOP_LEFT, v2(24.0, -24.0), v2(560.0, 132.0));
    let t = ui::label(panel, "UTS Perf", 15.0, Color::rgb(0.75, 1.0, 0.85), ui::FILL, Vector2::ZERO, v2(-20.0, -16.0), TextAlignmentOptions::TopLeft);
    t.set_richText(true);
    (Gc::new(root), Gc::new(t))
}

every_frame! { MEASURE @16; {
    let ms = engine::unscaled_delta_time() * 1000.0;
    let Some(begun) = S.run.borrow_mut().as_mut().map(|r| { r.frame(ms); r.window.time }) else { return };
    stay();
    if engine::real_time() - begun < WINDOW { return; }
    let (now, scene) = (Mark::now(), scene());
    let Some(text) = S.run.borrow_mut().as_mut().map(|r| text(r, now, &scene, S.key.get().and_then(|k| k.name()).unwrap_or("?"))) else { return };
    if let Some((_, t)) = S.view.borrow().as_ref() { if t.get().alive() && !t.get().text().is(&text) { t.get().set_text(&text); } }
} }
/// Writes the window down and begins the next one.
fn text(r: &mut Run, now: Mark, scene: &str, key: &str) -> String {
    let ([_, mb, gen0], [run_s, run_mb, run_gen0]) = (now.since(r.window), now.since(r.start));
    if r.window_frames > 0 { r.shown = (r.window_sum / r.window_frames as f32, r.window_max); }
    let (ms, max) = r.shown;
    (r.window, r.window_frames, r.window_sum, r.window_max) = (now, 0, 0.0, 0.0);
    let avg = r.average();
    // mspace keeps the digits in their columns
    format!("<mspace=0.55em>UTS Perf {}  {scene}  run {}\nnow  {:.1} fps  {ms:.1} avg  {max:.1} worst ms  {mb:.2} MB/s  gen0 {gen0:.1}/s\nrun  {:.1} fps  {avg:.1} avg  {} p99 ms  {run_mb:.2} MB/s  gen0 {run_gen0:.1}/s\n     {:.1}% frames >20 ms   {} stalls >200 ms\n     {key} hide   shift+{key} reset + log",
        crate::version(), minutes(run_s), fps(ms), fps(avg), r.slowest().map_or(">100".into(), tenth), r.long(), r.stalls)
}
/// The line to compare two builds with.
fn summary(why: &str) {
    let run = S.run.borrow();
    let Some(r) = run.as_ref().filter(|r| r.frames >= 30) else { return };
    let ([s, mb, gen0], avg) = (Mark::now().since(r.start), r.average());
    info!("[PerfHud] {why} | UTS {} | {} | {} | {:.1} fps avg | frame {avg:.2} ms avg, p99 {} ms, {:.1}% >20 ms | alloc {mb:.2} MB/s | gen0 {gen0:.2}/s | {} frames, {} stalls",
        crate::version(), scene(), minutes(s), fps(avg), r.slowest().map_or(">100".into(), |p| format!("{p:.2}")), r.long(), r.frames, r.stalls);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers() {
        let mut r = Run::new(Mark::default());
        for _ in 0..98 { r.frame(10.0); }
        r.frame(30.1);
        r.frame(150.0);
        r.frame(250.0);
        assert_eq!((r.frames, r.stalls, r.long(), r.slowest(), r.window_max), (100, 1, 2.0, Some(30.25), 150.0));
        r.frame(150.0);
        assert_eq!((r.slowest(), Run::new(Mark::default()).slowest()), (Some(30.25), Some(0.0)));
        for _ in 0..9 { r.frame(199.0); }
        assert_eq!(r.slowest(), None);
        assert_eq!((minutes(61.9), minutes(-1.0), fps(0.0)), ("01:01".into(), "00:00".into(), 0.0));
    }
    #[test]
    fn lines() {
        let mut r = Run::new(Mark::default());
        for _ in 0..50 { r.frame(10.0); }
        let t = text(&mut r, Mark { time: 0.5, bytes: 1048576, gen0: 1 }, "menu", "F10");
        assert_eq!(t.split_once("menu").unwrap().1, "  run 00:00\nnow  100.0 fps  10.0 avg  10.0 worst ms  2.00 MB/s  gen0 2.0/s\nrun  100.0 fps  10.0 avg  10.3 p99 ms  2.00 MB/s  gen0 2.0/s\n     0.0% frames >20 ms   0 stalls >200 ms\n     F10 hide   shift+F10 reset + log");
        assert_eq!((r.window_frames, r.window.time), (0, 0.5));
    }
}
