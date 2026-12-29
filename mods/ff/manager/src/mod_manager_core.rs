//! Registry of all mods. They write their data into the AppDomain, so no mod needs a reference to another.
use crate::rust_switch;
use crate::mod_catalog::{self, CatalogEntry};
use crate::mod_updater::UpdaterCore;
use crate::{plugins, uts_updater};
use ff_base::prelude::*;
use ff_base::version::Version;
use host::{Cfg, Pass, Thunk};
use std::rc::Rc;

/// A ConfigEntry of some mod.
pub enum Toggle { Entry(Managed), Own(&'static Cfg<bool>) }
impl Toggle {
    fn of(m: Managed) -> Option<Toggle> { m.is("BepInEx.Configuration.ConfigEntry{bool}").then_some(Toggle::Entry(m)) }
    pub fn get(&self) -> bool { match self { Toggle::Entry(e) => thunk!("get|BepInEx.Configuration.ConfigEntry{bool}|Value" => bool, e => &Managed), Toggle::Own(c) => c.get() } }
    /// Also writes the mod's config file.
    pub fn set(&self, on: bool) {
        match self {
            Toggle::Own(c) => c.set(on),
            Toggle::Entry(e) => {
                thunk!("set|BepInEx.Configuration.ConfigEntry{bool}|Value" => (), e => &Managed, on => bool);
                let file = thunk!("get|BepInEx.Configuration.ConfigEntryBase|ConfigFile" => Managed, e => &Managed);
                thunk!("call|BepInEx.Configuration.ConfigFile|Save" => (), &file => &Managed);
            }
        }
    }
}

pub struct ModInfo {
    pub guid: String, pub name: String, pub version: Option<Version>, pub owner: String, pub repo: String, pub color: Color,
    pub enabled: Option<Toggle>,
    /// The Rust version of the mod is the one that is loaded.
    pub rust: bool,
    /// Active since the start of the game. Differs from `enabled` once the player switches it: that takes a restart.
    pub running: bool,
    /// A switch of the mod that works at once.
    pub extra: Option<Toggle>, pub extra_label: Option<String>,
    /// Folders and files of the mod, relative to the BepInEx folder, that DELETE takes along. None: see `mod_manager_delete`.
    pub delete_paths: Option<Vec<String>>,
    updater: Link,
}
/// Who looks for updates of a mod. `None`: only distributed locally, there are none.
enum Link { None, Own, Catalog(&'static CatalogEntry), Foreign(&'static Foreign) }

impl ModInfo {
    fn core(&self) -> Option<Rc<UpdaterCore>> { match self.updater { Link::Own => uts_updater::own(), Link::Catalog(e) => uts_updater::for_mod(self, e), _ => None } }
    fn ask<R: Pass>(&self, what: Ask, arg: Option<bool>, core: impl FnOnce(&Rc<UpdaterCore>) -> R) -> Option<R> { match self.updater { Link::Foreign(f) => f.call(what, arg), _ => self.core().map(|c| core(&c)) } }
    pub fn has_update(&self) -> bool { self.ask(Ask::HasUpdate, None, |c| c.has_update()) == Some(true) }
    pub fn trigger_update(&self) { self.ask(Ask::TriggerUpdateFromManager, None, |c| c.install_update()); }
    /// 0 nothing, 1 downloading, 2 installed (restart needed), 3 failed
    pub fn update_state(&self) -> i32 { self.ask(Ask::GetUpdateState, None, |c| c.state()).unwrap_or(0) }
    pub fn update_progress(&self) -> f32 { self.ask(Ask::GetUpdateProgress, None, |c| c.progress()).unwrap_or(0.0) }
    /// The release check has ended, one way or the other. True for a mod without an updater.
    pub fn check_completed(&self) -> bool { matches!(self.updater, Link::None) || self.ask(Ask::GetCheckCompleted, None, |c| c.check_completed()) == Some(true) }
    pub fn trigger_check(&self) { self.ask(Ask::TriggerCheckFromManager, None, |c| c.check()); }
    /// None: the mod has no notes to offer.
    pub fn release_notes(&self) -> Option<String> {
        match self.updater { Link::Foreign(f) => f.call::<Str>(Ask::GetReleaseNotes, None).filter(|s| !s.is_null()).map(|s| s.to_string()), _ => self.core().map(|c| c.release_notes()) }
    }
    /// Switching to this channel would install another version than the running one (also an older one).
    pub fn has_channel_release(&self, stable: bool) -> bool { self.ask(Ask::HasChannelRelease, Some(stable), |c| c.has_channel_release(stable)) == Some(true) }
    pub fn switch_channel(&self, stable: bool) { self.ask(Ask::TriggerChannelSwitch, Some(stable), |c| c.install_channel(stable)); }
    /// False: the check failed, "up to date" would be a guess.
    pub fn releases_loaded(&self) -> bool { self.ask(Ask::ReleasesLoaded, None, |c| c.releases_loaded()) != Some(false) }
    /// This mod has no updater of its own in the installed version.
    pub fn needs_catalog_updater(&self) -> Option<&'static CatalogEntry> { if let Link::Catalog(e) = self.updater { Some(e) } else { None } }
    pub fn version_text(&self) -> String { self.version.map(|v| v.to_string()).unwrap_or_default() }
}

// ---- updaters of the other mods, C# components with a static `Instance`

#[derive(Clone, Copy)]
enum Ask { HasUpdate, TriggerUpdateFromManager, GetUpdateState, GetUpdateProgress, GetCheckCompleted, TriggerCheckFromManager, GetReleaseNotes, HasChannelRelease, TriggerChannelSwitch, ReleasesLoaded }
/// `gone`: this version of the mod does not have the member (bit 31: the type).
struct Foreign { guid: &'static str, instance: Thunk, calls: [Thunk; 10], gone: Cell<u32>, known: Cell<bool> }
macro_rules! foreign { ($($guid:literal $t:literal)*) => { [$(Foreign { guid: $guid, instance: Thunk::new(concat!("sget|", $t, "|Instance")), calls: [
    Thunk::new(concat!("call|", $t, "|HasUpdate")), Thunk::new(concat!("call|", $t, "|TriggerUpdateFromManager")), Thunk::new(concat!("call|", $t, "|GetUpdateState")), Thunk::new(concat!("call|", $t, "|GetUpdateProgress")),
    Thunk::new(concat!("call|", $t, "|GetCheckCompleted")), Thunk::new(concat!("call|", $t, "|TriggerCheckFromManager")), Thunk::new(concat!("call|", $t, "|GetReleaseNotes")), Thunk::new(concat!("call|", $t, "|HasChannelRelease")),
    Thunk::new(concat!("call|", $t, "|TriggerChannelSwitch")), Thunk::new(concat!("call|", $t, "|ReleasesLoaded"))], gone: Cell::new(0), known: Cell::new(false) }),*] }; }
static UPDATERS: MainCell<[Foreign; 8]> = MainCell::new(foreign! {
    "com.tormod.chancemodifier" "TOR_ChanceModifier.ChanceModUpdater"
    "com.trackerteam.hostfix" "HostFixPlugin.HostFixUpdater"
    "com.tormod.unknownscollection" "UnknownsCollection.UnknownsCollectionUpdater"
    "com.tormod.nightfall" "Nightfall.NightfallUpdater"
    "com.daunknown0.atlas" "UnknownsAtlas.AtlasUpdater"
    "com.daunknown.unknownshalloween" "UnknownsHalloween.HalloweenUpdater"
    "com.daunknown.unknownscoldcase" "UnknownsColdCase.ColdCaseUpdater"
    "com.daunknown.smokescreen" "UnknownsSmokescreen.SmokescreenUpdater"
});
impl Foreign {
    fn exists(&self) -> bool {
        if !self.known.replace(true) && guard(|| self.instance.get()).is_err() { self.gone.set(!0); }
        self.gone.get() != !0
    }
    /// None while there is no instance yet, or when this version of the mod does not have the method.
    fn call<R: Pass>(&self, what: Ask, arg: Option<bool>) -> Option<R> {
        let t = &self.calls[what as usize];
        if self.gone.get() >> what as u32 & 1 == 1 { return None; }
        if guard(|| t.get()).is_err() { self.gone.set(self.gone.get() | 1 << what as u32); return None; }
        type Me = <Obj as Pass>::Raw;
        type Flag = <bool as Pass>::Raw;
        let r = guard(|| unsafe {
            let instance: unsafe extern "C" fn() -> Me = core::mem::transmute(self.instance.get());
            let me = Obj::take(instance());
            self.instance.check();
            if me.is_null() { return None; }
            let v = match arg {
                None => core::mem::transmute::<usize, unsafe extern "C" fn(Me) -> R::Raw>(t.get())(me.give()),
                Some(b) => core::mem::transmute::<usize, unsafe extern "C" fn(Me, Flag) -> R::Raw>(t.get())(me.give(), b.give()),
            };
            t.check();
            Some(R::take(v))
        });
        r.unwrap_or_else(|e| { warning!("[ModManager] updater of {}: {e}", self.guid); None })
    }
}

// ---- the list

const PREFIX: &str = "ModManager.RegisteredMod.";
fn manifest() -> Vec<String> {
    static ALL: Thunk = Thunk::new("all|System.Collections.Generic.List{string}");
    let m = host::data("ModManager.Manifest");
    if m.is("System.Collections.Generic.List{string}") { plugins::copy(&ALL, &m).into_iter().map(|[s]| plugins::text(Str(s as _))).collect() } else { Vec::new() }
}
/// All registered mods. Kept for 2 seconds, or until another one registers.
pub fn all_mods() -> Rc<Vec<ModInfo>> {
    static KNOWN: MainCell<RefCell<(Option<Rc<Vec<ModInfo>>>, f32, usize)>> = MainCell::new(RefCell::new((None, 0.0, 0)));
    let now = engine::real_time();
    let mut guids = manifest();
    let count = guids.len();
    let before = KNOWN.borrow().0.clone();
    if let Some(l) = &before { let k = KNOWN.borrow(); if k.2 == count && now - k.1 < 2.0 { return l.clone(); } }
    // Mods from before the manifest write their entry directly.
    const KNOWN_GUIDS: [&str; 8] = ["com.tormod.chancemodifier", "com.trackerteam.hostfix", ff_base::GUID, "com.tormod.nightfall", "com.daunknown0.atlas", "com.daunknown.unknownshalloween", "com.daunknown.smokescreen", "com.daunknown.unknownscoldcase"];
    for g in KNOWN_GUIDS { if !guids.iter().any(|x| x == g) { guids.push(g.into()); } }
    let mods: Vec<ModInfo> = guids.iter().filter_map(|g| guard(|| read(g)).unwrap_or_else(|e| { error!("Failed to convert mod data for {g}: {e}"); None })).collect();
    if before.is_none_or(|b| b.len() != mods.len()) { info!("Mod Manager: Found {} mods (Manifest: {count}, Hardcoded: {})", mods.len(), KNOWN_GUIDS.len()); }
    let mods = Rc::new(mods);
    *KNOWN.borrow_mut() = (Some(mods.clone()), now, count);
    mods
}
fn read(guid: &str) -> Option<ModInfo> {
    static ALL: Thunk = Thunk::new("all|System.Collections.Generic.Dictionary{string,System.Object}");
    static PATHS: Thunk = Thunk::new("all|string[]");
    let data = host::data(&format!("{PREFIX}{guid}"));
    if !data.is("System.Collections.Generic.Dictionary{string,System.Object}") { return None; }
    let mut data: Vec<(String, Managed)> = plugins::copy(&ALL, &data).into_iter().map(|[k, v]| (plugins::text(Str(k as _)), Managed::from_raw(v))).collect();
    let mut take = |key: &str| data.iter().position(|(k, _)| k == key).map(|i| data.swap_remove(i).1);
    let text = |m: Option<Managed>, other: &str| m.map_or(other.to_string(), |m| m.as_text().unwrap_or_default());
    let guid = text(take("Guid"), guid);
    let own = guid == ff_base::GUID;
    let color = take("ButtonColor").filter(|c| c.is("UnityEngine.Color")).map_or(Color::WHITE, |c| Color::new(
        thunk!("get|UnityEngine.Color|r" => f32, &c => &Managed), thunk!("get|UnityEngine.Color|g" => f32, &c => &Managed), thunk!("get|UnityEngine.Color|b" => f32, &c => &Managed), thunk!("get|UnityEngine.Color|a" => f32, &c => &Managed)));
    let running = take("RuntimeEnabled").filter(|r| r.is("System.Boolean")).is_none_or(|r| r.as_bool());
    let rust = rust_switch::is_rust(&guid);
    // one repository per mod, for the Rust version as well; private ones have none
    let native = if rust { mod_catalog::in_rust(&guid) } else { None };
    let updater = match UPDATERS.iter().find(|u| u.guid == guid) {
        _ if own => Link::Own,
        _ if rust => native.map_or(Link::None, Link::Catalog),
        Some(u) if u.exists() => Link::Foreign(u),
        // An installed version without an updater gets ours.
        _ => match mod_catalog::by_guid(&guid) { Some(e) if !e.external => Link::Catalog(e), _ => Link::None },
    };
    Some(ModInfo {
        name: text(take("Name"), "Unknown"),
        version: if own { Some(ff_base::VERSION) } else { match take("Version") { None => Some(Version([1, 0, 0, -1])), Some(v) if v.is("System.Version") => Version::parse(&v.show()), Some(_) => None } },
        owner: text(take("RepositoryOwner"), ""), repo: { let r = text(take("RepositoryName"), ""); native.map_or(r, |e| e.rust.into()) }, color,
        enabled: take("Enabled").and_then(Toggle::of), running,
        extra: if own { running.then_some(Toggle::Own(&crate::MOD_SYNC)) } else { take("ExtraToggle").and_then(Toggle::of) },
        extra_label: if own { Some(tr("uts.modsync.title")) } else { take("ExtraToggleLabel").and_then(|l| l.as_text()) },
        delete_paths: take("DeletePaths").filter(|p| p.is("string[]")).map(|p| plugins::copy(&PATHS, &p).into_iter().map(|[s]| plugins::text(Str(s as _))).collect()),
        rust, guid, updater,
    })
}

// ---- update checks

/// `mark` at the start of the game, when the updaters look for themselves.
static LAST_CHECK: MainCell<Cell<Option<f32>>> = MainCell::new(Cell::new(None));
pub fn mark_update_check_now() { LAST_CHECK.set(Some(engine::real_time())); }
/// Opening the Mod Manager asks GitHub again, once a minute at most.
pub fn maybe_check_for_updates() {
    let now = engine::real_time();
    if let Some(t) = LAST_CHECK.get().filter(|t| now - t < 60.0) { info!("Mod Manager: no update check, the last one was {:.0}s ago.", now - t); return; }
    LAST_CHECK.set(Some(now));
    let mods = all_mods();
    let ask = || mods.iter().filter(|m| m.running && !m.owner.trim().is_empty() && !m.repo.trim().is_empty());
    ask().for_each(|m| m.trigger_check());
    info!("Mod Manager: checking {} mod(s) for updates.", ask().count());
}
/// Shared by all mods: with the manager on, none of them shows an update itself.
pub fn set_mod_manager_enabled(on: bool) { host::set_data("ModManager.IsEnabled", &Managed::bool(on)); }
pub fn is_mod_manager_enabled() -> bool { host::data("ModManager.IsEnabled").as_bool() }
