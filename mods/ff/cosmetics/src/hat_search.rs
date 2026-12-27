//! A search field over the hat tab: only hats whose name or author contains the text stay, and they close up. Escape or
//! Enter leaves the field, an empty one shows everything again.
use crate::{hat_variants, ByPointer, Pointers};
use ff_base::prelude::*;

struct State {
    tab: Held<HatsTab>, field: Held<GameObject>, back: Held<SpriteRenderer>, label: Held<TextMeshPro>, white: Held<Sprite>,
    text: RefCell<String>, focused: Cell<bool>, since: Cell<f32>, painted: Cell<Option<(bool, bool)>>,
    /// The places before a search, and the titles of the packages with their state.
    homes: RefCell<ByPointer<Vector3>>, titles: RefCell<Vec<(Gc<GameObject>, bool)>>, bottom: Cell<f32>,
}
static S: MainCell<State> = MainCell::new(State {
    tab: Held::new(HatsTab::NULL), field: Held::new(GameObject::NULL), back: Held::new(SpriteRenderer::NULL), label: Held::new(TextMeshPro::NULL), white: Held::new(Sprite::NULL),
    text: RefCell::new(String::new()), focused: Cell::new(false), since: Cell::new(0.0), painted: Cell::new(None),
    homes: RefCell::new(ByPointer::with_hasher(Pointers)), titles: RefCell::new(Vec::new()), bottom: Cell::new(0.0),
});

patch! { OPEN = HatsTab::M_OnEnable, (this: HatsTab); postfix @LOW {
    S.tab.set(this);
    S.text.take();
    S.focused.set(false);
    S.bottom.set(this.scroller().ContentYBounds().max());
    *S.homes.borrow_mut() = this.ColorChips().iter().filter(|c| c.alive()).map(|c| (c.0 as usize, c.transform().localPosition())).collect();
    let list = this.scroller().Inner();
    *S.titles.borrow_mut() = (0..list.childCount()).map(|i| list.GetChild(i)).filter(|t| !t.get::<ColorChip>().alive() && t.get::<TextMeshPro>().alive()).map(|t| (Gc::new(t.gameObject()), t.gameObject().activeSelf())).collect();
    build(this);
} }
patch! { TICK = HatsTab::M_Update, (this: HatsTab); postfix { if this == S.tab.get() && S.field.get().alive() { tick(); } } }

fn build(tab: HatsTab) {
    if let Some(old) = S.field.take().live() { UObject::Destroy(old); }
    let Some(list) = tab.scroller().Hitbox().live() else { return };
    let b = list.bounds();
    let child = |name: &str| { let g = GameObject::named(name); g.set_layer(tab.gameObject().layer()); g };
    let field = child("UTS_HatSearch");
    field.transform().SetParent_Transform_Boolean(tab.transform(), true);
    field.transform().set_position(v3(b.center.x, b.center.y + b.extents.y + 0.32, list.transform().position().z - 2.0));
    field.transform().set_localScale(Vector3::ONE);
    let back = child("Back");
    back.transform().SetParent_Transform_Boolean(field.transform(), false);
    back.transform().set_localScale(v3((b.extents.x * 2.0 * 0.8).min(3.2), 0.42, 1.0));
    let r = back.add::<SpriteRenderer>();
    if !S.white.get().alive() { let s = Sprite::Create_Texture2D_Rect_Vector2_Single(ui::solid().texture(), Rect::new(0.0, 0.0, 1.0, 1.0), v2(0.5, 0.5), 1.0); keep(s); S.white.set(s); }
    r.set_sprite(S.white.get());
    back.add::<BoxCollider2D>().set_size(Vector2::ONE);
    let text = child("Text");
    text.transform().SetParent_Transform_Boolean(field.transform(), false);
    text.transform().set_localPosition(v3(0.0, 0.0, -0.1));
    let t = text.add::<TextMeshPro>();
    t.set_fontSize(2.2);
    t.set_alignment(TextAlignmentOptions::Center);
    t.set_enableWordWrapping(false);
    t.rectTransform().set_sizeDelta(v2(3.1, 0.4));
    S.field.set(field);
    S.back.set(r);
    S.label.set(t);
    S.painted.set(None);
    paint();
}
fn paint() {
    let focused = S.focused.get();
    let caret = focused && (engine::time() - S.since.get()) % 1.0 < 0.55;
    if S.painted.replace(Some((focused, caret))) == Some((focused, caret)) { return; }
    let text = S.text.borrow().clone();
    S.label.get().set_text(if text.is_empty() && !focused { "<color=#9a9aa8>Search hats...</color>".into() } else { text + if caret { "|" } else { " " } });
    S.back.get().set_color(if focused { Color::new(0.18, 0.18, 0.26, 0.95) } else { Color::new(0.12, 0.12, 0.16, 0.9) });
}
fn tick() {
    if hat_variants::window_open() { return; }
    if Input::GetMouseButtonDown(0) {
        let over = Camera(engine::main_camera().0).live().is_some_and(|c| { let p = c.ScreenToWorldPoint(Input::mousePosition()); let b = S.back.get().bounds(); (p.x - b.center.x).abs() <= b.extents.x && (p.y - b.center.y).abs() <= b.extents.y });
        if S.focused.replace(over) != over { S.since.set(engine::time()); }
    }
    if S.focused.get() {
        let old = S.text.borrow().clone();
        let (new, done) = typed(&old, &Input::inputString().to_string());
        if done || Input::GetKeyDown(KeyCode::Escape) { S.focused.set(false); }
        if new != old { *S.text.borrow_mut() = new; S.painted.set(None); filter(); }
    }
    paint();
}
/// The text after these key presses, and whether Enter was among them.
fn typed(old: &str, keys: &str) -> (String, bool) {
    let (mut s, mut done) = (old.to_string(), false);
    for c in keys.chars() {
        match c { '\u{8}' => { s.pop(); } '\n' | '\r' => done = true, c if !c.is_control() && s.chars().count() < 24 => s.push(c), _ => {} }
    }
    (s, done)
}
fn filter() {
    let Some(tab) = S.tab.get().live() else { return };
    let want = S.text.borrow().trim().to_lowercase();
    let all = want.is_empty();
    hat_variants::search_changed(!all);
    for (t, on) in S.titles.borrow().iter() { if t.alive() { t.SetActive(all && *on); } }
    let mut n = 0;
    let per_row = tab.NumPerRow().max(1);
    for chip in tab.ColorChips().copy() {
        if !chip.alive() { continue; }
        let show = if all { !hat_variants::hidden(chip) } else { matches(chip, &want) };
        chip.gameObject().SetActive(show);
        if !show { continue; }
        if all { if let Some(at) = S.homes.borrow().get(&(chip.0 as usize)) { chip.transform().set_localPosition(*at); } continue; }
        let column = (n % per_row) as f32 / (per_row as f32 - 1.0);
        let x = tab.XRange();
        chip.transform().set_localPosition(v3(x.min() + (x.max() - x.min()) * column.clamp(0.0, 1.0), tab.YStart() - (n / per_row) as f32 * 1.5 * tab.YOffset(), -1.0));
        n += 1;
    }
    tab.scroller().ContentYBounds().set_max(if all { S.bottom.get() } else { (-(tab.YStart() - ((n - 1) / per_row) as f32 * 1.5 * tab.YOffset() - 2.5)).max(0.0) });
    tab.scroller().ScrollToTop();
}
/// The Other Roles writes "name, by author" under its chips.
fn matches(chip: ColorChip, want: &str) -> bool {
    let has = |s: Str| s.to_string().to_lowercase().contains(want);
    let hat = chip.Tag().cast::<HatData>();
    hat.alive() && has(hat.name())
        || chip.all_in_children::<TextMeshPro>(true).iter().any(|t| t.alive() && !t.gameObject().name().is(hat_variants::BADGE) && has(t.text()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys() {
        assert_eq!(typed("ab", "c\u{8}\u{8}d"), ("ad".into(), false));
        assert_eq!(typed("", "\u{8}x\r"), ("x".into(), true));
        assert_eq!(typed(&"a".repeat(24), "b").0.len(), 24);
        assert_eq!(typed("ü", "\u{8}").0, "");
    }
}
