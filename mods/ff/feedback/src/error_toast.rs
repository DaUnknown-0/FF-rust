//! A mod logs an error: a small card says so, and one click copies what a bug report needs. The report (the error, the mods, the
//! last 150 lines of the log) is also written to BepInEx/ErrorReports, the newest 20 are kept. Nothing is sent anywhere.
//!
//! The lines come from any thread, so `line` only stores them. Nothing in here may log: it would call itself.
use ff_base::prelude::*;
use host::{Dir, Thunk};
use kit::Clock;
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard};

il2::cfg! { ENABLED: bool = ("Interface", "Error Toast", true, "When a mod logs an error, show a small card with a button that copies an error report (also saved in BepInEx/ErrorReports)."); }

const RING: usize = 150;
const KEEP: usize = 20;
const SHOW: f32 = 10.0;
/// One card per mod in this time; the errors in between are counted on it.
const PER_SOURCE: f32 = 60.0;
/// The loaders and the game: not ours to report.
const FOREIGN: [&str; 6] = ["BepInEx", "Preloader", "Detour", "Chainloader", "Mono", "Interop"];
/// An exception inside of a patch comes from one of these; it counts when it names a mod.
const UNITY: [&str; 6] = ["Unity", "Unity Log", "IL2CPP", "Il2Cpp", "Il2CppInterop", "HarmonyX"];
/// The first match names the source, so the general one is the last.
const MODS: [&str; 10] = ["TheOtherRoles", "UsefulTORStuff", "UnknownsCollection", "HostFixPlugin", "UnknownsAtlas", "Nightfall", "ChanceMod", "TOR_ChanceModifier", "UnknownsFeedback", "Unknowns"];

/// While the self-test runs its checks, which throw errors on purpose.
#[derive(Clone, Copy, PartialEq)]
enum SelfTest { Before, During, Over }
struct Lines { ring: VecDeque<String>, errors: VecDeque<(String, String)>, test: SelfTest }
static LINES: Mutex<Lines> = Mutex::new(Lines { ring: VecDeque::new(), errors: VecDeque::new(), test: SelfTest::Before });
static ON: AtomicBool = AtomicBool::new(true);
/// Something is in `errors`.
static NEWS: AtomicBool = AtomicBool::new(false);
fn lines() -> MutexGuard<'static, Lines> { LINES.lock().unwrap_or_else(|e| e.into_inner()) }

impl Lines {
    /// True for an error of a mod.
    fn add(&mut self, level: i32, source: &str, text: &str) -> bool {
        if self.ring.len() >= RING { self.ring.pop_front(); }
        self.ring.push_back(format!("[{:<7}:{source:>10}] {text}", level_name(level)));
        if text.contains("[SelfTest]") {
            // Opens at the first of these lines and closes for good at the summary
            if text.contains("boot checks:") { self.test = SelfTest::Over; } else if self.test == SelfTest::Before { self.test = SelfTest::During; }
            return false;
        }
        const ERROR_OR_FATAL: i32 = 3;
        if self.test == SelfTest::During || level & ERROR_OR_FATAL == 0 || text.contains("SelfTest probe") { return false; }
        let one_of = |l: &[&str]| l.iter().any(|s| s.eq_ignore_ascii_case(source));
        if one_of(&FOREIGN) { return false; }
        let mut source = source;
        if one_of(&UNITY) { match ff_base::local_tools::namespace_in(text).or_else(|| MODS.iter().copied().find(|m| text.contains(*m))) { Some(m) if text.contains("Exception") => source = m, _ => return false } }
        if self.errors.len() >= 20 { return false; }
        self.errors.push_back((source.into(), text.into()));
        true
    }
}
fn level_name(level: i32) -> &'static str { match level { 1 => "Fatal", 2 => "Error", 4 => "Warning", 8 => "Message", 16 => "Info", 32 => "Debug", 0 => "None", _ => "All" } }

/// Called by the host for every line of every source, from any thread. The texts are UTF-8 and only lent.
unsafe extern "C" fn line(level: i32, source: *const u8, source_len: i32, text: *const u8, text_len: i32) {
    let _ = std::panic::catch_unwind(|| {
        if !ON.load(Relaxed) { return; }
        let read = |p: *const u8, n: i32| if p.is_null() || n <= 0 { "".into() } else { String::from_utf8_lossy(core::slice::from_raw_parts(p, n as usize)) };
        if lines().add(level, &read(source, source_len), &read(text, text_len)) { NEWS.store(true, Relaxed); }
    });
}
/// First of all while loading, so the errors of the start are seen as well.
pub fn install() {
    ON.store(ENABLED.get(), Relaxed);
    if let Err(e) = guard(|| thunk!("call|TorRust.Box|Listen" => (), line as *const () as usize => usize)) { warning!("[ErrorToast] the log cannot be read: {e}"); }
}

#[derive(Default)]
struct Card { root: Gc<GameObject>, body: Gc<TextMeshProUGUI> }
#[derive(Default)]
struct State { card: RefCell<Option<Card>>, source: RefCell<String>, report: RefCell<String>, more: Cell<u32>, hide_at: Cell<f32>, last: RefCell<HashMap<String, f32>> }
static S: MainCell<std::cell::LazyCell<State>> = MainCell::new(std::cell::LazyCell::new(State::default));
fn card() -> Option<(GameObject, TextMeshProUGUI)> { S.card.borrow().as_ref().and_then(|c| Some((c.root.get().live()?, c.body.get().live()?))) }

pub fn tick(now: f32) {
    if S.hide_at.get() > 0.0 && now >= S.hide_at.get() { close(); }
    if !NEWS.swap(false, Relaxed) { return ON.store(ENABLED.get(), Relaxed); }
    let new = core::mem::take(&mut lines().errors);
    for (source, text) in new { let _ = guard(|| error(source, &text, now)); }
}
fn close() { S.hide_at.set(0.0); if let Some((r, _)) = card() { r.SetActive(false); } }
fn error(source: String, text: &str, now: f32) {
    let again = S.last.borrow().get(&source).is_some_and(|at| now - at < PER_SOURCE);
    if again {
        if *S.source.borrow() == source && S.hide_at.get() > 0.0 { S.more.set(S.more.get() + 1); render(text); S.hide_at.set(now + SHOW); }
        return;
    }
    S.last.borrow_mut().insert(source.clone(), now);
    S.more.set(0);
    let report = report(&source, text, &mods(), &Clock::now(), &lines().ring);
    save(&source, &report);
    *S.report.borrow_mut() = report;
    *S.source.borrow_mut() = source;
    if card().is_none() { build(); }
    if let Some((r, _)) = card() { r.SetActive(true); }
    S.hide_at.set(now + SHOW);
    render(text);
}
/// The first line of an error, without tags and not too long.
fn first_line(text: &str) -> String {
    let s: String = text.split('\n').next().unwrap_or("").chars().filter(|c| !matches!(c, '<' | '>')).collect();
    let s = s.trim();
    if s.chars().count() > 140 { s.chars().take(137).collect::<String>() + "..." } else { s.into() }
}
fn render(text: &str) {
    let Some((_, body)) = card() else { return };
    let more = if S.more.get() > 0 { format!("\n<color=#8C9AAD>{}</color>", trf("uts.errortoast.more", &[&S.more.get()])) } else { String::new() };
    ui::set_text(body, &format!("<b>{}</b>\n<size=80%><color=#C9D2DE>{}</color></size>{more}", trf("uts.errortoast.title", &[&*S.source.borrow()]), first_line(text)));
}
fn copy() {
    let _ = guard(|| GUIUtility::set_systemCopyBuffer(&*S.report.borrow()));
    if let Some((_, body)) = card() { ui::set_text(body, &format!("<b>{}</b>\n<size=80%><color=#C9D2DE>{}</color></size>", tr("uts.errortoast.copied"), tr("uts.errortoast.where"))); }
    S.hide_at.set(engine::real_time() + 4.0);
}
fn build() {
    let root = ui::canvas("UTSErrorToast", 9800, false);
    let corner = v2(1.0, 0.0);
    let panel = ui::panel(root, v2(560.0, 150.0), corner, corner, v2(-24.0, 24.0));
    let body = ui::text(panel, "", 20.0, Color::WHITE, v2(20.0, -16.0), v2(520.0, 80.0));
    ui::button_at(panel, &tr("uts.errortoast.copy"), [corner; 3], v2(-84.0, 16.0), v2(180.0, 44.0), ui::TEAL, 0.0, copy);
    ui::button_at(panel, "X", [corner; 3], v2(-20.0, 16.0), v2(52.0, 44.0), ui::RED, 0.0, close);
    *S.card.borrow_mut() = Some(Card { root: Gc::new(root), body: Gc::new(body) });
}

fn mods() -> String {
    static ALL: Thunk = Thunk::new("all|System.Collections.Generic.Dictionary{string,BepInEx.PluginInfo}");
    guard(|| {
        let loader = thunk!("sget|BepInEx.Unity.IL2CPP.IL2CPPChainloader|Instance" => Managed);
        let list = thunk!("get|BepInEx.Bootstrap.BaseChainloader{BepInEx.Unity.IL2CPP.BasePlugin}|Plugins" => Managed, &loader => &Managed);
        let all = tor::copy_all::<[usize; 2]>(ALL.get(), list.raw());
        ALL.check();
        all.into_iter().filter_map(|[_, info]| {
            let info = Managed::from_raw(info);
            if info.is_null() { return None; }
            let meta = thunk!("get|BepInEx.PluginInfo|Metadata" => Managed, &info => &Managed);
            if meta.is_null() { return None; }
            Some(format!("{} {}", thunk!("get|BepInEx.BepInPlugin|Name" => Str, &meta => &Managed), thunk!("get|BepInEx.BepInPlugin|Version" => Managed, &meta => &Managed).show()))
        }).collect::<Vec<_>>().join(", ")
    }).unwrap_or_else(|_| "?".into())
}
fn report(source: &str, text: &str, mods: &str, at: &Clock, ring: &VecDeque<String>) -> String {
    let mut r = format!("Error report {} {}, source: {source}\nMods: {mods}\n\n--- error ---\n{text}\n\n--- last {} log lines ---\n", at.date(), at.time(), ring.len());
    for (i, l) in ring.iter().enumerate() { if i > 0 { r.push('\n'); } r += l; }
    r
}
fn save(source: &str, report: &str) {
    let (dir, name, report) = (host::path(Dir::BepInEx).join("ErrorReports"), file_name(source, &Clock::now()), report.to_string());
    std::thread::spawn(move || { let _ = write(&dir, &name, &report); });
}
fn file_name(source: &str, at: &Clock) -> String {
    let safe: String = source.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    format!("{}-{}_{safe}.txt", at.date().replace('-', ""), at.time().replace(':', ""))
}
/// Writes a report; the oldest ones go.
fn write(dir: &Path, name: &str, report: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(name), report)?;
    let mut all: Vec<_> = std::fs::read_dir(dir)?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt"))).filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p))).collect();
    all.sort();
    for (_, p) in all.iter().rev().skip(KEEP) { let _ = std::fs::remove_file(p); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn new() -> Lines { Lines { ring: VecDeque::new(), errors: VecDeque::new(), test: SelfTest::Before } }
    #[test]
    fn whose_error() {
        let mut l = new();
        assert!(l.add(2, "Unknown's Atlas", "boom") && l.add(1, "x", "fatal") && !l.add(4, "x", "only a warning"));
        assert!(!l.add(2, "bepinex", "Exception in Nightfall") && !l.add(2, "Unity", "Exception in the game") && !l.add(2, "Unity", "TheOtherRoles is slow"));
        assert!(l.add(2, "il2cppinterop", "System.Exception: at UnknownsHalloween.X()") && l.add(2, "Unity", "NullReferenceException at UnknownsAtlas.Y()"));
        assert_eq!(l.errors.iter().map(|e| e.0.as_str()).collect::<Vec<_>>(), ["Unknown's Atlas", "x", "Unknowns", "UnknownsAtlas"]);
        assert_eq!((l.ring[0].as_str(), l.ring[2].as_str()), ("[Error  :Unknown's Atlas] boom", "[Warning:         x] only a warning"));
        for i in 0..400 { l.add(2, "x", &i.to_string()); }
        assert_eq!((l.ring.len(), l.errors.len(), l.ring[149].ends_with("] 399")), (150, 20, true));
    }
    #[test]
    fn self_test_is_quiet() {
        let mut l = new();
        for (text, shown) in [("a", true), ("[SelfTest] begin", false), ("b", false), ("[SelfTest] boot checks: 9 fine", false), ("c", true), ("[SelfTest] report written", false), ("d", true), ("SelfTest probe", false)] { assert_eq!(l.add(2, "x", text), shown, "{text}"); }
    }
    #[test]
    fn reports() {
        let at = Clock { year: 2026, month: 12, day: 7, hour: 9, minute: 5, second: 3, milli: 0 };
        assert_eq!(file_name("Unknown's Ätlas", &at), "20261207-090503_Unknown_s_Ätlas.txt");
        assert_eq!(report("S", "E", "A 1, B 2", &at, &["x".to_string(), "y".to_string()].into()), "Error report 2026-12-07 09:05:03, source: S\nMods: A 1, B 2\n\n--- error ---\nE\n\n--- last 2 log lines ---\nx\ny");
        assert_eq!((first_line(" a <b>c\nd"), first_line(&"x".repeat(141)).len()), ("a bc".into(), 140));
        let d = crate::store::tests::temp("reports");
        for i in 0..25 { write(&d, &format!("{i:02}.txt"), "r").unwrap(); std::thread::sleep(std::time::Duration::from_millis(3)); }
        assert_eq!((std::fs::read_dir(&d).unwrap().count(), d.join("04.txt").exists(), d.join("05.txt").exists()), (20, false, true));
        std::fs::remove_dir_all(d).unwrap();
    }
}
