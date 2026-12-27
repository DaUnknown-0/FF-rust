//! "Restart now" for everything that only takes effect after a restart: downloads, and mods switched on or off.
//!
//! Among Us runs as a single instance, so a hidden PowerShell waits until this game has ended and starts it again. The restarted game
//! knows it is one (`is_restart`: the click file is at most 60 s old) and takes the shortcuts in `restart_shortcuts`.
use crate::{mod_downloader, mod_manager_core, plugins};
use ff_base::prelude::*;
use host::Dir;
use std::cell::OnceCell;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

static MARKED: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
/// For changes this module cannot see (modpacks applied, Submerged renamed).
pub fn mark() { MARKED.set(true) }
/// Something waits for the next start of the game.
pub fn needed() -> bool {
    MARKED.get() || mod_downloader::any_fetched() || mod_downloader::jobs().iter().any(|j| j.state.get() == mod_downloader::JobState::Done && !j.no_change.get())
        || mod_manager_core::all_mods().iter().any(|m| m.update_state() == 2 || m.enabled.as_ref().is_some_and(|e| e.get() != m.running))
}
/// A download is still running, a restart now would cut it off.
pub fn busy() -> bool { mod_downloader::is_running() || mod_manager_core::all_mods().iter().any(|m| m.update_state() == 1) }

/// When "Restart now" was clicked (UTC ticks). StartupTiming reads and deletes it.
pub fn click_file() -> PathBuf { plugins::dir(Dir::BepInEx).join("restart_clicked.txt") }
/// This game was started by "Restart now". Decided on the first call, `main` asks while the mod loads.
pub fn is_restart() -> bool {
    static ONCE: MainCell<OnceCell<bool>> = MainCell::new(OnceCell::new());
    *ONCE.get_or_init(|| {
        let age = click_file().metadata().and_then(|m| m.modified()).ok().map(|t| t.elapsed().unwrap_or_default());
        let r = age.is_some_and(|a| a < Duration::from_secs(60)); // we load about 20 s after the click
        if r { info!("[Restart] this game was started by Restart now: restart shortcuts on."); }
        r
    })
}

pub fn now() {
    let _ = std::fs::write(click_file(), crate::mod_manager_delete::ticks(SystemTime::now()).to_string());
    if let Err(e) = guard(ports::remember_lobby) { warning!("[Restart] lobby: {e}"); }
    match std::env::current_exe() { Ok(exe) => relaunch(&exe), Err(e) => error!("[Restart] relaunch failed, quitting only: {e}") }
    Application::Quit();
}
fn relaunch(exe: &Path) {
    let folder = plugins::dir(Dir::Game);
    match hidden("powershell.exe", &powershell(std::process::id(), exe, folder), folder) {
        Ok(()) => info!("[Restart] relaunching {} as soon as this game has ended.", exe.display()),
        Err(e) => {
            // no PowerShell: a fixed wait
            warning!("[Restart] PowerShell not available ({e}), fixed wait instead.");
            match hidden("cmd.exe", &format!("/c ping -n 3 127.0.0.1 >nul & start \"\" \"{}\"", exe.display()), folder) {
                Ok(()) => info!("[Restart] relaunching {} in about 2 s.", exe.display()),
                Err(e) => error!("[Restart] relaunch failed, quitting only: {e}"),
            }
        }
    }
}
fn powershell(pid: u32, exe: &Path, folder: &Path) -> String {
    let q = |p: &Path| p.display().to_string().replace('\'', "''");
    format!("-NoProfile -NonInteractive -ExecutionPolicy Bypass -WindowStyle Hidden -Command \"Wait-Process -Id {pid} -Timeout 30 -ErrorAction SilentlyContinue; Start-Process -FilePath '{}' -WorkingDirectory '{}'\"", q(exe), q(folder))
}
/// Doorstop marks this process with DOORSTOP_INITIALIZED and friends; a child that inherits them starts WITHOUT mods. Everything else
/// is kept, so DOTNET_TieredCompilation from the no-tiering starter survives.
fn hidden(program: &str, args: &str, folder: &Path) -> std::io::Result<()> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut c = Command::new(program);
    for (k, _) in std::env::vars_os() { if k.to_string_lossy().to_uppercase().starts_with("DOORSTOP_") { c.env_remove(k); } }
    c.raw_arg(args).current_dir(folder).creation_flags(CREATE_NO_WINDOW).spawn().map(drop)
}

#[cfg(test)]
mod tests {
    #[test]
    fn quotes() {
        let s = super::powershell(7, std::path::Path::new("D:\\It's\\Among Us.exe"), std::path::Path::new("D:\\It's"));
        assert!(s.ends_with("-Command \"Wait-Process -Id 7 -Timeout 30 -ErrorAction SilentlyContinue; Start-Process -FilePath 'D:\\It''s\\Among Us.exe' -WorkingDirectory 'D:\\It''s'\""));
    }
}
