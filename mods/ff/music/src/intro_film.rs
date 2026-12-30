//! The introduction film "Welcome to the Collective", played only by the button in the main menu.
//!
//! A folder with chapters, BepInEx/intro-film by default: film.json (chapters in order: id, key, requires = GUID of the mod the
//! chapter is about, video, subtitles, seconds, titles; films = one file for several chapters), film.<name>.json from other
//! sources (merged by id), videos with two audio tracks (0 English, 1 German) and subtitles. A chapter whose mod is not here is
//! left out without a trace.
//!
//! The button asks the manifests of all sources, loads what is missing or changed, then plays. Another mod is a source through
//! "public static class IntroFilmSource { public const string Manifest = ...; }" next to its plugin class. "Delete film" in the
//! Mod Manager removes the files; the next click may load them again.
//!
//! Once the last chapter was reached, the button offers a list of chapters first. Space, Enter or right arrow: next chapter,
//! Esc: the end.
use crate::video::{self, Remote};
use crate::trailer_film;
use ff_base::prelude::*;
use il2::host::Thunk;
use kit::http::Progress;
use kit::Json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Arc;
use task::next_frame;
use TextAlignmentOptions as Align;

const MANIFEST: &str = "https://raw.githubusercontent.com/DaUnknown-0/UTS-Music/main/film/manifest.json";
const STAMPS: &str = "stamps.txt";
/// 8 frames at 24 per second.
const FADE: f32 = 0.33;
const LAYER: i32 = 5;

il2::cfg! {
    FOLDER: String = ("IntroFilm", "Folder", "", "Folder of the film (film.json + chapter files). Empty = BepInEx\\intro-film.");
    DELETED: bool = ("IntroFilm", "Deleted", false, "The film was deleted in the Mod Manager; it loads again only when you press the film button in the main menu.");
    SEEN: bool = ("IntroFilm", "Seen", false, "The film's last chapter was reached once; the film button then offers the chapter list.");
}
/// `busy`: a click on the button is being worked on. `download`: runs now.
struct State { playing: Cell<bool>, busy: Cell<bool>, changes: Cell<i32>, download: RefCell<Option<Arc<Download>>> }
static S: MainCell<State> = MainCell::new(State { playing: Cell::new(false), busy: Cell::new(false), changes: Cell::new(0), download: RefCell::new(None) });

pub fn is_playing() -> bool { S.playing.get() }
fn mark_seen() { if !SEEN.get() { SEEN.set(true); } }
fn folder() -> PathBuf { let f = FOLDER.get(); if f.trim().is_empty() { host::path(host::Dir::BepInEx).join("intro-film") } else { f.into() } }
fn german() -> bool { guard(|| DataManager::Settings().Language().CurrentLanguage() == SupportedLangs::German).unwrap_or(false) }
fn both<'a>(de: &'a str, en: &'a str) -> &'a str { if german() { de } else { en } }

// ---------------------------------------------------------------------------------------------- what the film consists of

#[derive(Debug, PartialEq)]
struct Line { from: f32, to: f32, text: String }
/// `available`: its mod is loaded. `video`: empty without a file of its own.
struct Chapter { id: i32, key: String, title: String, available: bool, seconds: f32, video: PathBuf, lines: Vec<Line> }
/// One continuous video for several chapters.
struct Film { file: PathBuf, ids: Vec<i32> }

/// film.json first, then film.*.json with what other sources add.
fn descriptions(dir: &Path) -> Vec<Json> {
    let mut extra: Vec<_> = video::files(dir).into_iter().filter(|(n, _)| { let n = n.to_lowercase(); n.starts_with("film.") && n.ends_with(".json") && n != "film.json" }).collect();
    extra.sort_by_key(|f| f.0.to_uppercase());
    let main = dir.join("film.json");
    main.exists().then_some(main).into_iter().chain(extra.into_iter().map(|f| f.1))
        .filter_map(|p| read(&p)).collect()
}
fn read(p: &Path) -> Option<Json> { std::fs::read_to_string(p).map_err(|e| e.to_string()).and_then(|t| Json::parse(&t)).inspect_err(|e| warning!("[IntroFilm] {} unreadable: {e}", p.display())).ok() }
/// All chapters by id. `here`: the GUIDs of the loaded mods.
fn chapters(dir: &Path, all: &[Json], here: &[String], de: bool) -> Vec<Chapter> {
    let mut by_id = BTreeMap::new();
    for c in all.iter().flat_map(|d| d["chapters"].list()) {
        if !matches!(c["id"], Json::Num(_)) { warning!("[IntroFilm] a chapter without an id"); continue; }
        let requires = c["requires"].str();
        let file = |key: &str| Some(c[key].str()).filter(|n| !n.is_empty()).map(|n| dir.join(n)).filter(|p| p.is_file());
        let id = c["id"].int() as i32;
        by_id.insert(id, Chapter {
            id, key: c["key"].str().into(), title: c[if de { "title_de" } else { "title_en" }].str().into(), available: requires.is_empty() || here.iter().any(|g| g == requires),
            seconds: c["seconds"].num() as f32, video: file("video").unwrap_or_default(),
            lines: file("subtitles").and_then(|p| read(&p)).map_or(Vec::new(), |j| lines(&j, de)),
        });
    }
    by_id.into_values().collect()
}
fn lines(j: &Json, de: bool) -> Vec<Line> {
    let [from, to, text] = if de { ["s_de", "e_de", "de"] } else { ["s_en", "e_en", "en"] };
    j.list().iter().map(|l| { let who = l["who"].str(); Line { from: l[from].num() as f32, to: l[to].num() as f32, text: if who.is_empty() { l[text].str().into() } else { format!("<color=#E8B04A>{who}:</color> {}", l[text].str()) } } }).collect()
}
/// The films that are here and have at least one of these chapters: the best one covers the most of them, with the fewest others.
fn best_film(dir: &Path, all: &[Json], available: &[&Chapter]) -> Option<Film> {
    let films = all.iter().flat_map(|d| d["films"].list()).map(|f| Film { file: dir.join(f["file"].str()), ids: f["chapters"].list().iter().map(|i| i.int() as i32).collect() }).filter(|f| f.file.is_file());
    let mut best: Option<(usize, Film)> = None;
    for f in films {
        let n = available.iter().filter(|c| f.ids.contains(&c.id)).count();
        if n > 0 && best.as_ref().is_none_or(|(m, b)| n > *m || (n == *m && f.ids.len() < b.ids.len())) { best = Some((n, f)); }
    }
    best.map(|b| b.1)
}

/// GUID and plugin object of every loaded mod.
fn plugins() -> Vec<(String, Managed)> {
    static ALL: Thunk = Thunk::new("all|System.Collections.Generic.Dictionary{string,BepInEx.PluginInfo}");
    let loader = thunk!("sget|BepInEx.Unity.IL2CPP.IL2CPPChainloader|Instance" => Managed);
    let list = thunk!("get|BepInEx.Bootstrap.BaseChainloader{BepInEx.Unity.IL2CPP.BasePlugin}|Plugins" => Managed, &loader => &Managed);
    let mut rows = [[0usize; 2]; 512];
    let n = unsafe { let f: unsafe extern "C" fn(usize, *mut [usize; 2], i32) -> i32 = std::mem::transmute(ALL.get()); f(list.raw(), rows.as_mut_ptr(), rows.len() as i32) };
    ALL.check();
    if n as usize > rows.len() { return Vec::new(); }
    rows[..n as usize].iter().map(|[guid, info]| (Str(*guid as _).to_string(), thunk!("get|BepInEx.PluginInfo|Instance" => Managed, &Managed::from_raw(*info) => &Managed))).collect()
}
fn guids() -> Vec<String> { guard(plugins).unwrap_or_else(|e| { warning!("[IntroFilm] list of mods: {e}"); Vec::new() }).into_iter().map(|p| p.0).collect() }
/// IntroFilmSource.Manifest of a mod that has one.
fn source_of(plugin: &Managed) -> Option<String> {
    if plugin.is_null() { return None; }
    let class = thunk!("call|System.Object|GetType" => Managed, plugin => &Managed);
    let space = thunk!("get|System.Type|Namespace" => Str, &class => &Managed);
    let name = if space.is_null() { "IntroFilmSource".to_string() } else { format!("{space}.IntroFilmSource") };
    let assembly = thunk!("get|System.Type|Assembly" => Managed, &class => &Managed);
    let source = thunk!("call|System.Reflection.Assembly|GetType|string" => Managed, &assembly => &Managed, Str::new(&name) => Str);
    if source.is_null() { return None; }
    let field = thunk!("call|System.Type|GetField|string" => Managed, &source => &Managed, Str::new("Manifest") => Str);
    if field.is_null() { return None; }
    thunk!("call|System.Reflection.FieldInfo|GetValue|System.Object" => Managed, &field => &Managed, &Managed::NULL => &Managed).as_text()
}
fn sources() -> Vec<String> {
    let mut all = vec![MANIFEST.to_string()];
    let more = guard(|| plugins().iter().filter_map(|p| source_of(&p.1)).collect::<Vec<_>>());
    for url in more.unwrap_or_else(|e| { warning!("[IntroFilm] film sources: {e}"); Vec::new() }) { if video::allowed(&url) && !all.contains(&url) { all.push(url); } }
    all
}

// ---------------------------------------------------------------------------------------------- download

/// `file`: the file that loads now, `stop` in it ends everything. `remove`: deleted meanwhile, so nothing may stay.
#[derive(Default)]
struct Download { file: Progress, before: AtomicU64, total: AtomicU64, loaded: AtomicU64, remove: AtomicBool }
pub fn syncing() -> bool { S.download.borrow().is_some() }
/// 0 to 1 while the film is loading.
pub fn progress() -> f32 { S.download.borrow().as_ref().map_or(0.0, |d| d.part()) }
impl Download { fn part(&self) -> f32 { let t = self.total.load(Relaxed); if t == 0 { 0.0 } else { ((self.before.load(Relaxed) + self.file.done.load(Relaxed)) as f32 / t as f32).min(1.0) } } }
/// Changes with everything the Mod Manager shows of the film: whole percent of the download, done, deleted.
pub fn changes() -> i32 { S.changes.get().wrapping_add(S.download.borrow().as_ref().map_or(0, |d| (d.part() * 100.0).round() as i32 * 7919 + d.loaded.load(Relaxed) as i32)) }
fn changed() { S.changes.set(S.changes.get().wrapping_add(1)) }

/// Only what the film consists of; nothing else in the folder is touched.
fn is_ours(name: &str) -> bool {
    let n = name.to_lowercase();
    n.ends_with(".mp4") || n.ends_with(".part") || n == STAMPS || (n.ends_with(".json") && (n.starts_with("film") || (n.starts_with('c') && n[1..].starts_with(|c: char| c.is_ascii_digit()))))
}
fn own_files() -> Vec<PathBuf> { video::files(&folder()).into_iter().filter(|f| is_ours(&f.0)).map(|f| f.1).collect() }
/// What "Delete film" removes, the trailer included.
pub fn local_bytes() -> u64 { video::bytes(own_files().iter()) + trailer_film::local_bytes() }
pub fn delete() {
    DELETED.set(true);
    trailer_film::delete();
    match &*S.download.borrow() { Some(d) => { d.remove.store(true, Relaxed); d.file.stop.store(true, Relaxed); } None => remove_files() }
    changed();
}
fn remove_files() {
    let n = own_files().into_iter().filter(|f| std::fs::remove_file(f).inspect_err(|e| warning!("[IntroFilm] delete {}: {e}", f.display())).is_ok()).count();
    info!("[IntroFilm] film deleted ({n} files)");
}
fn start_download() {
    if syncing() { return; }
    let d = Arc::new(Download::default());
    *S.download.borrow_mut() = Some(d.clone());
    let (all, dir) = (sources(), folder());
    task::spawn(async move {
        let e = d.clone();
        let done = kit::work(move || sync(&all, &dir, &e)).await.and_then(|r| r);
        if d.file.stop.load(Relaxed) { info!("[IntroFilm] download stopped"); } else if let Err(e) = done { warning!("[IntroFilm] download failed: {e}"); }
        if d.remove.load(Relaxed) { remove_files(); }
        S.download.take();
        changed();
    });
}
/// On a thread of its own. Videos first and the descriptions last, so that a half-loaded film is never offered.
fn sync(sources: &[String], dir: &Path, d: &Download) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let stopped = || if d.file.stop.load(Relaxed) { Err("cancelled".to_string()) } else { Ok(()) };
    let mut wanted: Vec<Remote> = Vec::new();
    for url in sources {
        stopped()?;
        let j = match video::manifest(url, 5).and_then(|t| Json::parse(&t)) { Ok(j) => j, Err(e) => { warning!("[IntroFilm] manifest {url}: {e}"); continue } };
        for f in j["files"].list() {
            match Remote::read(f) {
                Ok(r) if r.name != STAMPS => { wanted.retain(|w| w.name != r.name); wanted.push(r); }
                Ok(_) => warning!("[IntroFilm] manifest entry {STAMPS} refused"),
                Err(e) => warning!("[IntroFilm] {e}"),
            }
        }
    }
    let mut stamps = read_stamps(&std::fs::read_to_string(dir.join(STAMPS)).unwrap_or_default());
    let mut missing = Vec::new();
    for r in &wanted {
        stopped()?;
        let path = dir.join(&r.name);
        // A file from before the stamps, or copied by hand, is checked once instead of loaded again.
        if r.has_size(&path) && (stamps.get(&r.name) == Some(&r.sha) || r.has_hash(&path)) { stamps.insert(r.name.clone(), r.sha.clone()); } else { missing.push(r); }
    }
    write_stamps(dir, &stamps);
    if missing.is_empty() { info!("[IntroFilm] film up to date ({} files)", wanted.len()); return Ok(()); }
    missing.sort_by_key(|r| r.name.ends_with(".json"));
    let total: u64 = missing.iter().map(|r| r.size).sum();
    d.total.store(total, Relaxed);
    info!("[IntroFilm] downloading {} film files ({:.1} MB)", missing.len(), total as f64 / 1048576.0);
    for r in missing {
        stopped()?;
        r.load(dir, &d.file)?;
        d.file.done.store(0, Relaxed);
        d.before.fetch_add(r.size, Relaxed);
        d.loaded.fetch_add(1, Relaxed);
        stamps.insert(r.name.clone(), r.sha.clone());
        write_stamps(dir, &stamps);
    }
    info!("[IntroFilm] film downloaded");
    Ok(())
}
/// Which files were checked against which checksum: "name|sha256" by line.
fn read_stamps(text: &str) -> BTreeMap<String, String> { text.lines().filter_map(|l| l.split_once('|')).filter(|l| !l.0.is_empty()).map(|(n, s)| (n.into(), s.into())).collect() }
fn write_stamps(dir: &Path, stamps: &BTreeMap<String, String>) {
    let text: String = stamps.iter().filter(|s| dir.join(s.0).exists()).map(|(n, s)| format!("{n}|{s}\r\n")).collect();
    let _ = std::fs::write(dir.join(STAMPS), text);
}

// ---------------------------------------------------------------------------------------------- main menu

fn label() -> &'static str { both("Einführungsfilm", "Intro film") }
// Last: the button of the Mod Manager has to be there, and TOR has to be done with the quit button.
patch! { MAIN_MENU = MainMenuManager::M_Start, (this: MainMenuManager); postfix @LAST { if !S.playing.get() { button(this); } } }
// Built like the other buttons there: a copy of the quit button, moved by its AspectPosition, under the button of the Mod Manager.
fn button(menu: MainMenuManager) {
    let Some(template) = GameObject::Find("ExitGameButton").live() else { return };
    let b = instantiate_free(template);
    b.set_name("UTSIntroFilmButton");
    // TOR makes the quit button narrow and its letters wide, to make up for it; the Mod Manager's was copied before that.
    let (manager, x, y) = ports::mod_manager_button();
    let mut step = 0.085f32;
    if manager.alive() {
        b.transform().set_localScale(manager.transform().localScale());
        let letters = |g: GameObject| g.transform().FindChild("FontPlacer").live();
        if let (Some(from), Some(to)) = (letters(manager), letters(b)) { to.set_localScale(from.localScale()); to.set_localPosition(from.localPosition()); }
        let (half, _) = engine::camera_half();
        if let Some(c) = manager.get::<BoxCollider2D>().live() { step = step.max(c.size().y * manager.transform().lossyScale().y / (half * 2.0) * 1.08); }
    }
    b.get::<AspectPosition>().set_anchorPoint(v2(x, (y - step).max(0.05)));
    let (menu, text) = (Gc::new(menu), Gc::new(b.get_in_children::<TMP_Text>(false)));
    let menu = Rc::new(menu);
    let text = Rc::new(text);
    let click = b.get::<PassiveButton>();
    click.set_OnClick(Button_ButtonClickedEvent::new());
    let (m, t) = (menu.clone(), text.clone());
    UnityEvent(click.OnClick().0).AddListener(unity_action(move || {
        if S.playing.get() || S.busy.get() { return; }
        let (m, t) = (m.clone(), t.clone());
        // The manifests are asked every time: a new film loads first, otherwise it plays right away. Ends with the menu.
        task::spawn_while(move || m.get().alive(), load_then_play(t));
    }));
    // The game writes its own text on a new button in the first frame.
    task::spawn_while(move || menu.get().alive(), task::lerp(0.1, move |_| write(&text, label())));
}
fn write(t: &Gc<TMP_Text>, s: &str) { if let Some(t) = t.get().live() { t.SetText_String_Boolean(s, true); } }

/// Ends with whatever ends the task.
struct Busy;
impl Drop for Busy { fn drop(&mut self) { S.busy.set(false); } }
async fn load_then_play(text: Rc<Gc<TMP_Text>>) {
    S.busy.set(true);
    let _busy = Busy;
    if DELETED.get() { DELETED.set(false); }
    start_download();
    let mut shown = -1;
    while syncing() {
        let percent = (progress() * 100.0).round() as i32;
        if percent != shown { shown = percent; write(&text, &format!("{} … {percent} %", both("Lädt", "Loading"))); }
        next_frame().await;
    }
    let (dir, de) = (folder(), german());
    let described = descriptions(&dir);
    let all = chapters(&dir, &described, &guids(), de);
    let available: Vec<&Chapter> = all.iter().filter(|c| c.available).collect();
    let film = best_film(&dir, &described, &available);
    let single: Vec<&Chapter> = available.iter().copied().filter(|c| !c.video.as_os_str().is_empty()).collect();
    if film.is_none() && single.is_empty() {
        write(&text, both("Laden fehlgeschlagen", "Download failed"));
        task::wait(3.0).await;
        write(&text, label());
        return;
    }
    write(&text, label());
    let from = if SEEN.get() { match choose(&available).await { Pick::Cancel => return, Pick::Start => None, Pick::Chapter(id) => Some(id) } } else { None };
    // One file for everything: a change between two videos stuttered in the game every time.
    match film { Some(f) => play_film(&f, &all, from, de).await, None => play_chapters(&single, from, de).await }
}

/// The buttons of the menu do not react to the mouse while this exists, not even to a pointer above them.
struct Muted(Vec<Gc<Collider2D>>);
impl Muted {
    fn new() -> Self { Muted(UObject::find_all::<PassiveButton>(false).iter().flat_map(|b| b.gameObject().GetComponents(il2::obj::type_of::<Collider2D>()).iter().map(|c| c.obj().cast::<Collider2D>()).collect::<Vec<_>>()).filter(|c| c.alive() && c.enabled()).map(|c| { c.set_enabled(false); Gc::new(c) }).collect()) }
}
impl Drop for Muted { fn drop(&mut self) { let _ = guard(|| for c in &self.0 { if let Some(c) = c.get().live() { c.set_enabled(true); } }); } }

#[derive(Clone, Copy)]
enum Pick { Cancel, Start, Chapter(i32) }
struct Window(Gc<GameObject>);
impl Drop for Window { fn drop(&mut self) { let _ = guard(|| if let Some(w) = self.0.get().live() { UObject::Destroy(w); }); } }
/// The list of chapters, once the film was seen.
async fn choose(chapters: &[&Chapter]) -> Pick {
    const ROW: f32 = 58.0;
    const STEP: f32 = ROW + 8.0;
    let _muted = Muted::new();
    let picked = Rc::new(Cell::new(None));
    let pick = |p: Pick| { let to = picked.clone(); move || to.set(Some(p)) };
    let root = ui::canvas("UTS_IntroFilmChapters", 8950, false);
    let _window = Window(Gc::new(root));
    ui::backdrop(root, pick(Pick::Cancel));
    let panel = ui::center_panel(root, v2(620.0, 118.0 + (chapters.len() + 1) as f32 * STEP + 16.0));
    let mut y = ui::title(panel, both("Kapitel wählen", "Choose a chapter")) - 12.0;
    ui::close_button(panel, pick(Pick::Cancel));
    let mut entry = |text: &str, color, p| { ui::button_at(panel, text, [v2(0.5, 1.0); 3], v2(0.0, y), v2(540.0, ROW), color, 0.0, pick(p)); y -= STEP; };
    entry(both("Von vorn", "From the start"), ui::TEAL, Pick::Start);
    for (i, c) in chapters.iter().enumerate() {
        let n = i + 1;
        entry(&if c.title.is_empty() { format!("{} {n}", both("Kapitel", "Chapter")) } else { format!("{n}. {}", c.title) }, ui::BLUE, Pick::Chapter(c.id));
    }
    loop {
        if Input::GetKeyDown(KeyCode::Escape) { return Pick::Cancel; }
        if let Some(p) = picked.get() { return p; }
        next_frame().await;
    }
}

// ---------------------------------------------------------------------------------------------- playback

/// A camera of its own that draws last and clears the screen: nothing of the other cameras shows through. The picture, the
/// subtitles and a hint for the keys stand far away from everything else. Dropping it cleans up and gives the menu back.
struct Stage {
    camera: Gc<Camera>, root: Gc<GameObject>, picture: Gc<Transform>, material: Gc<Material>, sub: Text, note: Text,
    players: Vec<(Gc<VideoPlayer>, Gc<RenderTexture>)>, line: Cell<*const Line>, laid: Cell<f32>, _muted: Muted, _playing: Playing,
}
struct Playing;
impl Drop for Playing { fn drop(&mut self) { S.playing.set(false); } }
/// A text and the dark box behind it.
struct Text { text: Gc<TextMeshPro>, back: Gc<GameObject> }
#[derive(PartialEq)]
enum Ready { Yes, No, Quit }

impl Stage {
    fn new(players: usize, de: bool) -> Stage {
        S.playing.set(true);
        let playing = Playing;
        let far = v3(6000.0, 6000.0, 0.0);
        let eye = GameObject::named("UTS_IntroFilmCamera");
        UObject::DontDestroyOnLoad(eye);
        eye.transform().set_position(far + v3(0.0, 0.0, -10.0));
        let camera = eye.add::<Camera>();
        camera.set_orthographic(true);
        camera.set_orthographicSize(3.0);
        camera.set_nearClipPlane(0.1);
        camera.set_farClipPlane(50.0);
        camera.set_clearFlags(CameraClearFlags::SolidColor);
        camera.set_backgroundColor(Color::BLACK);
        camera.set_cullingMask(1 << LAYER);
        camera.set_depth(1000.0);
        let root = GameObject::named("UTS_IntroFilm");
        UObject::DontDestroyOnLoad(root);
        root.transform().set_position(far);

        let picture = GameObject::CreatePrimitive(PrimitiveType::Quad);
        picture.set_name("video");
        picture.set_layer(LAYER);
        picture.transform().SetParent_Transform_Boolean(root.transform(), false);
        picture.transform().set_localPosition(v3(0.0, 0.0, 1.0));
        UObject::Destroy(picture.get::<Collider>());
        let material = Material::new(Shader::Find("Sprites/Default"));
        picture.get::<MeshRenderer>().set_sharedMaterial(material);
        let players = (0..players).map(|_| video::player(eye)).map(|(p, t)| (Gc::new(p), Gc::new(t))).collect();
        let (sub, note) = (Text::new(root, "subtitle", 0.55, Align::Center), Text::new(root, "note", 0.45, Align::BottomRight));
        note.text.get().set_text(if de { "<b>[Leertaste]</b> nächstes Kapitel   <b>[Esc]</b> Film beenden" } else { "<b>[Space]</b> next chapter   <b>[Esc]</b> end the film" });
        Stage { camera: Gc::new(camera), root: Gc::new(root), picture: Gc::new(picture.transform()), material: Gc::new(material), sub, note, players, line: Cell::new(std::ptr::null()), laid: Cell::new(0.0), _muted: Muted::new(), _playing: playing }
    }
    fn player(&self, i: usize) -> VideoPlayer { self.players[i % self.players.len()].0.get() }
    fn show(&self, i: usize) { self.material.get().set_mainTexture(self.players[i % self.players.len()].1.get()); }
    fn light(&self, a: f32) { self.material.get().set_color(Color::rgb(a, a, a)); }
    /// Waits up to ten seconds until a player can start.
    async fn ready(&self, i: usize) -> Ready {
        let p = self.player(i);
        let until = engine::real_time() + 10.0;
        while !video::ready(p) {
            if engine::real_time() >= until { return Ready::No; }
            self.lay_out();
            if Input::GetKeyDown(KeyCode::Escape) { return Ready::Quit; }
            next_frame().await;
        }
        Ready::Yes
    }
    /// The subtitle for this second.
    fn say(&self, lines: &[Line], t: f32) {
        let line = lines.iter().find(|l| t >= l.from && t <= l.to);
        let id = line.map_or(std::ptr::null(), |l| l as *const Line);
        if self.line.replace(id) != id { self.sub.text.get().set_text(line.map_or("", |l| l.text.as_str())); self.laid.set(0.0); }
        self.lay_out();
    }
    /// A 16:9 picture in the middle, subtitles in its lowest sixth, the keys at the top right. Again when a text or the window
    /// changed.
    fn lay_out(&self) {
        let c = self.camera.get();
        let aspect = c.aspect();
        if self.laid.replace(aspect) == aspect { return; }
        let h = c.orthographicSize() * 2.0;
        let w = (h * aspect).min(h * 16.0 / 9.0);
        let h = w * 9.0 / 16.0;
        self.picture.get().set_localScale(v3(w, h, 1.0));
        self.sub.place(v2(0.0, -h / 2.0 + h / 12.0), v2(w * 0.86, h / 6.0), h * 0.42, h * 0.012, false);
        self.note.place(v2(w / 2.0 - w * 0.31, h / 2.0 - h * 0.04), v2(w * 0.6, h * 0.06), h * 0.22, h * 0.008, true);
    }
}
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = guard(|| {
            for p in &self.players { if let Some(p) = p.0.get().live() { p.Stop(); } }
            if let Some(r) = self.root.get().live() { UObject::Destroy(r); }
            if let Some(c) = self.camera.get().live() { UObject::Destroy(c.gameObject()); }
            for p in &self.players { video::free(p.1.get()); }
            if let Some(m) = self.material.get().live() { UObject::Destroy(m); }
        });
    }
}
impl Text {
    fn new(root: GameObject, name: &str, dark: f32, align: Align) -> Text {
        let child = |name: &str| { let go = GameObject::named(name); go.set_layer(LAYER); go.transform().SetParent_Transform_Boolean(root.transform(), false); go };
        let back = child(&format!("{name}_bg"));
        let r = back.add::<SpriteRenderer>();
        r.set_sprite(ui::solid());
        r.set_color(Color::new(0.0, 0.0, 0.0, dark));
        r.set_sortingOrder(2);
        // The font of any text in the menu.
        let like = UObject::find::<TextMeshPro>(false);
        let go = child(name);
        let t = go.add::<TextMeshPro>();
        if like.alive() { t.set_font(like.font()); t.set_fontSharedMaterial(like.fontSharedMaterial()); }
        t.set_alignment(align);
        t.set_enableWordWrapping(true);
        t.set_color(Color::WHITE);
        t.set_text("");
        if let Some(r) = go.get::<MeshRenderer>().live() { r.set_sortingOrder(3); }
        Text { text: Gc::new(t), back: Gc::new(back) }
    }
    /// `right`: the text stands in the lower right corner of its box, otherwise in the middle.
    fn place(&self, at: Vector2, size: Vector2, font: f32, margin: f32, right: bool) {
        let (t, back) = (self.text.get(), self.back.get());
        t.rectTransform().set_sizeDelta(size);
        t.transform().set_localPosition(v3(at.x, at.y, -1.0));
        t.set_fontSize(font);
        let s = t.text();
        back.SetActive(!s.is_null() && !s.is_empty());
        if s.is_null() || s.is_empty() { return; }
        let need = t.GetPreferredValues_String_Single_Single(s, size.x, 0.0);
        let (w, h) = (need.x.min(size.x) + margin * 4.0, need.y + margin * 2.0);
        let mid = if right { v2(at.x + size.x / 2.0 - w / 2.0 + margin * 2.0, at.y - size.y / 2.0 + h / 2.0 - margin) } else { at };
        back.transform().set_localPosition(v3(mid.x, mid.y, -0.5));
        back.transform().set_localScale(v3(w * 100.0, h * 100.0, 1.0)); // the sprite is one pixel, 100 to a unit
    }
}
fn next_pressed() -> bool { [KeyCode::Space, KeyCode::Return, KeyCode::RightArrow].into_iter().any(Input::GetKeyDown) }

/// One file with the chapters back to back. The next chapter is a jump inside of it, and chapters of mods that are not here are
/// jumped over.
async fn play_film(film: &Film, all: &[Chapter], from: Option<i32>, de: bool) {
    let mut length = 0.0;
    let parts: Vec<(&Chapter, f32)> = film.ids.iter().filter_map(|id| all.iter().find(|c| c.id == *id)).map(|c| { let at = length; length += c.seconds; (c, at) }).collect();
    let names: Vec<String> = parts.iter().map(|(c, _)| format!("{}{}", c.key, if c.available { "" } else { " (skipped)" })).collect();
    info!("[IntroFilm] playing {}: {}, {}", film.file.file_name().unwrap_or_default().to_string_lossy(), names.join(", "), if de { "de" } else { "en" });
    let next = |i: usize| (i..parts.len()).find(|i| parts[*i].0.available);
    let last = parts.iter().rposition(|p| p.0.available);
    let stage = Stage::new(1, de);
    let p = stage.player(0);
    stage.show(0);
    video::open(p, &film.file, 2, de as u16);
    match stage.ready(0).await { Ready::Yes => {} Ready::No => { warning!("[IntroFilm] the video did not prepare"); return } Ready::Quit => { info!("[IntroFilm] film ended by the player"); return } }
    if let Some(i) = parts.iter().position(|p| Some(p.0.id) == from && p.0.available).or_else(|| next(0)).filter(|i| *i > 0) { p.set_time(parts[i].1 as f64); }
    p.Play();
    let end = engine::real_time() + p.length() as f32 + 10.0;
    let (mut started, mut shown, mut quit) = (false, usize::MAX, false);
    loop {
        let (t, plays) = (p.time() as f32, p.isPlaying());
        started |= plays && t > 0.0;
        let i = parts.iter().rposition(|p| t >= p.1 - 0.01).unwrap_or(0);
        if !parts[i].0.available {
            // On to the next chapter that is here, or the end.
            let Some(n) = next(i) else { break };
            shown = usize::MAX;
            p.set_time(parts[n].1 as f64);
            next_frame().await;
            continue;
        }
        if shown != i { shown = i; info!("[IntroFilm] chapter {} at {t:.2} s", parts[i].0.key); if Some(i) == last { mark_seen(); } }
        stage.say(&parts[i].0.lines, t - parts[i].1);
        if Input::GetKeyDown(KeyCode::Escape) { quit = true; break; }
        if next_pressed() { match next(i + 1) { Some(n) => p.set_time(parts[n].1 as f64), None => break } }
        if (started && !plays) || engine::real_time() > end { break; }
        next_frame().await;
    }
    info!("[IntroFilm] {}", if quit { "film ended by the player" } else { "film finished" });
}

/// A file for every chapter. Two players take turns: the next chapter opens while the current one runs, and the change goes
/// through black.
async fn play_chapters(all: &[&Chapter], from: Option<i32>, de: bool) {
    let all = &all[all.iter().position(|c| Some(c.id) == from).unwrap_or(0)..];
    info!("[IntroFilm] playing {} chapter(s) ({}), {}", all.len(), all.iter().map(|c| c.key.as_str()).collect::<Vec<_>>().join(", "), if de { "de" } else { "en" });
    let stage = Stage::new(2, de);
    let open = |i: usize| if let Some(c) = all.get(i) { video::open(stage.player(i), &c.video, 2, de as u16) };
    open(0);
    let mut quit = false;
    for (i, c) in all.iter().enumerate() {
        let p = stage.player(i);
        match stage.ready(i).await {
            Ready::Yes => {}
            Ready::Quit => { quit = true; break; }
            Ready::No => { warning!("[IntroFilm] chapter {}: video did not prepare, skipped", c.key); p.Stop(); open(i + 1); continue; }
        }
        info!("[IntroFilm] chapter {}: {} audio tracks", c.key, p.audioTrackCount());
        if i == all.len() - 1 { mark_seen(); }
        stage.light(0.0);
        p.Play();
        stage.show(i);
        let length = p.length() as f32;
        let end = engine::real_time() + length + 5.0;
        let (mut started, mut opened) = (false, false);
        loop {
            let (t, plays) = (p.time() as f32, p.isPlaying());
            started |= plays && t > 0.0;
            if started { stage.light((t / FADE).min((length - t) / FADE).clamp(0.0, 1.0)); }
            if started && t > 1.0 && !opened { opened = true; open(i + 1); }
            stage.say(&c.lines, t);
            if Input::GetKeyDown(KeyCode::Escape) { quit = true; break; }
            if next_pressed() || (started && !plays) || engine::real_time() > end { break; }
            next_frame().await;
        }
        stage.light(0.0);
        if !opened && !quit { open(i + 1); }
        p.Stop();
        stage.say(&[], 0.0);
        if quit { break; }
    }
    info!("[IntroFilm] {}", if quit { "film ended by the player" } else { "film finished" });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn describes_the_film() {
        let dir = std::env::temp_dir().join(format!("ff_music_film_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let write = |n: &str, t: &str| std::fs::write(dir.join(n), t).unwrap();
        write("film.json", r#"{"chapters":[{"id":2,"key":"b","requires":"mod.b","video":"c2.mp4","seconds":4.5},{"id":1,"key":"a","video":"c1.mp4","subtitles":"c1.json","seconds":3,"title_de":"Eins"}],"films":[{"file":"all.mp4","chapters":[1,2,3]},{"file":"short.mp4","chapters":[1]},{"file":"gone.mp4","chapters":[1]}]}"#);
        write("film.more.json", "\u{feff}{\"chapters\":[{\"id\":3,\"key\":\"c\",\"requires\":\"mod.c\"},{\"key\":\"none\"}]}");
        write("film.bad.json", "{");
        write("c1.json", r#"[{"s_de":0.5,"e_de":1,"s_en":2,"e_en":3,"who":"A","de":"Hallo","en":"Hello"},{"s_de":2,"e_de":3,"s_en":4,"e_en":5,"who":"","de":"x","en":"y"}]"#);
        for f in ["c1.mp4", "all.mp4", "short.mp4", "other.txt", "cover.json", "c1.mp4.part"] { write(f, ""); }
        let d = descriptions(&dir);
        assert_eq!(d.len(), 2);
        let all = chapters(&dir, &d, &["mod.c".into()], true);
        assert_eq!(all.iter().map(|c| (c.key.as_str(), c.available, c.video.is_file())).collect::<Vec<_>>(), [("a", true, true), ("b", false, false), ("c", true, false)]);
        assert_eq!((all[0].title.as_str(), all[1].seconds, all[0].lines[0].text.as_str(), all[0].lines[1].text.as_str()), ("Eins", 4.5, "<color=#E8B04A>A:</color> Hallo", "x"));
        assert_eq!(chapters(&dir, &d, &[], false)[0].lines[0].from, 2.0);
        // Most of the chapters first, then the fewest others.
        let some = |keys: &[&str]| best_film(&dir, &d, &all.iter().filter(|c| keys.contains(&c.key.as_str())).collect::<Vec<_>>()).map(|f| f.file.file_name().unwrap().to_string_lossy().into_owned());
        assert_eq!([some(&["a", "c"]), some(&["a"]), some(&["c"]), some(&[])], [Some("all.mp4".into()), Some("short.mp4".into()), Some("all.mp4".into()), None]);
        let ours: Vec<String> = video::files(&dir).into_iter().map(|f| f.0).filter(|n| !is_ours(n)).collect();
        assert_eq!(ours.len(), 2, "{ours:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn stamps() { assert_eq!(read_stamps("c1.mp4|ab\r\n|x\nnothing\nfilm.json|cd").into_iter().collect::<Vec<_>>(), [("c1.mp4".to_string(), "ab".to_string()), ("film.json".into(), "cd".into())]); }
}
