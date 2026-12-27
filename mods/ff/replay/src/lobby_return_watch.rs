//! After a round the host sees who is not back in the lobby yet and since when: those players hold up the start. Top left, where the
//! card of the settings changes sits; that one moves down below this card.
use crate::show;
use ff_base::prelude::*;

const AFTER: f32 = 2.0;
const LINES: usize = 8;

struct Missing { id: i32, name: String, since: f32 }
struct State { missing: RefCell<Vec<Missing>>, next: Cell<f32>, root: Held<GameObject>, card: Held<RectTransform>, text: Held<TextMeshProUGUI>, shown: RefCell<String> }
static S: MainCell<State> = MainCell::new(State {
    missing: RefCell::new(Vec::new()), next: Cell::new(0.0), root: Held::new(GameObject::NULL), card: Held::new(RectTransform::NULL), text: Held::new(TextMeshProUGUI::NULL), shown: RefCell::new(String::new()),
});

/// Space the card takes at the top left, 0 while it is hidden.
pub fn height() -> f32 { if S.root.get().alive() && engine::active_self(S.root.get()) { S.card.get().rect().height + 12.0 } else { 0.0 } }

pub fn tick() {
    let now = engine::real_time();
    if now < S.next.get() { return; }
    S.next.set(now + 0.5);
    if let Err(e) = guard(|| look(now)) { warning!("[LobbyReturnWatch] tick failed: {e}"); S.next.set(now + 5.0); }
}
fn look(now: f32) {
    let client = now::client().filter(|_| now::am_host() && now::lobby() && !now::ship());
    let Some(client) = client else { S.missing.borrow_mut().clear(); return draw(String::new()) };
    let away: Vec<(i32, String)> = client.allClients().iter()
        .filter(|c| !c.is_null() && c.Id() != client.ClientId() && (!c.InScene() || !c.Character().alive()))
        .map(|c| (c.Id(), c.PlayerName().to_string())).collect();
    update(&mut S.missing.borrow_mut(), away, now);
    let l = S.missing.borrow();
    let body = body(&l, now, |n| trf("uts.settingsfeed.more", &[&n]));
    drop(l);
    draw(body);
}
/// Who is back leaves the list, who is new gets its time: the list stays sorted by the time.
fn update(l: &mut Vec<Missing>, away: Vec<(i32, String)>, now: f32) {
    l.retain(|m| away.iter().any(|a| a.0 == m.id));
    for (id, name) in away {
        let i = l.iter().position(|m| m.id == id).unwrap_or_else(|| { l.push(Missing { id, name: format!("#{id}"), since: now }); l.len() - 1 });
        if !name.trim().is_empty() { l[i].name = name; }
    }
}
fn body(l: &[Missing], now: f32, more: impl Fn(usize) -> String) -> String {
    let late: Vec<_> = l.iter().filter(|m| now - m.since >= AFTER).collect();
    let mut lines: Vec<String> = late.iter().take(LINES).map(|m| {
        let s = (now - m.since) as u32;
        format!("{}<pos=78%><color=#8C9AAD>{}:{:02}</color>", m.name.replace(['<', '>'], ""), s / 60, s % 60)
    }).collect();
    if late.len() > LINES { lines.push(format!("<color=#8C9AAD>{}</color>", more(late.len() - LINES))); }
    lines.join("\n")
}
fn draw(body: String) {
    if body.is_empty() { show(S.root.get(), false); S.shown.borrow_mut().clear(); return; }
    if !S.root.get().alive() { build(); }
    show(S.root.get(), true);
    if *S.shown.borrow() != body { ui::set_text(S.text.get(), &body); S.shown.replace(body); }
}
fn build() {
    let root = ui::canvas("UTSLobbyReturnWatch", 7900, false);
    let card = ui::rounded(root, ui::BODY.alpha(0.88), ui::RADIUS_BOX + 4);
    let ring = ui::ring(card, ui::FRAME, ui::RADIUS_BOX + 4, 3);
    ui::stretch(ring);
    ring.add::<LayoutElement>().set_ignoreLayout(true);
    ui::place(card, ui::TOP_LEFT, v2(24.0, -250.0), v2(420.0, 0.0));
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

    let tab = ui::image(card, "TitleTab", ui::slant(), ui::AMBER);
    tab.set_type(Image_Type::Sliced);
    let h = tab.gameObject().add::<LayoutElement>();
    h.set_preferredHeight(34.0);
    h.set_minHeight(34.0);
    let title = ui::label(tab.gameObject(), &tr("uts.returnwatch.title"), 24.0, Color::WHITE, ui::FILL, Vector2::ZERO, Vector2::ZERO, TextAlignmentOptions::Left);
    title.set_fontStyle(FontStyles::UpperCase);
    ui::offsets(title.gameObject(), v2(14.0, 0.0), v2(-70.0, 0.0));
    ui::heading(title);
    let text = ui::label(card, "", 20.0, Color::WHITE, ui::FILL, Vector2::ZERO, Vector2::ZERO, TextAlignmentOptions::TopLeft);
    text.set_enableWordWrapping(false);
    S.root.set(root);
    S.card.set(card.get::<RectTransform>());
    S.text.set(text);
    S.shown.borrow_mut().clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn who_is_missing() {
        let mut l = Vec::new();
        let more = |n| format!("+{n}");
        update(&mut l, vec![(1, "<b>Ann".into()), (2, " ".into())], 10.0);
        assert_eq!(body(&l, 11.9, more), "");
        assert_eq!(body(&l, 75.0, more), "bAnn<pos=78%><color=#8C9AAD>1:05</color>\n#2<pos=78%><color=#8C9AAD>1:05</color>");
        update(&mut l, vec![(3, "Cy".into()), (2, "Bob".into())], 20.0);
        assert_eq!(body(&l, 21.0, more), "Bob<pos=78%><color=#8C9AAD>0:11</color>");
        update(&mut l, (0..10).map(|i| (i, format!("p{i}"))).collect(), 30.0);
        let b = body(&l, 40.0, more);
        assert_eq!((b.lines().count(), b.lines().last()), (9, Some("<color=#8C9AAD>+2</color>")));
    }
}
