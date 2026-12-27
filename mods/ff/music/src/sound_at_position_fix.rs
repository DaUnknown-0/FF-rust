//! TOR's sounds with a position (the Bomber's bomb) end by destroying an audio source that belongs to the game's sound manager.
//! From then on every sweep over its sources throws: the round end hangs, "Play Again" and "Leave" do nothing. The same thing
//! again here, ended through StopSound.
use ff_base::prelude::*;

/// How often each clip (by its address) was started. Two bombs share one source: only the newer one may touch it.
static STARTS: MainCell<RefCell<Vec<(usize, u32)>>> = MainCell::new(RefCell::new(Vec::new()));

patch_tor! { PLAY = tor::SoundEffectsManager::M_playAtPosition, (path: Str, position: Vector2, seconds: f32, range: f32, looped: bool);
    prefix { play(path, position, seconds, range, looped); Skip }
}
// Clips can be loaded again between lobbies.
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { STARTS.borrow_mut().clear(); } }

fn play(path: Str, position: Vector2, seconds: f32, range: f32, looped: bool) {
    if !tor::TORMapOptions::enableSoundEffects() || !Constants::ShouldPlaySfx() { return; }
    let (Some(clip), Some(manager), Some(hud)) = (tor::SoundEffectsManager::get(path).live(), SoundManager::instance().live(), now::hud()) else { return };
    let Some(source) = manager.PlaySound(clip, false, 1.0, AudioMixerGroup::NULL).live() else { return };
    source.set_loop(looped);
    let id = clip.0 as usize;
    let mine = {
        let mut all = STARTS.borrow_mut();
        let i = all.iter().position(|s| s.0 == id).unwrap_or_else(|| { all.push((id, 0)); all.len() - 1 });
        all[i].1 += 1;
        all[i].1
    };
    let (source, clip, hud) = (Gc::new(source), Gc::new(clip), Gc::new(hud));
    let step = move |p: f32| {
        let s = source.get();
        if !s.alive() || !STARTS.borrow().contains(&(id, mine)) { return; }
        if p < 1.0 { s.set_volume(now::me().map_or(0.0, |me| volume((position - me.GetTruePosition()).magnitude(), range))); }
        else if s.isPlaying() { if let Some(m) = SoundManager::instance().live() { m.StopSound(clip.get()); } }
    };
    step(0.0); // the task starts in the next frame
    task::spawn_while(move || hud.get().alive(), task::lerp(seconds, step));
}
fn volume(distance: f32, range: f32) -> f32 { if distance < range { 1.0 - distance / range } else { 0.0 } }
