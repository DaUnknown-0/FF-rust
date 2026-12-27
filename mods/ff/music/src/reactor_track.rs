//! The player's pick for the reactor music of Unknown's Collection. That mod asks once per meltdown through the AppDomain:
//! "Unknowns.Music.ReactorLoop" gives an AudioClip or null (its own score plays), "Unknowns.Music.ReactorVolume" the volume,
//! asked every frame. The next pick is drawn and decoded during the round.
//!
//! A track with the flag "tempo" gets faster the less time is left, from pitch 1 at the alarm to 1.4 at zero.
use crate::music_slot::REACTOR as SLOT;
use crate::tracks::Track;
use crate::{clips, close, sound_source};
use ff_base::prelude::*;

/// `next`: None when it is not drawn yet, Some(None) for the score of the other mod. `current`: handed out last.
struct State { next: RefCell<Option<Option<Track>>>, current: RefCell<Option<Track>>, faster: RefCell<Gc<AudioSource>>, total: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { next: RefCell::new(None), current: RefCell::new(None), faster: RefCell::new(Gc::empty(AudioSource::NULL)), total: Cell::new(0.0) });
const MAX_PITCH: f32 = 1.4;

pub fn undecide() { *S.next.borrow_mut() = None; }
pub fn uses(key: &str) -> bool { S.next.borrow().iter().flatten().chain(S.current.borrow().iter()).any(|t| t.key() == key) }

every_frame! { TICK @4; {
    if !now::ship() {
        if S.next.borrow().is_some() || S.current.borrow().is_some() { reset_tempo(); undecide(); *S.current.borrow_mut() = None; }
        return;
    }
    if S.next.borrow().is_none() { let t = SLOT.resolve(); *S.next.borrow_mut() = Some(t); }
    if let Some(Some(t)) = &*S.next.borrow() { clips::get(t); }
    if S.current.borrow().is_some() { stay(); }
    match &*S.current.borrow() { Some(t) if t.tempo() => tempo(t), _ => reset_tempo() }
} }
fn reset_tempo() {
    if S.total.replace(0.0) == 0.0 { return; }
    let s = S.faster.take();
    if s.get().alive() { s.get().set_pitch(1.0); }
}
/// Seconds left on the critical sabotage that runs.
fn time_left() -> Option<f32> {
    ShipStatus::Instance().Systems().iter().filter(|(k, _)| [SystemTypes::Reactor, SystemTypes::Laboratory, SystemTypes::HeliSabotage].contains(k))
        .map(|(_, s)| s.obj().cast::<ICriticalSabotage>()).find(|c| !c.is_null() && c.IsActive()).map(|c| c.Countdown().max(0.0))
}
fn tempo(t: &Track) {
    let Some(left) = time_left() else { reset_tempo(); return };
    // The countdown starts with its whole length.
    if left > S.total.get() { S.total.set(left); }
    let Some(s) = clips::get(t).and_then(sound_source) else { return };
    let p = pitch(left, S.total.get());
    if !close(s.pitch(), p) { s.set_pitch(p); }
    S.faster.borrow_mut().set(s);
}
fn pitch(left: f32, total: f32) -> f32 { let gone = if total > 0.1 { (1.0 - left / total).clamp(0.0, 1.0) } else { 0.0 }; 1.0 + (MAX_PITCH - 1.0) * gone.powf(1.4) }

/// A meltdown begins: the clip for it, null for the other mod's own score.
fn take() -> Managed {
    let t = S.next.take().flatten();
    *S.current.borrow_mut() = t.clone();
    let Some(t) = t else { return Managed::NULL };
    let Some(clip) = clips::get(&t) else { info!("[ReactorTrack] {} not decoded yet, the default score plays this time", t.title()); return Managed::NULL };
    info!("[ReactorTrack] reactor loop -> {}", t.title());
    // The .NET object of the clip: a tuple hands out its item as `object`.
    let holder = thunk!("new|System.Tuple{UnityEngine.AudioClip}|UnityEngine.AudioClip" => Managed, clip => AudioClip);
    thunk!("call|System.Runtime.CompilerServices.ITuple|get_Item|int" => Managed, &holder => &Managed, 0 => i32)
}
on_load! {
    host::set_data("Unknowns.Music.ReactorLoop", &net_fn!("System.Func{object}", | | -> Managed { take() }));
    host::set_data("Unknowns.Music.ReactorVolume", &net_fn!("System.Func{object}", | | -> Managed { Managed::float(SLOT.level()) }));
}

#[cfg(test)]
mod tests {
    #[test]
    fn faster_to_the_end() {
        assert_eq!([super::pitch(30.0, 30.0), super::pitch(0.0, 30.0), super::pitch(0.0, 0.0)], [1.0, 1.4, 1.0]);
        let half = super::pitch(15.0, 30.0);
        assert!(half > 1.15 && half < 1.2);
    }
}
