//! Switches, data and start of the notes. Players write a note to the author with a key or the bug button; it waits on their
//! disk until both meet in a lobby.
use crate::replies::Replies;
use crate::store::Store;
use crate::{net, panel};
use ff_base::prelude::*;
use host::Dir;

const STANDALONE: &str = "com.daunknown.unknownsfeedback";
il2::cfg! {
    pub ENABLED: bool = ("Feedback", "Enabled", true, "Feedback notes to the mod's author: the bug button (lobby and round) or the hotkey opens a note editor.");
    HOTKEY: String = ("Feedback", "Hotkey", "F4", "Key that opens the feedback editor (Unity KeyCode name, e.g. F4, F7, Insert)");
    pub SHOW_BUTTON: bool = ("Feedback", "ShowButton", true, "Show the small bug button at the top right in the lobby and during a round.");
    HARD_LOCK: bool = ("Feedback", "HardInputLock", true, "While the editor is open, no key reaches the game or any mod (native input lock). Off: only movement and ability hotkeys are blocked.");
}
provide! { hard_input_lock = || HARD_LOCK.get(); }

pub struct Data { pub store: Store, pub replies: Replies }
static DATA: MainCell<RefCell<Option<Data>>> = MainCell::new(RefCell::new(None));
static ACTIVE: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
static KEY: MainCell<Cell<KeyCode>> = MainCell::new(Cell::new(KeyCode::None));

/// The files are read and the notes are switched on.
#[inline]
pub fn active() -> bool { ACTIVE.get() }
pub fn hotkey() -> KeyCode { KEY.get() }
/// Works on the notes. Not from within itself.
pub fn with<R>(f: impl FnOnce(&mut Data) -> R) -> Option<R> { DATA.borrow_mut().as_mut().map(f) }

/// The key with this name (any case) or number.
pub fn key_named(name: &str, or: KeyCode) -> KeyCode {
    let n = name.trim();
    if let Ok(i) = n.parse() { return KeyCode(i); }
    (0..600).map(KeyCode).find(|k| k.name().is_some_and(|x| x.eq_ignore_ascii_case(n))).unwrap_or(or)
}

/// Once, after the patches are in.
pub fn init() {
    if !ENABLED.get() { return info!("[Feedback] disabled in config"); }
    KEY.set(key_named(&HOTKEY.get(), KeyCode::F4));
    let dir = host::path(Dir::BepInEx).join("UnknownsFeedback");
    task::spawn(async move {
        let d = dir.clone();
        match kit::work(move || Store::open(d.clone()).map(|store| Data { store, replies: Replies::open(d) })).await.and_then(|r| r) {
            Ok(d) => { *DATA.borrow_mut() = Some(d); ACTIVE.set(true); }
            Err(e) => return error!("[Feedback] init failed: {e}"),
        }
        // The first frame comes after every plugin has been loaded, so the old mod is seen wherever it stands in the order
        if let Err(e) = guard(take_over).and_then(|r| r) { warning!("[Feedback] could not switch off the standalone mod: {e}"); }
        info!("[Feedback] ready (hotkey {}, data {})", KEY.get().name().unwrap_or("?"), dir.display());
    });
}
/// The old mod "Unknown's Feedback": its patches come out now, its config is off for the next start.
fn take_over() -> Result<(), String> {
    let loader = thunk!("sget|BepInEx.Unity.IL2CPP.IL2CPPChainloader|Instance" => Managed);
    let plugins = thunk!("get|BepInEx.Bootstrap.BaseChainloader{BepInEx.Unity.IL2CPP.BasePlugin}|Plugins" => Managed, &loader => &Managed);
    if !thunk!("call|System.Collections.Generic.Dictionary{string,BepInEx.PluginInfo}|ContainsKey" => bool, &plugins => &Managed, Str::new(STANDALONE) => Str) { return Ok(()); }
    thunk!("call|HarmonyLib.Harmony|UnpatchID" => (), Str::new(STANDALONE) => Str);
    let file = host::path(Dir::Config).join(format!("{STANDALONE}.cfg"));
    if file.exists() {
        let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
        if let Some(off) = switched_off(&text) { std::fs::write(&file, off).map_err(|e| e.to_string())?; }
    }
    info!("[Feedback] standalone Unknown's Feedback found: switched off, UTS takes over");
    Ok(())
}
fn switched_off(cfg: &str) -> Option<String> {
    let on = kit::Regex::new(r"(?m)^Enabled\s*=\s*true\s*$").ok()?;
    on.is_match(cfg).then(|| on.replace_all(cfg, "Enabled = false").into_owned())
}

/// A key press costs a look at two keys, a frame without one costs a single question.
pub fn keys() {
    if ACTIVE.get() && !panel::is_open() && input_lock::own(|| Input::GetKeyDown(KEY.get())) && panel::can_open() { panel::open(); }
}
/// Everything that has time until its turn.
pub fn tick(now: f32) {
    if !ACTIVE.get() || now::hud().is_none() { return; }
    crate::context::tick();
    net::tick(now);
    crate::button::tick();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_of_keys() {
        assert_eq!((key_named(" f7 ", KeyCode::F4), key_named("282", KeyCode::F4), key_named("nope", KeyCode::F4), key_named("Insert", KeyCode::F4)), (KeyCode::F7, KeyCode::F1, KeyCode::F4, KeyCode::Insert));
    }
    #[test]
    fn old_config() {
        assert_eq!(switched_off("[Feedback]\r\nEnabled = true\r\nHotkey = F4\r\n").as_deref(), Some("[Feedback]\r\nEnabled = false\nHotkey = F4\r\n"));
        assert_eq!(switched_off("Enabled = false\nNotEnabled = true\n"), None);
    }
}
