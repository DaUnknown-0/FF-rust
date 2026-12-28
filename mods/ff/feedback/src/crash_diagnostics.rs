//! So that a hard crash leaves something to read: a log that survives the next start, a crash dump, and a line about the memory
//! every half minute. The first two change settings outside of the mod and are therefore off until the player wants them.
use crate::reg::{Key, CURRENT_USER};
use crate::win::private_mb;
use ff_base::prelude::*;
use host::Dir;
use std::collections::HashMap;
use std::path::Path;

il2::cfg! {
    KEEP_LOG: bool = ("CrashDiagnostics", "KeepBepInExLogAcrossSessions", false, "Set [Logging.Disk] AppendLog = true in BepInEx.cfg so a crash's log survives the restart that follows it. Applied once, effective from the next launch. Once LogOutput.log is larger than MaxLogMB, the next launch starts a fresh log.");
    MAX_LOG: i32 = ("CrashDiagnostics", "MaxLogMB", 50, "With KeepBepInExLogAcrossSessions: above this size LogOutput.log is started afresh at the next launch (AppendLog off for that one launch, then on again).");
    DUMPS: bool = ("CrashDiagnostics", "WriteCrashDumps", false, "Register Among Us.exe for Windows Error Reporting LocalDumps under HKEY_CURRENT_USER so a hard crash leaves a minidump in %LOCALAPPDATA%\\CrashDumps. Per-user, no admin.");
    FULL_DUMPS: bool = ("CrashDiagnostics", "FullCrashDumps", false, "With WriteCrashDumps: keep a FULL memory dump instead of a minidump (about 1.5 GB each, only the newest 2 are kept). Only a full dump lets a crash inside JIT-compiled mod code be traced back to the method (ClrMD); switch it on while hunting a crash, off again afterwards.");
    INTERVAL: f32 = ("CrashDiagnostics", "MemoryLogIntervalSeconds", 30.0, "How often to log the process's private bytes (0 = never). The game is a 32-bit process; the trend before an OutOfMemory crash is the only evidence there is.");
    WARN_AT: i32 = ("CrashDiagnostics", "MemoryWarnMB", 1500, "Private bytes above which every memory log line becomes a warning.");
    BREAKDOWN: bool = ("CrashDiagnostics", "LogMemoryBreakdown", false, "Only for hunting a crash, a pass can be felt as a hitch. On every scene change (and whenever private bytes grew by BreakdownGrowthMB since the last one) log Unity's own memory counters and the largest textures, audio clips and meshes by name, so a memory jump can be attributed to whatever loaded it.");
    GROWTH: i32 = ("CrashDiagnostics", "BreakdownGrowthMB", 200, "Growth of private bytes since the last breakdown that triggers another one.");
}

/// Once, while loading.
pub fn install() {
    let config = host::path(Dir::Config);
    keep_log(&config, &host::path(Dir::BepInEx).join("LogOutput.log"), KEEP_LOG.get(), MAX_LOG.get());
    if DUMPS.get() { if let Err(e) = local_dumps(FULL_DUMPS.get()) { warning!("[CrashDiagnostics] could not register LocalDumps: {e}"); } }
    let (bits, windows) = (size_of::<usize>() * 8, if std::env::var_os("PROCESSOR_ARCHITEW6432").is_some() || size_of::<usize>() == 8 { 64 } else { 32 });
    info!("[CrashDiagnostics] {bits}-bit process on a {windows}-bit OS; private bytes at load: {:.0} MB. Memory heartbeat every {:.0}s, warning above {} MB.", private_mb(), INTERVAL.get(), WARN_AT.get());
}

// ---------------------------------------------------------------------------------------------- the log of BepInEx

/// BepInEx holds its log open, so one that has become too large cannot be cut: the next start is told not to append, the one
/// after that appends again. The marker says that it was us who changed the setting; what the player chose himself stays.
fn keep_log(config: &Path, log: &Path, keep: bool, max_mb: i32) {
    let marker = config.join("UTS-AppendLog.flag");
    if keep {
        let large = std::fs::metadata(log).is_ok_and(|m| m.len() > max_mb.max(5) as u64 * 1048576);
        append_log(config, !large);
        let _ = std::fs::write(marker, "AppendLog in BepInEx.cfg is managed by KeepBepInExLogAcrossSessions.");
    } else if marker.exists() {
        append_log(config, false);
        let _ = std::fs::remove_file(marker);
    }
}
fn append_log(config: &Path, on: bool) {
    let file = config.join("BepInEx.cfg");
    if !file.exists() { return; }
    let r = std::fs::read(&file).and_then(|b| match with_append(&String::from_utf8_lossy(&b), on) {
        Some(text) => { let temp = config.join("BepInEx.cfg.uts-tmp"); std::fs::write(&temp, text)?; std::fs::rename(&temp, &file).map(|()| true) }
        None => Ok(false),
    });
    match r {
        Ok(false) => {}
        Ok(true) if on => info!("[CrashDiagnostics] BepInEx.cfg: AppendLog set to true - from the next launch on, LogOutput.log keeps earlier sessions (including the one that crashed)."),
        Ok(true) => info!("[CrashDiagnostics] LogOutput.log is above MaxLogMB - the next launch starts a fresh log."),
        Err(e) => warning!("[CrashDiagnostics] could not update BepInEx.cfg: {e}"),
    }
}
/// The file with the one key changed, None when there is nothing to do. Every other line stays as it is.
fn with_append(text: &str, on: bool) -> Option<String> {
    let line = format!("AppendLog = {on}");
    let mut lines: Vec<&str> = text.trim_start_matches('\u{feff}').lines().collect();
    let begins = |t: &str, with: &str| t.get(..with.len()).is_some_and(|s| s.eq_ignore_ascii_case(with));
    let start = lines.iter().position(|l| l.trim().eq_ignore_ascii_case("[Logging.Disk]"))? + 1;
    let end = lines[start..].iter().position(|l| l.trim().starts_with('[')).map_or(lines.len(), |n| start + n);
    let keys = (start..end).filter(|i| begins(lines[*i].trim(), "AppendLog")).collect::<Vec<_>>();
    match keys.iter().find_map(|i| Some((*i, lines[*i].split_once('=')?.1.trim()))) {
        Some((_, v)) if v.eq_ignore_ascii_case(if on { "true" } else { "false" }) => return None,
        Some((i, _)) => lines[i] = &line,
        None if keys.is_empty() => lines.insert(end, &line),
        None => return None,
    }
    Some(lines.join("\r\n") + "\r\n")
}

// ---------------------------------------------------------------------------------------------- dumps

/// Asks Windows to keep a dump of this program, for this user only. The key is never removed again.
fn local_dumps(full: bool) -> std::io::Result<()> {
    let exe = std::env::current_exe().ok().and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned())).unwrap_or("Among Us.exe".into());
    let key = Key::create(CURRENT_USER, &format!(r"Software\Microsoft\Windows\Windows Error Reporting\LocalDumps\{exe}"))?;
    let (kind, count) = dump_values(full, key.number("DumpType"), key.number("DumpCount"));
    let folder = !key.has("DumpFolder");
    if let Some(v) = kind { key.set_number("DumpType", v)?; }
    if let Some(v) = count { key.set_number("DumpCount", v)?; }
    if folder { key.set_expand("DumpFolder", r"%LOCALAPPDATA%\CrashDumps")?; }
    if kind.is_some() || count.is_some() || folder { info!("[CrashDiagnostics] Windows Error Reporting will keep a {} of {exe} in %LOCALAPPDATA%\\CrashDumps on a hard crash (HKCU LocalDumps, per user).", if full { "FULL dump (newest 2)" } else { "minidump" }); }
    Ok(())
}
/// What has to be written: type and number of dumps. More small dumps than ours are fine.
fn dump_values(full: bool, kind: Option<u32>, count: Option<u32>) -> (Option<u32>, Option<u32>) {
    let (k, n) = if full { (2, 2) } else { (1, 5) };
    (if kind == Some(k) { None } else { Some(k) }, if count.is_some_and(|c| if full { c == n } else { c as i32 >= n as i32 }) { None } else { Some(n) })
}

// ---------------------------------------------------------------------------------------------- memory

struct State { next: Cell<f32>, peak: Cell<f32>, scene: RefCell<Option<String>>, last: Cell<Option<f32>> }
static S: MainCell<State> = MainCell::new(State { next: Cell::new(0.0), peak: Cell::new(0.0), scene: RefCell::new(None), last: Cell::new(None) });
#[inline]
pub fn tick(now: f32) { if now >= S.next.get() { heartbeat(now) } }
#[cold]
fn heartbeat(now: f32) {
    let interval = INTERVAL.get();
    // Off: look at the switch again now and then
    S.next.set(now + if interval > 0.0 { interval.max(5.0) } else { 5.0 });
    if !(interval > 0.0) { return; }
    let mb = private_mb();
    S.peak.set(S.peak.get().max(mb));
    let managed = guard(|| thunk!("call|System.GC|GetTotalMemory|bool" => i64, false => bool)).unwrap_or(0) >> 20;
    let unity = guard(|| format!(", unity alloc {} / reserved {} MB, gfx driver {} MB", Profiler::GetTotalAllocatedMemoryLong() >> 20, Profiler::GetTotalReservedMemoryLong() >> 20, Profiler::GetAllocatedMemoryForGraphicsDriver() >> 20)).unwrap_or_default();
    let line = format!("[CrashDiagnostics] memory: {mb:.0} MB private ({managed} MB managed heap{unity}), peak {:.0} MB", S.peak.get());
    let limit = WARN_AT.get();
    if mb >= limit as f32 { warning!("{line} - above {limit} MB in a 32-bit process; an OutOfMemory crash is close."); } else { info!("{line}"); }
    // It walks over every loaded object: not during the start or a film
    if BREAKDOWN.get() && crate::startup_timing::ready() && !ports::film_playing() { if let Err(e) = guard(|| breakdown(mb)) { warning!("[CrashDiagnostics] breakdown failed: {e}"); } }
}

il2::icall! { fn scene_name(scene: i32) -> Str = "UnityEngine.SceneManagement.Scene::GetNameInternal" }
/// The largest objects of Unity by name, after a change of the scene or when the memory has grown a lot.
fn breakdown(mb: f32) {
    let scene = scene_name(SceneManager::GetActiveScene().m_Handle).to_string();
    let changed = S.scene.borrow().as_ref() != Some(&scene);
    if !changed && S.last.get().is_none_or(|l| mb - l < GROWTH.get() as f32) { return; }
    info!("[CrashDiagnostics] breakdown in scene '{scene}' at {mb:.0} MB private ({}):", if changed { "scene change" } else { "growth" });
    *S.scene.borrow_mut() = Some(scene);
    S.last.set(Some(mb));
    // Pictures of the mods mostly have no name: those are grouped by their size and format, which points at who loads them
    let look = |t: Texture2D| format!("{}x{} {}{}", t.width(), t.height(), t.format().name().map_or_else(|| t.format().0.to_string(), String::from), if t.mipmapCount() > 1 { " mips" } else { "" });
    report::<Texture2D>("Texture2D", look, |t, name| if name.is_empty() { format!("unnamed {}", look(t)) } else { name.into() });
    report::<RenderTexture>("RenderTexture", |t| format!("{}x{}", t.width(), t.height()), |_, n| n.into());
    report::<AudioClip>("AudioClip", |c| format!("{:.1}s {}ch {}Hz {}", c.length(), c.channels(), c.frequency(), c.loadType().name().unwrap_or("?")), |_, n| n.into());
    report::<Mesh>("Mesh", |m| format!("{} verts", m.vertexCount()), |_, n| n.into());
}
const TOP: usize = 12;
fn report<T: il2::obj::Typed + Is<UObject>>(label: &str, describe: impl Fn(T) -> String, group: impl Fn(T, &str) -> String) {
    let r = guard(|| {
        let (mut total, mut count) = (0, 0);
        let mut all: Vec<(i64, T, String)> = Vec::new();
        let mut groups: HashMap<String, (i64, u32)> = HashMap::new();
        for o in find_loaded::<T>().iter() {
            let u: UObject = o.up();
            if !u.alive() { continue; }
            let (size, name) = (Profiler::GetRuntimeMemorySizeLong(u), u.name().to_string());
            total += size;
            count += 1;
            let g = groups.entry(group(o, &name)).or_default();
            *g = (g.0 + size, g.1 + 1);
            all.push((size, o, name));
        }
        all.sort_by_key(|o| -o.0);
        let mut groups: Vec<_> = groups.into_iter().collect();
        groups.sort_by_key(|g| -g.1 .0);
        let mut s = format!("[CrashDiagnostics]   {label}: {count} object(s), {} MB total", total >> 20);
        for (size, o, name) in all.iter().take(TOP) { s += &format!("\n      {:>8} KB  {name} ({})", size >> 10, describe(*o)); }
        s += "\n      -- largest groups (by name, or by shape for unnamed) --";
        for (key, (size, n)) in groups.iter().take(15) { s += &format!("\n      {:>8} KB  {key}  x{n}", size >> 10); }
        info!("{s}");
    });
    if let Err(e) = r { warning!("[CrashDiagnostics]   {label}: failed: {e}"); }
}

#[cfg(test)]
mod tests {
    use super::*;
    const CFG: &str = "[Logging.Console]\r\nAppendLog = x\r\n\r\n[Logging.Disk]\r\n\r\n## Appends\r\n# Default value: false\r\nAppendLog = false\r\nEnabled = true\r\n\r\n[Preloader]\r\nA = 1\r\n";
    #[test]
    fn one_key_changes() {
        let on = with_append(CFG, true).unwrap();
        assert_eq!(on, CFG.replace("AppendLog = false", "AppendLog = true"));
        assert_eq!((with_append(CFG, false), with_append(&on, true), with_append(&on, false).as_deref()), (None, None, Some(CFG)));
        assert_eq!(with_append("[Logging.Disk]\nEnabled = true\n[Next]\n", true).as_deref(), Some("[Logging.Disk]\r\nEnabled = true\r\nAppendLog = true\r\n[Next]\r\n"));
        assert_eq!(with_append("\u{feff}[logging.disk]\nappendlog=FALSE", true).as_deref(), Some("[logging.disk]\r\nAppendLog = true\r\n"));
        assert_eq!((with_append("[Other]\n", true), with_append("[Logging.Disk]\nAppendLog\n", true)), (None, None));
    }
    #[test]
    fn marker_and_size() {
        let d = crate::store::tests::temp("crash");
        std::fs::create_dir_all(&d).unwrap();
        let (cfg, flag, log) = (d.join("BepInEx.cfg"), d.join("UTS-AppendLog.flag"), d.join("LogOutput.log"));
        let on = || std::fs::read_to_string(&cfg).unwrap().contains("\r\nAppendLog = true");
        std::fs::write(&cfg, CFG).unwrap();
        std::fs::write(&log, "x").unwrap();
        keep_log(&d, &log, false, 50);
        assert!(!on() && !flag.exists());
        keep_log(&d, &log, true, 50);
        assert!(on() && flag.exists());
        std::fs::File::create(&log).unwrap().set_len(6 << 20).unwrap();
        keep_log(&d, &log, true, 1);
        assert!(!on() && flag.exists());
        std::fs::write(&log, "x").unwrap();
        keep_log(&d, &log, true, 1);
        keep_log(&d, &log, false, 1);
        assert!(!on() && !flag.exists() && !d.join("BepInEx.cfg.uts-tmp").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn dumps() {
        assert_eq!([dump_values(false, None, None), dump_values(false, Some(1), Some(9)), dump_values(true, Some(1), Some(5)), dump_values(true, Some(2), Some(2))], [(Some(1), Some(5)), (None, None), (Some(2), Some(2)), (None, None)]);
    }
}
