//! Named selections of catalog mods, shareable as a short code. A pack says which mods are ON and per mod whether the newest
//! prerelease or the newest stable is wanted. Applying one queues the downloads and switches every other installed mod off, through its
//! own "[General] Enabled", or by renaming the DLL of a mod without such a switch (Submerged). All of it counts from the next start.
//!
//! Code: "UTSPACK1:<name>:1,3*,4", the URL-escaped name, then catalog ids, `*` for the prerelease. Only ids travel, unknown ones are
//! dropped. One code per line in config/UTSModpacks.txt.
use crate::mod_catalog::{self, CatalogEntry, LocalModState, ENTRIES};
use crate::{mod_downloader, mod_manager_core, plugins, release_feed, restart};
use ff_base::prelude::*;
use ff_base::version::show_test_versions;
use host::Dir;
use kit::Regex;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::{fs, io};

const PREFIX: &str = "UTSPACK1:";
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Modpack { pub name: String, /** Catalog id, and true for the newest prerelease */ pub mods: Vec<(u8, bool)> }

static PACKS: MainCell<RefCell<Option<Vec<Modpack>>>> = MainCell::new(RefCell::new(None));
fn file() -> PathBuf { plugins::dir(Dir::Config).join("UTSModpacks.txt") }
fn change<R>(f: impl FnOnce(&mut Vec<Modpack>) -> R) -> R {
    f(PACKS.borrow_mut().get_or_insert_with(|| fs::read(file()).map(|t| String::from_utf8_lossy(&t).lines().filter_map(|l| Modpack::from_code(l).ok()).map(|p| p.0).collect()).unwrap_or_default()))
}
/// The stored packs; the place in the list is what the other functions take.
pub fn all() -> Vec<Modpack> { change(|p| p.clone()) }
fn save() { if let Err(e) = fs::write(file(), all().iter().map(|p| p.code() + "\r\n").collect::<String>()) { warning!("[Modpacks] save failed: {e}"); } }
pub fn add(p: Modpack) { change(|l| l.push(p)); save(); }
pub fn delete(i: usize) { change(|l| if i < l.len() { l.remove(i); }); save(); }
pub fn rename(i: usize, name: &str) {
    let name = clean(name, "<>:");
    if name.is_empty() { return; }
    change(|l| if let Some(p) = l.get_mut(i) { p.name = name; });
    save();
}
/// The name is shown in rich text: no tags, no control characters (\p{C} of .NET, which also takes everything beyond 16 bits), 40 at most.
fn clean(name: &str, drop: &str) -> String {
    let bad = |c: char| c.is_control() || drop.contains(c) || matches!(c, '\u{AD}' | '\u{600}'..='\u{605}' | '\u{61C}' | '\u{6DD}' | '\u{70F}' | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{E000}'..='\u{F8FF}' | '\u{FEFF}' | '\u{FFF0}'..);
    name.chars().filter(|c| !bad(*c)).collect::<String>().trim().chars().take(40).collect()
}
/// A name no stored pack has yet: "Modpack 1", "Modpack 2", ...
pub fn free_name(stem: &str) -> String {
    let have: Vec<String> = all().iter().map(|p| p.name.to_lowercase()).collect();
    (1..1000).map(|i| format!("{stem} {i}")).find(|n| !have.contains(&n.to_lowercase())).unwrap_or(stem.into())
}

impl Modpack {
    pub fn contains(&self, id: u8) -> bool { self.get(id).is_some() }
    /// Prerelease or stable, None when the pack does not have the mod.
    pub fn get(&self, id: u8) -> Option<bool> { self.mods.iter().find(|m| m.0 == id).map(|m| m.1) }
    fn sorted(&self) -> Vec<(u8, bool)> { let mut m = self.mods.clone(); m.sort_by_key(|m| m.0); m }
    pub fn code(&self) -> String { format!("{PREFIX}{}:{}", release_feed::escape(&self.name), self.sorted().iter().map(|(id, pre)| format!("{id}{}", if *pre { "*" } else { "" })).collect::<Vec<_>>().join(",")) }
    /// The pack and how many of its ids this catalog does not know, or the key of an error text.
    pub fn from_code(code: &str) -> Result<(Modpack, usize), &'static str> {
        const FORMAT: &str = "uts.modpacks.err_format";
        if code.trim().is_empty() { return Err("uts.modpacks.err_empty"); }
        let (name, ids) = code.trim().strip_prefix(PREFIX).and_then(|r| r.split_once(':')).ok_or(FORMAT)?;
        let mut p = Modpack { name: clean(&release_feed::unescape(name), "<>"), mods: Vec::new() };
        if p.name.is_empty() { p.name = "Modpack".into(); }
        let mut unknown = 0;
        for t in ids.split(',').filter(|t| !t.is_empty()).map(str::trim) {
            let id: u8 = t.strip_suffix('*').unwrap_or(t).trim().parse().map_err(|_| FORMAT)?;
            if mod_catalog::by_id(id).is_none() { unknown += 1; } else if !p.contains(id) { p.mods.push((id, t.ends_with('*'))); }
        }
        Ok((p, unknown))
    }
    /// "Forgotten Fixes, Chaos*, Host Tools"
    pub fn describe(&self) -> String {
        if self.mods.is_empty() { return "-".into(); }
        self.sorted().iter().map(|(id, pre)| mod_catalog::by_id(*id).map_or(format!("#{id}"), |e| e.short.into()) + if *pre { "*" } else { "" }).collect::<Vec<_>>().join(", ")
    }
}
/// The host's set-up: every mod it runs that guests need too, a prerelease where it runs a test build. None without an inventory.
pub fn from_host(name: &str) -> Option<Modpack> {
    let mut p = Modpack { name: name.into(), mods: Vec::new() };
    for (id, v) in ports::host_mods()? { if mod_catalog::by_id(id).is_some_and(|e| !e.not_shared()) && !p.contains(id) { p.mods.push((id, v.is_test())); } }
    Some(p)
}
/// This install: every catalog mod that is installed and switched on, all with the channel of "show test versions".
pub fn from_current(name: &str) -> Modpack {
    let pre = show_test_versions();
    Modpack { name: name.into(), mods: ENTRIES.iter().filter(|e| mod_catalog::state_of(e).0 != LocalModState::Missing && is_switched_on(e)).map(|e| (e.id, pre)).collect() }
}

// ---- applying

#[derive(Default)]
pub struct Applied { pub downloads: usize, pub enabled: usize, pub disabled: usize, pub errors: Vec<&'static str> }
pub fn apply(p: &Modpack) -> Applied {
    let mut r = Applied::default();
    for e in &ENTRIES { if let Err(err) = apply_one(e, p.get(e.id), &mut r) { r.errors.push(e.short); warning!("[Modpacks] {}: {err}", e.short); } }
    if r.enabled + r.disabled > 0 { restart::mark(); }
    info!("[Modpacks] applied '{}': {} download(s), {} on, {} off, {} error(s).", p.name, r.downloads, r.enabled, r.disabled, r.errors.len());
    r
}
fn apply_one(e: &'static CatalogEntry, want: Option<bool>, r: &mut Applied) -> io::Result<()> {
    let state = mod_catalog::state_of(e).0;
    if let Some(prerelease) = want {
        let path = if e.external { external_path(e)? } else { e.target_path() };
        // a DLL parked as .disabled comes back without a download
        if state != LocalModState::Active && parked_name(&path).is_file() && !path.is_file() { fs::rename(parked_name(&path), &path)?; r.enabled += 1; }
        else { mod_downloader::enqueue(e, mod_downloader::latest(prerelease)); r.downloads += 1; }
        if switch(e, true)? { r.enabled += 1; }
    } else if state != LocalModState::Missing && e.guid != ff_base::GUID && switch(e, false)? { r.disabled += 1; } // never this mod itself, it owns the Mod Manager
    Ok(())
}

// ---- the switch of one catalog mod

/// Set to run at the next start. For Submerged: its DLL is in place.
pub fn is_switched_on(e: &CatalogEntry) -> bool {
    if e.external { return external_path(e).is_ok_and(|p| p.is_file()); }
    if let Some(on) = mod_manager_core::all_mods().iter().find(|m| m.guid == e.guid).and_then(|m| m.enabled.as_ref()).map(|t| t.get()) { return on; }
    // not registered (never ran): the config file decides, default on
    fs::read_to_string(config_of(e)).ok().and_then(|t| Enabled::find(&t).value.map(|v| !t[v].eq_ignore_ascii_case("false"))).unwrap_or(true)
}
/// For the next start. True when something changed.
pub fn switch(e: &CatalogEntry, on: bool) -> io::Result<bool> {
    if e.external {
        let path = external_path(e)?;
        let parked = parked_name(&path);
        let (from, to) = if on { (&parked, &path) } else { (&path, &parked) };
        if !from.is_file() || on && path.is_file() { return Ok(false); }
        return fs::rename(from, to).map(|()| true);
    }
    let mods = mod_manager_core::all_mods();
    if let Some(t) = mods.iter().find(|m| m.guid == e.guid).and_then(|m| m.enabled.as_ref()) { if t.get() == on { return Ok(false); } t.set(on); return Ok(true); }
    let old = match fs::read_to_string(config_of(e)) { Ok(t) => t, Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(), Err(e) => return Err(e) };
    let Some(new) = with_enabled(&old, on) else { return Ok(false) };
    fs::write(config_of(e), new).map(|()| true)
}
fn parked_name(p: &Path) -> PathBuf { let mut s = p.as_os_str().to_owned(); s.push(".disabled"); s.into() }
/// Switched off by a modpack in an earlier session.
pub fn parked(e: &CatalogEntry) -> bool { external_path(e).is_ok_and(|p| parked_name(&p).is_file() && !p.is_file()) }
/// Where the DLL of a mod without a switch lies or lay, also in a sub-folder.
fn external_path(e: &CatalogEntry) -> io::Result<PathBuf> {
    let loaded = e.write_path();
    if loaded.is_file() || parked_name(&loaded).is_file() { return Ok(loaded); }
    let (want, mut found) = (format!("{}.disabled", e.asset).to_lowercase(), Vec::new());
    let mut open = vec![plugins::dir(Dir::Plugins).to_path_buf()];
    while let Some(d) = open.pop() {
        for f in fs::read_dir(d)?.flatten() {
            if f.file_type()?.is_dir() { open.push(f.path()); } else if f.file_name().to_string_lossy().to_lowercase() == want { found.push(f.path().with_extension("")); }
        }
    }
    if found.len() > 1 { return Err(io::Error::other(format!("several switched off copies of {}", e.name))); }
    Ok(found.pop().unwrap_or(loaded))
}

// A mod that never ran has no ConfigFile object yet, so its file is read and written by hand: "[General]", then "Enabled = true".
fn config_of(e: &CatalogEntry) -> PathBuf { plugins::dir(Dir::Config).join(format!("{}.cfg", e.guid)) }
/// The value of "Enabled" inside [General] (other sections have their own), and the start of that section.
struct Enabled { value: Option<Range<usize>>, section: Option<usize> }
impl Enabled {
    fn find(text: &str) -> Enabled {
        let Some(s) = Regex::new(r"(?m)^\[General\]\s*$").unwrap().find(text) else { return Enabled { value: None, section: None } };
        let end = text[s.end()..].find("\n[").map_or(text.len(), |i| s.end() + i);
        let value = Regex::new(r"(?m)^Enabled\s*=\s*(\S+)\s*$").unwrap().captures(&text[s.start()..end]).and_then(|c| c.get(1)).map(|v| s.start() + v.start()..s.start() + v.end());
        Enabled { value, section: Some(s.start()) }
    }
}
/// None: nothing to write.
fn with_enabled(text: &str, on: bool) -> Option<String> {
    match Enabled::find(text) {
        Enabled { value: Some(v), .. } => (!text[v.clone()].eq_ignore_ascii_case(&on.to_string())).then(|| format!("{}{on}{}", &text[..v.start], &text[v.end..])),
        Enabled { section: Some(s), .. } => { let i = text[s..].find('\n').map_or(text.len(), |i| s + i + 1); Some(format!("{}Enabled = {on}\n{}", &text[..i], &text[i..])) }
        _ if on => None, // no file, and "on" is the default
        _ => { let t = text.trim_end(); Some(format!("{t}{}[General]\nEnabled = {on}\n", if t.is_empty() { "" } else { "\n\n" })) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn codes() {
        let p = Modpack { name: "Meine Mods: äö".into(), mods: vec![(3, true), (1, false)] };
        assert_eq!(p.code(), "UTSPACK1:Meine%20Mods%3A%20%C3%A4%C3%B6:1,3*");
        assert_eq!(p.describe(), "Forgotten Fixes, Collection*");
        assert_eq!(Modpack::from_code(&format!(" {} ", p.code())), Ok((Modpack { mods: vec![(1, false), (3, true)], ..p }, 0)));
        let (q, unknown) = Modpack::from_code("UTSPACK1:%3Cb%3E%00x:4, 4*,99,200*,").unwrap();
        assert_eq!((q, unknown), (Modpack { name: "bx".into(), mods: vec![(4, false)] }, 2));
        for (c, e) in [("", "uts.modpacks.err_empty"), ("UTSPACK2:a:1", "uts.modpacks.err_format"), ("UTSPACK1:a", "uts.modpacks.err_format"), ("UTSPACK1:a:x", "uts.modpacks.err_format"), ("UTSPACK1:a:256", "uts.modpacks.err_format")] { assert_eq!(Modpack::from_code(c), Err(e)); }
        assert_eq!((clean(&"x".repeat(50), "").len(), clean(" a\u{200B}<b>:😀 ", "<>:").as_str()), (40, "ab"));
    }
    #[test]
    fn config_files() {
        let cfg = "[Lobby]\r\n\r\nEnabled = true\r\n\r\n[General]\r\n\r\n## Enable\r\nEnabled = true\r\n\r\n[Other]\r\nEnabled = true\r\n";
        assert_eq!(with_enabled(cfg, true), None);
        let off = with_enabled(cfg, false).unwrap();
        assert_eq!(off, cfg.replace("## Enable\r\nEnabled = true", "## Enable\r\nEnabled = false"));
        assert_eq!(&off[Enabled::find(&off).value.unwrap()], "false");
        assert_eq!(with_enabled("[General]\nX = 1\n", false).unwrap(), "[General]\nEnabled = false\nX = 1\n");
        assert_eq!((with_enabled("", true), with_enabled("", false).unwrap().as_str(), with_enabled("[A]\nx = 1\n", false).unwrap().as_str()), (None, "[General]\nEnabled = false\n", "[A]\nx = 1\n\n[General]\nEnabled = false\n"));
    }
}
