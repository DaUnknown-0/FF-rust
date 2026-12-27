//! Fetches the DLL of one release, checks it and swaps it in, on worker threads. Also AuditFixD_PluginInstall: which version of a
//! DLL is ready for the next start.
//!
//! Nothing replaces a working DLL before the new one is shown to be whole: the hash from "<file>.dll.sha256" when the release has
//! one, a PE file whose sections all lie inside the download, and the assembly name. The old DLL stays as "<file>.dll.old" until the
//! next start; when anything fails, it stays where it is or goes back.
use crate::{mod_manager_delete, plugins, release_feed, rust_switch};
use ff_base::{download, version::Version};
use kit::http::Progress;
use std::collections::HashMap;
use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{atomic::{AtomicU32, Ordering::Relaxed}, Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fault { NotFound, Download, Write }
/// What went wrong, and the reason in words for the log.
pub type Failure = (Fault, String);

#[derive(Clone)]
pub struct Job { pub owner: String, pub repo: String, pub tag: String, pub asset: String, pub size: u64, pub target: PathBuf, pub agent: String }
fn share(p: &Progress) -> f32 { let t = p.total.load(Relaxed); if t == 0 { 0.0 } else { (p.done.load(Relaxed) as f32 / t as f32).min(1.0) } }

pub async fn run(work: impl FnOnce(&Progress) -> Result<(), Failure> + Send + 'static, mut each_frame: impl FnMut(f32)) -> Result<(), Failure> {
    let progress = Arc::new(Progress::default());
    let p = progress.clone();
    let mut work = std::pin::pin!(kit::work(move || work(&p)));
    std::future::poll_fn(move |cx| { each_frame(share(&progress)); work.as_mut().poll(cx) }).await.unwrap_or_else(|e| Err((Fault::Write, e)))
}
impl Job {
    /// `each_frame` gets 0 to 1.
    pub async fn run(self, each_frame: impl FnMut(f32)) -> Result<(), Failure> { run(move |p| self.fetch(p), each_frame).await }
    fn fetch(&self, progress: &Progress) -> Result<(), Failure> {
        let url = release_feed::download_url(&self.owner, &self.repo, &self.tag, &self.asset);
        let hash = match release_feed::text(&format!("{url}.sha256"), &self.agent) {
            Ok(t) => checksum(&t).ok_or((Fault::Download, "the checksum beside the file is unreadable".to_string()))?,
            Err(e) if e == "HTTP 404" => { il2::info!("{}: this release has no checksum, checking the file itself only", self.asset); String::new() }
            Err(e) => return Err((Fault::Download, e)), // without an answer it is not known whether there is one
        };
        let assembly = self.asset.strip_suffix(".dll").unwrap_or(&self.asset);
        let target = rust_switch::place(&plugins::full(&self.target), assembly);
        let temp = temp_for(&target);
        let done = download::to_file(&url, &temp, self.size, &hash, &self.agent, Some(progress))
            .map_err(|e| (if e == "HTTP 404" { Fault::NotFound } else { Fault::Download }, e))
            .and_then(|()| swap(&temp, &target, assembly));
        let _ = fs::remove_file(&temp);
        done
    }
}
pub fn checksum(text: &str) -> Option<String> { text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').find(|w| w.len() == 64 && w.bytes().all(|b| b.is_ascii_hexdigit())).map(String::from) }

// ---- the swap

/// Puts a DLL that is already in memory at `path`, with the same checks as a download.
pub fn install(path: &Path, dll: &[u8], assembly: &str, version: Version) -> Result<(), String> { put(rust_switch::place(&plugins::full(path), assembly), dll, assembly, version) }
fn put(path: PathBuf, dll: &[u8], assembly: &str, version: Version) -> Result<(), String> {
    let io = |e: std::io::Error| e.to_string();
    if let Some(d) = path.parent() { fs::create_dir_all(d).map_err(io)?; }
    let temp = temp_for(&path);
    let done = fs::write(&temp, dll).map_err(io).and_then(|()| swap(&temp, &path, assembly).map_err(|e| e.1));
    let _ = fs::remove_file(&temp);
    done?;
    remember(&path, version);
    Ok(())
}
fn unique() -> String {
    static N: AtomicU32 = AtomicU32::new(0);
    format!("{:x}{:x}{:x}", SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos()), std::process::id(), N.fetch_add(1, Relaxed))
}
fn beside(path: &Path, tail: &str) -> PathBuf { let mut s = path.as_os_str().to_owned(); s.push(tail); s.into() }
fn temp_for(path: &Path) -> PathBuf { beside(path, &format!(".{}.part", unique())) }

/// On an error the DLL that was there is still there.
fn swap(temp: &Path, path: &Path, assembly: &str) -> Result<(), Failure> {
    let io = |e: std::io::Error| (Fault::Write, e.to_string());
    let dll = fs::read(temp).map_err(io)?;
    if !is_whole_image(&dll) { return Err((Fault::Download, format!("the download is no complete DLL ({} bytes)", dll.len()))); }
    let name = assembly_name(&dll).ok_or((Fault::Download, "the download is no .NET assembly".to_string()))?;
    if name != assembly { return Err((Fault::Download, format!("the download is \"{name}\", not \"{assembly}\""))); }
    drop(dll);
    fs::OpenOptions::new().write(true).open(temp).and_then(|f| f.sync_all()).map_err(io)?; // on the disk before the old one gives way
    static ONE: Mutex<()> = Mutex::new(()); // two updaters never work on one file at a time
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    if !path.exists() { return fs::rename(temp, path).map_err(io); }
    // The running DLL can be renamed but not deleted, so a second update in the same session finds a ".old" that has to stay and
    // takes another name. Older backups go only once the new DLL is in place.
    let mut backup = beside(path, ".old");
    if backup.exists() { backup = beside(path, &format!(".{}.old", unique())); }
    fs::rename(path, &backup).map_err(io)?;
    if let Err(e) = fs::rename(temp, path) { if !path.exists() { let _ = fs::rename(&backup, path); } return Err(io(e)); }
    for old in left_behind(path) { if old != backup { let _ = fs::remove_file(old); } }
    Ok(())
}
/// Removes what earlier updates of this DLL left behind (the old DLL is free after a restart).
pub fn clean_up(path: &Path) { for f in left_behind(path) { let _ = fs::remove_file(f); } }
/// Not the ".part" of a download that is running right now, from another component or a second copy of the game.
fn left_behind(path: &Path) -> Vec<PathBuf> {
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else { return Vec::new() };
    let start = name.to_string_lossy().to_lowercase() + ".";
    let old = |p: &Path| p.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a > Duration::from_secs(600));
    fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| {
        let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        n.starts_with(&start) && (n.ends_with(".old") || n.ends_with(".part") && old(p))
    }).collect()
}

// ---- what is in the file

fn u16_at(d: &[u8], i: usize) -> Option<usize> { Some(u16::from_le_bytes(d.get(i..i.checked_add(2)?)?.try_into().ok()?) as usize) }
fn u32_at(d: &[u8], i: usize) -> Option<usize> { Some(u32::from_le_bytes(d.get(i..i.checked_add(4)?)?.try_into().ok()?) as usize) }
/// Per section: address in memory, size in memory, place in the file, size in the file.
fn sections(d: &[u8]) -> Option<Vec<[usize; 4]>> {
    if d.len() < 4096 || !d.starts_with(b"MZ") { return None; }
    let pe = u32_at(d, 0x3C)?;
    if u32_at(d, pe)? != 0x4550 { return None; }
    let (n, table) = (u16_at(d, pe + 6)?, pe + 24 + u16_at(d, pe + 20)?);
    if n == 0 { return None; }
    (0..n).map(|i| { let s = table + i * 40; Some([u32_at(d, s + 12)?, u32_at(d, s + 8)?, u32_at(d, s + 20)?, u32_at(d, s + 16)?]) }).collect()
}
/// A PE file with every section completely inside the data: an error page or a cut-off body is none.
fn is_whole_image(d: &[u8]) -> bool { sections(d).is_some_and(|s| s.iter().all(|s| s[3] == 0 || s[2].checked_add(s[3]).is_some_and(|e| e <= d.len()))) }
pub fn assembly_of(file: &Path) -> Option<String> { assembly_name(&fs::read(file).ok()?) }
/// AssemblyName.GetAssemblyName(..).Name: the name in the table Assembly of the .NET metadata.
fn assembly_name(d: &[u8]) -> Option<String> {
    let all = sections(d)?;
    let at = |rva: usize| all.iter().find(|s| rva >= s[0] && rva - s[0] < s[1].max(s[3])).map(|s| rva - s[0] + s[2]);
    let opt = u32_at(d, 0x3C)? + 24;
    let clr = u32_at(d, opt + if u16_at(d, opt)? == 0x20B { 112 } else { 96 } + 14 * 8)?;
    let meta = at(u32_at(d, at(clr)? + 8)?)?;
    if u32_at(d, meta)? != 0x424A_5342 { return None; }
    let mut p = meta + 16 + u32_at(d, meta + 12)?;
    let n = u16_at(d, p + 2)?;
    p += 4;
    let (mut tables, mut strings) = (None, None);
    for _ in 0..n {
        let name: Vec<u8> = d.get(p + 8..)?.iter().copied().take(32).take_while(|b| *b != 0).collect();
        let offset = Some(meta + u32_at(d, p)?);
        match name.as_slice() { b"#~" | b"#-" => tables = offset, b"#Strings" => strings = offset, _ => {} }
        p += 8 + (name.len() / 4 + 1) * 4;
    }
    let (t, strings) = (tables?, strings?);
    let heaps = *d.get(t + 6)?;
    let valid = u32_at(d, t + 8)? as u64 | (u32_at(d, t + 12)? as u64) << 32;
    let mut rows = [0usize; 64];
    let mut p = t + 24;
    for (i, r) in rows.iter_mut().enumerate() { if valid >> i & 1 == 1 { *r = u32_at(d, p)?; p += 4; } }
    if heaps & 0x40 != 0 { p += 4; }
    let row = p + (0..0x20).map(|i| rows[i] * row_size(i, &rows, heaps)).sum::<usize>();
    if rows[0x20] == 0 { return None; }
    // HashAlgId 4, version 4 x 2, flags 4, public key (blob), name (string)
    let i = row + 16 + if heaps & 4 != 0 { 4 } else { 2 };
    let i = strings + if heaps & 1 != 0 { u32_at(d, i)? } else { u16_at(d, i)? };
    Some(String::from_utf8_lossy(&d.get(i..)?.iter().copied().take(1024).take_while(|b| *b != 0).collect::<Vec<_>>()).into_owned())
}
/// Bytes of one row of the metadata tables before Assembly (ECMA-335 II.22). A digit is a fixed number of bytes, `s g b` an index into
/// the heaps, `[n]` one into a table, `(bits:tables)` one into several.
fn row_size(table: usize, rows: &[usize; 64], heaps: u8) -> usize {
    let heap = |bit: u8| if heaps & bit != 0 { 4 } else { 2 };
    let (s, g, b) = (heap(1), heap(2), heap(4));
    let of = |t: usize| if rows[t] > 0xFFFF { 4 } else { 2 };
    let coded = |bits: u32, t: &[usize]| if t.iter().any(|t| rows[*t] >= 1 << (16 - bits)) { 4 } else { 2 };
    let type_ref = coded(2, &[2, 1, 0x1B]);
    match table {
        0x00 => 2 + s + 3 * g,
        0x01 => coded(2, &[0, 0x1A, 0x23, 1]) + 2 * s,
        0x02 => 4 + 2 * s + type_ref + of(4) + of(6),
        0x03 => of(4), 0x05 => of(6), 0x07 => of(8), 0x13 => of(0x14), 0x16 => of(0x17),
        0x04 => 2 + s + b,
        0x06 => 8 + s + b + of(8),
        0x08 => 4 + s,
        0x09 => of(2) + type_ref,
        0x0A => coded(3, &[2, 1, 0x1A, 6, 0x1B]) + s + b,
        0x0B => 2 + coded(2, &[4, 8, 0x17]) + b,
        0x0C => coded(5, &[6, 4, 1, 2, 8, 9, 0x0A, 0, 0x0E, 0x17, 0x14, 0x11, 0x1A, 0x1B, 0x20, 0x23, 0x26, 0x27, 0x28, 0x2A, 0x2C, 0x2B]) + coded(3, &[6, 0x0A]) + b,
        0x0D => coded(1, &[4, 8]) + b,
        0x0E => 2 + coded(2, &[2, 6, 0x20]) + b,
        0x0F => 6 + of(2),
        0x10 => 4 + of(4),
        0x11 | 0x1B => b,
        0x12 => of(2) + of(0x14),
        0x14 => 2 + s + type_ref,
        0x15 => of(2) + of(0x17),
        0x17 => 2 + s + b,
        0x18 => 2 + of(6) + coded(1, &[0x14, 0x17]),
        0x19 => of(2) + 2 * coded(1, &[6, 0x0A]),
        0x1A => s,
        0x1C => 2 + coded(1, &[4, 6]) + s + of(0x1A),
        0x1D => 4 + of(4),
        _ => 0,
    }
}

// ---- which version is ready for the next start

static PREPARED: Mutex<Option<HashMap<String, Version>>> = Mutex::new(None);
pub fn prepared_version(path: &Path, other: Option<Version>) -> Option<Version> {
    PREPARED.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(&plugins::key(&plugins::full(path))).copied()).or(other)
}
/// After every swap: keeps the new version, and drops a queued deletion of this DLL.
pub fn remember(path: &Path, version: Version) {
    let path = plugins::full(path);
    PREPARED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(plugins::key(&path), version);
    mod_manager_delete::cancel_pending(&path);
}
ff_base::provide! { install_plugin = |path, bytes, name, version| install(Path::new(path), bytes, name, Version::parse(version).unwrap_or_default()).err().unwrap_or_default(); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hash_line() {
        let h = "0123456789abcdefABCDEF0123456789abcdef0123456789abcdef0123456789";
        assert_eq!((checksum(&format!("{h}  a.dll\n")).as_deref(), checksum("404"), checksum(&format!("{h}0"))), (Some(h), None, None));
    }
    #[test]
    fn images() {
        assert!(!is_whole_image(b"<html>") && !is_whole_image(&[0; 5000]));
        // a real assembly of this repository, when it is there
        let host = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../loader/host/bin/Release/net6.0/TorRustHost.dll");
        let Ok(mut d) = fs::read(host) else { return };
        assert!(is_whole_image(&d));
        assert_eq!(assembly_name(&d).as_deref(), Some("TorRustHost"));
        d.truncate(d.len() / 2);
        assert!(!is_whole_image(&d));
    }
    #[test]
    fn swapping() {
        let dir = std::env::temp_dir().join(format!("ffmanager{}", unique()));
        fs::create_dir_all(&dir).unwrap();
        let dll = dir.join("A.dll");
        fs::write(&dll, "old").unwrap();
        assert!(put(dll.clone(), b"<html>", "A", Version([1, 0, 0, 0])).is_err());
        assert_eq!(fs::read(&dll).unwrap(), b"old");
        for f in ["A.dll.old", "A.dll.x1.old", "A.dll.x2.part", "B.dll.old"] { fs::write(dir.join(f), "").unwrap(); }
        clean_up(&dll);
        let mut left: Vec<String> = fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        assert_eq!(left, ["A.dll", "A.dll.x2.part", "B.dll.old"]); // a young .part may still be running
        fs::remove_dir_all(&dir).unwrap();
    }
}
