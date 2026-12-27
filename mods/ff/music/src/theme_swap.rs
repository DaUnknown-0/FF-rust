//! Menu and lobby music: the theme that the game plays there gets the clip the player picked, and the volume of the slot (the
//! original theme too). Leaving puts clip and volume back: the source lives on in the game's sound pool.
//!
//! The theme pauses while the music panel previews a track or a film plays.
use crate::music_slot::{self as slots, MusicSlot};
use crate::tracks::Track;
use crate::{clips, close, intro_film, preview, trailer_film};
use ff_base::prelude::*;

/// Every menu outside of lobby and round, except the end screen, which has its own music.
pub static MENU: MainCell<ThemeSwap> = swap("MenuMusic", &slots::MENU, in_menus, long_music, || trailer_film::is_playing() || intro_film::is_playing());
/// The lobby, whose theme the game plays like a quiet radio.
pub static LOBBY: MainCell<ThemeSwap> = swap("LobbyMusic", &slots::LOBBY, now::lobby, lobby_theme, trailer_film::is_playing);

pub struct ThemeSwap {
    tag: &'static str, slot: &'static MainCell<MusicSlot>, here: fn() -> bool, find: fn(AudioClip) -> AudioSource, film: fn() -> bool,
    /// What this visit plays, None for the original. Outer None: not decided yet.
    wanted: RefCell<Option<Option<Track>>>,
    theme: RefCell<Option<Theme>>, paused: RefCell<Gc<AudioSource>>, scan: Cell<f32>, preview: Cell<bool>,
}
/// `base`: the volume the game wants. `written`: what we set last; anything else on the source came from the game.
struct Theme { source: Gc<AudioSource>, original: Gc<AudioClip>, ours: Gc<AudioClip>, base: f32, written: Option<f32> }
const fn swap(tag: &'static str, slot: &'static MainCell<MusicSlot>, here: fn() -> bool, find: fn(AudioClip) -> AudioSource, film: fn() -> bool) -> MainCell<ThemeSwap> {
    MainCell::new(ThemeSwap { tag, slot, here, find, film, wanted: RefCell::new(None), theme: RefCell::new(None), paused: RefCell::new(Gc::empty(AudioSource::NULL)), scan: Cell::new(0.0), preview: Cell::new(false) })
}

impl ThemeSwap {
    /// The choice changed: draw again.
    pub fn reset(&self) { *self.wanted.borrow_mut() = None; }
    pub fn uses(&self, key: &str) -> bool { self.wanted.borrow().iter().flatten().any(|t| t.key() == key) }

    fn tick(&self) {
        let mut theme = self.theme.borrow_mut();
        if !(self.here)() {
            if theme.is_some() || self.wanted.borrow().is_some() || !self.paused.borrow().get().is_null() { self.leave(&mut theme); }
            return;
        }
        if self.pause_for_preview(&theme) { return; }

        let mut ours = AudioClip::NULL;
        if &*self.slot.selected() != self.slot.base {
            if self.wanted.borrow().is_none() { let t = self.slot.resolve(); *self.wanted.borrow_mut() = Some(t); }
            // Not decoded yet: the original keeps playing.
            if let Some(Some(t)) = &*self.wanted.borrow() { ours = clips::get(t).unwrap_or(AudioClip::NULL); }
        }
        // The game put something else on the source: let go of it.
        if let Some(t) = &*theme {
            let s = t.source.get();
            if !s.alive() { *theme = None; }
            else { let c = s.clip(); if !c.same(t.original.get()) && !c.same(t.ours.get()) { s.set_volume(t.base); *theme = None; } }
        }
        if theme.is_none() {
            let now = engine::real_time();
            if now < self.scan.get() { return; }
            self.scan.set(now + 0.5);
            let s = (self.find)(ours);
            if !s.alive() { return; }
            let clip = s.clip();
            info!("[{}] theme found: '{}' ({:.1} s) on '{}'", self.tag, clip.name(), clip.length(), s.gameObject().name());
            *theme = Some(Theme { source: Gc::new(s), original: Gc::new(clip), ours: Gc::default(), base: s.volume(), written: None });
        }
        let Some(t) = &mut *theme else { return };
        let (s, original) = (t.source.get(), t.original.get());
        let target = if ours.is_null() { original } else { ours };
        if target.alive() && !s.clip().same(target) {
            restart(s, target);
            match &*self.wanted.borrow() { Some(Some(w)) if !ours.is_null() => info!("[{}] music -> {}", self.tag, w.title()), _ => info!("[{}] original theme restored", self.tag) }
        }
        t.ours.set(ours);
    }

    /// After all Updates: the level of the slot on top of the volume that the game gives the theme. It fades its themes in and may
    /// set the volume every frame, so a value that is not ours is its new base.
    /// True as long as there is a theme.
    fn late_tick(&self) -> bool {
        let mut theme = self.theme.borrow_mut();
        let Some(t) = &mut *theme else { return false };
        let s = t.source.get();
        if !s.alive() || !self.paused.borrow().get().is_null() { return true; }
        let now = s.volume();
        if !t.written.is_some_and(|w| close(now, w)) { t.base = now; }
        let v = (t.base * self.slot.level()).clamp(0.0, 1.0);
        if !close(now, v) { s.set_volume(v); }
        t.written = Some(v);
        true
    }

    fn pause_for_preview(&self, theme: &Option<Theme>) -> bool {
        let on = preview::playing() || (self.film)();
        let mut paused = self.paused.borrow_mut();
        if !on {
            self.preview.set(false);
            if !paused.get().is_null() { if paused.get().alive() { paused.get().UnPause(); } *paused = Gc::default(); }
            return false;
        }
        if paused.get().is_null() {
            let now = engine::real_time();
            let first = !self.preview.replace(true);
            let s = match theme { Some(t) if t.source.get().alive() => t.source.get(), _ if first || now >= self.scan.get() => { self.scan.set(now + 0.5); (self.find)(preview::clip()) } _ => return true };
            if s.alive() && s.isPlaying() { s.Pause(); *paused = Gc::new(s); }
        }
        true
    }

    /// The source may live on: it gets its own clip and volume back, silent.
    fn leave(&self, theme: &mut Option<Theme>) {
        if let Some(t) = theme.take() {
            let s = t.source.get();
            if s.alive() {
                let own = t.original.get();
                if own.alive() && !s.clip().same(own) { s.Stop(); s.set_clip(own); }
                s.set_volume(t.base);
            }
        }
        let paused = self.paused.take();
        if paused.get().alive() { paused.get().UnPause(); }
        self.reset();
    }
}
every_frame! { MENU_TICK @4; { MENU.tick(); } }
every_frame! { LOBBY_TICK @4; { LOBBY.tick(); } }
late_frame! { VOLUME @4; { if MENU.late_tick() | LOBBY.late_tick() { stay(); } } }

/// Puts a clip on a source and plays it from the start, looping.
pub fn restart(s: AudioSource, clip: AudioClip) { s.set_clip(clip); s.set_loop(true); s.set_time(0.0); s.Play(); }

icall! { fn scene_name(scene: i32) -> Str = "UnityEngine.SceneManagement.Scene::GetNameInternal" }
fn in_menus() -> bool {
    static SCENE: MainCell<Cell<(i32, bool)>> = MainCell::new(Cell::new((0, false)));
    if now::lobby() || now::ship() { return false; }
    let scene = SceneManager::GetActiveScene().m_Handle;
    if SCENE.get().0 != scene { let n = scene_name(scene); SCENE.set((scene, !["OnlineGame", "EndGame", "Tutorial"].iter().any(|s| n.is(s)))); }
    SCENE.get().1
}
/// The usual theme: playing, looping, on the game's music channel, longer than 15 s, not ours.
fn long_music(ours: AudioClip) -> AudioSource {
    // The raw field: `SoundManager::Instance()` would create an empty one in the menu that stays for the whole session.
    let music = SoundManager::instance().live().map_or(AudioMixerGroup::NULL, |m| m.MusicChannel());
    let fits = |a: &AudioSource| {
        if !a.alive() || !a.isPlaying() || !a.loop_() { return false; }
        let c = a.clip();
        c.alive() && !c.same(ours) && (!music.alive() || a.outputAudioMixerGroup().same(music)) && c.length() >= 15.0
    };
    UObject::find_all::<AudioSource>(false).iter().find(fits).unwrap_or(AudioSource::NULL)
}
fn lobby_theme(ours: AudioClip) -> AudioSource {
    let theme = LobbyBehaviour::Instance().live().map_or(AudioClip::NULL, |l| l.MapTheme());
    if theme.alive() { if let Some(a) = UObject::find_all::<AudioSource>(false).iter().find(|a| a.alive() && a.clip().same(theme) && a.isPlaying()) { return a; } }
    long_music(ours)
}
