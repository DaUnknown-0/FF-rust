//! The DELETE button of the Mod Manager: removes a mod with everything it brought along: the DLL that was loaded, its config files
//! (<guid>.cfg, <guid>.*.cfg), and its asset folders ("DeletePaths" in the registry, or the table below).
//!
//! A running mod keeps its files open. The DLL is renamed to "<name>.dll.deleted", so BepInEx no longer sees it. What cannot go now
//! is written to config/UTSPendingDelete.txt as "path<TAB>dll of the mod<TAB>.NET ticks" and removed at the next start; when that
//! DLL is newer than the entry (reinstalled in the same session), the entry is dropped. Config files are always queued too: the
//! running mod writes them again.
//!
//! Every path must lie strictly inside the BepInEx folder, not be one of its main folders, not lie in the loader's own folders and
//! not hold the DLL of another plugin.
use crate::mod_manager_core::ModInfo;
use crate::{mod_catalog, plugin_download, plugins, restart, rust_switch, FAST_START};
use ff_base::prelude::*;
use host::Dir;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// Asset folders of releases that do not publish "DeletePaths" yet.
const KNOWN_FOLDERS: [(&str, &[&str]); 5] = [
    ("com.tormod.unknownscollection", &["uc-assets"]), ("com.daunknown0.atlas", &["atlas-assets", "plugins/AtlasMaps"]),
    ("com.daunknown.unknownshalloween", &["halloween-assets", "config/UnknownsHalloween"]), ("com.tormod.nightfall", &["nightfall-models", "nightfall-reports", "nightfall-diag"]),
    ("com.daunknown.unknownscoldcase", &["coldcase-assets", "config/UnknownsColdCase"]),
];
const PROTECTED: [&str; 7] = ["plugins", "config", "core", "interop", "patchers", "unity-libs", "cache"];
/// Nothing inside them is ever deleted.
const PROTECTED_DEEP: [&str; 5] = ["core", "interop", "patchers", "unity-libs", "cache"];
static LOCK: Mutex<()> = Mutex::new(());
static DELETED: MainCell<RefCell<Vec<String>>> = MainCell::new(RefCell::new(Vec::new()));

fn pending_file() -> PathBuf { plugins::dir(Dir::Config).join("UTSPendingDelete.txt") }
pub fn can_delete(m: &ModInfo) -> bool { !m.guid.is_empty() && m.guid != ff_base::GUID && m.guid != mod_catalog::TOR.guid }
pub fn was_deleted(guid: &str) -> bool { DELETED.borrow().iter().any(|g| g == guid) }

/// Everything DELETE would remove: existing files and folders, full paths.
pub fn targets(m: &ModInfo) -> Vec<PathBuf> {
    let mut list: Vec<PathBuf> = Vec::new();
    if !can_delete(m) { return list; }
    list.extend(plugin_dll(&m.guid));
    // in Rust: the C# DLL that waits for the way back, otherwise the mod is there again after the restart
    if m.rust { list.extend(plugin_dll(&m.guid).and_then(|p| plugin_download::assembly_of(&p)).and_then(|a| rust_switch::original(&a)).map(plugins::full)); }
    let own = m.guid.to_lowercase() + ".";
    for f in fs::read_dir(plugins::dir(Dir::Config)).into_iter().flatten().flatten() {
        let n = f.file_name().to_string_lossy().to_lowercase();
        if n.starts_with(&own) && n.ends_with(".cfg") && f.path().is_file() { list.push(plugins::full(f.path())); }
    }
    let known = || KNOWN_FOLDERS.iter().find(|k| k.0 == m.guid).map_or(Vec::new(), |k| k.1.iter().map(|s| s.to_string()).collect());
    for rel in m.delete_paths.clone().unwrap_or_else(known) {
        if rel.trim().is_empty() { continue; }
        let p = plugins::full(plugins::dir(Dir::BepInEx).join(rel));
        if !holds_other_plugin(&p, &m.guid) && p.exists() { list.push(p); }
    }
    let mut seen = Vec::new();
    list.retain(|p| { let k = plugins::key(p); is_safe(p) && !seen.contains(&k) && { seen.push(k); true } });
    list
}
fn walk(dir: &Path, f: &mut dyn FnMut(&Path, u64)) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(m) = e.metadata() else { continue };
        if m.is_dir() { walk(&e.path(), f) } else { f(&e.path(), m.len()) }
    }
}
/// Size of the targets, folders with everything in them.
pub fn bytes(targets: &[PathBuf]) -> u64 {
    let mut sum = 0;
    for t in targets { match t.metadata() { Ok(m) if m.is_file() => sum += m.len(), _ => walk(t, &mut |_, n| sum += n) } }
    sum
}
/// Names of loaded plugins that no longer load once this mod is gone.
pub fn dependents(guid: &str) -> Vec<String> { plugins::all().iter().filter(|p| p.needs.iter().any(|n| n == guid)).map(|p| p.name.clone().unwrap_or_else(|| p.guid.clone())).collect() }

#[derive(Default)]
pub struct Deleted { pub removed: usize, /** still in use, gone at the next start */ pub pending: usize, /** neither removed nor queued */ pub unqueued: usize }
pub fn delete(m: &ModInfo) -> Deleted {
    let mut done = Deleted::default();
    if !can_delete(m) { return done; }
    let dll = plugin_dll(&m.guid).map(|p| p.display().to_string()).unwrap_or_default();
    let stamp = ticks(SystemTime::now());
    let mut later = String::new();
    for t in targets(m) {
        let left = remove(&t);
        if left.is_some() { done.pending += 1; } else { done.removed += 1; }
        // the running mod writes its config again on the next save: removed once more at the next start
        let again = left.or_else(|| t.extension().is_some_and(|e| e.eq_ignore_ascii_case("cfg")).then_some(t));
        if let Some(p) = again { later += &format!("{}\t{dll}\t{stamp}\r\n", p.display()); }
    }
    if !later.is_empty() {
        let _one = LOCK.lock();
        if let Err(e) = fs::OpenOptions::new().create(true).append(true).open(pending_file()).and_then(|mut f| f.write_all(later.as_bytes())) {
            done.unqueued = done.pending;
            warning!("[ModManager] could not queue {} path(s) for deletion: {e}", later.lines().count());
        }
    }
    rust_switch::forget(&m.guid);
    DELETED.borrow_mut().push(m.guid.clone());
    restart::mark();
    info!("[ModManager] deleted {} ({}): {} removed, {} queued for the next start", m.name, m.guid, done.removed, done.pending);
    done
}

/// Removes what an earlier session could not. First thing when the mod loads.
pub fn process_pending() {
    plugins::ready();
    let _one = LOCK.lock();
    walk(plugins::dir(Dir::Plugins), &mut |p, _| if p.to_string_lossy().to_lowercase().ends_with(".dll.deleted") { let _ = fs::remove_file(p); });
    let file = pending_file();
    let Ok(text) = fs::read(&file) else { return };
    let legacy = written(&file).unwrap_or(0);
    let (mut removed, mut left) = (0, Vec::new());
    for line in String::from_utf8_lossy(&text).lines() {
        let Some(q) = Queued::read(line, legacy) else { continue };
        let path = plugins::full(&q.path);
        // reinstalled since (Catalog tab, Mod Sync): a fresh DLL under the old name stays, and so do its config and asset folders
        if !is_safe(&path) || plugins::is_dll(&path) && written(&path) > Some(q.at) || !q.owner.is_empty() && written(Path::new(&q.owner)) > Some(q.at) { continue; }
        match remove(&path) { None => removed += 1, Some(p) => left.push(format!("{}\t{}\t{}\r\n", p.display(), q.owner, q.at)) }
    }
    let done = if left.is_empty() { fs::remove_file(&file) } else { replace(&file, &left.concat()) };
    if let Err(e) = done { warning!("[ModManager] pending deletions failed: {e}"); }
    info!("[ModManager] pending deletions: {removed} removed, {} still in use", left.len());
}
#[derive(Debug, PartialEq)]
struct Queued { path: String, owner: String, at: i64 }
impl Queued {
    /// "path" (older queues), "path<TAB>dll" or "path<TAB>dll<TAB>ticks"
    fn read(line: &str, legacy: i64) -> Option<Queued> {
        let mut p = line.split('\t').map(str::trim);
        let path = p.next().filter(|p| !p.is_empty())?.to_string();
        Some(Queued { path, owner: p.next().unwrap_or("").into(), at: p.next().and_then(|t| t.parse().ok()).filter(|t| (0..=3155378975999999999).contains(t)).unwrap_or(legacy) })
    }
}
fn replace(file: &Path, text: &str) -> std::io::Result<()> { let temp = PathBuf::from(format!("{}.tmp", file.display())); fs::write(&temp, text)?; fs::rename(&temp, file) }
/// A reinstallation drops only the entries of this DLL. May run on a background thread.
pub fn cancel_pending(dll: &Path) {
    let _one = LOCK.lock();
    if let Err(e) = cancel_in(&pending_file(), dll) { warning!("[ModManager] queued deletions stay, the time stamp of the DLL protects it: {e}"); }
}
fn cancel_in(file: &Path, dll: &Path) -> std::io::Result<()> {
    if !file.exists() { return Ok(()); }
    let dll = plugins::key(dll);
    let text = fs::read(file)?;
    replace(file, &String::from_utf8_lossy(&text).lines().filter(|l| !l.split('\t').take(2).any(|f| f.to_lowercase() == dll)).map(|l| format!("{l}\r\n")).collect::<String>())
}

/// DateTime.Ticks in UTC
pub fn ticks(t: SystemTime) -> i64 { 621355968000000000 + match t.duration_since(UNIX_EPOCH) { Ok(d) => (d.as_nanos() / 100) as i64, Err(e) => -((e.duration().as_nanos() / 100) as i64) } }
fn written(p: &Path) -> Option<i64> { p.metadata().ok().filter(|m| m.is_file()).and_then(|m| m.modified().ok()).map(ticks) }

/// None when it is gone, otherwise the path that is left over (a DLL that could only be renamed: "<name>.dll.deleted").
fn remove(path: &Path) -> Option<PathBuf> {
    let mut path = path.to_path_buf();
    if path.is_file() {
        if plugins::is_dll(&path) {
            let parked = PathBuf::from(format!("{}.deleted", path.display()));
            let _ = fs::remove_file(&parked);
            match fs::rename(&path, &parked) { Ok(()) => path = parked, Err(e) => warning!("[ModManager] could not park {}: {e}", path.display()) }
        }
        let _ = fs::remove_file(&path);
    } else if path.is_dir() && fs::remove_dir_all(&path).is_err() {
        // something inside is open: take what can go, the rest waits for the next start
        walk(&path, &mut |f, _| { let _ = fs::remove_file(f); });
        let _ = fs::remove_dir_all(&path);
    }
    path.exists().then_some(path)
}
fn is_safe(p: &Path) -> bool { is_safe_in(plugins::dir(Dir::BepInEx), p) }
fn is_safe_in(root: &Path, p: &Path) -> bool {
    if !plugins::inside(p, root) { return false; }
    let rel = plugins::key(&plugins::full(p))[plugins::key(&plugins::full(root)).len() + 1..].to_string();
    !PROTECTED.contains(&rel.as_str()) && !PROTECTED_DEEP.iter().any(|d| rel.strip_prefix(d).is_some_and(|r| r.starts_with('\\')))
}
fn holds_other_plugin(p: &Path, guid: &str) -> bool {
    plugins::all().iter().any(|o| o.guid != guid && o.guid != FAST_START && !o.location.is_empty() && { let l = plugins::full(&o.location); plugins::key(&l) == plugins::key(p) || plugins::inside(&l, p) })
}
fn plugin_dll(guid: &str) -> Option<PathBuf> {
    plugins::dll_of(guid).filter(|p| p.is_file()).or_else(|| mod_catalog::by_guid(guid).filter(|e| !e.external).map(|e| plugins::full(e.target_path())).filter(|p| p.is_file()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safe_paths() {
        let root = Path::new("C:\\G\\BepInEx");
        let ok = |p: &str| is_safe_in(root, &root.join(p));
        assert!(ok("uc-assets") && ok("plugins/AtlasMaps") && ok("config/x.cfg") && ok("plugins\\a.dll") && ok("cached"));
        for bad in ["", ".", "plugins", "Config/", "core/x.dll", "INTEROP\\y", "..", "../outside", "x/../core/a", "uc/../.."] { assert!(!ok(bad), "{bad}"); }
    }
    #[test]
    fn queue() {
        let q = |p: &str, o: &str, at| Some(Queued { path: p.into(), owner: o.into(), at });
        assert_eq!((Queued::read("C:\\a", 7), Queued::read(" C:\\a \tC:\\b.dll\t99", 7), Queued::read("C:\\a\tb\t-4", 7), Queued::read("\tb", 7)), (q("C:\\a", "", 7), q("C:\\a", "C:\\b.dll", 99), q("C:\\a", "b", 7), None));
        let file = std::env::temp_dir().join(format!("ffpending{}.txt", std::process::id()));
        fs::write(&file, "C:\\P\\A.dll\tC:\\P\\A.dll\t1\r\nC:\\c\\a.cfg\tc:\\p\\a.dll\t1\r\nC:\\c\\b.cfg\tC:\\P\\B.dll\t1\r\n").unwrap();
        cancel_in(&file, Path::new("C:\\P\\a.dll")).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "C:\\c\\b.cfg\tC:\\P\\B.dll\t1\r\n");
        fs::remove_file(&file).unwrap();
        assert_eq!(ticks(UNIX_EPOCH), 621355968000000000);
    }
}
