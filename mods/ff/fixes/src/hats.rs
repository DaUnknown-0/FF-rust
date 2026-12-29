//! TOR's hats: a second try when the list did not come, no half made hats, and the sounds only once.
use crate::dotnet;
use ff_base::prelude::*;
use tor::{CustomHat, CustomHatManager, EventUtility, List_CustomHat, SkinsConfigFile, SoundEffectsManager};

const REPOSITORY: &str = "https://raw.githubusercontent.com/TheOtherRolesAU/TheOtherHats/master";
struct State { asked: Cell<bool>, filled: Cell<bool> }
static S: MainCell<State> = MainCell::new(State { asked: Cell::new(false), filled: Cell::new(false) });

fn missing() -> bool { CustomHatManager::UnregisteredHats().len() == 0 && CustomHatManager::ViewDataCache().len() == 0 }
async fn list() -> Option<List_CustomHat> {
    for _ in 0..2 {
        let get = || kit::http::Request { url: &format!("{REPOSITORY}/CustomHats.json"), agent: &agent(), silence: 20, ..Default::default() }.send().ok().filter(|r| r.ok()).map(|r| r.text());
        let Ok(Some(text)) = kit::work(get).await else { continue };
        let hats = guard(|| {
            let file = SkinsConfigFile(dotnet::from_json(&text, "TheOtherRoles.Modules.CustomHats.SkinsConfigFile"));
            if file.is_null() || file.Hats().is_null() { None } else { Some(CustomHatManager::SanitizeHats(&file)) }
        });
        match hats { Ok(Some(l)) => return Some(l), Ok(None) => {} Err(e) => warning!("[TorFixes/TOR-040] Hutmanifest ungültig: {e}") }
    }
    None
}
pub fn agent() -> String { format!("UsefulTORStuff/{}", ff_base::VERSION) }
/// Uri.EscapeDataString
fn escape(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
/// A file name and nothing else: it must stay in the hat folder.
fn plain(file: &str) -> bool { !file.is_empty() && !file.contains(['/', '\\', ':']) }

async fn fetch() {
    let Some(hats) = list().await else { return };
    let mut files: Vec<String> = CustomHatManager::GenerateDownloadList(&hats).to_vec().iter().map(|f| f.to_string()).filter(|f| plain(f)).collect();
    if EventUtility::isEnabled() { for h in CustomHatManager::loadHorseHats().to_vec() { hats.add(&h); } }
    let (pending, views) = (CustomHatManager::UnregisteredHats(), CustomHatManager::ViewDataCache());
    let mut known: std::collections::HashSet<String> = pending.to_vec().iter().map(|h| h.Name().to_string()).collect();
    let new: Vec<CustomHat> = hats.to_vec().into_iter().filter(|h| !views.has(&h.Name()) && known.insert(h.Name().to_string())).collect();
    if new.is_empty() { return; } // TOR's own request came through meanwhile
    for h in &new { pending.add(h); }
    S.filled.set(true);
    files.sort_unstable();
    files.dedup();
    let folder = std::path::PathBuf::from(CustomHatManager::HatsDirectory().to_string());
    let load = move || {
        let get = |f: &String| download::to_file(&format!("{REPOSITORY}/hats/{}", escape(f)), &folder.join(f), 0, "", &agent(), None);
        files.iter().filter_map(|f| get(f).or_else(|_| get(f)).err().map(|e| format!("{f}: {e}"))).collect::<Vec<_>>()
    };
    match kit::work(load).await { Ok(failed) => for f in failed { warning!("[TorFixes/TOR-040] Hutdatei {f}"); }, Err(e) => warning!("[TorFixes/TOR-040] {e}") }
}
// TOR asks before this mod is there and does not try again
patch! { MENU = MainMenuManager::M_Start, (this: MainMenuManager); when { !il2::own::active() } postfix {
    if S.asked.replace(true) || !missing() { return; }
    task::spawn(async { fetch().await; let l = CustomHatManager::Loader(); if !l.is_null() { l.set_isRunning(false); } });
} }
// and when its answer comes after ours, every hat would be there twice
patch_tor! { LATE = CustomHatManager::M_SanitizeHats, (file: SkinsConfigFile) -> (hats: List_CustomHat); when { !il2::own::active() } postfix { if S.filled.get() { hats = List_CustomHat::new(); } } }

// Before the graphics are there TOR throws, and leaves an empty picture behind that counts as the hat.
patch_tor! { MAKE = CustomHatManager::M_CreateHatBehaviour, (hat: CustomHat, test: bool) -> (made: HatData); when { !il2::own::active() } state (before: Option<HatViewData>);
    prefix { before = CustomHatManager::ViewDataCache().get(&hat.Name()); Run }
    finalizer |e| {
        if e.is_none() { return false; }
        let (views, name) = (CustomHatManager::ViewDataCache(), hat.Name());
        let broken = views.get(&name).and_then(|v| v.live()).filter(|v| Some(*v) != before);
        match before { Some(v) => views.set(&name, &v), None => { views.remove(&name); } }
        let Some(v) = broken else { return false };
        for s in [v.MainImage(), v.BackImage(), v.ClimbImage()].into_iter().filter_map(|s| s.live()) {
            if let Some(t) = s.texture().live() { UObject::Destroy(t); }
            UObject::Destroy(s);
        }
        UObject::Destroy(v);
        false
    }
}

static LOADED: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
patch_tor! { SOUNDS = SoundEffectsManager::M_Load, (); prefix { if LOADED.get() { Skip } else { Run } } postfix { LOADED.set(true); } }

#[cfg(test)]
mod tests {
    #[test]
    fn names() {
        assert_eq!(super::escape("a b+ü.png"), "a%20b%2B%C3%BC.png");
        assert!(super::plain("a.png") && !super::plain("") && !super::plain("a/b.png") && !super::plain("c:x.png") && !super::plain("..\\x.png"));
    }
}
