//! A changed option of The Other Roles would come as a popup of the game, one after another and without its role. It becomes a line in
//! a card on the left: name, old value, new value. Clicks on the same option share a line.
use crate::options::{self, strip_tags, All};
use ff_base::prelude::*;

/// Popup texts from this number on are options: the number is the id.
const FIRST: i32 = 6000;
const LINES: usize = 5;
const SECONDS: f32 = 8.0;
struct Line { id: i32, label: String, old: String, new: String, until: f32 }
struct Card { root: Gc<GameObject>, place: Gc<RectTransform>, text: Gc<TextMeshProUGUI> }
struct State { lines: RefCell<Vec<Line>>, card: RefCell<Option<Card>>, shown: Cell<bool> }
static S: MainCell<State> = MainCell::new(State { lines: RefCell::new(Vec::new()), card: RefCell::new(None), shown: Cell::new(false) });

/// "Role · Option" with the colours of both. The role is left out when the option names it.
pub fn label(all: &All, i: usize) -> String {
    let name = one_line(all.list[i].name());
    let top = all.root(i);
    if top == i { return name; }
    let above = one_line(all.list[top].name());
    let role = strip_tags(&above).trim().to_lowercase();
    if role.is_empty() || strip_tags(&name).to_lowercase().contains(&role) { return name; }
    format!("{above} <color=#8C9AAD>{}</color> {name}", symbol("·", "/"))
}
fn one_line(name: &str) -> String {
    let n = name.split('\n').map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    if strip_tags(&n).trim().starts_with("- ") { n.replacen("- ", "", 1).trim().to_string() } else { n }
}
/// `other` when the font of the game does not have the letter.
pub fn symbol(s: &'static str, other: &'static str) -> &'static str { if ui::fonts().0.is_some_and(|f| f.HasCharacters(s)) { s } else { other } }

patch! { POPUP = NotificationPopper::M_AddSettingsChangeMessage, (this: NotificationPopper, key: StringNames, value: Str, play: bool, role: RoleTypes); prefix { if add(key.0 - FIRST, value) { Skip } else { Run } } }
/// False: not one of ours. The option still has its old value.
fn add(id: i32, value: Str) -> bool {
    if id < 0 { return false; }
    let all = options::all();
    let Some(i) = all.find(id) else { return false };
    let o = &all.list[i];
    let raw = |n: i32| options::raw_value(&o.opt, n).unwrap_or_else(|| "?".into());
    let mut new = if value.is_null() { "?".into() } else { value.to_string() };
    let switch = all.values(i).switch;
    if switch { if let Some(n) = (0..2).find(|n| raw(*n) == new) { new = options::switch_text(n == 1); } }
    let old = { let mut l = S.lines.borrow_mut(); l.iter().position(|l| l.id == id).map(|at| l.remove(at).old) };
    let old = old.unwrap_or_else(|| { let s = o.selection(); if switch { options::switch_text(s == 1) } else { raw(s) } });
    // clicked back to where it was: nothing has changed
    if new != old { S.lines.borrow_mut().insert(0, Line { id, label: label(&all, i), old, new, until: engine::real_time() + SECONDS }); }
    render();
    true
}
every_frame! { TICK @16; {
    if S.lines.borrow().is_empty() && !S.shown.get() { return; }
    let t = engine::real_time();
    if now::lobby() { S.lines.borrow_mut().retain(|l| l.until > t); } else { S.lines.borrow_mut().clear(); }
    render();
} }
fn render() {
    let lines = S.lines.borrow();
    let mut card = S.card.borrow_mut();
    if lines.is_empty() {
        if S.shown.replace(false) { if let Some(r) = card.as_ref().and_then(|c| c.root.live()) { r.SetActive(false); } }
        return;
    }
    if !card.as_ref().is_some_and(|c| c.root.alive()) { *card = Some(build()); S.shown.set(true); }
    let c = card.as_ref().unwrap();
    if !S.shown.replace(true) { c.root.SetActive(true); }
    c.place.set_anchoredPosition(v2(24.0, -250.0 - ports::return_card_height()));
    let arrow = symbol("→", "->");
    let mut text: Vec<String> = lines.iter().take(LINES).map(|l| format!("{}: <color=#8C9AAD>{}</color> {arrow} <color=#9EFFA1>{}</color>", l.label, l.old, l.new)).collect();
    if lines.len() > LINES { text.push(format!("<color=#8C9AAD>{}</color>", trf("uts.settingsfeed.more", &[&(lines.len() - LINES)]))); }
    ui::set_text(*c.text, &text.join("\n"));
}
fn build() -> Card {
    let root = ui::canvas("UTSSettingsChangeFeed", 7900, false);
    let card = ui::rounded(root, ui::BODY.alpha(0.88), ui::RADIUS_BOX + 4);
    card.set_name("Bg");
    let ring = ui::ring(card, ui::FRAME, ui::RADIUS_BOX + 4, 3);
    ui::stretch(ring);
    ring.add::<LayoutElement>().set_ignoreLayout(true);
    let place = ui::place(card, ui::TOP_LEFT, v2(24.0, -250.0), v2(600.0, 0.0));
    card.add::<ContentSizeFitter>().set_verticalFit(ContentSizeFitter_FitMode::PreferredSize);
    let l = card.add::<VerticalLayoutGroup>();
    let pad = RectOffset::new();
    pad.set_left(16);
    pad.set_right(16);
    pad.set_top(12);
    pad.set_bottom(12);
    l.set_padding(pad);
    l.set_spacing(6.0);
    l.set_childControlHeight(true);
    l.set_childControlWidth(true);
    l.set_childForceExpandHeight(false);

    let tab = ui::image(card, "TitleTab", ui::slant(), ui::TEAL);
    tab.set_type(Image_Type::Sliced);
    let tab = tab.gameObject();
    let height = tab.add::<LayoutElement>();
    height.set_preferredHeight(34.0);
    height.set_minHeight(34.0);
    let title = ui::label(tab, &tr("uts.settingsfeed.title"), 24.0, Color::WHITE, ui::FILL, Vector2::ZERO, Vector2::ZERO, TextAlignmentOptions::Left);
    title.set_fontStyle(FontStyles::UpperCase);
    ui::offsets(title.gameObject(), v2(14.0, 0.0), v2(-150.0, 0.0));
    ui::heading(title);
    let text = ui::label(card, "", 19.0, Color::WHITE, ui::FILL, Vector2::ZERO, Vector2::ZERO, TextAlignmentOptions::TopLeft);
    Card { root: Gc::new(root), place: Gc::new(place), text: Gc::new(text) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn names() {
        assert_eq!(super::one_line("- <color=#FF0000FF>Max Amount \n Of Roles</color>"), "<color=#FF0000FF>Max Amount Of Roles</color>");
        assert_eq!(super::one_line("<color=#FF0000FF>- Speed</color>"), "<color=#FF0000FF>Speed</color>");
        assert_eq!(super::one_line("Max - Min"), "Max - Min");
    }
}
