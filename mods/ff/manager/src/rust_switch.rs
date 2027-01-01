//! The switch, seen from the Rust side. A small BepInEx patcher (`loader/switch`) puts the files of `BepInEx/rust/package` into place before
//! the next start loads any mod; where a player came from the C# mods, those wait in `rust/original` and come back when a start fails.
//! What the files in `BepInEx/rust` mean is written in `loader/switch/RustPackage.cs`.
use crate::mod_catalog::CatalogEntry;
use crate::{plugin_download, plugins};
use ff_base::prelude::*;
use host::Dir;
use std::cell::OnceCell;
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

/// The files in plugins were put there by the switch.
pub fn active() -> bool { Notes::read().get("active") == "rust" }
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
/// Does this mod run in Rust? Asks the plugin that is loaded, not a list. The own one is not on it yet while it loads, and there its updater begins.
pub fn is_rust(guid: &str) -> bool { guid == ff_base::GUID || thunk!("call|TorRust.Started|IsRust" => bool, Str::new(guid) => Str) }
/// In Rust: it runs here in Rust, or it is not installed and would come in Rust.
pub fn runs_here(e: &CatalogEntry, missing: bool) -> bool { !e.rust.is_empty() && if missing { active() } else { is_rust(e.guid) } }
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

// ---- "Enable Vanilla"

/// The normal The Other Roles runs, as it was released, and of all mods only this one, which is nothing but the Mod Manager in the main menu then.
/// The others lie in `rust/aside` until it is switched off again (`loader/switch/Swap.cs`). Stays as it is until the game ends.
pub fn vanilla() -> bool {
    static ONCE: MainCell<OnceCell<bool>> = MainCell::new(OnceCell::new());
    *ONCE.get_or_init(|| Notes::read().get("mode") == "vanilla")
}
/// The DLL of the original is here, the switch can put it back.
pub fn vanilla_fits() -> bool { !is_rust(crate::mod_catalog::TOR.guid) || original("TheOtherRoles").is_some() }
/// Who began with our package for a new installation never had it: then it comes from the release of its makers, this file and no other.
pub async fn fetch_tor(each_frame: impl FnMut(f32)) -> Result<(), String> {
    const URL: &str = "https://github.com/TheOtherRolesAU/TheOtherRoles/releases/download/v4.8.0/TheOtherRoles.dll";
    const SHA256: &str = "3e377246db529ecd702daa8bcf70e45ed8ada3cc88ddb6a8c5fb1b75fcf3e4f7";
    let to = folder().join("original").join("TheOtherRoles.dll");
    let agent = format!("UsefulTORStuff/{}", ff_base::VERSION);
    plugin_download::run(move |p| ff_base::download::to_file(URL, &to, 9_995_264, SHA256, &agent, Some(p)).map_err(|e| (plugin_download::Fault::Download, e)), each_frame).await.map_err(|e| e.1)
}
// ---- The Other Roles in C# or in Rust

/// Why it has to stay in C# whatever the player chose: the C# mods that need it, or its version. Written down by the switch at the start.
pub fn tor_kept() -> Option<String> { let n = Notes::read(); let why = n.get("tor_kept"); (!why.is_empty()).then(|| why.into()) }
/// From the next start on. Without a choice the switch decides by the mods that are here (`StaysOriginal` in `loader/switch/Swap.cs`).
pub fn want_tor(in_rust: bool) -> std::io::Result<()> {
    let mut n = Notes::read();
    n.set("tor", if in_rust { "rust" } else { "original" });
    n.save()
}
/// From the next start on.
pub fn want_vanilla(on: bool) -> std::io::Result<()> {
    let mut n = Notes::read();
    n.set("vanilla", if on { "on" } else { "" });
    n.save()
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
