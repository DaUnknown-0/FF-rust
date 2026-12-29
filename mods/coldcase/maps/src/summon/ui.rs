//! The two windows of the circle (C# WinterSummonBook.cs): the page of the Book of Long Nights and the choice of the spirit. Both block,
//! close with X, Esc and a click beside them, and also with a meeting, death or too much distance.
use super::{view, BOOK_REACH, BOOK_SPOT, CALL_REACH, CENTER, STAR_TIP};
use cc_base::prelude::*;
use common::ui::{self, TOP};
use TextAlignmentOptions as Align;

const PAPER: Color = Color::rgb(0.95, 0.93, 0.86);
const INK: Color = Color::rgb(0.16, 0.2, 0.3);
const RULE: Color = Color::rgb(0.42, 0.55, 0.7);
const RULES: [&str; 4] = [
    "Walks the house with heavy steps and bells.\nSacks up to two who come close, idlers first.",
    "Did you do half your tasks? She shields the crew once.\nIf not, she takes the laziest one near her.",
    "A blizzard for everyone, and he hunts the lonely.\nStand in pairs and he passes you by.",
    "Prowls one lap through the house.\nShe eats anyone she meets without a hat.",
];
const TITLES: [&str; 4] = ["KRAMPUS", "FRAU PERCHTA", "WENDIGO", "YULE CAT"];

struct Windows { book: RefCell<Option<Gc<GameObject>>>, chooser: RefCell<Option<Gc<GameObject>>> }
static U: MainCell<Windows> = MainCell::new(Windows { book: RefCell::new(None), chooser: RefCell::new(None) });

fn there(w: &RefCell<Option<Gc<GameObject>>>) -> bool { w.borrow().as_ref().is_some_and(|g| g.alive()) }
pub fn open() -> bool { there(&U.book) || there(&U.chooser) }
fn shut(w: &RefCell<Option<Gc<GameObject>>>) {
    let g = w.borrow_mut().take();
    if let Some(g) = g { if g.alive() { UObject::Destroy(g.get()); } }
}
pub fn close_book() { shut(&U.book) }
pub fn close_chooser() { shut(&U.chooser) }
pub fn close() { close_book(); close_chooser(); }

fn boxed(parent: GameObject, color: Color, min: Vector2, max: Vector2, off_min: Vector2, off_max: Vector2) -> GameObject {
    let go = ui::child(parent, "Box");
    let rt = ui::rect(go, [min, max, v2(0.5, 0.5)]);
    rt.set_offsetMin(off_min);
    rt.set_offsetMax(off_max);
    let i = go.add::<Image>();
    i.set_sprite(ui::solid());
    i.set_color(color);
    i.set_raycastTarget(false);
    go
}
fn picture(parent: GameObject, name: &str, sprite: Sprite, color: Color) -> GameObject {
    let i = ui::image(parent, name, sprite, color);
    i.set_preserveAspect(true);
    i.gameObject()
}
fn words(parent: GameObject, text: &str, size: f32, color: Color, a: ui::Anchor, pos: Vector2, delta: Vector2, align: Align) -> TextMeshProUGUI { ui::label(parent, text, size, color, a, pos, delta, align) }

/// The page with the order of the candles of this round and the four spirits.
pub fn open_book(order: [u8; 5]) {
    close();
    if now::hud().is_none() { return; }
    let root = ui::canvas("ColdCase_SummonBook", 9400, true);
    ui::backdrop(root, close_book);
    let panel = ui::center_panel(root, v2(1500.0, 860.0));
    let paper = boxed(panel, PAPER, v2(0.0, 0.0), v2(1.0, 1.0), v2(26.0, 26.0), v2(-26.0, -26.0));
    boxed(paper, Color::rgb(0.8, 0.78, 0.7), v2(0.44, 0.0), v2(0.44, 1.0), v2(-2.0, 14.0), v2(2.0, -14.0));
    ui::heading(words(paper, "THE BOOK OF LONG NIGHTS", 46.0, INK, [v2(0.0, 1.0), v2(0.44, 1.0), v2(0.5, 1.0)], v2(0.0, -24.0), v2(-40.0, 64.0), Align::Center));

    // the ring of candles as in the room, the step at every candle
    let ring = picture(paper, "Ring", view::circle_sprite(), Color::rgb(0.55, 0.7, 0.9));
    ui::place(ring, [v2(0.22, 0.52), v2(0.22, 0.52), v2(0.5, 0.5)], Vector2::ZERO, v2(600.0, 400.0));
    let mut step = [0; 5];
    for (i, &k) in order.iter().enumerate() { step[k as usize] = i + 1; }
    for (k, tip) in STAR_TIP.iter().enumerate() {
        let at = v2(tip.0 * 300.0, tip.1 * 167.5); // the points of the star of a picture of 600 x 335
        let candle = picture(ring, "Candle", view::candle_sprite(false), Color::WHITE);
        ui::place(candle, [v2(0.5, 0.5), v2(0.5, 0.5), v2(0.5, 0.1)], at, v2(46.0, 80.0));
        let np = at + v2(if k == 0 { 1.0 } else { at.x.signum() } * 48.0, 44.0);
        // a disc of paper keeps the number readable on the runes
        ui::place(picture(ring, "Step", view::dot(), PAPER), ui::CENTER, np, v2(62.0, 62.0));
        ui::heading(words(ring, &step[k].to_string(), 60.0, Color::rgb(0.75, 0.12, 0.12), ui::CENTER, np, v2(70.0, 70.0), Align::Center));
    }
    words(paper, "Light the five candles in this order,\nthen call one of the four.", 32.0, INK, [v2(0.0, 0.0), v2(0.44, 0.0), v2(0.5, 0.0)], v2(0.0, 40.0), v2(-60.0, 110.0), Align::Center);

    for b in 0..4u8 {
        let y0 = 1.0 - b as f32 * 0.25;
        let row = ui::child(paper, "Being");
        let rt = ui::rect(row, [v2(0.46, y0 - 0.25), v2(1.0, y0), v2(0.5, 0.5)]);
        rt.set_offsetMin(v2(10.0, 6.0));
        rt.set_offsetMax(v2(-24.0, -6.0));
        ui::place(picture(row, "Pic", view::portrait(b), Color::WHITE), [v2(0.0, 0.0), v2(0.0, 1.0), v2(0.0, 0.5)], Vector2::ZERO, v2(170.0, 0.0));
        ui::heading(words(row, TITLES[b as usize], 36.0, INK, [v2(0.0, 1.0), v2(1.0, 1.0), v2(0.0, 1.0)], v2(190.0, -6.0), v2(-190.0, 46.0), Align::Left));
        words(row, RULES[b as usize], 26.0, Color::rgb(0.2, 0.22, 0.28), [v2(0.0, 0.0), v2(1.0, 1.0), v2(0.0, 1.0)], v2(190.0, -54.0), v2(-190.0, -54.0), Align::TopLeft);
        if b < 3 { boxed(row, RULE, v2(0.0, 0.0), v2(1.0, 0.0), v2(0.0, -6.0), v2(0.0, -4.0)); }
    }
    ui::close_button(panel, close_book);
    *U.book.borrow_mut() = Some(Gc::new(root));
    view::sfx("whoosh", BOOK_SPOT, 0.4, 6.0);
    info!("[ColdCase/Summon] book opened");
}

/// Four picture buttons, one per spirit.
pub fn open_chooser() {
    close();
    if now::hud().is_none() || super::S.lit.get() != 31 || super::S.cold.get() { return; }
    let root = ui::canvas("ColdCase_SummonChooser", 9400, true);
    ui::backdrop(root, close_chooser);
    let panel = ui::center_panel(root, v2(1240.0, 520.0));
    ui::heading(words(panel, "CALL A WINTER SPIRIT", 44.0, Color::WHITE, TOP, v2(0.0, -22.0), v2(-40.0, 60.0), Align::Center));
    for b in 0..4u8 {
        let x = -450.0 + b as f32 * 300.0;
        let btn = ui::button(panel, "", v2(x, 60.0), v2(270.0, 360.0), ui::GREY, move || super::request_call(b));
        let pic = picture(btn, "Pic", view::portrait(b), Color::WHITE);
        let rt = ui::rect(pic, [v2(0.0, 0.0), v2(1.0, 1.0), v2(0.5, 0.5)]);
        rt.set_offsetMin(v2(14.0, 70.0));
        rt.set_offsetMax(v2(-14.0, -14.0));
        ui::heading(words(btn, TITLES[b as usize], 30.0, Color::WHITE, [v2(0.0, 0.0), v2(1.0, 0.0), v2(0.5, 0.0)], v2(0.0, 14.0), v2(-16.0, 48.0), Align::Center));
    }
    ui::close_button(panel, close_chooser);
    *U.chooser.borrow_mut() = Some(Gc::new(root));
    view::sfx("chime", CENTER, 0.3, 6.0);
}

pub fn tick(meeting: bool) {
    if !open() { return; }
    let dead = !now::me().is_some_and(super::alive);
    let at = now::me().map(|m| m.GetTruePosition());
    let esc = Input::GetKeyDown(KeyCode::Escape);
    let far = |spot: Vector2, reach: f32| at.is_none_or(|a| (a - spot).magnitude() > reach + 1.2);
    if there(&U.book) && (esc || dead || meeting || far(BOOK_SPOT, BOOK_REACH)) { close_book(); }
    if there(&U.chooser) && (esc || dead || meeting || far(CENTER, CALL_REACH) || super::S.lit.get() != 31 || super::S.cold.get()) { close_chooser(); }
}
