//! The ONLY trust anchor of the mod sync: not a single byte that came in over the network may end up in a URL, a file path or a file
//! name. The host sends a catalog ID (one byte); everything needed to fetch a DLL is compiled into the table below. No mod NAME travels
//! over the wire either, names are looked up here.
//!
//! IDS ARE PERMANENT. Never re-use or re-number an entry, only append: an older client resolves the ID with ITS table.
use crate::{mod_manager_core, modpacks, plugins, release_feed};
use ff_base::prelude::*;
use ff_base::version::Version;
use host::Dir;
use std::cell::OnceCell;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug)]
pub struct CatalogEntry {
    pub id: u8, pub guid: &'static str, pub name: &'static str, pub owner: &'static str, pub repo: &'static str,
    /// File name in the release and in the plugins folder. Never the name that GitHub sends.
    pub asset: &'static str,
    /// Label for the host's Mod-Check lines
    pub short: &'static str,
    /// Runs on the host only: never offered to a guest, never "missing" in the host view.
    pub host_only: bool,
    /// A personal tool: never "missing" or "different", never offered by the sync or a host modpack.
    pub local_only: bool,
    /// Counts only while the mod publishes its handshake column (Atlas: while one of its maps is chosen).
    pub board_gated: bool,
    /// From outside this family (Submerged): never registers, so "loaded" already means "running".
    pub external: bool,
    /// Only this exact version may be synced.
    pub pinned: Option<Version>,
    /// Short tag behind this mod's options in the settings list and the search
    pub tag: Option<&'static str>,
    /// Plugin that must be loaded before this mod is offered
    pub requires: Option<&'static str>,
    /// Repository with the releases of the Rust version, "" when there is none
    pub rust: &'static str,
}
const fn entry(id: u8, guid: &'static str, name: &'static str, repo: &'static str, asset: &'static str, short: &'static str, tag: Option<&'static str>, rust: &'static str) -> CatalogEntry {
    CatalogEntry { id, guid, name, owner: "DaUnknown-0", repo, asset, short, host_only: false, local_only: false, board_gated: false, external: false, pinned: None, tag, requires: None, rust }
}
/// Append only. Id 0 is reserved for "a mod outside this catalog": counted, never named, never offered.
pub static ENTRIES: [CatalogEntry; 10] = [
    entry(1, ff_base::GUID, ff_base::NAME, ff_base::REPO_NAME, "UsefulTORStuff.dll", "Forgotten Fixes", Some("FF"), "FF-rust"),
    entry(2, "com.tormod.chancemodifier", "TOR - Unknown Chaos", "TOR-Chance", "TOR-ChanceModifier.dll", "Chaos", Some("Chance"), "Chance-rust"),
    entry(3, "com.tormod.unknownscollection", "Unknown's Collection", "UnknownsCollection", "UnknownsCollection.dll", "Collection", Some("UC"), "UC-rust"),
    CatalogEntry { host_only: true, ..entry(4, "com.trackerteam.hostfix", "TOR - Host Tools", "TOR-Host-Fix", "HostFixPlugin.dll", "Host Tools", None, "HostTools-rust") },
    entry(5, "com.tormod.nightfall", "Nightfall", "Nightfall", "Nightfall.dll", "Nightfall", Some("NF"), "Nightfall-rust"),
    CatalogEntry { board_gated: true, ..entry(6, "com.daunknown0.atlas", "Unknown's Atlas", "UnknownsAtlas", "UnknownsAtlas.dll", "Atlas", None, "Atlas-rust") },
    // Pinned to the release for Among Us 2024.11.26 that was tested with TOR and our mods. Needs Reactor, which the TOR package ships.
    CatalogEntry { owner: "SubmergedAmongUs", external: true, pinned: Some(Version([2025, 1, 30, -1])), requires: Some("gg.reactor.api"), ..entry(7, "Submerged", "Submerged", "Submerged", "Submerged.dll", "Submerged", None, "") },
    entry(8, "com.daunknown.unknownshalloween", "Unknown's Halloween", "UnknownsHalloween", "UnknownsHalloween.dll", "Halloween", Some("HW"), "Halloween-rust"),
    CatalogEntry { local_only: true, ..entry(9, "com.daunknown.smokescreen", "Unknown's Smokescreen", "UnknownsSmokescreen", "UnknownsSmokescreen.dll", "Smokescreen", None, "Smokescreen-rust") },
    entry(10, "com.daunknown.unknownscoldcase", "Unknown's Cold Case", "UnknownsColdCase", "UnknownsColdCase.dll", "Cold Case", Some("CC"), "ColdCase-rust"),
];
/// Not in the list above: every player has it, and in C# it comes from its own team. Only its Rust version gets its updates from here.
pub static TOR: CatalogEntry = entry(0, "me.eisbison.theotherroles", "The Other Roles", "TOR-rust", "TheOtherRoles.dll", "The Other Roles", None, "TOR-rust");
/// Where the updates of a mod that runs in Rust come from.
pub fn in_rust(guid: &str) -> Option<&'static CatalogEntry> { ENTRIES.iter().chain([&TOR]).find(|e| e.guid == guid && !e.rust.is_empty()) }
pub fn by_id(id: u8) -> Option<&'static CatalogEntry> { ENTRIES.iter().find(|e| e.id == id) }
pub fn by_guid(guid: &str) -> Option<&'static CatalogEntry> { ENTRIES.iter().find(|e| e.guid == guid) }
/// Tag of the mod whose options come from this assembly (the DLL's name without its ending).
fn option_tag(assembly: &str) -> Option<&'static str> { ENTRIES.iter().find(|e| e.asset.strip_suffix(".dll") == Some(assembly)).and_then(|e| e.tag) }
provide! { option_tag = option_tag; }

impl CatalogEntry {
    /// Not part of the shared lobby setup.
    pub fn not_shared(&self) -> bool { self.host_only || self.local_only }
    pub fn allows(&self, v: Option<Version>) -> bool { self.pinned.is_none_or(|p| v.is_some_and(|v| release_feed::compare(v, p).is_eq())) }
    pub fn target_path(&self) -> PathBuf { plugins::dir(Dir::Plugins).join(self.asset) }
    /// Where an update goes: over the DLL that is loaded, when it lies inside the plugins folder (a sub-folder or another file name
    /// would otherwise end up with a second copy beside it).
    pub fn write_path(&self) -> PathBuf { plugins::dll_of(self.guid).unwrap_or_else(|| self.target_path()) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LocalModState { Missing = 0, Active = 1, Disabled = 2 }
pub struct LocalEntry { pub entry: &'static CatalogEntry, pub state: LocalModState, /** None when missing */ pub version: Option<Version> }
/// One row per catalog entry, and how many loaded plugins the catalog does not know.
pub struct Inventory { pub rows: Vec<LocalEntry>, pub unknown: usize }

/// Computed once: BepInEx loads plugins only at the start. Never ask during load, mods register at the end of theirs.
pub fn inventory() -> &'static Inventory {
    static ONCE: MainCell<OnceCell<Inventory>> = MainCell::new(OnceCell::new());
    ONCE.get_or_init(|| {
        let (loaded, running) = (plugins::all(), mod_manager_core::all_mods());
        let rows: Vec<LocalEntry> = ENTRIES.iter().map(|entry| {
            let row = |state, version| LocalEntry { entry, state, version };
            match loaded.iter().find(|p| p.guid == entry.guid && p.version.is_some()) {
                Some(p) if entry.external => row(LocalModState::Active, p.version),
                // Registered = running, and its version is the exact one: BepInEx only knows three numbers.
                Some(p) => match running.iter().find(|m| m.running && m.guid == entry.guid).and_then(|m| m.version) { Some(v) => row(LocalModState::Active, Some(v)), None => row(LocalModState::Disabled, p.version) },
                // Parked by a modpack: switched off, not missing, or the sync would offer to download it right back.
                None if entry.external && modpacks::parked(entry) => row(LocalModState::Disabled, None),
                None => row(LocalModState::Missing, None),
            }
        }).collect();
        let unknown = loaded.iter().filter(|p| p.version.is_some() && by_guid(&p.guid).is_none() && !never_syncable(&p.guid)).count();
        let list: Vec<String> = rows.iter().map(|r| format!("{} {:?}{}", r.entry.short, r.state, r.version.map(|v| format!(" {v}")).unwrap_or_default())).collect();
        info!("[ModSync] local inventory: {}; unknown plugins {unknown}", list.join(", "));
        Inventory { rows, unknown }
    })
}
/// The base install everybody has, and our own tooling that is not distributed: never "a mod the host runs that you are missing".
fn never_syncable(guid: &str) -> bool {
    let low = guid.to_lowercase();
    matches!(guid, "me.eisbison.theotherroles" | "gg.reactor.api" | crate::FAST_START)
        || ff_base::local_tools::is_plugin(guid)
        || low.starts_with("com.bepinex") || low.starts_with("gg.reactor") || low.contains("regioninstall")
}
/// Loaded by BepInEx at all, running or not.
pub fn is_loaded(guid: &str) -> bool { plugins::all().iter().any(|p| p.guid == guid && p.version.is_some()) }
pub fn state_of(e: &CatalogEntry) -> (LocalModState, Option<Version>) { inventory().rows.iter().find(|r| r.entry.id == e.id).map_or((LocalModState::Missing, None), |r| (r.state, r.version)) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn table() {
        for (i, e) in ENTRIES.iter().enumerate() { assert!(e.id as usize == i + 1 && e.asset.ends_with(".dll")); }
        let s = by_guid("Submerged").unwrap();
        assert!(s.allows(Version::parse("2025.1.30")) && s.allows(Version::parse("2025.1.30.0")) && !s.allows(Version::parse("2025.2.0")) && !s.allows(None) && by_id(1).unwrap().allows(None));
        assert_eq!((option_tag("UnknownsCollection"), option_tag("UnknownsAtlas"), option_tag("x")), (Some("UC"), None, None));
        assert!(in_rust(TOR.guid).is_some() && by_guid(TOR.guid).is_none() && in_rust("Submerged").is_none() && ENTRIES.iter().all(|e| e.external || e.rust.ends_with("-rust")));
        assert!(never_syncable("com.BepInEx.x") && never_syncable("at.duikbo.regioninstall") && !never_syncable("com.other.mod"));
    }
}
