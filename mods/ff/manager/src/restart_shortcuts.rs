//! Work that a game started by "Restart now" may skip or bring forward, because the game before it did it minutes ago:
//! * TOR checks the MD5 of about 1000 hat files against its manifest at each start.
//! * TOR loads all hats in one frame on the first `GetHatById`, about 8 s after the menu. Here as soon as TOR's list is in, so that
//!   frame falls into the time the game waits for the login anyway.
//! * The login waits about 5 s for the cloud write of player.prefs. That one is also skipped on a normal start (config).
use crate::restart::is_restart;
use ff_base::prelude::*;

il2::cfg! { pub SKIP_CLOUD_SAVE: bool = ("Startup", "Skip Login Cloud Save", true, "During the login the game writes player.prefs to the cloud and waits ~5 s for it. On: that write is skipped until the login is done (later saves go to the cloud as usual). Off: only after a restart through the Mod Manager."); }

patch_tor! { SKIP_HAT_HASHES = tor::CustomHatManager::M_GenerateDownloadList, (hats: &tor::List_CustomHat) -> (list: tor::List_Str); when { is_restart() } prefix {
    list = tor::List_Str::new();
    info!("[Restart] hat files: MD5 check skipped (checked by the game before the restart)");
    Skip
} }

// Ending the wait coroutine from outside left the login hanging, so the write itself goes. Through Harmony, the parameter is a struct
// without a binding.
static SKIPPED: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
patch_tor! { SKIP_LOGIN_CLOUD_SAVE = "PlayerStorageManager|SaveChanges", (this: PlayerStorageManager, prefs: Obj); prefix {
    if !(is_restart() || SKIP_CLOUD_SAVE.get()) || !EOSManager::InstanceExists() || EOSManager::Instance().HasFinishedLoginFlow() { return Run; }
    if !SKIPPED.replace(true) { info!("[Restart] login: cloud write of player.prefs skipped, the login does not wait for it"); }
    Skip
} }

static STARTED: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
patch! { LOAD_HATS_EARLY = MainMenuManager::M_Start, (this: MainMenuManager); postfix { if is_restart() && !STARTED.replace(true) { task::spawn_while(move || this.alive(), load_hats()); } } }
async fn load_hats() {
    let start = engine::real_time();
    // TOR's manifest coroutine fills the list; until then there is nothing to load
    task::until(|| engine::real_time() - start >= 30.0 || tor::CustomHatManager::UnregisteredHats().len() > 0 && HatManager::InstanceExists()).await;
    if !HatManager::InstanceExists() { info!("[Restart] hats early: no HatManager"); return; }
    let clock = std::time::Instant::now();
    HatManager::Instance().GetHatById("hat_NoHat");
    info!("[Restart] hats early: loaded {} ms, {:.1} s after the menu", clock.elapsed().as_millis(), engine::real_time() - start);
}
