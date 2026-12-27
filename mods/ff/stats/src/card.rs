//! A see-through card on the edge of the screen: a slanted tab with the title, below it lines of text that give the height.
use ff_base::prelude::*;

const ALL: ui::Anchor = ui::FILL;
/// Returns the card and its text.
pub fn new(root: GameObject, corner: ui::Anchor, pos: Vector2, opacity: f32, tab_color: Color, title: &str, size: f32) -> (GameObject, TextMeshProUGUI) {
    let card = ui::rounded(root, Color { a: opacity, ..ui::BODY }, ui::RADIUS_BOX + 4);
    let ring = ui::ring(card, ui::FRAME, ui::RADIUS_BOX + 4, 3);
    ui::stretch(ring);
    ring.add::<LayoutElement>().set_ignoreLayout(true);
    ui::place(card, corner, pos, v2(560.0, 0.0));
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

    let tab = ui::image(card, "TitleTab", ui::slant(), tab_color);
    tab.set_type(Image_Type::Sliced);
    let tab = tab.gameObject();
    let height = tab.add::<LayoutElement>();
    height.set_preferredHeight(34.0);
    height.set_minHeight(34.0);
    let t = ui::label(tab, title, 24.0, Color::WHITE, ALL, Vector2::ZERO, Vector2::ZERO, TextAlignmentOptions::Left);
    t.set_fontStyle(FontStyles::UpperCase);
    ui::offsets(t.gameObject(), v2(14.0, 0.0), v2(-150.0, 0.0));
    ui::heading(t);
    (card, ui::label(card, "", size, Color::WHITE, ALL, Vector2::ZERO, Vector2::ZERO, TextAlignmentOptions::TopLeft))
}
