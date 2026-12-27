//! Listening to a track in the panel: it loops on the music channel until it is stopped or the panel closes, at the volume of
//! the open tab, so that the slider is heard.
use crate::tracks::{changed, find, kind_key};
use crate::{clips, draft_music, draft_music_ui as panel, music_library as library, music_slot::DRAFT, sound_source};
use ff_base::prelude::*;

/// `wanted`: plays as soon as it is decoded.
struct State { playing: RefCell<Option<(String, Gc<AudioClip>)>>, wanted: RefCell<Option<String>> }
static S: MainCell<State> = MainCell::new(State { playing: RefCell::new(None), wanted: RefCell::new(None) });

pub fn playing() -> bool { S.playing.borrow().is_some() }
/// The clip that plays, null without a preview.
pub fn clip() -> AudioClip { S.playing.borrow().as_ref().map_or(AudioClip::NULL, |p| p.1.get()) }
pub fn key_is(key: &str) -> bool { S.playing.borrow().as_ref().is_some_and(|p| p.0 == key) }
/// This track plays, or a version of this kind.
pub fn is_playing(key: &str) -> bool { S.playing.borrow().as_ref().is_some_and(|p| p.0 == key || kind_key(&p.0) == key) }
pub fn is_pending(key: &str) -> bool { S.wanted.borrow().as_ref().is_some_and(|w| w == key || kind_key(w) == key) }

/// For a kind the first version that can play.
pub fn toggle(key: &str) {
    let on = is_playing(key) || is_pending(key);
    stop();
    if on { return; }
    let key = match library::kind_of(key) { Some(k) => match library::first(k) { Some(v) => v.key, None => return }, None => key };
    *S.wanted.borrow_mut() = Some(key.into());
    changed();
    start();
}
pub fn stop() {
    if let Some(w) = S.wanted.take() { clips::cancel(&w); changed(); }
    if let Some((_, c)) = S.playing.take() {
        if let (Some(m), true) = (SoundManager::instance().live(), c.get().alive()) { m.StopSound(c.get()); }
        changed();
    }
}
fn start() {
    let Some(key) = S.wanted.borrow().clone() else { return };
    let clip = if key == DRAFT.base { draft_music::tor_clip() } else {
        let Some(t) = find(&key).filter(|t| !clips::failed(t.key())) else { S.wanted.take(); changed(); return };
        clips::get(&t)
    };
    let (Some(clip), Some(m)) = (clip, SoundManager::instance().live()) else { return };
    m.PlaySound(clip, true, 1.0, m.MusicChannel());
    S.wanted.take();
    *S.playing.borrow_mut() = Some((key, Gc::new(clip)));
    changed();
}

every_frame! { TICK @4; {
    if S.wanted.borrow().is_some() { start(); } else if !playing() { return; }
    stay();
    if let Some(s) = clip().live().and_then(sound_source) { s.set_volume(panel::level().clamp(0.0, 1.0)); }
    if !now::in_lobby_screen() && !panel::outside_lobby() { stop(); }
} }
