//! Background music in meetings, off by default: the game plays nothing there. The track of the next meeting is chosen and
//! decoded during the round, fades in over 1.5 s and out over 1 s when the meeting ends or the exile begins.
use crate::music_slot::MEETING as SLOT;
use crate::tracks::Track;
use crate::clips;
use ff_base::prelude::*;
use std::rc::Rc;

/// `next`: the choice it was drawn for, and the track. `none`: a choice that gave nothing in this meeting, not tried again.
struct State { next: RefCell<Option<(Rc<str>, Option<Track>)>>, none: RefCell<Option<Rc<str>>>, playing: RefCell<Option<Track>>, sound: RefCell<Option<(Gc<AudioClip>, Gc<AudioSource>)>>, fade: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { next: RefCell::new(None), none: RefCell::new(None), playing: RefCell::new(None), sound: RefCell::new(None), fade: Cell::new(0.0) });

pub fn undecide() { *S.next.borrow_mut() = None; }
pub fn uses(key: &str) -> bool { S.playing.borrow().iter().chain(S.next.borrow().iter().filter_map(|n| n.1.as_ref())).any(|t| t.key() == key) }

every_frame! { TICK @4; {
    let meeting = now::meeting() && !now::exile();
    let playing = S.playing.borrow().is_some();
    if meeting || playing { stay(); } else if !now::ship() { return; }
    let chosen = SLOT.selected();
    let off = &*chosen == SLOT.base;
    if !meeting || off {
        if playing { fade_out(); }
        if meeting { return; }
        *S.none.borrow_mut() = None;
        if off || !now::ship() { return; }
        if S.next.borrow().as_ref().is_none_or(|n| n.0 != chosen) { let t = SLOT.resolve(); *S.next.borrow_mut() = Some((chosen, t)); }
        if let Some((_, Some(t))) = &*S.next.borrow() { clips::get(t); }
        return;
    }
    if !playing {
        if S.none.borrow().as_ref() == Some(&chosen) { return; }
        let ready = S.next.take().filter(|n| n.0 == chosen);
        let Some(t) = ready.map_or_else(|| SLOT.resolve(), |n| n.1) else { *S.none.borrow_mut() = Some(chosen); return };
        S.fade.set(0.0);
        info!("[MeetingMusic] meeting music: {}", t.title());
        *S.playing.borrow_mut() = Some(t);
    }
    if !source().alive() {
        let Some(clip) = S.playing.borrow().as_ref().and_then(clips::get) else { return };
        let Some(m) = SoundManager::instance().live() else { return };
        *S.sound.borrow_mut() = Some((Gc::new(clip), Gc::new(m.PlaySound(clip, true, 0.0, m.MusicChannel()))));
    }
    fade(1.0 / 1.5);
} }
fn source() -> AudioSource { S.sound.borrow().as_ref().map_or(AudioSource::NULL, |s| s.1.get()) }
fn fade(per_second: f32) {
    S.fade.set((S.fade.get() + engine::delta_time() * per_second).clamp(0.0, 1.0));
    if source().alive() { source().set_volume((S.fade.get() * SLOT.level()).clamp(0.0, 1.0)); }
}
fn fade_out() {
    fade(-1.0);
    if S.fade.get() > 0.0 && source().alive() { return; }
    if let Some((clip, _)) = S.sound.take() { if let (Some(m), true) = (SoundManager::instance().live(), clip.get().alive()) { m.StopSound(clip.get()); } }
    *S.playing.borrow_mut() = None;
}
