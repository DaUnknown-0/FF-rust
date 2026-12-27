//! The current update trailer, full screen in the lobby: from the lobby menu for oneself, or by the chat command of the mod's
//! author (package `lobby`) for everybody together, once the host has allowed it. Esc, leaving the lobby and the start of the
//! round end it.
//!
//! The manifest names the file, so that a new trailer needs no new DLL. Nothing is fetched before somebody asks for it; the file
//! stays in BepInEx/trailer, and without a connection the copy that is here plays.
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
/// `close_menu`: Esc was meant for us, the game's menu must not stay open.
struct State {
    step: Cell<Step>, since: Cell<f32>, together: Cell<bool>, leading: Cell<Option<f32>>, reports: RefCell<BTreeMap<u8, u8>>,
    loading: Cell<bool>, load: RefCell<Option<Arc<Progress>>>, file: RefCell<Option<PathBuf>>,
    failed: Cell<f32>, close_menu: Cell<u8>, card: RefCell<Option<Card>>, film: RefCell<Option<Film>>,
}
static S: MainCell<State> = MainCell::new(State {
    step: Cell::new(Step::Idle), since: Cell::new(0.0), together: Cell::new(false), leading: Cell::new(None), reports: RefCell::new(BTreeMap::new()),
    loading: Cell::new(false), load: RefCell::new(None), file: RefCell::new(None),
    failed: Cell::new(0.0), close_menu: Cell::new(0), card: RefCell::new(None), film: RefCell::new(None),
});

pub fn is_playing() -> bool { S.step.get() == Step::Playing }
/// The small card that says how far it is.
pub fn card_shown() -> bool { S.card.borrow().is_some() }

on_load! {
    rpc::register(MODULE, received);
    menu::add("uts.trailer", 55, now::in_lobby_screen, || tr("uts.trailer.button"), ui::AMBER, start_own);
}

// ---------------------------------------------------------------------------------------------- requests

fn enter(step: Step) { S.step.set(step); S.since.set(engine::real_time()); S.failed.set(0.0); }
fn end(why: &str) {
    if S.step.get() != Step::Idle { info!("[Trailer] ended: {why}"); }
    S.film.take();
    enter(Step::Idle);
}
/// Only for me.
pub fn start_own() {
    if is_playing() { return; }
    S.together.set(false);
    if S.step.get() == Step::Waiting { play(); return; }
    enter(Step::Loading);
    load();
}
/// The host allowed the author's command. `target`: the player it is for, or EVERYBODY.
pub fn start_shared(target: u8) {
    let Some(me) = now::me() else { return };
    if people::is_author(me) { S.leading.set(Some(engine::real_time())); S.reports.borrow_mut().clear(); }
    if (target != EVERYBODY && target != me.PlayerId()) || is_playing() { return; }
    S.together.set(true);
    enter(Step::Loading);
    report(0);
    load();
}
/// The author ends it for everybody.
pub fn stop_all() { S.leading.set(None); end("stopped by the author"); }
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

fn folder() -> PathBuf { host::path(host::Dir::BepInEx).join("trailer") }
fn cancel() { if let Some(l) = &*S.load.borrow() { l.stop.store(true, Relaxed); } }
pub fn local_bytes() -> u64 { video::bytes(video::files(&folder()).iter().map(|f| &f.1)) }
pub fn delete() {
    cancel();
    for (name, path) in video::files(&folder()) {
        if name.starts_with("trailer-") || name == MANIFEST_FILE { if let Err(e) = std::fs::remove_file(path) { warning!("[Trailer] delete {name}: {e}"); } }
    }
}
fn load() {
    if S.loading.replace(true) { return; }
    S.file.take();
    let progress = Arc::new(Progress::default());
    *S.load.borrow_mut() = Some(progress.clone());
    task::spawn(async move {
        let p = progress.clone();
        match kit::work(move || fetch(&folder(), &p)).await.and_then(|r| r) {
            Ok(file) => { info!("[Trailer] {} is here", file.file_name().unwrap_or_default().to_string_lossy()); *S.file.borrow_mut() = Some(file); }
            Err(_) if progress.stop.load(Relaxed) => info!("[Trailer] loading stopped"),
            Err(e) => warning!("[Trailer] loading failed: {e}"),
        }
        S.loading.set(false);
    });
}
/// On a thread of its own.
fn fetch(dir: &Path, progress: &Progress) -> Result<PathBuf, String> {
    let copy = dir.join(MANIFEST_FILE);
    let text = video::manifest(MANIFEST, 6).or_else(|e| std::fs::read_to_string(&copy).inspect(|_| warning!("[Trailer] manifest: {e}; using the copy on this computer")).map_err(|_| e))?;
    let r = current(&text)?;
    let path = dir.join(&r.name);
    let stopped = || if progress.stop.load(Relaxed) { Err("cancelled".to_string()) } else { Ok(()) };
    stopped()?;
    if !r.has_size(&path) || !r.has_hash(&path) {
        info!("[Trailer] loading {} ({:.1} MB)", r.name, r.size as f64 / 1048576.0);
        r.load(dir, progress)?;
    }
    stopped()?;
    std::fs::write(&copy, &text).map_err(|e| e.to_string())?;
    for (name, old) in video::files(dir) { if name.starts_with("trailer-") && name != r.name { let _ = std::fs::remove_file(old); } }
    Ok(path)
}
/// The first file of the manifest is the current trailer.
fn current(manifest: &str) -> Result<Remote, String> {
    let r = Remote::read(&Json::parse(manifest)?["files"][0])?;
    if r.name.starts_with("trailer-") && r.name.ends_with(".mp4") { Ok(r) } else { Err(format!("manifest entry {} refused", r.name)) }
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
            if S.file.borrow().is_some() { if S.together.get() { report(1); enter(Step::Waiting); } else { play(); } }
            // Asked for again while the download that Esc stopped was still ending.
            else if S.load.borrow().as_ref().is_some_and(|l| l.stop.load(Relaxed)) { load(); }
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
    let Some(file) = S.file.borrow().clone().filter(|f| f.exists()) else { end("no file"); return };
    preview::stop();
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
        ((self.started.get() && !plays) || age > length + 8.0).then_some("finished")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn manifest() {
        let of = |name: &str| super::current(&format!(r#"{{"title":"x","files":[{{"name":"{name}","url":"https://github.com/DaUnknown-0/a","size":9,"sha256":"{}"}}]}}"#, "0".repeat(64)));
        assert_eq!(of("trailer-2026-12.mp4").unwrap().size, 9);
        assert!(of("film.mp4").is_err() && of("trailer-x.exe").is_err() && super::current("{}").is_err());
    }
}
