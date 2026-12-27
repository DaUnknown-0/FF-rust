//! Where a running Rust test version gets the next one from. The repository of the C# mod holds a small file that names the one with
//! the Rust version (`rust.json`, the same way the C# mod goes, see RustLink.cs there); its releases carry one package with all mods.
//! A new package only replaces the folder `BepInEx/rust/package`: the files that run are copies, and the patcher of `loader/switch`
//! puts the new ones in place at the next start. Blocking, for `kit::work`.
use crate::plugin_download::{self, Failure, Fault};
use crate::release_feed::{self, Release};
use crate::plugins;
use ff_base::version::Version;
use host::Dir;
use il2::host;
use ff_base::download;
use kit::{http::Progress, zip::Zip, Json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const OWNER: &str = "DaUnknown-0";
pub const ASSET: &str = "tor-mods-rust.zip";
/// The repository of the last answer.
static REPO: Mutex<String> = Mutex::new(String::new());

/// Name of the repository and whether only its full releases count. Only a repository of the same owner is ever taken.
fn link(text: &str) -> Option<(String, bool)> {
    let j = Json::parse(text).ok()?;
    let repo = j["repo"].str().strip_prefix("DaUnknown-0/")?.to_string();
    let fits = (1..=100).contains(&repo.len()) && !repo.starts_with('.') && repo.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    let full = match j["channel"].str() { "test" => false, "full" => true, _ => return None };
    fits.then_some((repo, full))
}
/// Nothing public yet is no error.
pub fn load(agent: &str) -> Result<Vec<Release>, String> {
    let none = |e: String| if e == "HTTP 404" { Ok(Vec::new()) } else { Err(e) };
    let text = match release_feed::text(&format!("{}/{OWNER}/{}/raw/main/rust.json", release_feed::WEB, ff_base::REPO_NAME), agent) { Ok(t) => t, Err(e) => return none(e) };
    let Some((repo, full)) = link(&text) else { return Ok(Vec::new()) };
    if let Err(e) = release_feed::page(OWNER, &repo, None, agent) { return none(e); }
    let mut found = release_feed::load(OWNER, &repo, ASSET, agent)?;
    if full { found.retain(|r| r.version.is_some_and(|v| !v.is_test())); }
    *REPO.lock().unwrap() = repo;
    Ok(found)
}

pub fn install(release: &Release, agent: &str, progress: &Progress) -> Result<(), Failure> {
    let url = release_feed::download_url(OWNER, &REPO.lock().unwrap().clone(), &release.tag, ASSET);
    let hash = release_feed::text(&format!("{url}.sha256"), agent).ok().and_then(|t| plugin_download::checksum(&t)).ok_or((Fault::Download, "no checksum beside the package".to_string()))?;
    let rust = plugins::dir(Dir::BepInEx).join("rust");
    let temp = rust.join(format!("{ASSET}.part"));
    let io = |e: std::io::Error| (Fault::Write, e.to_string());
    fs::create_dir_all(&rust).map_err(io)?;
    let done = download::to_file(&url, &temp, release.file.unwrap_or(0), &hash, agent, Some(progress)).map_err(|e| (if e == "HTTP 404" { Fault::NotFound } else { Fault::Download }, e))
        .and_then(|()| fs::read(&temp).map_err(io))
        .and_then(|data| unpack(data, &rust, release.version));
    let _ = fs::remove_file(&temp);
    place_patcher(&rust, &plugins::dir(Dir::BepInEx).join("patchers/TorRustSwitch.dll"), &done?).map_err(io)
}
/// Checks every file before the package that is there goes. Returns the name of the patcher in it.
fn unpack(data: Vec<u8>, rust: &Path, version: Option<Version>) -> Result<String, Failure> {
    let bad = |e: &str| (Fault::Download, e.to_string());
    let io = |e: std::io::Error| (Fault::Write, e.to_string());
    let zip = Zip::open(data).map_err(|e: String| bad(&e))?;
    let manifest = String::from_utf8(zip.get("manifest.txt").ok_or(bad("no manifest.txt"))?).map_err(|_| bad("manifest.txt"))?;
    let (fresh, folder) = (rust.join("package.new"), rust.join("package"));
    if fresh.exists() { fs::remove_dir_all(&fresh).map_err(io)?; }
    let (mut patcher, mut says, mut bits) = (String::new(), None, "");
    let write = |path: &str, data: &[u8]| -> std::io::Result<()> { let to = fresh.join(path); if let Some(d) = to.parent() { fs::create_dir_all(d)?; } fs::write(to, data) };
    for line in manifest.lines() {
        let f: Vec<&str> = line.split('|').collect();
        match f[..] {
            ["version", v, ..] => says = Version::parse(v),
            ["bits", b, ..] => bits = b,
            [kind @ ("file" | "patcher"), hash, size, path, ..] => {
                if !inside(path) { return Err(bad(path)); }
                let data = zip.get(path).ok_or_else(|| bad(path))?;
                if data.len().to_string() != size || !kit::hex(&kit::sha256(&data)).eq_ignore_ascii_case(hash) { return Err(bad(path)); }
                write(path, &data).map_err(io)?;
                if kind == "patcher" { patcher = path.into(); }
            }
            _ => {}
        }
    }
    if patcher.is_empty() || bits != (usize::BITS).to_string() || says.is_none() || says != version { return Err(bad("manifest.txt")); }
    write("manifest.txt", manifest.as_bytes()).map_err(io)?;
    if folder.exists() { fs::remove_dir_all(&folder).map_err(io)?; }
    fs::rename(&fresh, &folder).map_err(io)?;
    Ok(patcher)
}
/// No path in a manifest leads out of the folder.
fn inside(path: &str) -> bool { !path.is_empty() && !path.contains(':') && path.replace('\\', "/").split('/').all(|p| !matches!(p, "" | "." | "..")) }
/// The one that is loaded can be renamed, not overwritten.
fn place_patcher(rust: &Path, to: &Path, name: &str) -> std::io::Result<()> {
    let new = fs::read(rust.join("package").join(name))?;
    if fs::read(to).is_ok_and(|old| old == new) { return Ok(()); }
    if let Some(d) = to.parent() { fs::create_dir_all(d)?; }
    if to.exists() { let old: PathBuf = to.with_extension("dll.old"); let _ = fs::remove_file(&old); fs::rename(to, old)?; }
    fs::write(to, new)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn links() {
        let l = |repo: &str, channel: &str| link(&format!(r#"{{"repo": "{repo}", "channel": "{channel}"}}"#));
        assert_eq!((l("DaUnknown-0/FF-rust", "test"), l("DaUnknown-0/UC-rust", "full")), (Some(("FF-rust".into(), false)), Some(("UC-rust".into(), true))));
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
    #[test]
    fn packages() {
        let rust = std::env::temp_dir().join(format!("ffupdate{}", std::process::id()));
        fs::create_dir_all(rust.join("package")).unwrap();
        fs::write(rust.join("package/manifest.txt"), "old").unwrap();
        let v = Version::parse("1.10.0.2");
        let entry = |kind: &str, path: &str, data: &[u8]| format!("{kind}|{}|{}|{path}\n", kit::hex(&kit::sha256(data)), data.len());
        let head = format!("version|1.10.0.2\nbits|{}\nlater|x\n", usize::BITS);
        let whole = format!("{head}{}{}", entry("file", "native/a.dll", b"new"), entry("patcher", "P.dll", b"patcher"));
        let pack = |manifest: &str, a: &[u8]| unpack(zip(&[("manifest.txt", manifest.as_bytes()), ("native/a.dll", a), ("P.dll", b"patcher")]), &rust, v);
        let old = || fs::read_to_string(rust.join("package/manifest.txt")).unwrap() == "old";
        assert!(pack(&whole, b"neu").is_err() && old(), "damaged");
        assert!(pack(&head, b"new").is_err() && old(), "nothing in it");
        assert!(pack(&whole.replace("1.10.0.2", "1.10.0.3"), b"new").is_err() && old(), "another version than the tag");
        assert!(pack(&whole.replace("native/a.dll", "../a.dll"), b"new").is_err() && old() && !rust.join("a.dll").exists(), "a path to the outside");
        assert!(unpack(b"<html>".to_vec(), &rust, v).is_err() && old());
        assert_eq!(pack(&whole, b"new"), Ok("P.dll".into()));
        assert_eq!((fs::read(rust.join("package/native/a.dll")).unwrap(), rust.join("package.new").exists()), (b"new".to_vec(), false));
        let to = rust.join("patchers/T.dll");
        place_patcher(&rust, &to, "P.dll").unwrap();
        fs::write(&to, "older").unwrap();
        place_patcher(&rust, &to, "P.dll").unwrap();
        assert_eq!((fs::read(&to).unwrap(), fs::read(rust.join("patchers/T.dll.old")).unwrap()), (b"patcher".to_vec(), b"older".to_vec()));
        fs::remove_dir_all(&rust).unwrap();
    }
}
