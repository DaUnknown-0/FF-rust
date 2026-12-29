//! The updater of this mod, the ones for installed mods without their own (CatalogUpdater), and what they show in the main menu: with
//! the Mod Manager on, no mod announces its own update, one announcement names all mods that have one.
use crate::mod_catalog::{self, CatalogEntry};
use crate::mod_manager_core::{self, ModInfo};
use crate::mod_updater::{Setup, UpdaterCore};
use crate::mod_manager_button;
use ff_base::prelude::*;
use std::rc::Rc;

#[derive(Default)]
struct State { own: RefCell<Option<Rc<UpdaterCore>>>, others: RefCell<Vec<(&'static str, Rc<UpdaterCore>)>>, announced: Cell<bool>, menu: Held<MainMenuManager> }
static S: MainCell<RefCell<Option<Rc<State>>>> = MainCell::new(RefCell::new(None));
fn state() -> Rc<State> { S.borrow_mut().get_or_insert_default().clone() }

pub fn own() -> Option<Rc<UpdaterCore>> { state().own.borrow().clone() }
/// NULL or destroyed outside the main menu.
pub fn main_menu() -> MainMenuManager { state().menu.get() }

/// Once, when the mod loads. The check begins with the first frame, when the other mods are there too.
pub fn start() {
    let core = UpdaterCore::new(Setup { entry: &mod_catalog::ENTRIES[0], running: ff_base::VERSION, color: Color::GREEN, anchor: v2(0.458, 0.39), number: 6973, delay: 2.0, settle: 0.6 }); // after the announcements of all other mods
    *state().own.borrow_mut() = Some(core.clone());
    task::spawn(async move { core.start(); start_others(); });
}
fn start_others() { for m in mod_manager_core::all_mods().iter() { if let Some(e) = m.needs_catalog_updater() { for_mod(m, e); } } }
/// Place of the button in the main menu, number of the announcement and how long it waits: as every mod has them in C#.
const PLACES: [(&str, f32, f32, i32, f32); 7] = [
    ("com.tormod.chancemodifier", 0.458, 0.21, 6970, 0.0), ("com.trackerteam.hostfix", 0.458, 0.30, 6971, 1.5), ("com.tormod.nightfall", 0.458, 0.57, 6972, 1.8), ("com.tormod.unknownscollection", 0.458, 0.48, 6974, 0.0),
    ("com.daunknown0.atlas", 0.458, 0.66, 6975, 1.8), ("com.daunknown.unknownshalloween", 0.458, 0.75, 6976, 1.8), ("com.daunknown.unknownscoldcase", 0.458, 0.84, 6977, 1.8),
];
/// The updater from here for a mod that has none, started on first use.
pub fn for_mod(m: &ModInfo, entry: &'static CatalogEntry) -> Option<Rc<UpdaterCore>> {
    let s = state();
    if let Some((_, c)) = s.others.borrow().iter().find(|o| o.0 == entry.guid) { return Some(c.clone()); }
    let running = m.version.filter(|_| m.running && s.own.borrow().is_some())?;
    let color = m.color.lerp(Color::WHITE, 0.5); // Smokescreen's grey is hard to read on the button
    let other = if entry.guid == mod_catalog::TOR.guid { (0.629, 0.214, 6979) } else { (0.629, 0.124, 6978) }; // Smokescreen's place and number
    let (x, y, number, delay) = PLACES.iter().find(|p| p.0 == entry.guid).map_or((other.0, other.1, other.2, 1.8), |p| (p.1, p.2, p.3, p.4));
    let core = UpdaterCore::new(Setup { entry, running, color, anchor: v2(x, y), number, delay, settle: 0.2 });
    s.others.borrow_mut().push((entry.guid, core.clone()));
    info!("[Updater] {} {running} has no updater of its own, looking for updates from here.", entry.name);
    core.start();
    Some(core)
}

// First, before the menu and TOR's patches: sceneLoaded in C#. The button of the Mod Manager is a copy of the quit button, which TOR
// makes smaller afterwards.
patch! { MAIN_MENU = MainMenuManager::M_Start, (this: MainMenuManager); prefix @FIRST {
    let s = state();
    s.menu.set(this);
    if let Err(e) = guard(mod_manager_button::show) { error!("[ModManager] button: {e}"); }
    let running: Vec<_> = s.own.borrow().iter().cloned().chain(s.others.borrow().iter().map(|o| o.1.clone())).collect();
    for c in running { c.offer(); }
    start_others();
    if mod_manager_core::is_mod_manager_enabled() && !s.announced.replace(true) { task::spawn(announce_all()); }
    Run
} }

/// One announcement with every mod that has an update.
async fn announce_all() {
    let mods = mod_manager_core::all_mods();
    // until every running mod has finished its release check, 20 seconds at most
    for _ in 0..80 { if mods.iter().all(|m| !m.running || m.check_completed()) { break; } task::wait(0.25).await; }
    let names: Vec<String> = mods.iter().filter(|m| m.running && m.has_update()).map(|m| trf("uts.updater.mod_list_line", &[&m.name, &m.version_text()])).collect();
    if names.is_empty() { return; }
    let (one, list) = (names.len() == 1, names.join("\n"));
    // A singular and a plural sentence where the language has them, the old form with a suffix otherwise.
    let key = if one { "uts.updater.consolidated_announcement_one" } else { "uts.updater.consolidated_announcement_many" };
    let text = if loc::active_has(key) { trf(key, &[&list]) } else { trf("uts.updater.consolidated_announcement", &[&if one { "" } else { "s" }, &list]) };
    if let Some(c) = own() { c.announce(text, tr("uts.updater.consolidated_short_title"), tr("uts.updater.consolidated_title"), String::new()).await; }
}
