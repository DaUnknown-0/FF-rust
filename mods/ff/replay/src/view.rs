//! The window in the lobby: the map with everybody on it, the list of events, the timeline, and the light of a chosen player.
use crate::host::{self, Look};
use crate::map_image::MAP;
use crate::markers;
use crate::pack::{Frame, STEP};
use crate::record::{bit, duration, Ev, What, REC};
use crate::timeline::{clock, color, follow, Filter, Play, Stop, CATEGORIES};
use crate::{boxed, edged, hex, one_line, show, styled, world, Last};
use ff_base::prelude::*;
use std::rc::Rc;
use TextAlignmentOptions as Align;

const PANEL: Vector2 = v2(1760.0, 1010.0);
/// The map, top left, with the row of players below it
pub const MAP_AT: Vector2 = v2(30.0, -128.0);
pub const MAP_SIZE: Vector2 = v2(1240.0, 712.0 - 72.0);
const BAR_X: f32 = 560.0;
const BAR_W: f32 = PANEL.x - BAR_X - 190.0;
const LIST_X: f32 = MAP_AT.x + MAP_SIZE.x + 20.0;
const LIST: Vector2 = v2(PANEL.x - LIST_X - 30.0, 710.0);
const ROW_H: f32 = 28.0;
const ROWS: usize = ((LIST.y - 38.0 - 28.0) / ROW_H) as usize;
const CARD: Vector2 = v2(660.0, 470.0);
const CARD_SECONDS: f32 = 5.0;
/// Every second sample of the last ten seconds
const TRAIL: usize = 20;
const GREY_TEXT: Color = Color::rgb(0.65, 0.65, 0.7);
const GOLD: Color = Color::rgb(1.0, 0.85, 0.3);

/// Kept while the window is closed: a second look has the same switches.
struct State { root: Held<GameObject>, ui: RefCell<Option<Rc<Ui>>>, of: Cell<Option<usize>>, on: Cell<[bool; 7]>, mode: Cell<u8>, at_kills: Cell<bool>, speed: Cell<f32>, play: Play }
static V: MainCell<State> = MainCell::new(State {
    root: Held::new(GameObject::NULL), ui: RefCell::new(None), of: Cell::new(None), on: Cell::new([true, true, true, true, true, false, false]),
    mode: Cell::new(1), at_kills: Cell::new(false), speed: Cell::new(2.0), play: Play::new(),
});

/// The floor plan in the window
pub struct Map { pub area: Gc<GameObject>, corner: Vector2, scale: f32 }
impl Map { pub fn at(&self, p: Vector2) -> Vector2 { (p - self.corner) * self.scale } }
struct Spot { rt: Gc<RectTransform>, image: Gc<Image> }
struct Dot { at: Spot, name: Gc<TextMeshProUGUI>, look: Last<usize> }
struct Row { row: Gc<GameObject>, back: Gc<Image>, stripe: Gc<Image>, time: Gc<TextMeshProUGUI>, text: Gc<TextMeshProUGUI> }
struct List { rt: Gc<RectTransform>, mode: Gc<TextMeshProUGUI>, rows: Vec<Row>, info: Gc<TextMeshProUGUI>, top: Cell<usize>, drawn: Last<(usize, Option<usize>)>, scrolled: Cell<f32> }
/// `until`: when the card goes, below 0 it is not running. `pinned`: paused while it was up, it stays until play.
struct Card { card: Gc<GameObject>, text: Gc<TextMeshProUGUI>, fill: Gc<RectTransform>, until: Cell<f32>, pinned: Cell<bool> }
struct Ui {
    map: Map, frames: Vec<Vec<Frame>>, end: f32,
    vision: Gc<RectTransform>, trail: Vec<Spot>, spot: Spot, halos: [Spot; 2], dots: Vec<Dot>, crosses: Vec<(f32, Gc<GameObject>)>, markers: markers::Shown,
    banner: Gc<GameObject>, banner_text: Gc<TextMeshProUGUI>, chips: Vec<(Gc<Image>, Color)>, sees: Gc<TextMeshProUGUI>, view: Gc<TextMeshProUGUI>,
    play: Gc<TextMeshProUGUI>, speed: Gc<TextMeshProUGUI>, kills: (Gc<Image>, Gc<TextMeshProUGUI>), categories: Vec<(Gc<Image>, Gc<TextMeshProUGUI>)>,
    fill: Gc<RectTransform>, time: Gc<TextMeshProUGUI>, ticks: Vec<Gc<GameObject>>, list: List, card: Card,
    shown: RefCell<Vec<usize>>, drawn: Drawn,
}
struct Drawn { filter: Last<Filter>, place: Last<(f32, Option<usize>)>, trail: Last<(usize, Option<usize>)>, sees: Last<(Option<usize>, u8, u64)>, banner: Last<(usize, Option<usize>)>, controls: Last<(bool, f32, bool)>, second: Last<i32>, view: Last<&'static str> }

pub fn forget_perspective() { V.of.set(None) }
fn plain(i: usize) -> String { let t = &REC.tracks.borrow()[i]; format!("<color=#{}>{}</color>", hex(t.color), t.name) }
/// What the others saw of him at a sample, as a place in `looks`; before the first look the first one.
pub fn look_at(looks: &[(usize, Look)], sample: usize) -> Option<usize> { if looks.is_empty() { None } else { Some(looks.partition_point(|l| l.0 <= sample).saturating_sub(1)) } }

on_load! { panels::register("replay", close); }
pub fn open() {
    if V.root.get().alive() { return close(); }
    if !REC.ready.get() || !MAP.tex.get().alive() { warning!("[RoundReplay] open refused: ready={}, map image {}.", REC.ready.get(), crate::map_image::describe()); return; }
    panels::close_others("replay");
    let root = ui::canvas("UTSReplayUI", 9500, true);
    V.root.set(root);
    panels::track(root);
    match guard(|| { ui::backdrop(root, close); build(root) }) {
        Ok(ui) => { V.play.t.set(0.0); V.play.aim.set(None); V.play.on.set(true); V.ui.replace(Some(Rc::new(ui))); tick(); }
        Err(e) => { error!("[RoundReplay] panel failed: {e}"); close(); }
    }
}
pub fn close() {
    world::close();
    V.ui.replace(None);
    if let Some(root) = V.root.take().live() { UObject::Destroy(root); panels::closed(); }
}

// ---------------------------------------------------------------------------------------------- the window
type Pair = (GameObject, TextMeshProUGUI);
fn button(parent: GameObject, text: &str, at: Vector2, size: Vector2, color: Color, click: impl Fn() + 'static) -> Pair { ui::button_at(parent, text, ui::TOP_LEFT, at, size, color, 0.0, click) }
/// The coloured part of a button
fn fill(b: GameObject) -> Gc<Image> { b.transform().Find("Fill").live().map_or(Image::NULL, |t| t.get()).into() }
fn on_click(i: Image, click: impl Fn() + 'static) { i.set_raycastTarget(true); ui::Click::set(click, i.gameObject().add::<Button>()); }
/// Something on the map: its place is measured from the lower left corner of the picture.
const ON_MAP: ui::Anchor = [Vector2::ZERO, Vector2::ZERO, v2(0.5, 0.5)];
fn disc(map: GameObject, size: f32, color: Color, on: bool) -> Spot {
    let i = ui::image(map, "B", ui::circle(), color);
    let rt = ui::place(i.gameObject(), ON_MAP, Vector2::ZERO, v2(size, size));
    if !on { i.gameObject().SetActive(false); }
    Spot { rt: rt.into(), image: i.into() }
}

fn build(root: GameObject) -> Ui {
    let panel = ui::center_panel(root, PANEL);
    let (events, tracks, host) = (REC.events.borrow(), REC.tracks.borrow(), host::on_host());
    let end = duration();
    ui::title_at(panel, &tr("uts.replay.title"), 14.0, 30.0, ui::TEAL);
    let count = events.iter().filter(|e| e.kind != What::Meeting).count();
    let sub = ui::label(panel, &trf("uts.replay.subtitle", &[&*REC.map.borrow(), &clock(end), &count]), 15.0, ui::MUTED, ui::TOP, v2(0.0, -ui::FRAME_W - 30.0), v2(-2.0 * (ui::FRAME_W + 30.0), 26.0), Align::TopRight);
    let r = sub.rectTransform();
    r.set_offsetMax(v2(-ui::FRAME_W - 90.0, r.offsetMax().y));
    r.set_offsetMin(v2(720.0, r.offsetMin().y));
    sub.set_enableAutoSizing(true);
    sub.set_fontSizeMin(11.0);
    sub.set_fontSizeMax(15.0);

    let map = build_map(panel);
    let area = *map.area;
    let crosses = events.iter().filter(|e| e.kind == What::Death).map(|e| {
        let x = styled(ui::label(area, "X", 30.0, Color::rgb(1.0, 0.25, 0.25), ON_MAP, map.at(e.pos), v2(40.0, 40.0), Align::Center), FontStyles::Bold);
        x.gameObject().SetActive(false);
        (e.t, x.gameObject().into())
    }).collect();
    let vision = disc(area, 0.0, Color::new(1.0, 0.8, 0.15, 0.38), false).rt;
    let trail = (0..TRAIL).map(|_| disc(area, 9.0, Color::WHITE, false)).collect();
    let spot = disc(area, 34.0, Color::WHITE, false);
    let halos = [Color::new(1.0, 0.85, 0.2, 0.9), Color::new(1.0, 0.25, 0.25, 0.9)].map(|c| disc(area, 36.0, c, false));
    let markers = markers::build(&map);
    let dots = tracks.iter().map(|t| {
        let at = disc(area, 22.0, t.color, true);
        let name = edged(ui::label(at.rt.gameObject(), &t.name, 13.0, Color::WHITE, [v2(0.5, 0.0), v2(0.5, 0.0), v2(0.5, 1.0)], v2(0.0, -2.0), v2(160.0, 18.0), Align::Top), 0.25);
        Dot { at, name: name.into(), look: Last::new() }
    }).collect();
    let real = host && world::possible();
    if real { world::open(panel); }

    let banner = boxed(panel, MAP_AT + v2(100.0, -4.0), v2(MAP_SIZE.x - 200.0, if host { 50.0 } else { 36.0 }), Color::new(0.0, 0.0, 0.0, 0.6)).gameObject();
    let banner_text = styled(ui::label(banner, "", 17.0, Color::WHITE, ui::FILL, Vector2::ZERO, v2(-16.0, 0.0), Align::Center), FontStyles::Bold);
    banner_text.set_enableAutoSizing(true);
    banner_text.set_fontSizeMin(11.0);
    banner_text.set_fontSizeMax(17.0);
    banner.SetActive(false);

    // Whose eyes: for everybody a filter of the list, light and sight only the host has.
    let y = MAP_AT.y - MAP_SIZE.y - 8.0;
    let n = tracks.len() + 1;
    let w = ((MAP_SIZE.x - 6.0 * (n - 1) as f32) / n as f32).min(150.0);
    let chips = (0..n).map(|k| {
        let of = k.checked_sub(1);
        let (color, name) = of.map_or_else(|| (ui::GREY, tr("uts.replay.persp_all")), |i| (tracks[i].color, tracks[i].name.clone()));
        let (b, t) = button(panel, &name, v2(MAP_AT.x + k as f32 * (w + 6.0), y), v2(w, 30.0), Color::WHITE, move || V.of.set(of));
        ui::fit(t, 9.0, 15.0);
        t.set_outlineWidth(0.25);
        t.set_outlineColor(Color32 { r: 0, g: 0, b: 0, a: 255 });
        (fill(b), color)
    }).collect();
    let sees = if host { one_line(ui::text(panel, "", 15.0, Color::rgb(0.85, 0.85, 0.9), v2(MAP_AT.x, y - 36.0), v2(MAP_SIZE.x - 220.0, 24.0))) } else { TextMeshProUGUI::NULL };
    if host { sees.set_overflowMode(TextOverflowModes::Ellipsis); }
    let view = if real { let t = button(panel, "", v2(MAP_AT.x + MAP_SIZE.x - 210.0, y - 36.0), v2(210.0, 26.0), ui::GREY, world::toggle).1; t.set_fontSize(13.0); t } else { TextMeshProUGUI::NULL };

    // the controls
    let y = 150.0 - PANEL.y;
    let play = button(panel, "", v2(30.0, y), v2(140.0, 40.0), ui::TEAL, toggle_play).1;
    button(panel, "<", v2(176.0, y), v2(46.0, 40.0), ui::GREY, || step(true));
    button(panel, ">", v2(228.0, y), v2(46.0, 40.0), ui::GREY, || step(false));
    let speed = button(panel, "", v2(280.0, y), v2(70.0, 40.0), ui::GREY, || V.speed.set(if V.speed.get() >= 8.0 { 1.0 } else { V.speed.get() * 2.0 })).1;
    let (kills, kills_text) = button(panel, "", v2(356.0, y), v2(184.0, 40.0), Color::WHITE, || V.at_kills.set(!V.at_kills.get()));
    kills_text.set_enableAutoSizing(true);
    kills_text.set_fontSizeMin(10.0);
    kills_text.set_fontSizeMax(15.0);
    let (bar, ticks) = build_timeline(panel, y, end.max(1.0), &events);
    let time = styled(ui::text(panel, "", 16.0, Color::WHITE, v2(PANEL.x - 180.0, y - 8.0), v2(160.0, 26.0)), FontStyles::Bold);
    time.set_alignment(Align::TopRight);

    let categories = build_filters(panel);
    let list = build_list(panel);
    let card = build_card(panel);
    ui::close_button(panel, close);
    Ui {
        map, frames: tracks.iter().map(|t| t.pack.unpack()).collect(), end, vision, trail, spot, halos, dots, crosses, markers,
        banner: banner.into(), banner_text: banner_text.into(), chips, sees: sees.into(), view: view.into(), play: play.into(), speed: speed.into(), kills: (fill(kills), kills_text.into()), categories,
        fill: bar, time: time.into(), ticks, list, card, shown: RefCell::new(Vec::new()),
        drawn: Drawn { filter: Last::new(), place: Last::new(), trail: Last::new(), sees: Last::new(), banner: Last::new(), controls: Last::new(), second: Last::new(), view: Last::new() },
    }
}
/// The floor plan as large as its frame allows. The mask cuts the circle of light.
fn build_map(panel: GameObject) -> Map {
    let world = MAP.world.get();
    let (w, h) = (world.width.max(0.1), world.height.max(0.1));
    let scale = (MAP_SIZE.x / w).min(MAP_SIZE.y / h);
    let size = v2(w * scale, h * scale);
    let area = ui::child(panel, "MapArea");
    ui::place(area, ui::TOP_LEFT, MAP_AT + v2((MAP_SIZE.x - size.x) / 2.0, -(MAP_SIZE.y - size.y) / 2.0), size);
    area.add::<RectMask2D>();
    let go = ui::child(area, "Map");
    ui::stretch(go);
    let i = go.add::<RawImage>();
    i.set_texture(MAP.tex.get());
    i.set_uvRect(if MAP.mirrored.get() { Rect::new(1.0, 0.0, -1.0, 1.0) } else { Rect::new(0.0, 0.0, 1.0, 1.0) });
    i.set_raycastTarget(false);
    Map { area: area.into(), corner: v2(world.x, world.y), scale }
}
fn build_timeline(panel: GameObject, y: f32, end: f32, events: &[Ev]) -> (Gc<RectTransform>, Vec<Gc<GameObject>>) {
    let bar = boxed(panel, v2(BAR_X, y - 14.0), v2(BAR_W, 12.0), Color::new(1.0, 1.0, 1.0, 0.12)).gameObject();
    let meetings: Vec<usize> = (0..events.len()).filter(|i| events[*i].kind == What::Meeting).collect();
    // The meetings cut the round into parts, every second one is a shade lighter.
    let mut from = 0.0;
    for (k, to) in meetings.iter().map(|i| events[*i].t).chain([end]).enumerate() {
        if k % 2 == 1 && to > from { boxed(bar, v2(BAR_W * from / end, 0.0), v2(BAR_W * (to - from) / end, 12.0), Color::new(1.0, 1.0, 1.0, 0.1)); }
        from = to;
    }
    let fill = boxed(bar, Vector2::ZERO, v2(0.0, 12.0), Color::new(0.45, 0.8, 1.0, 0.9)).rectTransform();
    let ticks = events.iter().map(|e| {
        let (x, w, up, h) = if matches!(e.kind, What::Meeting | What::Exile | What::Death) { (2.0, 4.0, 6.0, 24.0) } else { (1.0, 2.0, 2.0, 16.0) };
        boxed(bar, v2(BAR_W * e.t / end - x, up), v2(w, h), color(e.kind)).gameObject().into()
    }).collect();
    let hit = boxed(bar, v2(0.0, 14.0), v2(BAR_W, 40.0), Color::new(0.0, 0.0, 0.0, 0.0));
    let rt = Gc::new(hit.rectTransform());
    on_click(hit, move || {
        let mut p = Vector2::ZERO;
        if RectTransformUtility::ScreenPointToLocalPointInRectangle(*rt, Input::mousePosition().xy(), Camera::NULL, &mut p) { if let Some(ui) = ui() { seek(&ui, (p.x / BAR_W).clamp(0.0, 1.0) * ui.end); } }
    });
    for (n, i) in meetings.into_iter().enumerate() {
        button(panel, &format!("M{}", n + 1), v2(BAR_X + BAR_W * events[i].t / end - 20.0, y - 44.0), v2(40.0, 20.0), ui::AMBER, move || jump(i)).1.set_fontSize(12.0);
    }
    (fill.into(), ticks)
}
fn build_filters(panel: GameObject) -> Vec<(Gc<Image>, Gc<TextMeshProUGUI>)> {
    const Y: f32 = -90.0;
    one_line(styled(ui::text(panel, &tr("uts.replay.filter"), 15.0, GREY_TEXT, v2(MAP_AT.x, Y - 5.0), v2(84.0, 24.0)), FontStyles::Bold));
    CATEGORIES.iter().enumerate().map(|(c, (_, key))| {
        let (b, t) = button(panel, &tr(key), v2(MAP_AT.x + 88.0 + c as f32 * 156.0, Y), v2(150.0, 30.0), Color::WHITE, move || { let mut on = V.on.get(); on[c] = !on[c]; V.on.set(on); });
        ui::fit(t, 9.0, 14.0);
        t.set_color(Color::WHITE);
        (fill(b), t.into())
    }).collect()
}
fn build_list(panel: GameObject) -> List {
    let list = boxed(panel, v2(LIST_X, MAP_AT.y), LIST, Color::new(0.0, 0.0, 0.0, 0.25));
    list.set_raycastTarget(true);
    let go = list.gameObject();
    let mode = button(go, "", Vector2::ZERO, v2(LIST.x, 30.0), ui::GREY, || if V.of.get().is_some() { V.mode.set((V.mode.get() + 1) % if host::on_host() { 3 } else { 2 }) }).1;
    ui::fit(mode, 10.0, 14.0);
    let rows = (0..ROWS).map(|r| {
        let back = boxed(go, v2(0.0, -38.0 - r as f32 * ROW_H), v2(LIST.x, ROW_H - 2.0), Color::new(1.0, 1.0, 1.0, 0.04));
        on_click(back, move || if let Some(e) = ui().and_then(|ui| ui.shown.borrow().get(ui.list.top.get() + r).copied()) { jump(e) });
        let row = back.gameObject();
        let stripe = boxed(row, Vector2::ZERO, v2(5.0, ROW_H - 2.0), Color::WHITE);
        let time = styled(ui::text(row, "", 13.0, GREY_TEXT, v2(11.0, 0.0), v2(44.0, ROW_H - 2.0)), FontStyles::Bold);
        time.set_alignment(Align::MidlineLeft);
        let text = one_line(ui::text(row, "", 13.0, Color::WHITE, v2(58.0, 0.0), v2(LIST.x - 64.0, ROW_H - 2.0)));
        text.set_alignment(Align::MidlineLeft);
        text.set_overflowMode(TextOverflowModes::Ellipsis);
        Row { row: row.into(), back: back.into(), stripe: stripe.into(), time: time.into(), text: text.into() }
    }).collect();
    let info = one_line(ui::text(go, "", 13.0, GREY_TEXT, v2(8.0, 24.0 - LIST.y), v2(LIST.x - 16.0, 20.0)));
    List { rt: list.rectTransform().into(), mode: mode.into(), rows, info: info.into(), top: Cell::new(0), drawn: Last::new(), scrolled: Cell::new(-10.0) }
}
fn build_card(panel: GameObject) -> Card {
    let card = boxed(panel, MAP_AT + v2((MAP_SIZE.x - CARD.x) / 2.0, -70.0), CARD, Color::new(0.06, 0.07, 0.1, 0.96));
    on_click(card, || if let Some(ui) = ui() { hide_card(&ui) });
    let go = card.gameObject();
    boxed(go, Vector2::ZERO, v2(CARD.x, 6.0), GOLD);
    let text = ui::text(go, "", 18.0, Color::WHITE, v2(24.0, -22.0), v2(CARD.x - 48.0, CARD.y - 70.0));
    text.set_enableAutoSizing(true);
    text.set_fontSizeMin(11.0);
    text.set_fontSizeMax(18.0);
    one_line(ui::text(go, &tr("uts.replay.mr.hint"), 13.0, GREY_TEXT, v2(24.0, 36.0 - CARD.y), v2(CARD.x - 48.0, 20.0)));
    let foot = |c| boxed(go, v2(0.0, 6.0 - CARD.y), v2(CARD.x, 6.0), c).rectTransform();
    foot(Color::new(1.0, 1.0, 1.0, 0.1));
    let fill = foot(GOLD.alpha(0.9));
    go.SetActive(false);
    Card { card: go.into(), text: text.into(), fill: fill.into(), until: Cell::new(-1.0), pinned: Cell::new(false) }
}

// ---------------------------------------------------------------------------------------------- what the buttons do
fn ui() -> Option<Rc<Ui>> { V.ui.borrow().clone() }
fn seek(ui: &Ui, t: f32) { hide_card(ui); V.play.aim.set(None); V.play.t.set(t.clamp(0.0, ui.end)); }
fn jump(e: usize) { if let Some(ui) = ui() { hide_card(&ui); V.play.jump(&REC.events.borrow(), e); } }
fn step(back: bool) { if let Some(ui) = ui() { let e = V.play.neighbour(&REC.events.borrow(), &ui.shown.borrow(), back); if let Some(e) = e { jump(e); } } }
fn toggle_play() {
    let Some(ui) = ui() else { return };
    let c = &ui.card;
    // While the card is up, pause keeps it and play goes on.
    if c.until.get() > 0.0 { c.until.set(-1.0); c.pinned.set(true); return V.play.on.set(false); }
    if c.pinned.get() { hide_card(&ui); return V.play.on.set(true); }
    if !V.play.on.get() && V.play.t.get() >= ui.end - 0.01 { seek(&ui, 0.0); }
    V.play.on.set(!V.play.on.get());
}
fn hide_card(ui: &Ui) { ui.card.until.set(-1.0); ui.card.pinned.set(false); show(*ui.card.card, false); }
fn number(events: &[Ev], e: usize) -> usize { events[..=e].iter().filter(|e| e.kind == What::Meeting).count() }
fn show_card(ui: &Ui, events: &[Ev], e: usize) {
    // A guest only knows that a meeting began: no second line for him.
    let who = if events[e].text == tr("uts.replay.meeting") { String::new() } else { format!("\n{}", events[e].text) };
    ui::set_text(*ui.card.text, &format!("<b><color=#FFD94D>{}</color></b>{who}\n\n{}", trf("uts.replay.mr.title", &[&number(events, e)]), events[e].result));
    show(*ui.card.card, true);
    ui.card.until.set(engine::real_time() + CARD_SECONDS);
    ui.card.pinned.set(false);
}

// ---------------------------------------------------------------------------------------------- every frame
pub fn tick() {
    let root = V.root.get();
    if root.is_null() { return; }
    il2::frame::stay();
    if !root.alive() || Input::GetKeyDown(KeyCode::Escape) || !now::in_lobby_screen() { return close(); }
    if let Some(ui) = ui() { world::tick(); animate(&ui); }
}
fn animate(ui: &Ui) {
    let events = REC.events.borrow();
    refresh_filter(ui, &events);
    if Input::GetKeyDown(KeyCode::LeftArrow) { step(true); }
    if Input::GetKeyDown(KeyCode::RightArrow) { step(false); }
    let play = &V.play;
    if play.on.get() && ui.card.until.get() <= 0.0 {
        let before = play.t.get();
        play.t.set(before + engine::unscaled_delta_time() * V.speed.get());
        if play.t.get() >= ui.end { play.t.set(ui.end); play.on.set(false); }
        let stop = play.stop(&events, &ui.shown.borrow(), before, V.at_kills.get());
        if let Some(Stop::Meeting(e)) = stop { show_card(ui, &events, e); }
    }
    let (t, of) = (play.t.get(), V.of.get());
    let i = (t / STEP) as usize;
    let part = t / STEP - i as f32;
    // the light of the chosen player
    let eye = of.filter(|_| host::on_host()).map(|o| (o, at(&ui.frames[o], i)));
    let sees = eye.filter(|(_, f)| f.r > 0.0 && !f.vent).map_or(0, |(_, f)| f.sees);
    if ui.drawn.place.changed((t, of)) { draw_players(ui, i, part, of, eye, sees); }
    markers::animate(&ui.markers, i, of);
    let real = world::animate(eye.map(|e| e.0), &ui.frames, i, part, t);
    let wheel = Input::mouseScrollDelta().y;
    if wheel.abs() > 0.01 && !scroll(ui, wheel) && real { world::zoom(if wheel > 0.0 { 0.88 } else { 1.14 }); }
    if ui.view.alive() { let key = world::label(); if ui.drawn.view.changed(key) { ui::set_text(*ui.view, &tr(key)); } }
    draw_sees(ui, eye, sees);
    for (at, x) in &ui.crosses { show(**x, *at <= t); }
    draw_banner(ui, &events, eye.map(|e| e.0), t);
    draw_controls(ui, t);
    let current = play.current(&events, &ui.shown.borrow());
    draw_list(ui, &events, current);
    draw_marks(ui, &events, i, current, t);
}
fn at(l: &[Frame], i: usize) -> Frame { l.get(i.min(l.len().saturating_sub(1))).copied().unwrap_or(Frame::AWAY) }
/// Where he is between two samples. The next one may be missing: he died or left.
pub fn between(l: &[Frame], i: usize, part: f32) -> Vector2 { let a = l[i].p; match l.get(i + 1) { Some(b) if b.here() => a.lerp(b.p, part), _ => a } }

fn refresh_filter(ui: &Ui, events: &[Ev]) {
    let of = V.of.get();
    let f = Filter { on: V.on.get(), mode: V.mode.get(), of: of.map(|i| (REC.tracks.borrow()[i].id, bit(i))) };
    if !ui.drawn.filter.changed(f) { return; }
    ui.shown.replace((0..events.len()).filter(|e| f.passes(&events[*e])).collect());
    for (e, tick) in events.iter().zip(&ui.ticks) { show(**tick, f.passes(e)); }
    ui.list.drawn.forget();
    for (c, (image, text)) in ui.categories.iter().enumerate() {
        let k = color(CATEGORIES[c].0);
        image.set_color(if f.on[c] { Color::new(k.r * 0.8, k.g * 0.8, k.b * 0.8, 0.95) } else { Color::new(0.25, 0.25, 0.3, 0.8) });
        text.set_alpha(if f.on[c] { 1.0 } else { 0.5 });
    }
    for (k, (image, color)) in ui.chips.iter().enumerate() { image.set_color(color.alpha(if k.checked_sub(1) == of { 1.0 } else { 0.35 })); }
    let text = match of { None => tr("uts.replay.mode_pick"), Some(i) => trf(["uts.replay.mode_all", "uts.replay.mode_own", "uts.replay.mode_seen"][f.mode as usize], &[&plain(i)]) };
    ui::set_text(*ui.list.mode, &text);
}
fn draw_players(ui: &Ui, i: usize, part: f32, of: Option<usize>, eye: Option<(usize, Frame)>, sees: u64) {
    let (colors, mut light) = (Palette::PlayerColors(), false);
    for (k, (d, l)) in ui.dots.iter().zip(&ui.frames).enumerate() {
        let go = d.at.rt.gameObject();
        let here = l.get(i).is_some_and(|f| f.here());
        show(go, here);
        if !here { continue; }
        d.at.rt.set_anchoredPosition(ui.map.at(between(l, i, part)));
        let t = &REC.tracks.borrow()[k];
        // the colour the others saw (Morphling, Camouflager..)
        let look = look_at(&t.looks, i);
        let seen = look.map(|n| &t.looks[n].1);
        let mut c = seen.and_then(|s| colors.slice().get(s.color as usize)).map_or(t.color, |c| Color::from(*c));
        c.a = if l[i].vent || seen.is_some_and(|s| s.hidden) { 0.35 } else { 1.0 };
        if eye.is_some_and(|e| e.0 != k && sees & bit(k) == 0) { c.a *= 0.2; }
        d.at.image.set_color(c);
        let size = if of == Some(k) { 1.4 } else { 1.0 };
        d.at.rt.set_localScale(v3(size, size, 1.0));
        if let (Some(n), Some(s)) = (look, seen) { if t.looks.len() > 1 && d.look.changed(n) { ui::set_text(*d.name, &name_as_seen(&t.name, &t.looks[0].1, s)); } }
        if let Some((_, f)) = eye.filter(|e| e.0 == k && e.1.r > 0.0 && !e.1.vent) {
            let size = 2.0 * f.r * ui.map.scale;
            ui.vision.set_sizeDelta(v2(size, size));
            ui.vision.set_anchoredPosition(d.at.rt.anchoredPosition());
            light = true;
        }
    }
    show(ui.vision.gameObject(), light);
}
fn name_as_seen(name: &str, first: &Look, now: &Look) -> String {
    if now.hidden { trf("uts.replay.label_hidden", &[&name]) }
    else if now.color == first.color { name.into() }
    else if now.name.is_empty() { trf("uts.replay.label_camo", &[&name]) }
    else { trf("uts.replay.label_as", &[&name, &now.name]) }
}
fn names(seen: u64) -> Vec<String> { (0..REC.tracks.borrow().len().min(64)).filter(|k| seen & bit(*k) != 0).map(plain).collect() }
fn draw_sees(ui: &Ui, eye: Option<(usize, Frame)>, sees: u64) {
    if !ui.sees.alive() { return; }
    let how = eye.map_or(0, |(_, f)| if f.r <= 0.0 { 1 } else if f.vent { 2 } else { 3 });
    if !ui.drawn.sees.changed((eye.map(|e| e.0), how, sees)) { return; }
    let text = match eye {
        None => tr("uts.replay.persp_hint"),
        Some((i, _)) if how == 1 => trf("uts.replay.persp_dead", &[&plain(i)]),
        Some((i, _)) if how == 2 => trf("uts.replay.persp_vent", &[&plain(i)]),
        Some((i, _)) if sees == 0 => trf("uts.replay.persp_none", &[&plain(i)]),
        Some((i, _)) => trf("uts.replay.persp_sees", &[&plain(i), &names(sees).join(", ")]),
    };
    ui::set_text(*ui.sees, &text);
}
/// The newest shown event of the last three seconds. The card of a meeting covers the map, then there is none.
fn draw_banner(ui: &Ui, events: &[Ev], eye: Option<usize>, t: f32) {
    let shown = ui.shown.borrow();
    let e = shown.partition_point(|e| events[*e].t <= t).checked_sub(1).map(|i| shown[i]).filter(|e| t - events[*e].t < 3.0 && !engine::active_self(*ui.card.card));
    show(*ui.banner, e.is_some());
    if let Some(e) = e { if ui.drawn.banner.changed((e, eye)) { ui::set_text(*ui.banner_text, &(events[e].text.clone() + &seen_by(&events[e], eye))); } }
}
/// Who could see it: for a chosen player yes or no, else the list.
fn seen_by(e: &Ev, eye: Option<usize>) -> String {
    let Some(seen) = e.seen else { return String::new() };
    let text = match eye {
        Some(i) if REC.tracks.borrow()[i].id == e.actor => return String::new(),
        Some(i) => trf(if seen & bit(i) != 0 { "uts.replay.seen_yes" } else { "uts.replay.seen_no" }, &[&plain(i)]),
        None if seen == 0 => tr("uts.replay.seen_nobody"),
        None => trf("uts.replay.seen_by", &[&names(seen).join(", ")]),
    };
    format!("\n{text}")
}
fn draw_controls(ui: &Ui, t: f32) {
    let now = (V.play.on.get(), V.speed.get(), V.at_kills.get());
    if ui.drawn.controls.changed(now) {
        ui::set_text(*ui.play, &tr(if now.0 { "uts.replay.pause" } else { "uts.replay.play" }));
        ui::set_text(*ui.speed, &format!("{}x", now.1));
        ui.kills.0.set_color(if now.2 { ui::RED } else { ui::GREY });
        ui::set_text(*ui.kills.1, &tr(if now.2 { "uts.replay.killstop_on" } else { "uts.replay.killstop_off" }));
    }
    ui.fill.set_sizeDelta(v2(if ui.end > 0.0 { BAR_W * t / ui.end } else { 0.0 }, 12.0));
    if ui.drawn.second.changed(t.round_ties_even() as i32) { ui::set_text(*ui.time, &format!("{} / {}", clock(t), clock(ui.end))); }
    let c = &ui.card;
    if c.until.get() > 0.0 { let left = c.until.get() - engine::real_time(); if left <= 0.0 { hide_card(ui); } else { c.fill.set_sizeDelta(v2(CARD.x * left / CARD_SECONDS, 6.0)); } }
}

// ---- the list ----
/// The wheel over the list moves it. False when the mouse is elsewhere.
fn scroll(ui: &Ui, wheel: f32) -> bool {
    let l = &ui.list;
    if !RectTransformUtility::RectangleContainsScreenPoint(*l.rt, Input::mousePosition().xy(), Camera::NULL) { return false; }
    let last = ui.shown.borrow().len().saturating_sub(ROWS);
    l.top.set(if wheel > 0.0 { l.top.get().saturating_sub(3) } else { l.top.get() + 3 }.min(last));
    l.scrolled.set(engine::real_time());
    true
}
fn draw_list(ui: &Ui, events: &[Ev], current: Option<usize>) {
    let (l, shown) = (&ui.list, ui.shown.borrow());
    // It follows the playback, unless it was moved by hand just now.
    if engine::real_time() - l.scrolled.get() > 4.0 { l.top.set(follow(l.top.get(), ROWS, shown.len(), current).min(shown.len().saturating_sub(ROWS))); }
    if !l.drawn.changed((l.top.get(), current)) { return; }
    for (r, w) in l.rows.iter().enumerate() {
        let i = l.top.get() + r;
        let Some(e) = shown.get(i) else {
            let empty = shown.is_empty() && r == 0;
            show(*w.row, empty);
            if empty {
                w.back.set_color(Color::new(1.0, 1.0, 1.0, 0.02));
                w.stripe.set_color(Color::new(0.0, 0.0, 0.0, 0.0));
                ui::set_text(*w.time, "");
                ui::set_text(*w.text, &tr("uts.replay.list_empty"));
                w.text.set_alpha(0.6);
            }
            continue;
        };
        show(*w.row, true);
        let ev = &events[*e];
        let meeting = ev.kind == What::Meeting;
        ui::set_text(*w.time, &clock(ev.t));
        if meeting { ui::set_text(*w.text, &trf("uts.replay.list_meeting", &[&number(events, *e), &ev.text])); } else { ui::set_text(*w.text, &ev.text); }
        w.text.set_alpha(if current.is_none_or(|c| i > c) { 0.55 } else { 1.0 });
        w.stripe.set_color(color(ev.kind));
        w.back.set_color(if current == Some(i) { Color::new(0.35, 0.75, 1.0, 0.3) } else if meeting { GOLD.alpha(0.14) } else { Color::new(1.0, 1.0, 1.0, 0.04) });
    }
    let count = |l: &mut dyn Iterator<Item = &Ev>| l.filter(|e| e.kind != What::Meeting).count();
    ui::set_text(*l.info, &trf("uts.replay.list_count", &[&count(&mut shown.iter().map(|e| &events[*e])), &count(&mut events.iter())]));
}

// ---- trail, place of the event, and who took part ----
fn mark(s: &Spot, at: Option<Vector2>) { show(s.rt.gameObject(), at.is_some()); if let Some(p) = at { s.rt.set_anchoredPosition(p); } }
fn draw_marks(ui: &Ui, events: &[Ev], i: usize, current: Option<usize>, t: f32) {
    let of = V.of.get();
    if ui.drawn.trail.changed((i, of)) {
        for (k, s) in ui.trail.iter().enumerate() {
            let f = of.and_then(|o| Some((o, *ui.frames[o].get(i.checked_sub(2 * (k + 1))?)?))).filter(|(_, f)| f.here());
            mark(s, f.map(|(_, f)| ui.map.at(f.p)));
            if let Some((o, _)) = f { s.image.set_color(REC.tracks.borrow()[o].color.alpha(0.75 * (1.0 - k as f32 / TRAIL as f32))); }
        }
    }
    // the aim of a jump, or the newest event within three seconds
    let newest = || current.map(|c| ui.shown.borrow()[c]).filter(|e| t - events[*e].t < 3.0);
    let e = V.play.aim.get().or_else(newest).map(|e| &events[e]).filter(|_| !engine::active_self(*ui.card.card));
    let place = e.filter(|e| !e.pos.x.is_nan());
    mark(&ui.spot, place.map(|e| ui.map.at(e.pos)));
    if let Some(e) = place {
        let wave = (engine::real_time() * 6.0).sin();
        ui.spot.image.set_color(color(e.kind).alpha(0.35 + 0.2 * wave));
        ui.spot.rt.set_localScale(v3(1.0 + 0.25 * wave, 1.0 + 0.25 * wave, 1.0));
    }
    for (halo, id) in ui.halos.iter().zip([e.map_or(255, |e| e.actor), e.map_or(255, |e| e.target)]) {
        let d = REC.tracks.borrow().iter().position(|t| t.id == id).map(|k| &ui.dots[k].at.rt).filter(|d| engine::active_self(d.gameObject()));
        mark(halo, d.map(|d| d.anchoredPosition()));
        if let Some(d) = d { halo.rt.set_localScale(d.localScale()); }
    }
}
