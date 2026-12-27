//! The built-in music: kinds of song (Synthwave, Chase, ...) with one or more versions each. The files are not in the DLL. They
//! come from the repository UTS-Music into BepInEx/uts-music, only when the player asks, and are checked against the catalog.
//!
//! The player keeps one or several versions of a kind switched on, one of them is drawn each time the kind plays. Without a
//! choice the best rated ones are on. A deleted version is remembered: "Load music" leaves it out, its own Download does not.
use crate::tracks::changed;
use crate::{clips, random};
use ff_base::prelude::*;
use kit::http::Progress;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::future::Future;
use std::path::PathBuf;
use std::sync::{atomic::Ordering::Relaxed, Arc};

pub use crate::catalog::KINDS;
pub struct Kind { pub key: &'static str, pub style: &'static str, pub versions: &'static [Version] }
/// `size` and `sha256` of the download, `best`: one of the best rated versions of its kind.
pub struct Version { pub key: &'static str, pub title: &'static str, pub size: u64, pub sha256: &'static str, pub best: bool }
impl Version {
    pub fn kind(&'static self) -> &'static Kind { KINDS.iter().find(|k| k.versions.iter().any(|v| std::ptr::eq(v, self))).expect("in the catalog") }
    pub fn path(&self) -> PathBuf { host::path(host::Dir::BepInEx).join("uts-music").join(format!("{}.ogg", self.key)) }
}
pub fn kind_of(key: &str) -> Option<&'static Kind> { KINDS.iter().find(|k| k.key == key) }
pub fn version(key: &str) -> Option<&'static Version> { kind_of(key.rsplit_once('-')?.0)?.versions.iter().find(|v| v.key == key) }
pub fn all_versions() -> impl Iterator<Item = &'static Version> { KINDS.iter().flat_map(|k| k.versions) }

const SOURCE: &str = "https://raw.githubusercontent.com/DaUnknown-0/UTS-Music/v1/tracks/";
il2::cfg! {
    VERSIONS: String = ("Music", "Versions", "", "Which versions of a kind of song are switched on, e.g. synthwave=a,c;noir=a. Kinds not listed use their best rated versions. Easier: click a kind in the music panel.");
    DELETED: String = ("Music", "Deleted", "", "Versions you deleted, separated by |. Load music leaves them out; their Download button brings them back.");
    DOWNLOAD_SOURCE: String = ("Music", "Download source", SOURCE, "Where Load music downloads from. Leave as it is.");
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dl { None, Queued, Running, Failed }
/// Kind and its versions that are switched on.
type Chosen = Vec<(&'static str, BTreeSet<&'static str>)>;
struct State {
    chosen: RefCell<Option<Chosen>>,
    deleted: RefCell<Option<BTreeSet<&'static str>>>,
    present: RefCell<BTreeMap<&'static str, bool>>,
    queue: RefCell<VecDeque<&'static Version>>,
    failed: RefCell<BTreeSet<&'static str>>,
    running: RefCell<Option<(&'static Version, Arc<Progress>)>>,
    busy: Cell<bool>,
}
static S: MainCell<State> = MainCell::new(State { chosen: RefCell::new(None), deleted: RefCell::new(None), present: RefCell::new(BTreeMap::new()), queue: RefCell::new(VecDeque::new()), failed: RefCell::new(BTreeSet::new()), running: RefCell::new(None), busy: Cell::new(false) });

// ---------------------------------------------------------------------------------------------- which versions are on

fn read_chosen(text: &str) -> Chosen {
    let mut out = Chosen::new();
    for (kind, letters) in text.split(';').filter_map(|p| p.split_once('=')) {
        let Some(k) = kind_of(kind.trim()) else { continue };
        let on: BTreeSet<_> = letters.split(',').filter_map(|l| version(&format!("{}-{}", k.key, l.trim()))).map(|v| v.key).collect();
        if !on.is_empty() { out.retain(|c| c.0 != k.key); out.push((k.key, on)); }
    }
    out
}
fn write_chosen(c: &Chosen) -> String {
    c.iter().map(|(kind, on)| format!("{kind}={}", on.iter().map(|v| &v[kind.len() + 1..]).collect::<Vec<_>>().join(","))).collect::<Vec<_>>().join(";")
}
pub fn is_on(v: &'static Version) -> bool {
    let kind = v.key.rsplit_once('-').map_or("", |k| k.0);
    S.chosen.borrow_mut().get_or_insert_with(|| read_chosen(&VERSIONS.get())).iter().find(|c| c.0 == kind).map_or(v.best, |c| c.1.contains(v.key))
}
pub fn on_count(k: &'static Kind) -> usize { k.versions.iter().filter(|v| is_on(v)).count() }
fn choose(k: &'static Kind, on: BTreeSet<&'static str>) {
    let text = {
        let mut c = S.chosen.borrow_mut();
        let c = c.get_or_insert_default();
        match c.iter_mut().find(|c| c.0 == k.key) { Some(c) => c.1 = on, None => c.push((k.key, on)) }
        write_chosen(c)
    };
    VERSIONS.set(text);
    changed();
}
/// Switches one version on or off; the last one of a kind stays on.
pub fn toggle(v: &'static Version) {
    let k = v.kind();
    let mut on: BTreeSet<_> = k.versions.iter().filter(|v| is_on(v)).map(|v| v.key).collect();
    if !on.remove(v.key) { on.insert(v.key); } else if on.is_empty() { return; }
    choose(k, on);
}
/// Only this version of its kind.
pub fn only(v: &'static Version) { is_on(v); choose(v.kind(), BTreeSet::from([v.key])) }

// ---------------------------------------------------------------------------------------------- what is on this computer

/// The file is here and has the right size. (Its hash was checked when it was written.)
pub fn ready(v: &'static Version) -> bool {
    if let Some(r) = S.present.borrow().get(v.key).copied() { return r; }
    let r = std::fs::metadata(v.path()).is_ok_and(|m| m.is_file() && m.len() == v.size);
    S.present.borrow_mut().insert(v.key, r);
    r
}
pub fn rescan() { S.present.borrow_mut().clear() }
fn can_play(v: &'static Version) -> bool { ready(v) && !clips::failed(v.key) }
/// The versions of a kind that can play now: those that are switched on and here, else all that are here.
fn pool(k: &'static Kind) -> Vec<&'static Version> {
    let (on, off): (Vec<_>, Vec<_>) = k.versions.iter().filter(|v| can_play(v)).partition(|v| is_on(v));
    if on.is_empty() { off } else { on }
}
pub fn first(k: &'static Kind) -> Option<&'static Version> { pool(k).first().copied() }
pub fn draw(k: &'static Kind) -> Option<&'static Version> { let p = pool(k); if p.is_empty() { None } else { Some(p[random(p.len())]) } }
pub fn playable(k: &'static Kind) -> bool { k.versions.iter().any(can_play) }
pub fn ready_count(k: &'static Kind) -> usize { k.versions.iter().filter(|v| ready(v)).count() }

// ---------------------------------------------------------------------------------------------- deleted versions

fn with_deleted<R>(f: impl FnOnce(&mut BTreeSet<&'static str>) -> R) -> R {
    f(S.deleted.borrow_mut().get_or_insert_with(|| DELETED.get().split('|').filter_map(|k| version(k.trim())).map(|v| v.key).collect()))
}
fn mark_deleted(v: &'static Version, on: bool) {
    let new = with_deleted(|d| if on { d.insert(v.key) } else { d.remove(v.key) }.then(|| d.iter().copied().collect::<Vec<_>>().join("|")));
    if let Some(text) = new { DELETED.set(text); }
}
pub fn is_deleted(v: &'static Version) -> bool { with_deleted(|d| d.contains(v.key)) }
fn remove_file(v: &'static Version) {
    if let Err(e) = std::fs::remove_file(v.path()) { if e.kind() != std::io::ErrorKind::NotFound { warning!("[Music] delete {}: {e}", v.key); } }
}
/// Ends the download that runs, when it is one of these.
fn cancel(which: impl Fn(&'static Version) -> bool) { if let Some((v, p)) = &*S.running.borrow() { if which(v) { p.stop.store(true, Relaxed); } } }
pub fn delete(v: &'static Version) {
    S.queue.borrow_mut().retain(|q| q.key != v.key);
    S.failed.borrow_mut().remove(v.key);
    S.present.borrow_mut().remove(v.key);
    cancel(|r| r.key == v.key);
    remove_file(v);
    mark_deleted(v, true);
    clips::forget(v.key);
    info!("[Music] {} deleted", v.key);
    changed();
}
/// Every downloaded version goes. Nothing is marked as deleted: "Load music" brings them back.
pub fn delete_all() {
    S.queue.borrow_mut().clear();
    S.failed.borrow_mut().clear();
    cancel(|_| true);
    for v in all_versions() { remove_file(v); clips::forget(v.key); }
    rescan();
    info!("[Music] all music deleted");
    changed();
}

// ---------------------------------------------------------------------------------------------- downloads, only when the player asks

pub fn state_of(v: &'static Version) -> Dl {
    if S.running.borrow().as_ref().is_some_and(|r| r.0.key == v.key) { Dl::Running }
    else if S.queue.borrow().iter().any(|q| q.key == v.key) { Dl::Queued }
    else if S.failed.borrow().contains(v.key) { Dl::Failed } else { Dl::None }
}
/// 0 to 1 while this version is loading.
pub fn progress(v: &'static Version) -> f32 { S.running.borrow().as_ref().filter(|r| r.0.key == v.key).map_or(0.0, |r| r.1.done.load(Relaxed) as f32 / v.size as f32) }
pub fn busy() -> bool { S.busy.get() }
pub fn pending() -> usize { S.queue.borrow().len() + S.running.borrow().is_some() as usize }
/// What "Load music" would fetch: everything that is neither here nor deleted.
pub fn missing() -> Vec<&'static Version> { all_versions().filter(|v| !ready(v) && !is_deleted(v)).collect() }
pub fn bytes(of: &[&'static Version]) -> u64 { of.iter().map(|v| v.size).sum() }
/// Megabytes with at most one decimal, never 0.
pub fn mb(bytes: u64) -> String { ((bytes as f64 / 1048576.0 * 10.0).round_ties_even() / 10.0).max(0.1).to_string() }

/// One version, also a deleted one (it is no longer deleted then).
pub fn download(v: &'static Version) { mark_deleted(v, false); enqueue(v); run(); }
/// "Load music"
pub fn download_all() { for v in missing() { enqueue(v); } run(); }
fn enqueue(v: &'static Version) {
    if ready(v) || matches!(state_of(v), Dl::Queued | Dl::Running) { return; }
    S.failed.borrow_mut().remove(v.key);
    S.queue.borrow_mut().push_back(v);
    changed();
}
fn run() {
    if S.queue.borrow().is_empty() || S.busy.replace(true) { return; }
    task::spawn(async {
        loop {
            let Some(v) = S.queue.borrow_mut().pop_front() else { break };
            if !ready(v) { fetch(v).await; }
        }
        S.busy.set(false);
        changed();
    });
}
/// Only from the repository of the catalog, or from a test server on this computer.
fn source() -> String {
    let mut s = DOWNLOAD_SOURCE.get().trim().to_string();
    if !s.ends_with('/') { s.push('/'); }
    if s.starts_with("https://raw.githubusercontent.com/DaUnknown-0/UTS-Music/") || s.starts_with("http://127.0.0.1:") { s } else { SOURCE.into() }
}
async fn fetch(v: &'static Version) {
    let progress = Arc::new(Progress::default());
    *S.running.borrow_mut() = Some((v, progress.clone()));
    changed();
    let (url, path, p) = (format!("{}{}.ogg", source(), v.key), v.path(), progress.clone());
    let mut job = Box::pin(kit::work(move || download::to_file(&url, &path, v.size, v.sha256, &crate::agent(), Some(&p))));
    let mut shown = 0;
    let done = std::future::poll_fn(|cx| {
        let tenth = progress.done.load(Relaxed) * 10 / v.size;
        if tenth != shown { shown = tenth; changed(); }
        job.as_mut().poll(cx)
    }).await.and_then(|r| r);
    *S.running.borrow_mut() = None;
    S.present.borrow_mut().remove(v.key);
    // deleted meanwhile: the file may have got there all the same
    if progress.stop.load(Relaxed) { remove_file(v); }
    else if let Err(e) = done { S.failed.borrow_mut().insert(v.key); warning!("[Music] {}: download failed ({e})", v.key); }
    else { info!("[Music] {} downloaded ({} bytes)", v.key, v.size); }
    changed();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog() {
        assert_eq!((KINDS.len(), all_versions().count()), (33, 84));
        for v in all_versions() { assert!(std::ptr::eq(version(v.key).unwrap(), v)); assert_eq!(v.kind().key, v.key.rsplit_once('-').unwrap().0); assert_eq!(v.sha256.len(), 64); }
        assert!(KINDS.iter().all(|k| k.versions.iter().any(|v| v.best)));
        assert!(version("synthwave").is_none() && version("synthwave-z").is_none() && kind_of("").is_none());
    }
    #[test]
    fn choice_in_the_config() {
        let c = read_chosen("synthwave = c, a,x ;noir=;nothing=a;;lofi=a;=b");
        assert_eq!(write_chosen(&c), "synthwave=a,c;lofi=a");
        assert_eq!(write_chosen(&read_chosen(&write_chosen(&c))), "synthwave=a,c;lofi=a");
    }
    #[test]
    fn megabytes() {
        assert_eq!([mb(0), mb(574_688), mb(1_048_576), mb(12_900_000)], ["0.1", "0.5", "1", "12.3"]);
    }
}
