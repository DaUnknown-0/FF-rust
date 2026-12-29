//! The button "Rust Version", seen from the Rust side: here it mostly leads back. The change itself is made by a small BepInEx
//! patcher before the next start loads any mod (`loader/switch`), which also brings the C# mods back when a start fails.
//! What the files in `BepInEx/rust` mean is written in `loader/switch/RustPackage.cs`.
use crate::mod_catalog::CatalogEntry;
use crate::{plugin_download, plugins};
use ff_base::prelude::*;
use host::Dir;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn folder() -> PathBuf { plugins::dir(Dir::BepInEx).join("rust") }
#[derive(Default)]
struct Notes(BTreeMap<String, String>);
impl Notes {
    fn read() -> Notes { Notes::of(&folder()) }
    fn of(folder: &Path) -> Notes { Notes(fs::read_to_string(folder.join("state.txt")).unwrap_or_default().lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect()) }
    fn get(&self, key: &str) -> &str { self.0.get(key).map_or("", |v| v) }
    fn set(&mut self, key: &str, value: &str) { if value.is_empty() { self.0.remove(key); } else { self.0.insert(key.into(), value.into()); } }
    /// Never half a file: written beside the old one, then put in its place.
    fn save(&self) -> std::io::Result<()> {
        let (file, new) = (folder().join("state.txt"), folder().join("state.txt.new"));
        fs::write(&new, self.0.iter().map(|(k, v)| format!("{k}={v}\r\n")).collect::<String>())?;
        fs::rename(new, file)
    }
}

/// Rust from the next start on, too.
pub fn on() -> bool { let n = Notes::read(); n.get("want") == "rust" }
/// The files in plugins were put there by the switch.
pub fn active() -> bool { Notes::read().get("active") == "rust" }
/// Installed in Rust from the beginning: there is no C# version of this mod to go back to, and without it no button to come here again.
pub fn only_rust() -> bool { active() && original("UsefulTORStuff").is_none() }
/// These mods are here without a C# DLL: the switch puts them in place as well.
fn added(n: &Notes) -> Vec<String> { n.get("added").split(',').filter(|g| !g.is_empty()).map(String::from).collect() }
/// Fetched in Rust although it was not installed: from the next start on it belongs to the mods here.
pub fn add(guid: &str) { change_added(|l| if !l.iter().any(|g| g == guid) { l.push(guid.into()) }) }
pub fn forget(guid: &str) { change_added(|l| l.retain(|g| g != guid)) }
fn change_added(f: impl FnOnce(&mut Vec<String>)) {
    let mut n = Notes::read();
    let mut l = added(&n);
    f(&mut l);
    let l = l.join(",");
    if l == n.get("added") { return; }
    n.set("added", &l);
    if let Err(e) = n.save() { warning!("[RustSwitch] could not note the added mods: {e}"); }
}
/// Rust DLLs that were put into plugins by hand, and now there is a package: from now on the switch looks after them.
pub fn take_over() {
    let mut n = Notes::read();
    if n.get("active") == "rust" || n.get("want") == "rust" { return; }
    n.set("want", "rust");
    if let Err(e) = n.save() { warning!("[RustSwitch] {e}"); }
}
/// Text key of the reason why it cannot be switched on, None when it can.
pub fn blocked() -> Option<&'static str> {
    // Without the switch (DLLs put there by hand) there is nothing to change over.
    if Notes::read().get("active") != "rust" { Some("rust_none") } else { None }
}
pub fn set(on: bool) -> Result<(), String> {
    let mut n = Notes::read();
    n.set("want", if on { "rust" } else { "" });
    n.save().map_err(|e| e.to_string())?;
    info!("[RustSwitch] from the next start on: {}", if on { "Rust" } else { "C#" });
    Ok(())
}
/// Does this mod run in Rust? Asks the plugin that is loaded, not a list. The own one is not on it yet while it loads, and there its updater begins.
pub fn is_rust(guid: &str) -> bool { guid == ff_base::GUID || thunk!("call|TorRust.Started|IsRust" => bool, Str::new(guid) => Str) }
/// In Rust: it runs here in Rust, or it is not installed and would come in Rust.
pub fn runs_here(e: &CatalogEntry, missing: bool) -> bool { !e.rust.is_empty() && if missing { active() } else { is_rust(e.guid) } }
/// What still is C# apart from the mods in the window.
pub fn rest() -> String {
    let mut s = vec!["BepInEx"];
    if !is_rust("me.eisbison.theotherroles") { s.insert(0, "The Other Roles"); }
    s.join(", ")
}

/// Where a C# DLL for `target` belongs. While the loader of a Rust mod lies there, the C# mod waits in rust/original, and that one is
/// replaced: a download (mod sync, modpack, catalog) must never overwrite the loader.
pub fn place(target: &Path, assembly: &str) -> PathBuf { place_in(&folder(), &plugins::full(plugins::dir(Dir::Plugins)), target, assembly) }
fn place_in(folder: &Path, plugins: &Path, target: &Path, assembly: &str) -> PathBuf {
    if Notes::of(folder).get("active") != "rust" { return target.into(); }
    let Ok(at) = target.strip_prefix(plugins) else { return target.into() };
    let name = at.to_string_lossy().replace('\\', "/");
    if !fs::read_to_string(folder.join("installed.txt")).unwrap_or_default().lines().any(|l| l.eq_ignore_ascii_case(&name)) { return target.into(); }
    let original = folder.join("original");
    dlls(&original).into_iter().find(|f| plugin_download::assembly_of(f).is_some_and(|a| a == assembly)).unwrap_or_else(|| original.join(at))
}
/// The C# DLL of a mod that runs in Rust.
pub fn original(assembly: &str) -> Option<PathBuf> { dlls(&folder().join("original")).into_iter().find(|f| plugin_download::assembly_of(f).is_some_and(|a| a == assembly)) }
fn dlls(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for e in fs::read_dir(folder).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { found.extend(dlls(&p)); } else if plugins::is_dll(&p) { found.push(p); } }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn downloads_never_hit_a_loader() {
        let dir = std::env::temp_dir().join(format!("ffrust{}", std::process::id()));
        let (rust, plugins) = (dir.join("rust"), dir.join("plugins"));
        fs::create_dir_all(rust.join("original")).unwrap();
        fs::write(rust.join("installed.txt"), "TorRustHost.dll\r\nA.dll\r\nnative/a.dll\r\n").unwrap();
        let place = |name: &str| place_in(&rust, &plugins, &plugins.join(name), "A");
        assert_eq!(place("A.dll"), plugins.join("A.dll"), "C# is running");
        fs::write(rust.join("state.txt"), "active=rust\r\n").unwrap();
        assert_eq!(place("a.DLL"), rust.join("original").join("a.DLL"));
        assert_eq!(place("B.dll"), plugins.join("B.dll"), "a mod that is still C#");
        assert_eq!(place_in(&rust, &plugins, &dir.join("A.dll"), "A"), dir.join("A.dll"), "outside of plugins");
        fs::remove_dir_all(&dir).unwrap();
    }
}
