//! The modded game keeps its settings and its player data in files of its own (settings.amogus_TOR), so the plain game and this
//! one do not overwrite each other. The first start copies the plain files.
use ff_base::prelude::*;

const SUFFIX: &str = "_TOR";
il2::cfg! { ENABLED: bool = ("SaveFiles", "Separate", true,
    "Keep this modded game's settings.amogus and player.amogus apart from the plain game (files settings.amogus_TOR / player.amogus_TOR). The first start copies the plain files once."); }
static READY: MainCell<RefCell<Vec<String>>> = MainCell::new(RefCell::new(Vec::new()));

patch! { SETTINGS = SettingsData::M_FileName, (this: SettingsData) -> (name: Str); postfix { name = redirect(name); } }
patch! { PLAYER = PlayerData::M_FileName, (this: PlayerData) -> (name: Str); postfix { name = redirect(name); } }
fn redirect(name: Str) -> Str {
    if name.is_null() || name.is_empty() || !ENABLED.get() { return name; }
    let plain = name.to_string();
    if plain.ends_with(SUFFIX) { return name; }
    let own = plain.clone() + SUFFIX;
    let new = !READY.borrow().contains(&plain);
    if new {
        if let Err(e) = copy_once(&plain, &own) { warning!("[SaveFiles] copy {plain} -> {own} failed: {e}"); }
        READY.borrow_mut().push(plain);
    }
    Str::new(&own)
}
fn copy_once(plain: &str, own: &str) -> std::io::Result<()> {
    let dir = std::path::PathBuf::from(Application::persistentDataPath().to_string());
    let (from, to) = (dir.join(plain), dir.join(own));
    if to.exists() { info!("[SaveFiles] using {own}"); }
    else if from.exists() { std::fs::copy(from, to)?; info!("[SaveFiles] first start: copied {plain} -> {own}"); }
    else { info!("[SaveFiles] {own} starts fresh (no {plain} to copy)"); }
    Ok(())
}
/// The game may have read its settings before our patch was there.
pub fn reload_early() {
    if !ENABLED.get() { return; }
    let done = guard(|| {
        if !DataManager::IsSettingsLoaded() { return; }
        DataManager::Settings().ForceLoad();
        let music = guard(|| DataManager::Settings().Audio().MusicVolume()).unwrap_or(-1.0);
        info!("[SaveFiles] settings had been read before the patch; reloaded from settings.amogus_TOR (music volume {music:.4})");
    });
    if let Err(e) = done { warning!("[SaveFiles] reloading the settings failed: {e}"); }
}
