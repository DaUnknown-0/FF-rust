//! The window of the statistics in the lobby: table and page of a player, or the titles of the evening.
use crate::session_book::{percent, round, tenth, Row, Table, Title, LEFT, NEMESIS, OTHERS, TALKER};
use crate::session_stats::{self as stats, ON};
use crate::Held;
use ff_base::prelude::*;
use std::rc::Rc;

const NAME: &str = "stats";
struct State {
    root: Held<GameObject>,
    /// The table on screen.
    shown: RefCell<Option<Rc<Table>>>,
    selected: Cell<u8>, titles: Cell<bool>,
    /// Opened by the host for everybody at the end of the evening.
    ceremony: Cell<bool>,
}
static S: MainCell<State> = MainCell::new(State { root: Held::new(GameObject::NULL), shown: RefCell::new(None), selected: Cell::new(u8::MAX), titles: Cell::new(false), ceremony: Cell::new(false) });

on_load! {
    menu::add("uts.sessionstats", 30, available, || tr("uts.sessionstats.button"), ui::BLUE, toggle);
    menu::add("uts.replay", 40, ports::replay_button, || tr("uts.replay.button"), ui::TEAL, ports::open_replay);
    panels::register(NAME, close);
}
fn is_open() -> bool { !S.root.get().is_null() }
fn available() -> bool { now::in_lobby_screen() && now::client().is_some() && ON.bool() }

every_frame! { ESCAPE @8; { if !is_open() { return; } stay(); if Input::GetKeyDown(KeyCode::Escape) { close(); } } }
/// Four times a second.
pub fn tick() {
    if !is_open() { return; }
    if !now::in_lobby_screen() { return close(); }
    let new = stats::table().is_some_and(|t| !S.shown.borrow().as_ref().is_some_and(|s| Rc::ptr_eq(s, &t)));
    if new { rebuild(); }
}
pub fn close() {
    S.ceremony.set(false);
    let root = S.root.take();
    if root.alive() { UObject::Destroy(root); }
    if !root.is_null() { panels::closed(); }
}
fn toggle() {
    if is_open() { return close(); }
    panels::close_others(NAME);
    stats::request();
    open();
}
/// The titles for everybody. Guests do not ask for the table: the host sends a new one right behind the message.
pub fn open_ceremony() {
    if !now::in_lobby_screen() { return; }
    ports::close_replay();
    show(|| { S.titles.set(true); S.ceremony.set(true); if now::am_host() { stats::request(); } });
    info!("[SessionStats] end-of-evening titles opened.");
}
fn open_for(player: u8) { if available() { show(|| { S.selected.set(player); S.titles.set(false); stats::request(); }); } }
fn show(prepare: impl FnOnce()) { panels::close_others(NAME); close(); prepare(); open(); }
fn rebuild() { let keep = S.ceremony.get(); close(); S.ceremony.set(keep); open(); }
/// Makes a name in the list of a shield clickable: it opens the page of the player.
pub fn link_name(row: GameObject, top_left: Vector2, size: Vector2, player: u8) {
    if available() { ui::clickable(ui::field_in(row, top_left, size, Color::CLEAR, ui::RADIUS_BOX), move || open_for(player)); }
}

// ---------------------------------------------------------------------------------------------- the window

const W: f32 = 1540.0;
const H: f32 = 900.0;
const TOP: f32 = -128.0;
const LEFT_EDGE: f32 = 34.0;
const FOOTER: f32 = 90.0;
const GREY: Color = Color::rgb(0.45, 0.45, 0.5);
const GONE: Color = Color::rgb(0.5, 0.5, 0.55);
const EMPTY: Color = Color::new(1.0, 1.0, 1.0, 0.08);
const GOLD: Color = Color::rgb(1.0, 0.82, 0.3);
const ENDS: [(&str, Color); 6] = [
    ("survived", Color::rgb(0.35, 0.8, 0.45)), ("killed", Color::rgb(0.9, 0.3, 0.3)), ("voted", Color::rgb(0.95, 0.7, 0.25)),
    ("guessed", Color::rgb(0.7, 0.45, 0.95)), ("other", Color::rgb(0.4, 0.6, 0.85)), ("self", Color::rgb(0.55, 0.55, 0.6)),
];
const TEAMS: [(&str, Color); 3] = [("crew", Color::rgb(0.55, 0.85, 1.0)), ("imp", Color::rgb(1.0, 0.35, 0.35)), ("neutral", Color::rgb(0.75, 0.75, 0.8))];
/// Key, x and width of the columns.
const COLUMNS: [(&str, f32, f32); 6] = [("player", 16.0, 260.0), ("rounds", 280.0, 75.0), ("wins", 360.0, 75.0), ("meetings", 440.0, 110.0), ("survived", 555.0, 115.0), ("kills", 675.0, 60.0)];
const CAPS: FontStyles = FontStyles(FontStyles::Bold.0 | FontStyles::UpperCase.0);

fn t(key: &str) -> String { tr(&format!("uts.sessionstats.{key}")) }
fn tf(key: &str, args: &[&dyn std::fmt::Display]) -> String { trf(&format!("uts.sessionstats.{key}"), args) }
fn styled(l: TextMeshProUGUI, style: FontStyles) -> TextMeshProUGUI { l.set_fontStyle(style); l }
fn disc(parent: GameObject, x: f32, y: f32, size: f32, color: Color) -> Image { let i = ui::image(parent, "Dot", ui::circle(), color); ui::place(i.gameObject(), ui::TOP_LEFT, v2(x, y), v2(size, size)); i }

/// A player of the table: the one who is here, or the name the host has sent.
struct Who { name: String, color: Color, here: bool }
impl Who {
    fn of(id: u8, table: &Table) -> Who {
        // a name must not bring tags into the text
        let plain = |s: &str| s.replace(['<', '>'], "");
        if let Some(name) = table.row(id).and_then(|r| r.left.as_ref()) { return Who { name: plain(name), color: GONE, here: false }; }
        match now::player(id).filter(|p| id < LEFT && now::data(*p).is_some_and(|d| !d.Disconnected())) {
            Some(p) => Who { name: plain(&people::name(p)), color: now::color(p), here: true },
            None => Who { name: "?".into(), color: GREY, here: false },
        }
    }
    fn text_color(&self) -> Color { if self.here { Color::WHITE } else { GONE } }
    fn tagged(&self, me: bool) -> String { format!("{}{}{}", self.name, if me { format!(" {}", t("you_tag")) } else { String::new() }, if self.here { String::new() } else { format!(" {}", t("left_tag")) }) }
}

fn open() {
    let table = stats::table();
    S.shown.replace(table.clone());
    let root = ui::canvas("UTSSessionStatsUI", 9500, true);
    S.root.set(root);
    panels::track(root);
    ui::backdrop(root, close);
    if let Err(e) = guard(|| build(root, table.as_deref())) { error!("[SessionStats] panel failed: {e}"); close(); }
}
fn build(root: GameObject, table: Option<&Table>) {
    let ceremony = S.ceremony.get();
    let panel = ui::center_panel(root, v2(W, H));
    let y = ui::title_at(panel, &t(if ceremony { "ceremony_title" } else { "title" }), 16.0, 34.0, if ceremony { ui::AMBER } else { ui::TEAL });
    let table = table.filter(|t| t.complete());
    ui::subtitle(panel, &match table { None => t("waiting"), Some(x) if x.session_rounds == 0 => t("empty"), Some(x) => tf("subtitle", &[&x.session_rounds]) }, y - 6.0);
    if let Some(table) = table { content(panel, table, ceremony); }
    ui::close_button(panel, close);
}
fn content(panel: GameObject, table: &Table, ceremony: bool) {
    let mut rows: Vec<(&Row, Who)> = table.rows.iter().map(|r| (r, Who::of(r.id, table))).filter(|(r, w)| w.here || r.left.is_some()).collect();
    if rows.is_empty() { return; }
    rows.sort_by_cached_key(|(r, w)| (!w.here, -r.rounds, w.name.to_uppercase()));
    let me = now::me().map_or(u8::MAX, |p| p.PlayerId());
    let titles = S.titles.get();
    ui::button_at(panel, &t(if titles { "tab_stats" } else { "tab_titles" }), ui::TOP_RIGHT, v2(-ui::FRAME_W - 24.0, -ui::FRAME_W - 22.0), v2(260.0, 44.0), ui::TEAL, 0.0, || { S.titles.set(!S.titles.get()); rebuild(); });
    if titles {
        cards(panel, table, me);
        if !ceremony && now::am_host() && table.all_titles().next().is_some() {
            ui::button_at(panel, &t("ceremony_button"), [v2(1.0, 0.0); 3], v2(-ui::FRAME_W - 24.0, ui::FRAME_W + 16.0), v2(320.0, 48.0), ui::AMBER, 0.0, stats::send_ceremony);
        }
        return;
    }
    let at = |id: u8| rows.iter().position(|(r, _)| r.id == id);
    let selected = at(S.selected.get()).or_else(|| at(me)).unwrap_or(0);
    S.selected.set(rows[selected].0.id);
    list(panel, &rows, selected, me);
    let (r, w) = &rows[selected];
    page(panel, table, r, w, r.id == me);
}

fn cell(row: GameObject, text: &str, column: usize, size: f32, color: Color) -> TextMeshProUGUI {
    let (_, x, w) = COLUMNS[column];
    ui::label(row, text, size, color, [v2(0.0, 0.0), v2(0.0, 1.0), v2(0.0, 0.5)], v2(x, 0.0), v2(w, 0.0), if column == 0 { TextAlignmentOptions::Left } else { TextAlignmentOptions::Center })
}
fn list(panel: GameObject, rows: &[(&Row, Who)], selected: usize, me: u8) {
    const WIDTH: f32 = 750.0;
    let head = ui::field_in(panel, v2(LEFT_EDGE, TOP), v2(WIDTH, 30.0), Color::CLEAR, ui::RADIUS_BOX);
    for (i, c) in COLUMNS.iter().enumerate() { styled(cell(head, &t(&format!("col_{}", c.0)), i, 13.0, ui::MUTED), CAPS); }
    // the rows get lower before they leave the panel
    let space = H + TOP - 34.0 - FOOTER;
    let step = (space / rows.len() as f32).clamp(22.0, 40.0);
    let (height, font) = (step - 4.0, if step >= 34.0 { 1.0 } else { 0.82 });
    for (i, (r, w)) in rows.iter().take((space / step) as usize).enumerate() {
        let row = ui::field_in(panel, v2(LEFT_EDGE, TOP - 34.0 - i as f32 * step), v2(WIDTH, height), if i == selected { ui::FIELD_LIGHT } else { ui::FIELD }, ui::RADIUS_BOX);
        let id = r.id;
        ui::clickable(row, move || { S.selected.set(id); rebuild(); });
        if i == selected { ui::field_in(row, Vector2::ZERO, v2(5.0, height), ui::TEAL, 2); }
        let dot = (step - 10.0).min(18.0);
        disc(row, COLUMNS[0].1, -(height - dot) / 2.0, dot, w.color);
        let color = w.text_color();
        let name = styled(cell(row, &w.tagged(id == me), 0, 16.0 * font, if id == me { ui::BLUE } else { color }), FontStyles::Bold).rectTransform();
        name.set_anchoredPosition(name.anchoredPosition() + v2(26.0, 0.0));
        name.set_sizeDelta(name.sizeDelta() - v2(26.0, 0.0));
        let or_dash = |known: bool, text: String| if known { text } else { "-".into() };
        let played = r.rounds > 0;
        let texts = [r.rounds.to_string(), or_dash(played, format!("{}%", percent(r.wins, r.rounds))), or_dash(played, tenth(r.meetings)), or_dash(r.share >= 0.0, format!("{}%", round(r.share * 100.0))), r.kills.to_string()];
        for (i, text) in texts.iter().enumerate() { cell(row, text, i + 1, 15.0 * font, color); }
    }
}

/// The page of one player on the right.
fn page(panel: GameObject, table: &Table, r: &Row, w: &Who, me: bool) {
    const WIDTH: f32 = 680.0;
    let d = ui::field_in(panel, v2(820.0, TOP), v2(WIDTH, H + TOP - FOOTER), ui::FIELD, ui::RADIUS_BOX);
    disc(d, 18.0, -16.0, 26.0, w.color);
    styled(ui::text(d, &w.tagged(me), 22.0, Color::WHITE, v2(54.0, -12.0), v2(WIDTH - 70.0, 34.0)), FontStyles::Bold);
    ui::text(d, &tf("detail_summary", &[&r.rounds, &r.wins, &percent(r.wins, r.rounds)]), 15.0, ui::MUTED, v2(18.0, -50.0), v2(WIDTH - 36.0, 24.0));
    let mut y = -84.0;
    for (i, (team, color)) in TEAMS.iter().enumerate() {
        let (wins, rounds) = (r.team_wins[i], r.team_rounds[i]);
        ui::text(d, &tf("team_line", &[&t(&format!("team_{team}")), &wins, &rounds]), 14.0, if rounds > 0 { Color::WHITE } else { ui::MUTED }, v2(18.0, y), v2(300.0, 22.0));
        ui::field_in(d, v2(330.0, y - 6.0), v2(300.0, 10.0), EMPTY, 4);
        if rounds > 0 { ui::field_in(d, v2(330.0, y - 6.0), v2((300.0 * wins as f32 / rounds as f32).max(10.0), 10.0), *color, 4); }
        y -= 26.0;
    }
    let roles: Vec<_> = r.roles.iter().map(|(role, n)| format!("{role} x{n}")).collect();
    ui::text(d, &tf("roles", &[&if roles.is_empty() { "-".into() } else { roles.join(", ") }]), 14.0, Color::WHITE, v2(18.0, y - 4.0), v2(WIDTH - 36.0, 40.0));

    let opponents = |l: &[(u8, i32)]| l.iter().map(|(id, n)| if *id == OTHERS { (*n, GREY, t("others")) } else { let w = Who::of(*id, table); (*n, w.color, w.name) }).collect::<Vec<_>>();
    let ends: Vec<_> = ENDS.iter().zip(r.ends).filter(|x| x.1 > 0).map(|((key, color), n)| (n, *color, t(&format!("cat_{key}")))).collect();
    pie(d, "pie_deaths", &ends, v2(18.0, y - 56.0));
    pie(d, "pie_killedby", &opponents(&r.killed_by), v2(240.0, y - 56.0));
    pie(d, "pie_victims", &opponents(&r.victims), v2(462.0, y - 56.0));
}
fn pie(parent: GameObject, title: &str, slices: &[(i32, Color, String)], at: Vector2) {
    const SIZE: f32 = 150.0;
    styled(ui::text(parent, &t(title), 15.0, ui::TITLE, at, v2(200.0, 22.0)), CAPS);
    let full = |color| disc(parent, at.x + 25.0, at.y - 28.0, SIZE, color);
    let mut y = at.y - 36.0 - SIZE;
    let total: i32 = slices.iter().map(|s| s.0).sum();
    if total <= 0 {
        full(EMPTY);
        styled(ui::text(parent, &t("none"), 13.0, ui::MUTED, v2(at.x, y), v2(200.0, 20.0)), FontStyles::Italic);
        return;
    }
    // every slice reaches from the top to its end, the first one lies above the others
    let mut end = total;
    for s in slices.iter().rev() {
        let i = full(s.1);
        i.set_type(Image_Type::Filled);
        i.set_fillMethod(Image_FillMethod::Radial360);
        i.set_fillOrigin(2);
        i.set_fillClockwise(true);
        i.set_fillAmount(end as f32 / total as f32);
        end -= s.0;
    }
    for (n, color, text) in slices {
        disc(parent, at.x, y - 4.0, 12.0, *color);
        ui::text(parent, &format!("{text} {n}x ({}%)", percent(*n, total)), 13.0, Color::WHITE, v2(at.x + 18.0, y), v2(190.0, 20.0));
        y -= 20.0;
    }
}

// ---------------------------------------------------------------------------------------------- titles of the evening

/// Up to nine titles have three wide columns, then up to five, then the cards get lower.
fn grid(n: usize) -> (usize, f32, f32) {
    const GAP: f32 = 20.0;
    let columns = if n <= 9 { 3 } else { n.div_ceil(3).clamp(4, 5) };
    let rows = n.div_ceil(columns) as f32;
    let width = if columns == 3 { 470.0 } else { (W - 2.0 * LEFT_EDGE - (columns - 1) as f32 * GAP) / columns as f32 };
    // down to the button of the host
    (columns, width, ((H + TOP - 96.0 - (rows - 1.0) * GAP) / rows).min(200.0))
}
fn cards(panel: GameObject, table: &Table, me: u8) {
    let n = table.all_titles().count();
    if n == 0 { styled(ui::text(panel, &t("titles_none"), 16.0, ui::MUTED, v2(LEFT_EDGE, TOP), v2(W - 60.0, 30.0)), FontStyles::Italic); return; }
    let (columns, width, height) = grid(n);
    let low = height < 180.0;
    let step = if low { 26.0 } else { 32.0 };
    for (i, title) in table.all_titles().enumerate() {
        let at = v2(LEFT_EDGE + (i % columns) as f32 * (width + 20.0), TOP - (i / columns) as f32 * (height + 20.0));
        let card = ui::field_in(panel, at, v2(width, height), if title.holders.contains(&me) { ui::FIELD_LIGHT } else { ui::FIELD }, ui::RADIUS_BOX);
        let (name, value) = words(title);
        ui::fit(styled(ui::text(card, &name, 22.0, GOLD, v2(18.0, -14.0), v2(width - 36.0, 32.0)), CAPS), 14.0, 22.0);
        ui::text(card, &value, 14.0, ui::MUTED, v2(18.0, -50.0), v2(width - 36.0, 40.0));
        let holder = |id: u8, y: f32| {
            let w = Who::of(id, table);
            disc(card, 18.0, y - 2.0, 22.0, w.color);
            let name = if w.name == "?" { t("others") } else { w.tagged(false) };
            styled(ui::text(card, &name, 18.0, w.text_color(), v2(52.0, y), v2(width - 70.0, 28.0)), FontStyles::Bold);
        };
        let y = if low { -84.0 } else { -98.0 };
        match title.holders[..] {
            [killer, victim] if title.id == NEMESIS => {
                holder(killer, y);
                styled(ui::text(card, &t("nemesis_of"), 14.0, ui::MUTED, v2(52.0, y - step + 2.0), v2(width - 70.0, 22.0)), FontStyles::Italic);
                holder(victim, y - 2.0 * step + 8.0);
            }
            _ => for (i, id) in title.holders.iter().enumerate() { holder(*id, y - i as f32 * step); },
        }
    }
}
/// Heading and value of a title. One of another mod speaks this client's language when the mod is here, else the host's.
fn words(x: &Title) -> (String, String) {
    if !x.key.is_empty() {
        return (stats::title_name(&x.key).filter(|n| !n.is_empty()).unwrap_or_else(|| x.name.clone()), stats::title_value(&x.key, x.value).unwrap_or_else(|| x.text.clone()));
    }
    let value = if x.id == TALKER { tenth(x.value as f32 / 100.0) } else { x.value.to_string() };
    (t(&format!("title_{}_name", x.id)), tf(&format!("title_{}_value", x.id), &[&value]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cards_fit() {
        assert_eq!(grid(9), (3, 470.0, 200.0));
        assert_eq!(grid(11), (4, 353.0, 200.0));
        assert_eq!((grid(15).0, grid(15).2), (5, 200.0));
        assert_eq!(grid(18).2, 154.0);
    }
}
