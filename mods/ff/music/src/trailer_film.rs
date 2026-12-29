//! The update trailers, full screen in the lobby: chosen in `trailer_menu` for oneself, or by the chat command of the mod's author
//! (package `lobby`) for everybody together, once the host has allowed it. Esc, leaving the lobby and the start of the round end it.
//!
//! The manifest names the files, the newest first, so that a new trailer needs no new DLL. Nothing is fetched before somebody asks for
//! it; the files stay in BepInEx/trailer, and without a connection the copies that are here play.
//!
//! Together: module 228. Sub 0 [state]: 0 loading, 1 ready, 2 not taking part; only the author's client listens. Sub 1: play
//! now, taken from the author only. The author's client starts it once nobody who reported is still loading, at the latest
//! after MAX_WAIT; who is later starts when the file is there.
use crate::video::{self, Remote};
use crate::preview;
use ff_base::prelude::*;
use kit::http::Progress;
use kit::Json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use TextAlignmentOptions as Align;

const MODULE: u8 = 228;
const MANIFEST: &str = "https://raw.githubusercontent.com/DaUnknown-0/UTS-Music/main/trailer/manifest.json";
const MANIFEST_FILE: &str = "manifest.json";
const MAX_WAIT: f32 = 120.0;
const MIN_WAIT: f32 = 2.0;
const HINT_SECONDS: f32 = 6.0;
const FADE: f32 = 0.35;
const CARD_W: f32 = 560.0;
/// `start_shared` for everybody.
pub const EVERYBODY: u8 = 255;

#[derive(Clone, Copy, PartialEq)]
enum Step { Idle, Loading, Waiting, Playing }
/// `together`: wait for the common start. `leading`: since when this client is the one that gives it, `reports`: the state of
/// every player. `load`: the running or last download, `file`: the checked file. `failed`: until when the card says so.
/// `close_menu`: Esc was meant for us, the game's menu must not stay open. `which`: the trailer that was asked for, empty for the newest;
/// `file` says for which one it is.
struct State {
    step: Cell<Step>, since: Cell<f32>, together: Cell<bool>, leading: Cell<Option<f32>>, reports: RefCell<BTreeMap<u8, u8>>,
    loading: Cell<bool>, load: RefCell<Option<Arc<Progress>>>, file: RefCell<Option<(String, PathBuf)>>, which: RefCell<String>, asked: RefCell<Option<String>>, /** When this client last had one shown to everybody */ shown: Cell<Option<f32>>,
    failed: Cell<f32>, close_menu: Cell<u8>, card: RefCell<Option<Card>>, film: RefCell<Option<Film>>,
}
static S: MainCell<State> = MainCell::new(State {
    step: Cell::new(Step::Idle), since: Cell::new(0.0), together: Cell::new(false), leading: Cell::new(None), reports: RefCell::new(BTreeMap::new()),
    loading: Cell::new(false), load: RefCell::new(None), file: RefCell::new(None), which: RefCell::new(String::new()), asked: RefCell::new(None), shown: Cell::new(None),
    failed: Cell::new(0.0), close_menu: Cell::new(0), card: RefCell::new(None), film: RefCell::new(None),
});

pub fn is_playing() -> bool { S.step.get() == Step::Playing }
/// The small card that says how far it is.
pub fn card_shown() -> bool { S.card.borrow().is_some() }

on_load! {
    rpc::register(MODULE, received);
    menu::add("uts.trailer", 55, now::in_lobby_screen, || tr("uts.trailer.button"), ui::AMBER, crate::trailer_menu::toggle);
}

// ---------------------------------------------------------------------------------------------- requests

const FINISHED: &str = "finished";
fn enter(step: Step) { S.step.set(step); S.since.set(engine::real_time()); S.failed.set(0.0); }
fn end(why: &str) {
    if S.step.get() != Step::Idle { info!("[Trailer] ended: {why}"); }
    if why == FINISHED { S.shown.set(None); } // it was as long for the others
    S.film.take();
    enter(Step::Idle);
}
/// Only for me.
pub fn start_own(which: &str) {
    if is_playing() { return; }
    S.together.set(false);
    if S.step.get() == Step::Waiting && *S.which.borrow() == which { play(); return; }
    want(which);
}
fn want(which: &str) {
    *S.which.borrow_mut() = which.into();
    enter(Step::Loading);
    load();
}
/// The host allowed the author's command. `target`: the player it is for, or EVERYBODY. `which`: see `pick`.
pub fn start_shared(target: u8, which: &str) {
    let Some(me) = now::me() else { return };
    if people::is_author(me) { S.shown.set(Some(engine::real_time())); S.leading.set(Some(engine::real_time())); S.reports.borrow_mut().clear(); }
    if (target != EVERYBODY && target != me.PlayerId()) || is_playing() { return; }
    S.together.set(true);
    report(0);
    want(which);
}
/// It may still be playing somewhere: longer than ten minutes none is.
pub fn can_stop() -> bool { S.shown.get().is_some_and(|t| engine::real_time() - t < 600.0) }
/// The author ends it for everybody.
pub fn stop_all() { S.leading.set(None); S.shown.set(None); end("stopped by the author"); }
/// Esc: over for this player only.
fn skip() {
    if S.step.get() != Step::Playing { report(2); cancel(); }
    S.together.set(false);
    S.close_menu.set(3);
    end("Esc");
}

// ---------------------------------------------------------------------------------------------- together

fn report(state: u8) { if S.together.get() && rpc::can_send() { rpc::send(MODULE, |w| { w.Write_Byte(0); w.Write_Byte(state); }); } }
fn received(r: MessageReader, sender: PlayerControl) {
    match r.ReadByte() {
        0 => { let state = r.ReadByte(); if S.leading.get().is_some() && sender.alive() { S.reports.borrow_mut().insert(sender.PlayerId(), state); } }
        1 if people::is_author(sender) => go(),
        _ => {}
    }
}
fn go() { if S.together.replace(false) && S.step.get() == Step::Waiting { play(); } }
fn lead() {
    let Some(since) = S.leading.get() else { return };
    let waited = engine::real_time() - since;
    if waited < MIN_WAIT || (S.step.get() == Step::Loading && waited < MAX_WAIT) { return; }
    let (all, pending) = {
        let r = S.reports.borrow();
        (r.len(), r.iter().filter(|(id, state)| **state == 0 && now::player(**id).and_then(now::data).is_some_and(|d| !d.Disconnected())).count())
    };
    if pending > 0 && waited < MAX_WAIT { return; }
    S.leading.set(None);
    info!("[Trailer] start for everybody after {waited:.0} s ({all} others, {pending} still loading)");
    if rpc::can_send() { rpc::send(MODULE, |w| w.Write_Byte(1)); }
    go();
}

// ---------------------------------------------------------------------------------------------- the file

/// One entry of the manifest. `id`: its file without "trailer-" and ".mp4", the name in the chat command.
#[derive(Clone)]
pub struct Trailer { pub id: String, pub title: String, pub date: String, pub seconds: i32, pub file: Remote, pub picture: Option<Remote> }
/// The newest first. An entry this version cannot read is left out.
fn list(manifest: &str) -> Result<Vec<Trailer>, String> {
    let j = Json::parse(manifest)?;
    let mut wrong = "the manifest names no trailer".to_string();
    let l: Vec<Trailer> = j["files"].list().iter().enumerate().filter_map(|(i, f)| match Remote::read(f) {
        Ok(file) if file.name.starts_with("trailer-") && file.name.ends_with(".mp4") => {
            let id = file.name[8..file.name.len() - 4].to_string();
            let title = [&f["title"], if i == 0 { &j["title"] } else { &f["title"] }].iter().map(|t| t.str()).find(|t| !t.is_empty()).unwrap_or(&id).to_string();
            let picture = Remote::read(&f["picture"]).ok().filter(|p| p.name.starts_with("trailer-") && p.name.ends_with(".jpg") && p.size < 1 << 20);
            Some(Trailer { id, title, date: f["date"].str().into(), seconds: f["seconds"].int() as i32, file, picture })
        }
        Ok(file) => { wrong = format!("manifest entry {} refused", file.name); None }
        Err(e) => { wrong = e; None }
    }).collect();
    if l.is_empty() { Err(wrong) } else { Ok(l) }
}
/// The one with this id, else the first whose id or title begins like this. Nothing asked for: the newest.
fn pick(l: &[Trailer], which: &str) -> Option<Trailer> {
    let w = which.trim().to_lowercase();
    let begins = |t: &&Trailer| t.id.to_lowercase().starts_with(&w) || t.title.to_lowercase().starts_with(&w);
    l.iter().find(|t| t.id.to_lowercase() == w).or_else(|| l.iter().find(begins)).cloned()
}
/// What there is, on a thread of its own: the list of now, without a connection the one that is here.
pub fn all(dir: &Path) -> Result<(Vec<Trailer>, String), String> {
    let text = video::manifest(MANIFEST, 6).or_else(|e| std::fs::read_to_string(dir.join(MANIFEST_FILE)).inspect(|_| warning!("[Trailer] manifest: {e}; using the copy on this computer")).map_err(|_| e))?;
    Ok((list(&text)?, text))
}
pub fn folder() -> PathBuf { host::path(host::Dir::BepInEx).join("trailer") }
fn cancel() { if let Some(l) = &*S.load.borrow() { l.stop.store(true, Relaxed); } }
pub fn local_bytes() -> u64 { video::bytes(video::files(&folder()).iter().map(|f| &f.1)) }
pub fn delete() {
    cancel();
    for (name, path) in video::files(&folder()) {
        if name.starts_with("trailer-") || name == MANIFEST_FILE { if let Err(e) = std::fs::remove_file(path) { warning!("[Trailer] delete {name}: {e}"); } }
    }
}
fn load() {
    // the one that is on its way may be another one: then it stops, and TICK begins again
    if S.loading.replace(true) { if S.asked.borrow().as_ref().is_some_and(|a| *a != *S.which.borrow()) { cancel(); } return; }
    S.file.take();
    let which = S.which.borrow().clone();
    *S.asked.borrow_mut() = Some(which.clone());
    let progress = Arc::new(Progress::default());
    *S.load.borrow_mut() = Some(progress.clone());
    task::spawn(async move {
        let p = progress.clone();
        let w = which.clone();
        match kit::work(move || fetch(&folder(), &w, &p)).await.and_then(|r| r) {
            Ok(file) => { info!("[Trailer] {} is here", file.file_name().unwrap_or_default().to_string_lossy()); *S.file.borrow_mut() = Some((which, file)); }
            Err(_) if progress.stop.load(Relaxed) => info!("[Trailer] loading stopped"),
            Err(e) => warning!("[Trailer] loading failed: {e}"),
        }
        S.loading.set(false);
    });
}
/// On a thread of its own.
fn fetch(dir: &Path, which: &str, progress: &Progress) -> Result<PathBuf, String> {
    let (all, text) = all(dir)?;
    let r = pick(&all, which).ok_or_else(|| format!("no trailer is called {which}"))?.file;
    let path = dir.join(&r.name);
    let stopped = || if progress.stop.load(Relaxed) { Err("cancelled".to_string()) } else { Ok(()) };
    stopped()?;
    if !r.has_size(&path) || !r.has_hash(&path) {
        info!("[Trailer] loading {} ({:.1} MB)", r.name, r.size as f64 / 1048576.0);
        r.load(dir, progress)?;
    }
    stopped()?;
    std::fs::write(dir.join(MANIFEST_FILE), &text).map_err(|e| e.to_string())?;
    // what the list does not name any more
    let named = |n: &str| all.iter().any(|t| t.file.name == n || t.picture.as_ref().is_some_and(|p| p.name == n));
    for (name, old) in video::files(dir) { if name.starts_with("trailer-") && !named(&name) { let _ = std::fs::remove_file(old); } }
    Ok(path)
}

// ---------------------------------------------------------------------------------------------- every frame

every_frame! { TICK @8; {
    if S.step.get() == Step::Idle && S.leading.get().is_none() && S.close_menu.get() == 0 && S.failed.get() == 0.0 { return; }
    stay();
    if S.close_menu.get() > 0 {
        S.close_menu.set(S.close_menu.get() - 1);
        if let Some(m) = now::hud().and_then(|h| h.GameMenu().live()) { if m.IsOpen() { m.Close(); } }
    }
    if !now::in_lobby_screen() {
        S.leading.set(None);
        if S.step.get() != Step::Idle { end("lobby left or round started"); }
    } else {
        lead();
        if S.step.get() != Step::Idle && Input::GetKeyDown(KeyCode::Escape) { skip(); }
    }
    match S.step.get() {
        Step::Loading if !S.loading.get() => {
            if S.file.borrow().as_ref().is_some_and(|f| f.0 == *S.which.borrow()) { if S.together.get() { report(1); enter(Step::Waiting); } else { play(); } }
            // Asked for again, or for another one, while the download that was stopped was still ending.
            else if S.file.borrow().is_some() || S.load.borrow().as_ref().is_some_and(|l| l.stop.load(Relaxed)) { load(); }
            else { report(2); enter(Step::Idle); S.failed.set(engine::real_time() + 4.0); }
        }
        // The author is gone, or the start never came.
        Step::Waiting if S.leading.get().is_none() && engine::real_time() - S.since.get() > MAX_WAIT + 10.0 => { S.together.set(false); play(); }
        Step::Playing => film_tick(),
        _ => {}
    }
    card();
} }

struct Card { root: Gc<GameObject>, text: Gc<TextMeshProUGUI>, bar: Gc<RectTransform> }
fn card() {
    if S.failed.get() > 0.0 && engine::real_time() >= S.failed.get() { S.failed.set(0.0); }
    let (text, part) = match S.step.get() {
        Step::Loading => { let p = S.load.borrow().as_ref().map_or(0.0, |l| video::part_done(l)); (trf("uts.trailer.loading", &[&(p * 100.0).round_ties_even()]), p) }
        Step::Waiting => (tr("uts.trailer.waiting"), 1.0),
        Step::Idle if S.failed.get() > 0.0 => (tr("uts.trailer.failed"), 0.0),
        _ => { if let Some(c) = S.card.take() { UObject::Destroy(c.root.get()); } return; }
    };
    let mut card = S.card.borrow_mut();
    let c = card.get_or_insert_with(build_card);
    ui::set_text(c.text.get(), &text);
    c.bar.get().set_sizeDelta(v2((CARD_W - 72.0) * part, 8.0));
}
fn build_card() -> Card {
    let root = ui::canvas("UTSTrailerCard", 9600, false);
    let top = v2(0.5, 1.0);
    let panel = ui::panel(root, v2(CARD_W, 118.0), top, top, v2(0.0, -150.0));
    let text = ui::label(panel, "", 24.0, Color::WHITE, ui::TOP, v2(0.0, -18.0), v2(-72.0, 34.0), Align::Center);
    text.set_fontStyle(FontStyles::Bold);
    ui::fit(text, 13.0, 24.0);
    ui::label(panel, &tr("uts.trailer.skip"), 17.0, ui::MUTED, [v2(0.0, 0.0), v2(1.0, 0.0), v2(0.5, 0.0)], v2(0.0, 14.0), v2(-72.0, 24.0), Align::Center);
    let bar = |color| ui::place(ui::image(panel, "Bar", ui::solid(), color).gameObject(), ui::TOP_LEFT, v2(36.0, -62.0), v2(CARD_W - 72.0, 8.0));
    bar(ui::RULE);
    Card { root: Gc::new(root), text: Gc::new(text), bar: Gc::new(bar(ui::TEAL)) }
}

// ---------------------------------------------------------------------------------------------- playback

/// A canvas over everything: black, the picture, a hint for the key. `length`: known once it plays.
struct Film { root: Gc<GameObject>, rect: Gc<RectTransform>, picture: Gc<RectTransform>, image: Gc<RawImage>, hint: Gc<CanvasGroup>, player: Gc<VideoPlayer>, texture: Gc<RenderTexture>, length: Cell<Option<f32>>, started: Cell<bool> }
impl Drop for Film {
    fn drop(&mut self) {
        let _ = guard(|| {
            if let Some(p) = self.player.get().live() { p.Stop(); }
            // Inactive at once: the game's buttons work again in this frame.
            if let Some(r) = self.root.get().live() { r.SetActive(false); UObject::Destroy(r); }
            video::free(self.texture.get());
        });
    }
}
fn play() {
    let Some(file) = S.file.borrow().as_ref().map(|f| f.1.clone()).filter(|f| f.exists()) else { end("no file"); return };
    preview::stop();
    crate::trailer_menu::close();
    ports::close_lobby_menu();
    if let Some(chat) = now::hud().and_then(|h| h.Chat().live()) { if chat.IsOpenOrOpening() { chat.ForceClosed(); } }
    enter(Step::Playing);
    match guard(|| build_film(&file)) {
        Ok(f) => { *S.film.borrow_mut() = Some(f); film_tick(); }
        Err(e) => { warning!("[Trailer] playback failed: {e}"); end("error"); }
    }
}
fn build_film(file: &Path) -> Film {
    let root = ui::canvas("UTSTrailer", 32000, true);
    ui::stretch(ui::image(root, "Black", ui::solid(), Color::BLACK).gameObject());
    let image = ui::child(root, "Video").add::<RawImage>();
    image.set_raycastTarget(false);
    image.set_color(Color::BLACK);
    let picture = ui::rect(image.gameObject(), ui::CENTER);
    let hint = ui::child(root, "Hint");
    ui::place(hint, ui::TOP_RIGHT, v2(-28.0, -24.0), v2(300.0, 44.0));
    ui::stretch(ui::rounded(hint, Color::new(0.0, 0.0, 0.0, 0.6), 12));
    ui::label(hint, &tr("uts.trailer.close"), 21.0, Color::WHITE, ui::FILL, Vector2::ZERO, v2(-16.0, 0.0), Align::Center);
    let (player, texture) = video::player(root);
    image.set_texture(texture);
    let film = Film { root: Gc::new(root), rect: Gc::new(root.get()), picture: Gc::new(picture), image: Gc::new(image), hint: Gc::new(hint.add()), player: Gc::new(player), texture: Gc::new(texture), length: Cell::new(None), started: Cell::new(false) };
    video::open(player, file, 1, 0);
    film
}
fn film_tick() {
    let over = match &*S.film.borrow() { Some(f) => guard(|| f.tick()).unwrap_or_else(|e| { warning!("[Trailer] playback failed: {e}"); Some("error") }), None => return };
    if let Some(why) = over { end(why); }
}
impl Film {
    /// Why it is over.
    fn tick(&self) -> Option<&'static str> {
        let r = self.rect.get().rect();
        let w = r.width.min(r.height * 16.0 / 9.0);
        self.picture.get().set_sizeDelta(v2(w, w * 9.0 / 16.0));
        let p = self.player.get();
        let age = engine::real_time() - S.since.get();
        let Some(length) = self.length.get() else {
            if video::ready(p) { p.Play(); self.length.set(Some(p.length() as f32)); S.since.set(engine::real_time()); }
            else if age > 10.0 { return Some("the video did not prepare"); }
            return None;
        };
        let (t, plays) = (p.time() as f32, p.isPlaying());
        if plays && t > 0.0 && !self.started.replace(true) { info!("[Trailer] playing, {length:.0} s, {}x{}, {} audio track(s)", p.width(), p.height(), p.audioTrackCount()); }
        let light = if self.started.get() { (t / FADE).min((length - t) / FADE).clamp(0.0, 1.0) } else { 0.0 };
        self.image.get().set_color(Color::rgb(light, light, light));
        self.hint.get().set_alpha((HINT_SECONDS - age).clamp(0.0, 1.0));
        ((self.started.get() && !plays) || age > length + 8.0).then_some(FINISHED)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn manifest() {
        let file = |name: &str, more: &str| format!(r#"{{"name":"{name}","url":"https://github.com/DaUnknown-0/a","size":9,"sha256":"{}"{more}}}"#, "0".repeat(64));
        let of = |files: &[String]| super::list(&format!(r#"{{"title":"The first","files":[{}]}}"#, files.join(",")));
        // the first version of the list: one file, its title at the top
        let one = of(&[file("trailer-2026-12.mp4", "")]).unwrap();
        assert_eq!((one[0].file.size, &*one[0].title, &*one[0].id, one[0].picture.is_none()), (9, "The first", "2026-12", true));
        assert!(of(&[file("film.mp4", "")]).is_err() && of(&[file("trailer-x.exe", "")]).is_err() && super::list("{}").is_err());
        let two = of(&[file("trailer-rust.mp4", r#","title":"Version 2.0.0","date":"2027-01-01","seconds":95"#), file("other.mp4", ""),
            file("trailer-redrawn.mp4", &format!(r#","title":"The Redrawn Update","picture":{}"#, file("trailer-redrawn.jpg", "")))]).unwrap();
        assert_eq!((two.len(), &*two[0].title, two[0].seconds, two[1].picture.is_some()), (2, "Version 2.0.0", 95, true));
        let id = |which: &str| super::pick(&two, which).map(|t| t.id);
        assert_eq!((id(""), id("redrawn"), id(" The Red"), id("RUST"), id("nothing")), (Some("rust".into()), Some("redrawn".into()), Some("redrawn".into()), Some("rust".into()), None));
    }
}
