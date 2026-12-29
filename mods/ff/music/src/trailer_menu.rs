//! The trailers to choose from, from the lobby menu: a picture, what it is, how long, and "Watch". The mod's author also gets "Show
//! everyone" for each of them. That only writes the chat command (package `lobby`), so the host is asked like for every other one.
use crate::trailer_film::{self as film, Trailer};
use crate::video::Remote;
use ff_base::prelude::*;
use kit::http::Progress;
use ui::{Anchor, AMBER, BLUE, FIELD, MUTED, RED, TEAL_BRIGHT, TOP_LEFT, WARN};
use TextAlignmentOptions as Align;

const WIDTH: f32 = 1040.0;
const HEAD: f32 = 132.0;
const ROW: f32 = 126.0;
const STEP: f32 = 138.0;
const INSET: f32 = 34.0;
/// More do not fit; the list in the repository begins with the newest.
const MOST: usize = 6;
const RIGHT: Anchor = [v2(1.0, 0.5); 3];

enum List { Looking, Failed, Here(Vec<Trailer>) }
struct State { root: RefCell<Gc<GameObject>>, list: RefCell<List>, pictures: RefCell<Vec<(String, Gc<Texture2D>)>>, turn: Cell<u32>, could_stop: Cell<bool>, poll: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { root: RefCell::new(Gc::empty(GameObject::NULL)), list: RefCell::new(List::Looking), pictures: RefCell::new(Vec::new()), turn: Cell::new(0), could_stop: Cell::new(false), poll: Cell::new(0.0) });

on_load! { panels::register("trailers", close); }

fn is_open() -> bool { S.root.borrow().get().alive() }
pub fn toggle() { if is_open() { close() } else { open() } }
fn open() {
    if film::is_playing() { return; }
    panels::close_others("trailers");
    *S.list.borrow_mut() = List::Looking;
    let turn = S.turn.get() + 1;
    S.turn.set(turn);
    rebuild();
    task::spawn(async move {
        let found = kit::work(|| film::all(&film::folder())).await.and_then(|r| r);
        if S.turn.get() != turn || !is_open() { return; }
        let l = match found {
            Ok((l, _)) => l.into_iter().take(MOST).collect::<Vec<_>>(),
            Err(e) => { warning!("[Trailer] list: {e}"); *S.list.borrow_mut() = List::Failed; return rebuild(); }
        };
        *S.list.borrow_mut() = List::Here(l.clone());
        rebuild();
        for (id, picture) in l.into_iter().filter_map(|t| Some((t.id, t.picture?))) {
            let Ok(Ok(data)) = kit::work(move || load_picture(&picture).inspect_err(|e| warning!("[Trailer] picture: {e}"))).await else { continue };
            if S.turn.get() != turn || !is_open() { return; }
            let t = Texture2D::new_Int32_Int32_TextureFormat_Boolean(2, 2, TextureFormat::RGB24, false);
            if !ImageConversion::LoadImage_Texture2D_Array_Boolean(t, bytes(&data), true) { UObject::Destroy(t); continue; }
            t.set_hideFlags(HideFlags(t.hideFlags().0 | HideFlags::DontUnloadUnusedAsset.0));
            S.pictures.borrow_mut().push((id, Gc::new(t)));
            rebuild();
        }
    });
}
/// On a thread of its own.
fn load_picture(r: &Remote) -> Result<Vec<u8>, String> {
    let dir = film::folder();
    let path = dir.join(&r.name);
    if !r.has_size(&path) || !r.has_hash(&path) { r.load(&dir, &Progress::default())?; }
    std::fs::read(path).map_err(|e| e.to_string())
}
pub fn close() {
    S.turn.set(S.turn.get() + 1);
    teardown();
    for (_, t) in S.pictures.take() { if t.alive() { UObject::Destroy(t.get()); } }
}
fn teardown() {
    let root = S.root.take().get();
    if !root.alive() { return; }
    UObject::Destroy(root);
    panels::closed();
}
fn rebuild() {
    teardown();
    if let Err(e) = guard(build) { error!("[Trailer] window failed: {e}"); teardown(); }
}
every_frame! { TICK @8; {
    if !is_open() { return; }
    stay();
    if Input::GetKeyDown(KeyCode::Escape) || !now::in_lobby_screen() { return close(); }
    let t = engine::real_time();
    if t < S.poll.get() { return; }
    S.poll.set(t + 0.5);
    if film::can_stop() != S.could_stop.get() { rebuild(); }
} }

fn build() {
    let list = S.list.borrow();
    let l = if let List::Here(l) = &*list { &l[..] } else { &[] };
    let root = ui::canvas("UTSTrailers", 9500, true);
    S.root.borrow_mut().set(root);
    panels::track(root);
    ui::backdrop(root, close);
    let panel = ui::center_panel(root, v2(WIDTH, HEAD + STEP * l.len().max(1) as f32 + 24.0));
    let y = ui::title_at(panel, &tr("uts.trailer.title"), 16.0, 34.0, AMBER);
    ui::label(panel, &tr("uts.trailer.hint"), 15.0, MUTED, ui::TOP, v2(0.0, y - 6.0), v2(-2.0 * (ui::FRAME_W + 30.0), 26.0), Align::Top);
    ui::close_button(panel, close);
    let author = now::me().is_some_and(people::is_author);
    S.could_stop.set(film::can_stop());
    if author && film::can_stop() { ui::button_at(panel, &tr("uts.trailer.stop"), ui::TOP_RIGHT, v2(-74.0, -22.0), v2(240.0, 44.0), RED, 0.0, || { say("stop"); close(); }); }
    match &*list {
        List::Looking => { ui::label(panel, &tr("uts.trailer.looking"), 20.0, MUTED, ui::TOP, v2(0.0, -HEAD - 40.0), v2(-80.0, 40.0), Align::Center); }
        List::Failed => { ui::label(panel, &tr("uts.trailer.no_list"), 20.0, WARN, ui::TOP, v2(0.0, -HEAD - 40.0), v2(-80.0, 40.0), Align::Center); }
        List::Here(_) => {}
    }
    for (i, t) in l.iter().enumerate() { row(panel, t, -HEAD - i as f32 * STEP, author); }
}
fn row(panel: GameObject, t: &Trailer, y: f32, author: bool) {
    let go = ui::row(panel, y, ROW, INSET, FIELD);
    go.set_name(format!("Trailer_{}", t.id));
    let (w, h) = (192.0, 108.0);
    let frame = ui::field_in(go, v2(9.0, -9.0), v2(w, h), Color::rgb(0.05, 0.05, 0.05), 6);
    match S.pictures.borrow().iter().find(|p| p.0 == t.id).and_then(|p| p.1.live()) {
        Some(p) => { let image = ui::child(frame, "Picture").add::<RawImage>(); image.set_texture(p); image.set_raycastTarget(false); ui::inset(image.gameObject(), 2.0); }
        None => { ui::label(frame, &tr("uts.trailer.button"), 16.0, ui::RULE, ui::FILL, Vector2::ZERO, Vector2::ZERO, Align::Center); }
    }
    let x = w + 30.0;
    let room = WIDTH - 2.0 * INSET - x - 14.0 - 170.0 - if author { 232.0 } else { 0.0 };
    let title = ui::label(go, &t.title, 24.0, Color::WHITE, TOP_LEFT, v2(x, -24.0), v2(room, 38.0), Align::Left);
    title.set_fontStyle(FontStyles::Bold);
    ui::fit(title, 15.0, 24.0);
    let here = t.file.has_size(&film::folder().join(&t.file.name));
    let facts = [t.date.clone(), if t.seconds > 0 { format!("{}:{:02}", t.seconds / 60, t.seconds % 60) } else { String::new() }, format!("{:.0} MB", t.file.size as f64 / 1048576.0)];
    ui::fit(ui::label(go, &facts.into_iter().filter(|f| !f.is_empty()).collect::<Vec<_>>().join("   "), 16.0, MUTED, TOP_LEFT, v2(x, -62.0), v2(room, 24.0), Align::Left), 11.0, 16.0);
    if here { ui::fit(ui::label(go, &tr("uts.trailer.here"), 14.0, TEAL_BRIGHT, TOP_LEFT, v2(x, -86.0), v2(room, 22.0), Align::Left), 10.0, 14.0); }
    let id = t.id.clone();
    ui::button_at(go, &tr("uts.trailer.watch"), RIGHT, v2(-14.0, 0.0), v2(160.0, 50.0), BLUE, 0.0, move || { close(); film::start_own(&id); });
    if author {
        let id = t.id.clone();
        ui::button_at(go, &tr("uts.trailer.everyone"), RIGHT, v2(-184.0, 0.0), v2(222.0, 50.0), AMBER, 0.0, move || { say(&format!("all, {id}")); close(); });
    }
}
/// The command of the author, as if typed. Every client reads it, the host decides.
fn say(what: &str) { if let Some(me) = now::me() { me.RpcSendChat(&format!("ff.trigger.trailer({what})")); } }
