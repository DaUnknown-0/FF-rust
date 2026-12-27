//! Two lines in the log per game start: when the main menu was on screen, and when the game really took input. That is the end
//! of the last long frame, once the login is through and five calm seconds have followed.
use crate::win::{clock, start_time};
use ff_base::prelude::*;
use host::Dir;

const STALL: f32 = 0.15;
const CALM: f32 = 5.0;
const LIMIT: f32 = 60.0;
/// Written by "Restart now": when it was clicked, in ticks of .NET.
pub const CLICK_FILE: &str = "restart_clicked.txt";
/// Ticks of .NET at the beginning of the time of Windows (1601).
const TICKS_1601: i64 = 504_911_232_000_000_000;

static STATE: MainCell<Cell<(bool, bool)>> = MainCell::new(Cell::new((false, false)));
/// The start is over.
pub fn ready() -> bool { STATE.get().1 }
patch! { MENU = MainMenuManager::M_Start, (this: MainMenuManager); postfix { if !STATE.get().0 { STATE.set((true, false)); task::spawn(measure()); } } }

fn since_start() -> f64 { start_time().map_or(-1.0, |t| (clock() - t) as f64 / 1e7) }
/// Seconds since the click, None when it was not for this start.
fn clicked(text: &str, now: i64) -> Option<f64> { let s = (now + TICKS_1601 - text.trim().parse::<i64>().ok()?) as f64 / 1e7; (s > 0.0 && s < 600.0).then_some(s) }

async fn measure() {
    task::next_frame().await; // the first frame with the menu is through
    let menu = since_start();
    let file = host::path(Dir::BepInEx).join(CLICK_FILE);
    let click = std::fs::read_to_string(&file).ok().and_then(|t| { let _ = std::fs::remove_file(&file); clicked(&t, clock()) });
    info!("[Startup] main menu on screen {menu:.1} s after Among Us.exe was started{}", click.map_or(String::new(), |s| format!("; {s:.1} s after \"Restart now\" was clicked")));
    let from = engine::real_time();
    let (mut last, mut calm_since, mut login, mut stalls) = (from, from, None, String::new());
    while last - from < LIMIT {
        task::next_frame().await;
        let now = engine::real_time();
        let dt = now - last;
        last = now;
        if dt > STALL { stalls += &format!(" {:.1}s+{:.0}ms", since_start() - dt as f64, dt * 1000.0); calm_since = now; }
        if login.is_none() && guard(|| EOSManager::InstanceRaw().live().is_some_and(|e| e.HasFinishedLoginFlow())) == Ok(true) { login = Some(since_start()); }
        if login.is_some() && now - calm_since > CALM && !ports::hats_loading() { break; }
    }
    let ready = since_start() - (engine::real_time() - calm_since) as f64;
    STATE.set((true, true));
    info!("[Startup] takes input {ready:.1} s after Among Us.exe was started{}; login {}; stalls over 150 ms:{}", click.map_or(String::new(), |s| format!(" ({:.1} s after \"Restart now\")", ready + s - menu)),
        login.map_or("not finished".into(), |l| format!("{l:.1} s")), if stalls.is_empty() { " none" } else { &stalls });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn click() {
        // 2026-12-27 00:00:00 UTC in both counts
        let (net, win) = (639_028_224_000_000_000i64, 134_116_992_000_000_000i64);
        assert_eq!(net - win, TICKS_1601);
        assert_eq!((clicked(&format!("{net}\r\n"), win + 25_000_000), clicked(&net.to_string(), win + 6_000_000_001), clicked("x", win)), (Some(2.5), None, None));
        assert!((clock() + TICKS_1601 - (crate::store::unix_now() * 10_000_000 + 621_355_968_000_000_000)).abs() < 20_000_000);
    }
}
