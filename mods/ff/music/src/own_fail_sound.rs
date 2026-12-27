//! A sound of our own instead of TOR's "fail" (a kill on a shield, a refused guess, a refused option). TOR looks every clip up
//! in its table, so the entry there is exchanged, and TOR's own clip comes back when the feature is off.
use ff_base::prelude::*;

const KEY: &str = "assets/audio/fail.ogg";
il2::cfg! { ON: bool = ("Sounds", "OwnFailSound", true, "Replace TOR's \"fail\" sound (kill on a shield, refused Guesser shot, refused option) with the mod's own synthetic one. Only affects your own game; the host's option decides whether the lobby uses it at all."); }
static HOST: Opt = Opt::new();
static CLIP: Cue = Cue::new("uts_fail", asset!("uts_fail.ogg"));
struct State { applied: Cell<bool>, original: RefCell<Gc<AudioClip>>, broken: Cell<bool> }
static S: MainCell<State> = MainCell::new(State { applied: Cell::new(false), original: RefCell::new(Gc::empty(AudioClip::NULL)), broken: Cell::new(false) });

on_load! {
    menu::external_toggle(|| tr("uts.options.failsound_toggle"), || ON.get(), |on| ON.set(on));
    CLIP.warm();
}
pub fn create_options() {
    HOST.on_off(1398, Kind::General, "Own Fail Sound", true, With::HEADER);
    HOST.title("uts.failsound.option_name");
}
// The HUD is there in the lobby and in every round, which is everywhere the sound can play.
every_frame! { APPLY @16; {
    let want = ON.get() && (!HOST.created() || HOST.bool());
    if want == S.applied.get() || S.broken.get() || now::hud().is_none() { return; }
    let table = tor::SoundEffectsManager::soundEffects();
    let key = Str::new(KEY);
    if want {
        let clip = CLIP.get();
        if !clip.alive() { S.broken.set(true); warning!("[OwnFailSound] clip missing, keeping TOR's sound"); return; }
        let mut original = S.original.borrow_mut();
        if original.get().is_null() { if let Some(own) = table.get(&key) { original.set(own); } }
        table.set(&key, &clip);
    } else {
        let own = S.original.borrow().get();
        if !own.is_null() { table.set(&key, &own); }
    }
    S.applied.set(want);
    info!("[OwnFailSound] {}", if want { "own clip is the fail sound now" } else { "TOR's fail sound is back" });
} }
