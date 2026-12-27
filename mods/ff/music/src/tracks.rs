//! Everything that can play: versions of the built-in music, own files in BepInEx/draft-music, tracks of other mods.
//!
//! Keys as in the config: "synthwave-a" one version, "synthwave" one of the kind's versions, "file:My Song.ogg", "ext:<id>".
//! Other mods add tracks through the AppDomain: "UTS.Music.AddTrack" (id, title, group, path, flags) and "UTS.Music.RemoveTrack"
//! (id). Flags, a list: names of slots limit the tabs it shows in, "random" puts it into the random pool, "tempo" lets the
//! reactor music get faster while the time runs out.
use crate::decode::{format, FORMATS};
use crate::music_library::{self as library, Version};
use crate::{clips, music_slot::NAMES};
use ff_base::prelude::*;
use std::path::PathBuf;
use std::rc::Rc;

pub const RANDOM: &str = "random";
pub const PLAYLIST: &str = "playlist";
const FILE: &str = "file:";
const EXT: &str = "ext:";
const MAX_FILES: usize = 12;

#[derive(Clone)]
pub enum Track { Version(&'static Version), File(Rc<FileTrack>) }
/// `style`: the group of a track of another mod. `slots`: the tabs it shows in, empty for all.
pub struct FileTrack { pub key: String, pub title: String, pub style: String, pub path: PathBuf, slots: Vec<&'static str>, random: bool, tempo: bool }
impl Track {
    pub fn key(&self) -> &str { match self { Track::Version(v) => v.key, Track::File(f) => &f.key } }
    pub fn title(&self) -> &str { match self { Track::Version(v) => v.title, Track::File(f) => &f.title } }
    pub fn style(&self) -> &str { match self { Track::Version(v) => v.kind().style, Track::File(f) => &f.style } }
    pub fn tempo(&self) -> bool { matches!(self, Track::File(f) if f.tempo) }
    pub fn path(&self) -> PathBuf { match self { Track::Version(v) => v.path(), Track::File(f) => f.path.clone() } }
}

struct State { files: RefCell<Vec<Rc<FileTrack>>>, scanned: Cell<Option<f32>>, external: RefCell<Vec<Rc<FileTrack>>>, version: Cell<i32> }
static S: MainCell<State> = MainCell::new(State { files: RefCell::new(Vec::new()), scanned: Cell::new(None), external: RefCell::new(Vec::new()), version: Cell::new(0) });

/// Counts up with everything that a music panel shows.
pub fn version() -> i32 { S.version.get() }
pub fn changed() { S.version.set(S.version.get().wrapping_add(1)) }

pub fn folder() -> PathBuf { host::path(host::Dir::BepInEx).join("draft-music") }
/// The player's own files, looked up again after two seconds.
pub fn files() -> Vec<Rc<FileTrack>> {
    let now = engine::real_time();
    if S.scanned.get().is_none_or(|at| now - at >= 2.0) { S.scanned.set(Some(now)); *S.files.borrow_mut() = scan(); }
    S.files.borrow().clone()
}
fn scan() -> Vec<Rc<FileTrack>> {
    let Ok(dir) = std::fs::read_dir(folder()) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = dir.flatten().map(|e| e.path()).filter(|p| FORMATS.contains(&format(p).as_str()) && p.is_file()).collect();
    paths.sort_by_key(|p| p.to_string_lossy().to_uppercase());
    let name = |n: Option<&std::ffi::OsStr>| n.map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    paths.into_iter().take(MAX_FILES).map(|p| Rc::new(FileTrack { key: format!("{FILE}{}", name(p.file_name())), title: name(p.file_stem()), style: String::new(), path: p, slots: Vec::new(), random: false, tempo: false })).collect()
}
/// The tracks of other mods for one slot.
pub fn external_for(slot: &str) -> Vec<Rc<FileTrack>> { S.external.borrow().iter().filter(|t| t.slots.is_empty() || t.slots.contains(&slot)).cloned().collect() }

/// The track behind a key; for a kind one of its versions, drawn anew on every call.
pub fn find(key: &str) -> Option<Track> {
    if let Some(k) = library::kind_of(key) { return library::draw(k).map(Track::Version); }
    if let Some(v) = library::version(key) { return Some(Track::Version(v)); }
    if key.starts_with(FILE) { return files().into_iter().find(|t| t.key == key).map(Track::File); }
    S.external.borrow().iter().find(|t| t.key == key && t.path.exists()).cloned().map(Track::File)
}
/// The kind of a version, every other key as it is.
pub fn kind_key(key: &str) -> &str { library::version(key).map_or(key, |v| v.kind().key) }
/// What "random" draws from: kinds that can play, own files, tracks of other mods that want to be in there.
pub fn random_pool(slot: &str) -> Vec<String> {
    let extra = external_for(slot).into_iter().filter(|t| t.random && t.path.exists());
    library::KINDS.iter().filter(|k| library::playable(k)).map(|k| k.key.to_string()).chain(files().into_iter().chain(extra).filter(|t| !clips::failed(&t.key)).map(|t| t.key.clone())).collect()
}

const README: &str = "Put your own draft music here: .ogg (Ogg Vorbis), .mp3 or .wav files, up to 6 minutes each.\n\
    They show up in the lobby menu (bottom left) under Draft music. A file loops while the\n\
    draft runs, so a track whose end flows back into its start sounds best.\n\
    MP3 files usually carry a short silence at the start, so they do not loop as cleanly,\n\
    and they need a sample rate of 32 kHz or more (44.1 or 48 kHz, as music files have).\n\
    Ogg Opus files are not supported; convert them to Ogg Vorbis first.\n";
/// The folder exists after this, with a note on what belongs in it. (A note of older versions knew only Ogg.)
fn ensure_folder() {
    let note = folder().join("README.txt");
    let write = || { std::fs::create_dir_all(folder())?; if std::fs::read_to_string(&note).is_ok_and(|t| t.contains(".mp3")) { Ok(()) } else { std::fs::write(&note, README) } };
    if let Err(e) = write() { warning!("[DraftMusic] folder: {e}"); }
}
pub fn open_folder() {
    ensure_folder();
    if let Err(e) = std::process::Command::new("explorer").arg(folder()).spawn() { warning!("[DraftMusic] open folder: {e}"); }
}
/// The panel opens: forget failures and look at the disk again.
pub fn refresh() {
    if folder().is_dir() { ensure_folder(); }
    clips::forget_failures();
    library::rescan();
    S.scanned.set(None);
    changed();
}

fn parse(id: &str, title: &str, group: &str, path: &str, flags: &str) -> Option<Result<FileTrack, String>> {
    let id = id.trim().replace('|', "");
    if id.is_empty() || path.is_empty() { return None; }
    let path = PathBuf::from(path);
    let ext = format(&path);
    if !FORMATS.contains(&ext.as_str()) { return Some(Err(format!("track '{id}' refused: .{ext} is not .ogg, .mp3 or .wav"))); }
    let flags = flags.to_lowercase();
    let flags: Vec<&str> = flags.split([',', ';', ' ']).map(str::trim).collect();
    let title = if title.trim().is_empty() { id.clone() } else { title.trim().into() };
    let slots = NAMES.into_iter().filter(|n| flags.contains(n)).collect();
    Some(Ok(FileTrack { key: format!("{EXT}{id}"), title, style: group.into(), path, slots, random: flags.contains(&"random"), tempo: flags.contains(&"tempo") }))
}
fn drop_external(key: &str) -> bool { let mut e = S.external.borrow_mut(); let n = e.len(); e.retain(|t| t.key != key); e.len() < n }
fn add(t: FileTrack) {
    drop_external(&t.key);
    clips::forget_failure(&t.key);
    info!("[DraftMusic] track '{}' added by another plugin ({}{}): {}", t.key, if t.slots.is_empty() { "all tabs".into() } else { t.slots.join("/") }, if t.tempo { ", tempo" } else { "" }, t.path.file_name().unwrap_or_default().to_string_lossy());
    S.external.borrow_mut().push(Rc::new(t));
    changed();
}
on_load! {
    host::set_data("UTS.Music.AddTrack", &net_fn!("System.Action{string,string,string,string,string}", |id: Str, title: Str, group: Str, path: Str, flags: Str| {
        match parse(&id.to_string(), &title.to_string(), &group.to_string(), &path.to_string(), &flags.to_string()) { Some(Ok(t)) => add(t), Some(Err(e)) => warning!("[DraftMusic] {e}"), None => {} }
    }));
    host::set_data("UTS.Music.RemoveTrack", &net_fn!("System.Action{string}", |id: Str| {
        let key = format!("{EXT}{}", id.to_string().trim());
        if drop_external(&key) { clips::forget(&key); changed(); }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn track_of_another_mod() {
        let t = parse(" a|b ", " ", "Horror", "C:/x/Song.OGG", "Reactor, tempo;menu").unwrap().unwrap();
        assert_eq!((t.key.as_str(), t.title.as_str(), t.style.as_str(), t.tempo, t.random), ("ext:ab", "ab", "Horror", true, false));
        assert_eq!(t.slots, ["menu", "reactor"]);
        assert!(parse("a", "", "", "x.flac", "").unwrap().is_err());
        assert!(parse("|", "", "", "x.ogg", "").is_none() && parse("a", "", "", "", "").is_none());
    }
    #[test]
    fn kinds() { assert_eq!([kind_key("noir-a"), kind_key("noir"), kind_key("file:a-b.ogg")], ["noir", "noir", "file:a-b.ogg"]); }
}
