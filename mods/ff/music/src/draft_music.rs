//! The music of TOR's Role Draft. TOR plays its track through the game's sound manager, which keeps one source per clip. While
//! the draft runs, that source gets the player's clip instead: TOR's own stop still finds it, so ours ends where TOR's would.
//! The track is chosen and decoded in the lobby, so it plays from the first frame. Nobody else hears or needs anything.
use crate::music_slot::DRAFT as SLOT;
use crate::theme_swap::restart;
use crate::tracks::Track;
use crate::{clips, close, preview, sound_source};
use ff_base::prelude::*;
use std::rc::Rc;
use tor::RoleDraft;

/// `next`: the choice it was drawn for, and the track (None: TOR's own). `title`: TOR's title and what we made of it.
struct State { next: RefCell<Option<(Rc<str>, Option<Track>)>>, current: RefCell<Option<Track>>, running: Cell<bool>, tor: RefCell<Gc<AudioClip>>, title: RefCell<(Vec<u16>, Gc<Str>)> }
static S: MainCell<State> = MainCell::new(State { next: RefCell::new(None), current: RefCell::new(None), running: Cell::new(false), tor: RefCell::new(Gc::empty(AudioClip::NULL)), title: RefCell::new((Vec::new(), Gc::empty(Str::NULL))) });

provide! { draft_running = RoleDraft::isRunning; }
pub fn undecide() { *S.next.borrow_mut() = None; }
pub fn uses(key: &str) -> bool { S.current.borrow().iter().chain(S.next.borrow().iter().filter_map(|n| n.1.as_ref())).any(|t| t.key() == key) }
fn key_of(t: &Option<Track>) -> &str { t.as_ref().map_or(SLOT.base, |t| t.key()) }
/// TOR's own track.
pub fn tor_clip() -> Option<AudioClip> {
    let mut c = S.tor.borrow_mut();
    if !c.get().alive() { c.set(tor::SoundEffectsManager::get("draft")); }
    c.get().live()
}

every_frame! { TICK @4; {
    // TOR clears the flag at the very end of its draft, so one that was cut short leaves it set: the intro has to be there too.
    if !RoleDraft::isRunning() || !now::intro() {
        if S.running.replace(false) {
            info!("[DraftMusic] draft over ({})", key_of(&S.current.borrow()));
            // The sound manager only calls Play on this source again: without TOR's clip the next draft would play ours.
            if let Some(t) = tor_clip() { if let Some(s) = sound_source(t) { if !s.clip().same(t) { s.Stop(); s.set_clip(t); } } }
            *S.current.borrow_mut() = None;
        }
        if !now::in_lobby_screen() { return; }
        let chosen = SLOT.selected();
        if &*chosen == SLOT.base { return; }
        if S.next.borrow().as_ref().is_none_or(|n| n.0 != chosen) { let t = SLOT.resolve(); *S.next.borrow_mut() = Some((chosen, t)); }
        if let Some((_, Some(t))) = &*S.next.borrow() { clips::get(t); }
        return;
    }
    stay();
    if !S.running.replace(true) {
        TITLE.wake();
        preview::stop();
        let chosen = SLOT.selected();
        let ready = S.next.take().filter(|n| n.0 == chosen);
        let t = ready.map_or_else(|| SLOT.resolve(), |n| n.1);
        info!("[DraftMusic] draft started, music: {}", key_of(&t));
        *S.current.borrow_mut() = t;
    }
    let Some(tor) = tor_clip() else { return };
    let Some(s) = sound_source(tor) else { return };
    let v = SLOT.level().clamp(0.0, 1.0);
    if !close(s.volume(), v) { s.set_volume(v); }
    let current = S.current.borrow();
    let Some(t) = &*current else {
        // One of ours is still on it, from a draft that was cut short.
        if !s.clip().same(tor) && s.isPlaying() { restart(s, tor); }
        return;
    };
    // Until the clip is decoded TOR's track plays. When TOR's did not start (sounds off), ours stays silent too.
    let Some(clip) = clips::get(t) else { return };
    let now = s.clip();
    if now.same(clip) || (now.same(tor) && !s.isPlaying()) { return; }
    restart(s, clip);
    info!("[DraftMusic] draft music -> {}", t.title());
} }

const CREDIT: &str = "Ultimate Superhero 3";
// TOR writes the name of its track into the title in every frame.
late_frame! { TITLE @4; {
    if !S.running.get() { return; }
    stay();
    let current = S.current.borrow();
    let Some(t) = &*current else { return };
    let Some(title) = now::intro_object().and_then(|i| i.TeamTitle().live()) else { return };
    let text = title.text();
    let mut seen = S.title.borrow_mut();
    if seen.0 != text.units() {
        let name = if t.style().is_empty() { t.title().to_string() } else { format!("{} ({})", t.title(), t.style()) };
        let new = credit(&text.to_string(), &name).map_or(Str::NULL, |n| Str::new(&n));
        *seen = (text.units().to_vec(), Gc::new(new));
    }
    let new = seen.1.get();
    if !new.is_null() { title.set_text(new); }
} }
/// Another name between the start of TOR's credit and the closing note.
fn credit(title: &str, name: &str) -> Option<String> {
    let at = title.find(CREDIT)?;
    let rest = title[at..].find('♫').map_or(String::new(), |end| format!(" {}", &title[at + end..]));
    Some(format!("{}{name}{rest}", &title[..at]))
}

// A draft that was cut short leaves the flag set, and the next game without a draft would be taken for one.
patch! { STALE = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str);
    postfix { if RoleDraft::isRunning() { RoleDraft::set_isRunning(false); info!("[DraftMusic] RoleDraft.isRunning was still set from a draft cut short - cleared."); } }
}

#[cfg(test)]
mod tests {
    use super::credit;
    #[test]
    fn credit_line() {
        let tor = "<size=3>Pick! ♫ Music: Ultimate Superhero 3 - Kenny ♫</size>";
        assert_eq!(credit(tor, "Neon Draft (Synthwave)").unwrap(), "<size=3>Pick! ♫ Music: Neon Draft (Synthwave) ♫</size>");
        assert_eq!(credit("Ultimate Superhero 3", "x").unwrap(), "x");
        assert_eq!(credit("Neon Draft", "x"), None);
    }
}
