//! Updates of the mods that run in Rust. Every mod has a repository and releases of its own, a release carries one package for it
//! (`<assembly>-rust.zip`): its loader, its native DLL, the host and the switch. The package is put into the one the player has,
//! `BepInEx/rust/package`; the files that run are copies of that, and the patcher of `loader/switch` puts the new ones in place at the next
//! start. The releases of this mod also carry `tor-mods-rust.zip` with all mods, for the button of the C# version and as the way out when
//! the package on the disk is damaged. Blocking, for `kit::work`.
//!
//! The repository of this mod is named by a small file in the one of the C# mod (`rust.json`, see RustLink.cs there), the others are in the
//! catalog. Nothing that comes over the network ends up in an address or, unchecked, in a path.
use crate::mod_catalog::CatalogEntry;
use crate::plugin_download::{self, Failure, Fault};
use crate::plugins;
use crate::release_feed::{self, Release};
use ff_base::download;
use ff_base::version::Version;
use host::Dir;
use il2::host;
use kit::{http::Progress, zip::Zip, Json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const OWNER: &str = "DaUnknown-0";
const ALL: &str = "tor-mods-rust.zip";
/// The repository of the last answer.
static REPO: Mutex<String> = Mutex::new(String::new());
static ONE: Mutex<()> = Mutex::new(());

/// Name of the repository, only one of the same owner is ever taken. Its "channel" is for the C# version; here the player's own choice of test
/// versions counts, as for every other mod.
fn link(text: &str) -> Option<String> {
    let j = Json::parse(text).ok()?;
    let repo = j["repo"].str().strip_prefix("DaUnknown-0/")?.to_string();
    let fits = (1..=100).contains(&repo.len()) && !repo.starts_with('.') && repo.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    (fits && matches!(j["channel"].str(), "test" | "full")).then_some(repo)
}
/// The releases of a mod in Rust, newest first. Nothing public yet is no error.
pub fn load(e: &CatalogEntry, agent: &str) -> Result<Vec<Release>, String> {
    let none = |e: String| if e == "HTTP 404" { Ok(Vec::new()) } else { Err(e) };
    let repo = if e.guid != ff_base::GUID { e.rust.to_string() } else {
        let text = match release_feed::text(&format!("{}/{OWNER}/{}/raw/main/rust.json", release_feed::WEB, ff_base::REPO_NAME), agent) { Ok(t) => t, Err(e) => return none(e) };
        let Some(l) = link(&text) else { return Ok(Vec::new()) };
        l
    };
    // The newest page first: a repository without releases answers 404, that is no reason to ask anybody else.
    let mut found = match release_feed::page(OWNER, &repo, None, agent) { Ok(l) => l, Err(e) => return none(e) };
    // a full page of test versions: the newest full release lies further back
    if found.len() >= release_feed::PAGE_SIZE && release_feed::latest(&found, true).is_none() { found = release_feed::load(OWNER, &repo, &asset(e), agent)?; }
    found.sort_by(|a, b| b.version.unwrap_or_default().0.cmp(&a.version.unwrap_or_default().0));
    if e.guid == ff_base::GUID { *REPO.lock().unwrap() = repo; }
    Ok(found)
}
fn asset(e: &CatalogEntry) -> String { format!("{}-rust.zip", e.asset.trim_end_matches(".dll")) }

/// Fetches this release of a mod, checks it and puts it into the package for the next start.
pub fn install(e: &CatalogEntry, release: &Release, agent: &str, progress: &Progress) -> Result<(), Failure> {
    let (own, rust) = (e.guid == ff_base::GUID, plugins::dir(Dir::BepInEx).join("rust"));
    let repo = if own { let r = REPO.lock().unwrap().clone(); if r.is_empty() { e.rust.into() } else { r } } else { e.rust.to_string() };
    let get = |name: &str| -> Result<Vec<u8>, Failure> {
        let url = release_feed::download_url(OWNER, &repo, &release.tag, name);
        let hash = release_feed::text(&format!("{url}.sha256"), agent).map_err(|e| (if e == "HTTP 404" { Fault::NotFound } else { Fault::Download }, e))?;
        let hash = plugin_download::checksum(&hash).ok_or((Fault::Download, "no checksum beside the package".to_string()))?;
        let temp = rust.join(format!("{name}.part"));
        fs::create_dir_all(&rust).map_err(io)?;
        let done = download::to_file(&url, &temp, release.file.unwrap_or(0), &hash, agent, Some(progress)).map_err(|e| (if e == "HTTP 404" { Fault::NotFound } else { Fault::Download }, e)).and_then(|()| fs::read(&temp).map_err(io));
        let _ = fs::remove_file(&temp);
        done
    };
    let done = get(&asset(e)).and_then(|d| unpack(d, &rust, release.version, true));
    // without its own package in the release, or with a damaged one on the disk: everything new
    let done = match done { Err((Fault::NotFound, _) | (Fault::Write, _)) if own => get(ALL).and_then(|d| unpack(d, &rust, release.version, false)), d => d };
    place_patcher(&rust, &plugins::dir(Dir::BepInEx).join("patchers/TorRustSwitch.dll"), &done?).map_err(io)?;
    crate::rust_switch::take_over();
    Ok(())
}
fn io(e: std::io::Error) -> Failure { (Fault::Write, e.to_string()) }

// ---- the package

/// manifest.txt, see loader/switch/RustPackage.cs.
#[derive(Default)]
struct Manifest { version: String, bits: String, /** Of several packages the one with the higher number brings the host and the switch */ host: u32, mods: Vec<Mod>, files: Vec<Item> }
#[derive(Clone)]
struct Mod { guid: String, version: String, files: Vec<String>, line: String }
#[derive(Clone)]
struct Item { patcher: bool, hash: String, size: u64, path: String }
impl Item { fn fits(&self, data: &[u8]) -> bool { data.len() as u64 == self.size && kit::hex(&kit::sha256(data)).eq_ignore_ascii_case(&self.hash) } }
impl Manifest {
    /// None: not one that can be used.
    fn read(text: &str) -> Option<Manifest> {
        let mut m = Manifest::default();
        for line in text.lines() {
            let f: Vec<&str> = line.split('|').collect();
            match f[..] {
                ["version", v, ..] => m.version = v.trim().into(),
                ["bits", b, ..] => m.bits = b.trim().into(),
                ["host", n, ..] => m.host = n.trim().parse().ok()?,
                ["mod", guid, _, version, _, _, files, ..] => m.mods.push(Mod { guid: guid.into(), version: version.into(), files: files.split(',').map(String::from).collect(), line: line.into() }),
                [kind @ ("file" | "patcher"), hash, size, path, ..] => { if !inside(path) { return None; } m.files.push(Item { patcher: kind == "patcher", hash: hash.into(), size: size.parse().ok()?, path: path.into() }) }
                _ => {}
            }
        }
        let whole = Version::parse(&m.version).is_some() && !m.mods.is_empty() && m.files.iter().filter(|f| f.patcher).count() == 1 && m.mods.iter().all(|x| x.files.iter().all(|n| m.files.iter().any(|f| !f.patcher && f.path == *n)));
        whole.then_some(m)
    }
    fn text(&self) -> String {
        let mut t = format!("version|{}\nbits|{}\nhost|{}\n", self.version, self.bits, self.host);
        for m in &self.mods { t += &m.line; t.push('\n'); }
        for f in &self.files { t += &format!("{}|{}|{}|{}\n", if f.patcher { "patcher" } else { "file" }, f.hash, f.size, f.path); }
        t
    }
    /// Belongs to one of the mods, otherwise all need it.
    fn of_a_mod(&self, path: &str) -> bool { self.mods.iter().any(|m| m.files.iter().any(|f| f == path)) }
}
/// No path in a manifest leads out of the folder.
fn inside(path: &str) -> bool { !path.is_empty() && !path.contains(':') && path.replace('\\', "/").split('/').all(|p| !matches!(p, "" | "." | "..")) }

/// Checks every file, then builds the new package beside the old one. `keep`: the mods in the old one that this one does not bring stay.
/// Returns the name of the patcher in it.
fn unpack(data: Vec<u8>, rust: &Path, version: Option<Version>, keep: bool) -> Result<String, Failure> {
    let bad = |e: &str| (Fault::Download, e.to_string());
    let zip = Zip::open(data).map_err(|e: String| bad(&e))?;
    let text = String::from_utf8(zip.get("manifest.txt").ok_or(bad("no manifest.txt"))?).map_err(|_| bad("manifest.txt"))?;
    let mut new = Manifest::read(&text).filter(|m| m.bits == usize::BITS.to_string() && version.is_some() && Version::parse(&m.version) == version).ok_or(bad("manifest.txt"))?;
    let mut files: Vec<(Item, Vec<u8>)> = Vec::new();
    for f in std::mem::take(&mut new.files) { let d = zip.get(&f.path).filter(|d| f.fits(d)).ok_or_else(|| bad(&f.path))?; files.push((f, d)); }
    new.files = files.iter().map(|f| f.0.clone()).collect();

    // two downloads may end at the same moment
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (fresh, folder) = (rust.join("package.new"), rust.join("package"));
    if keep {
        let gone = |what: &str| (Fault::Write, format!("the package on the disk is damaged: {what}"));
        let old = fs::read_to_string(folder.join("manifest.txt")).ok().and_then(|t| Manifest::read(&t)).filter(|m| m.bits == new.bits).ok_or(gone("manifest.txt"))?;
        let take = |f: &Item| fs::read(folder.join(&f.path)).ok().filter(|d| f.fits(d)).map(|d| (f.clone(), d)).ok_or(gone(&f.path));
        if old.host > new.host {
            files.retain(|f| new.of_a_mod(&f.0.path));
            for f in old.files.iter().filter(|f| !old.of_a_mod(&f.path)) { files.push(take(f)?); }
            new.host = old.host;
        }
        let stay: Vec<&Mod> = old.mods.iter().filter(|m| new.mods.iter().all(|n| n.guid != m.guid)).collect();
        for f in old.files.iter().filter(|f| stay.iter().any(|m| m.files.contains(&f.path))) { files.push(take(f)?); }
        // in the order the player had
        let mut mods: Vec<Mod> = old.mods.iter().map(|m| new.mods.iter().find(|n| n.guid == m.guid).unwrap_or(m).clone()).collect();
        mods.extend(new.mods.iter().filter(|n| old.mods.iter().all(|m| m.guid != n.guid)).cloned());
        new.mods = mods;
        new.files = files.iter().map(|f| f.0.clone()).collect();
        // The number of the whole is the one of this mod: the C# version compares it with the releases of this mod's repository.
        new.version = new.mods.iter().find(|m| m.guid == ff_base::GUID).map_or(old.version, |m| m.version.clone());
        for (i, f) in new.files.iter().enumerate() { if new.files[..i].iter().any(|g| g.path == f.path) { return Err(bad(&format!("{} is there twice", f.path))); } }
    }
    if fresh.exists() { fs::remove_dir_all(&fresh).map_err(io)?; }
    for (f, d) in &files { let to = fresh.join(&f.path); if let Some(d) = to.parent() { fs::create_dir_all(d).map_err(io)?; } fs::write(to, d).map_err(io)?; }
    fs::write(fresh.join("manifest.txt"), new.text()).map_err(io)?;
    if folder.exists() { fs::remove_dir_all(&folder).map_err(io)?; }
    fs::rename(&fresh, &folder).map_err(io)?;
    Ok(new.files.iter().find(|f| f.patcher).map(|f| f.path.clone()).unwrap_or_default())
}
/// The one that is loaded can be renamed, not overwritten.
fn place_patcher(rust: &Path, to: &Path, name: &str) -> std::io::Result<()> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let new = fs::read(rust.join("package").join(name))?;
    if fs::read(to).is_ok_and(|old| old == new) { return Ok(()); }
    if let Some(d) = to.parent() { fs::create_dir_all(d)?; }
    // The second update since the start: the loaded one already lies there as ".old" and stays, what is in its place now is free.
    let old: PathBuf = to.with_extension("dll.old");
    if to.exists() && (fs::remove_file(&old).is_ok() || !old.exists()) { fs::rename(to, old)?; }
    fs::write(to, new)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn links() {
        let l = |repo: &str, channel: &str| link(&format!(r#"{{"repo": "{repo}", "channel": "{channel}"}}"#));
        assert_eq!((l("DaUnknown-0/FF-rust", "test"), l("DaUnknown-0/UC-rust", "full")), (Some("FF-rust".into()), Some("UC-rust".into())));
        for (r, c) in [("Somebody/FF-rust", "test"), ("DaUnknown-0/../x/y", "test"), ("DaUnknown-0/", "test"), ("DaUnknown-0/..", "test"), ("https://example.com/DaUnknown-0/a", "test"), ("DaUnknown-0/a\\n", "test"), ("DaUnknown-0/FF-rust", "x")] { assert_eq!(l(r, c), None, "{r} {c}"); }
        for t in ["", "<html>", "[1]", "{}", r#"{"repo": 5, "channel": "test"}"#] { assert_eq!(link(t), None, "{t}"); }
    }
    #[test]
    fn paths() {
        assert!(inside("A.dll") && inside("native/a.dll"));
        for p in ["", "../a", "a/../../b", "/a", "C:/a", "a\\..\\b", "a//b"] { assert!(!inside(p), "{p}"); }
    }
    /// A zip without compression, as small as it gets.
    fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut out, mut list) = (Vec::new(), Vec::new());
        for (name, data) in files {
            let (at, n, d) = (out.len() as u32, name.len() as u16, data.len() as u32);
            let sizes = [d.to_le_bytes(), d.to_le_bytes()].concat();
            out.extend([&b"PK\x03\x04"[..], &[0; 14], &sizes, &n.to_le_bytes(), &[0; 2], name.as_bytes(), data].concat());
            list.extend([&b"PK\x01\x02"[..], &[0; 16], &sizes, &n.to_le_bytes(), &[0; 12], &at.to_le_bytes(), name.as_bytes()].concat());
        }
        let (at, size, n) = (out.len() as u32, list.len() as u32, (files.len() as u16).to_le_bytes());
        out.extend([&list[..], b"PK\x05\x06", &[0; 4], &n, &n, &size.to_le_bytes(), &at.to_le_bytes(), &[0; 2]].concat());
        out
    }
    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Folder { let p = std::env::temp_dir().join(format!("ff{name}{}", std::process::id())); let _ = fs::remove_dir_all(&p); fs::create_dir_all(p.join("package")).unwrap(); Folder(p) }
        fn read(&self, f: &str) -> String { fs::read_to_string(self.0.join("package").join(f)).unwrap_or_default() }
    }
    impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
    /// A package with these mods (guid, version, contents of the native file) and the shared files of host `host`.
    fn pack(version: &str, host: u32, mods: &[(&str, &str, &str)]) -> Vec<u8> {
        let name = |g: &str| g.rsplit('.').next().unwrap().to_string();
        let shared = (format!("host {host}"), format!("switch {host}"));
        let mut files: Vec<(String, Vec<u8>)> = vec![("H.dll".into(), shared.0.into()), ("S.dll".into(), shared.1.into())];
        let mut text = format!("version|{version}\nbits|{}\n{}later|x\n", usize::BITS, if host > 0 { format!("host|{host}\n") } else { String::new() });
        for (g, v, data) in mods { let n = name(g); text += &format!("mod|{g}|{n}|{v}|1.0.0 abc|{n}|{n}.dll,native/{n}.dll\n"); files.push((format!("{n}.dll"), format!("loader {v}").into())); files.push((format!("native/{n}.dll"), data.as_bytes().into())); }
        for (n, d) in &files { text += &format!("{}|{}|{}|{n}\n", if n == "S.dll" { "patcher" } else { "file" }, kit::hex(&kit::sha256(d)), d.len()); }
        let mut all: Vec<(&str, &[u8])> = vec![("manifest.txt", text.as_bytes())];
        all.extend(files.iter().map(|(n, d)| (n.as_str(), &d[..])));
        zip(&all)
    }
    const FF: &str = ff_base::GUID;
    #[test]
    fn a_whole_package() {
        let f = Folder::new("whole");
        fs::write(f.0.join("package/manifest.txt"), "old").unwrap();
        let v = Version::parse("1.10.0.2");
        let good = pack("1.10.0.2", 1, &[(FF, "1.10.0.2", "new")]);
        let put = |d: Vec<u8>| unpack(d, &f.0, v, false);
        let old = || f.read("manifest.txt") == "old";
        let changed = |from: &str, to: &str| { let mut d = good.clone(); let i = d.windows(from.len()).position(|w| w == from.as_bytes()).unwrap(); d[i..i + from.len()].copy_from_slice(to.as_bytes()); d };
        assert!(put(changed("|usefultorstuff.dll,native", "|usefultorstuff.dll,nativX")).is_err() && old(), "a file of a mod that is not in it");
        assert!(put(changed("native/usefultorstuff.dll\n", "../../xusefultorstuff.dll\n")).is_err() && old(), "a path to the outside");
        assert!(put(changed("loader 1", "loader 2")).is_err() && old(), "damaged");
        assert!(put(changed("version|1.10.0.2", "version|1.10.0.3")).is_err() && old(), "another version than the tag");
        assert!(unpack(good.clone(), &f.0, v, true).is_err_and(|e| e.0 == Fault::Write) && old(), "nothing to put it into");
        assert!(put(b"<html>".to_vec()).is_err() && old());
        assert_eq!(put(good.clone()), Ok("S.dll".into()));
        assert_eq!((f.read("native/usefultorstuff.dll"), f.0.join("package.new").exists()), ("new".into(), false));
        let to = f.0.join("patchers/T.dll");
        place_patcher(&f.0, &to, "S.dll").unwrap();
        fs::write(&to, "older").unwrap();
        place_patcher(&f.0, &to, "S.dll").unwrap();
        assert_eq!((fs::read(&to).unwrap(), fs::read(f.0.join("patchers/T.dll.old")).unwrap()), (b"switch 1".to_vec(), b"older".to_vec()));
    }
    #[test]
    fn two_updates_in_one_session() {
        #[link(name = "kernel32")]
        extern "system" { fn LoadLibraryExW(name: *const u16, file: usize, flags: u32) -> usize; fn FreeLibrary(module: usize) -> i32; }
        let f = Folder::new("two");
        let (to, old) = (f.0.join("T.dll"), f.0.join("T.dll.old"));
        fs::copy(PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32/version.dll"), &to).unwrap();
        let name: Vec<u16> = to.to_str().unwrap().encode_utf16().chain([0]).collect();
        let loaded = unsafe { LoadLibraryExW(name.as_ptr(), 0, 0x20) };     // as an image, like the one BepInEx has loaded
        assert!(loaded != 0 && fs::write(&to, "x").is_err(), "it is in use");
        for new in ["first", "second", "third"] {
            fs::write(f.0.join("package/S.dll"), new).unwrap();
            place_patcher(&f.0, &to, "S.dll").unwrap_or_else(|e| panic!("{new}: {e}"));
            assert!(fs::read_to_string(&to).unwrap() == new && old.exists());
        }
        unsafe { FreeLibrary(loaded); }
        fs::write(f.0.join("package/S.dll"), "after the restart").unwrap();
        place_patcher(&f.0, &to, "S.dll").unwrap();
        assert_eq!(fs::read_to_string(&old).unwrap(), "third");
    }
    #[test]
    fn one_mod_into_the_package() {
        let f = Folder::new("one");
        let v = |s| Version::parse(s);
        unpack(pack("1.10.0.6", 2, &[(FF, "1.10.0.6", "ff 6"), ("x.atlas", "1.3.0.2", "atlas 2"), ("x.private", "1.0.0.1", "mine")]), &f.0, v("1.10.0.6"), false).unwrap();
        let mods = || Manifest::read(&f.read("manifest.txt")).unwrap().mods.iter().map(|m| m.version.clone()).collect::<Vec<_>>().join(" ");
        let shared = || (f.read("H.dll"), f.read("S.dll"), Manifest::read(&f.read("manifest.txt")).unwrap().host);
        // a newer mod, with an older host: everything else stays as it is
        unpack(pack("1.3.0.3", 1, &[("x.atlas", "1.3.0.3", "atlas 3")]), &f.0, v("1.3.0.3"), true).unwrap();
        assert_eq!((mods(), f.read("native/atlas.dll"), f.read("native/private.dll"), shared()), ("1.10.0.6 1.3.0.3 1.0.0.1".into(), "atlas 3".into(), "mine".into(), ("host 2".into(), "switch 2".into(), 2)));
        assert!(f.read("manifest.txt").starts_with("version|1.10.0.6\n"), "the number of the whole stays the one of this mod");
        // with a newer host
        unpack(pack("1.3.0.4", 3, &[("x.atlas", "1.3.0.4", "atlas 4")]), &f.0, v("1.3.0.4"), true).unwrap();
        assert_eq!((mods(), shared()), ("1.10.0.6 1.3.0.4 1.0.0.1".into(), ("host 3".into(), "switch 3".into(), 3)));
        // a step back, a mod that was not there, this mod itself
        unpack(pack("1.3.0.2", 3, &[("x.atlas", "1.3.0.2", "atlas 2")]), &f.0, v("1.3.0.2"), true).unwrap();
        unpack(pack("1.7.1.4", 3, &[("x.uc", "1.7.1.4", "uc 4")]), &f.0, v("1.7.1.4"), true).unwrap();
        unpack(pack("1.10.0.7", 3, &[(FF, "1.10.0.7", "ff 7")]), &f.0, v("1.10.0.7"), true).unwrap();
        assert_eq!(mods(), "1.10.0.7 1.3.0.2 1.0.0.1 1.7.1.4");
        assert!(f.read("manifest.txt").starts_with("version|1.10.0.7\n") && !f.0.join("package.new").exists());
        let m = Manifest::read(&f.read("manifest.txt")).unwrap();
        assert!(m.files.len() == 10 && m.files.iter().all(|x| x.fits(&fs::read(f.0.join("package").join(&x.path)).unwrap())));
        // one of the others is damaged: refused, nothing changed
        fs::write(f.0.join("package/native/private.dll"), "mink").unwrap();
        assert!(unpack(pack("1.7.1.5", 3, &[("x.uc", "1.7.1.5", "uc 5")]), &f.0, v("1.7.1.5"), true).is_err_and(|e| e.0 == Fault::Write));
        assert_eq!(mods(), "1.10.0.7 1.3.0.2 1.0.0.1 1.7.1.4");
    }
    #[test]
    fn a_package_from_before() {
        // 1.10.0.5: no host number, and a single native DLL that all mods share
        let f = Folder::new("before");
        unpack(pack("1.10.0.5", 0, &[(FF, "1.10.0.5", "ff 5"), ("x.atlas", "1.3.0.1", "atlas 1")]), &f.0, Version::parse("1.10.0.5"), false).unwrap();
        unpack(pack("1.3.0.2", 2, &[("x.atlas", "1.3.0.2", "atlas 2")]), &f.0, Version::parse("1.3.0.2"), true).unwrap();
        assert_eq!((f.read("native/atlas.dll"), f.read("H.dll")), ("atlas 2".into(), "host 2".into()));
    }
}
