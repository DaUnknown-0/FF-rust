//! A place where the player's own music can play (Role Draft, menus, lobby, meetings, reactor), with its own choice, playlist
//! and volume.
//!
//! Choices: the base key (what plays without us: "tor", "original", "off", "default"), "random" (any track, never the same
//! twice in a row), "playlist" (only its tracks; an empty one plays like random) or the key of one track.
use crate::tracks::{changed, find, random_pool, Track, PLAYLIST, RANDOM};
use crate::{clips, draft_music, meeting_music, music_library as library, random, reactor_track, theme_swap};
use ff_base::prelude::*;
use il2::host::Cfg;
use std::rc::Rc;

il2::cfg! {
    DRAFT_TRACK: String = ("DraftMusic", "Track", "tor", "Music during TOR's Role Draft, only for you. tor = TOR's own track, random = a different one every draft, playlist = a different one of your playlist every draft, a kind of music like synthwave, chase or noir (downloaded with Load music), or file:<name> for an .ogg, .mp3 or .wav file in BepInEx/draft-music. Easier: the lobby menu (bottom left) has a Draft music panel.");
    DRAFT_LIST: String = ("DraftMusic", "Playlist", "", "Tracks for Track = playlist, separated by |, e.g. tor|noir|file:My Song.ogg. Easier: the + buttons in the Draft music panel.");
    DRAFT_VOLUME: i32 = ("DraftMusic", "VolumePercent", 100, "Volume of the draft music in percent of full volume (0..100). Easier: the slider in the music panel.") in "0;100";
    MENU_TRACK: String = ("MenuMusic", "Track", "original", "Music in the main menu, only for you. original = the game's own theme, random = a different one on every visit, playlist = a different one of your playlist on every visit, or one of the draft music tracks (synthwave, noir, ...) or file:<name> from BepInEx/draft-music. Easier: the music panel in the lobby menu has a Menu music tab.");
    MENU_LIST: String = ("MenuMusic", "Playlist", "", "Tracks for Track = playlist, separated by |, e.g. original|noir. Easier: the + buttons in the panel.");
    MENU_VOLUME: i32 = ("MenuMusic", "VolumePercent", 50, "Volume of the menu music in percent of full volume (0..100). Easier: the slider in the music panel.") in "0;100";
    LOBBY_TRACK: String = ("LobbyMusic", "Track", "original", "Music in the lobby, only for you. original = the game's own lobby theme, random = a different one in every lobby, playlist = a different one of your playlist, or one of the draft music tracks (synthwave, noir, ...) or file:<name> from BepInEx/draft-music. Easier: the music panel in the lobby menu has a Lobby music tab.");
    LOBBY_LIST: String = ("LobbyMusic", "Playlist", "", "Tracks for Track = playlist, separated by |, e.g. original|lofi. Easier: the + buttons in the panel.");
    LOBBY_VOLUME: i32 = ("LobbyMusic", "VolumePercent", 20, "Volume of the lobby music in percent of full volume (0..100). Easier: the slider in the music panel.") in "0;100";
    MEETING_TRACK: String = ("MeetingMusic", "Track", "off", "Background music during meetings, only for you. off = none (like the game), random = a different one in every meeting, playlist = a different one of your playlist in every meeting, or one of the draft music tracks (synthwave, noir, ...) or file:<name> from BepInEx/draft-music. Easier: the Draft music panel in the lobby menu has a Meetings tab.");
    MEETING_LIST: String = ("MeetingMusic", "Playlist", "", "Tracks for Track = playlist, separated by |, e.g. noir|lofi. Easier: the + buttons in the panel.");
    MEETING_VOLUME: i32 = ("MeetingMusic", "VolumePercent", 60, "Volume of the meeting music (people talk in meetings) in percent of full volume (0..100). Easier: the slider in the music panel.") in "0;100";
    REACTOR_TRACK: String = ("ReactorMusic", "Track", "default", "Unknown's Collection's reactor meltdown music, only for you. default = its own score, random = a different one in every meltdown, playlist = a different one of your playlist, or one of the draft music tracks or file:<name> from BepInEx/draft-music (plays from the alarm to the end). Easier: the music panel (lobby menu or Mod Options) has a Reactor tab.");
    REACTOR_LIST: String = ("ReactorMusic", "Playlist", "", "Tracks for Track = playlist, separated by |, e.g. default|chase. Easier: the + buttons in the panel.");
    REACTOR_VOLUME: i32 = ("ReactorMusic", "VolumePercent", 60, "Volume of the reactor music in percent of full volume (0..100). Easier: the slider in the music panel.") in "0;100";
}
/// The names other mods use for the slots.
pub const NAMES: [&str; 5] = ["draft", "menu", "lobby", "meeting", "reactor"];
/// The slots in the order of the tabs. The numbers are the volumes the game itself gives this music at full volume.
pub static DRAFT: MainCell<MusicSlot> = slot("draft", "tor", true, 1.0, (&DRAFT_TRACK, &DRAFT_LIST, &DRAFT_VOLUME), draft_music::undecide);
pub static MENU: MainCell<MusicSlot> = slot("menu", "original", true, 0.5, (&MENU_TRACK, &MENU_LIST, &MENU_VOLUME), || theme_swap::MENU.reset());
pub static LOBBY: MainCell<MusicSlot> = slot("lobby", "original", true, 0.07, (&LOBBY_TRACK, &LOBBY_LIST, &LOBBY_VOLUME), || theme_swap::LOBBY.reset());
pub static MEETING: MainCell<MusicSlot> = slot("meeting", "off", false, 1.0, (&MEETING_TRACK, &MEETING_LIST, &MEETING_VOLUME), meeting_music::undecide);
pub static REACTOR: MainCell<MusicSlot> = slot("reactor", "default", true, 0.6, (&REACTOR_TRACK, &REACTOR_LIST, &REACTOR_VOLUME), reactor_track::undecide);
pub static ALL: [&MainCell<MusicSlot>; 5] = [&DRAFT, &MENU, &LOBBY, &MEETING, &REACTOR];

type Settings = (&'static Cfg<String>, &'static Cfg<String>, &'static Cfg<i32>);
pub struct MusicSlot {
    pub name: &'static str, pub base: &'static str, pub base_on_playlist: bool, standard: f32, settings: Settings,
    /// The owner forgets what it prepared for the old choice.
    forget: fn(),
    /// While the slider is held: its value, heard at once, saved when it is let go.
    pub live: Cell<Option<f32>>,
    last: RefCell<String>,
    /// The choice, read again when any setting changed.
    choice: RefCell<Option<Rc<str>>>, seen: Cell<i32>,
}
const fn slot(name: &'static str, base: &'static str, base_on_playlist: bool, standard: f32, settings: Settings, forget: fn()) -> MainCell<MusicSlot> {
    MainCell::new(MusicSlot { name, base, base_on_playlist, standard, settings, forget, live: Cell::new(None), last: RefCell::new(String::new()), choice: RefCell::new(None), seen: Cell::new(0) })
}
impl MusicSlot {
    /// The volume as a part of full volume, 0 to 1.
    pub fn percent(&self) -> f32 { self.live.get().map_or_else(|| self.settings.2.get() as f32 / 100.0, |v| v).clamp(0.0, 1.0) }
    pub fn save_percent(&self, v: f32) { self.settings.2.set((v * 100.0).round_ties_even() as i32) }
    /// The factor on the volume that the game gives this music, which keeps the game's fades.
    pub fn level(&self) -> f32 { self.percent() / self.standard.max(0.01) }

    /// The key of the choice. Free of charge every frame.
    pub fn selected(&self) -> Rc<str> {
        let serial = host::api().map_or(0, |a| unsafe { *a.cfg_serial });
        let mut c = self.choice.borrow_mut();
        if self.seen.replace(serial) != serial { *c = None; }
        c.get_or_insert_with(|| self.settings.0.get().into()).clone()
    }
    pub fn select(&self, key: &str) {
        if &*self.selected() == key { return; }
        self.settings.0.set(key.into());
        *self.choice.borrow_mut() = None;
        (self.forget)();
        changed();
    }

    fn playlist(&self) -> Vec<String> { read_list(&self.settings.1.get()) }
    pub fn on_playlist(&self, key: &str) -> bool { self.playlist().iter().any(|k| k == key) }
    fn can_list(&self, key: &str) -> bool { !key.is_empty() && key != RANDOM && key != PLAYLIST && (key != self.base || self.base_on_playlist) }
    /// Adds or removes a track. Adding switches the slot to its playlist: that is what the player means by it.
    pub fn toggle_playlist(&self, key: &str) {
        let mut list = self.playlist();
        let n = list.len();
        list.retain(|k| k != key);
        let add = list.len() == n;
        if add { if !self.can_list(key) { return; } list.push(key.into()); }
        self.settings.1.set(list.join("|"));
        if add { self.select(PLAYLIST); }
        (self.forget)();
        changed();
    }
    /// What can play right now: own files that were deleted drop out.
    fn playable(&self) -> Vec<String> {
        self.playlist().into_iter().filter(|k| (k == self.base && self.base_on_playlist) || (!clips::failed(k) && find(k).is_some())).collect()
    }
    pub fn playlist_count(&self) -> usize { self.playable().len() }

    /// What plays next. None: the base.
    pub fn resolve(&self) -> Option<Track> {
        let chosen = self.selected();
        if &*chosen == self.base { return None; }
        let mut keys = if &*chosen == PLAYLIST { self.playable() } else { Vec::new() };
        if keys.is_empty() && (&*chosen == PLAYLIST || &*chosen == RANDOM) {
            keys = random_pool(self.name);
            if keys.is_empty() { return None; }
        }
        if !keys.is_empty() {
            let key = draw(keys, &self.last.borrow());
            let track = if key == self.base { None } else { find(&key) };
            *self.last.borrow_mut() = key;
            return track;
        }
        let t = find(&chosen);
        if t.is_none() {
            if library::kind_of(&chosen).is_some() { warning!("[Music] '{chosen}' is not downloaded, the original plays"); } else { warning!("[Music] choice '{chosen}' not found, the original plays"); }
        }
        t
    }
}
fn read_list(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for k in text.split('|').map(str::trim) { if !k.is_empty() && !out.iter().any(|o| o == k) { out.push(k.into()); } }
    out
}
/// One of them, but not the last one again while there are others.
fn draw(mut keys: Vec<String>, last: &str) -> String {
    if keys.len() > 1 { if let Some(i) = keys.iter().position(|k| k == last) { keys.remove(i); } }
    keys.swap_remove(random(keys.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn playlist_in_the_config() { assert_eq!(read_list(" tor| |noir|file:My Song.ogg|noir|"), ["tor", "noir", "file:My Song.ogg"]); }
    #[test]
    fn never_the_same_twice() {
        let all = || vec!["a".to_string(), "b".into(), "c".into()];
        let mut seen = std::collections::BTreeSet::new();
        let mut last = String::new();
        for _ in 0..300 { let k = draw(all(), &last); assert_ne!(k, last); seen.insert(k.clone()); last = k; }
        assert_eq!(seen.len(), 3);
        assert_eq!(draw(vec!["a".into()], "a"), "a");
    }
}
