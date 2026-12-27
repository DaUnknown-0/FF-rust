//! Variants of a hat share one place in the hat tab: the one that is worn, else the first, with a "+N" on it. A click opens a
//! window with all of them. Mods name the groups with `UsefulTORStuff.HatVariants.SetGroup(hat, group, label)`.
//!
//! The tab is built by The Other Roles. This runs after it and after `startup_hats`, before `hat_search`, which takes the grouped
//! places for the normal ones. When the grid is not the one of The Other Roles, or with a controller, the tab stays as it is.
use crate::startup_hats::{package_of, preview_of};
use ff_base::prelude::*;
use std::{collections::HashMap, rc::Rc};
use TextAlignmentOptions as Align;

pub const BADGE: &str = "UTS_VariantBadge";
struct Entry { group: String, label: Option<String> }
struct Variant { chip: Gc<ColorChip>, hat: Gc<HatData>, label: String }
struct Group { name: String, all: Vec<Variant>, shown: Cell<usize>, slot: Cell<Vector3>, badge: Gc<TextMeshPro> }
struct State { entries: RefCell<Option<HashMap<String, Entry>>>, tab: Held<HatsTab>, groups: RefCell<Vec<Rc<Group>>>, searching: Cell<bool>, warned: Cell<bool>, window: Held<GameObject>, escape: Cell<i32> }
static S: MainCell<State> = MainCell::new(State { entries: RefCell::new(None), tab: Held::new(HatsTab::NULL), groups: RefCell::new(Vec::new()), searching: Cell::new(false), warned: Cell::new(false), window: Held::new(GameObject::NULL), escape: Cell::new(-1) });

/// Puts a hat (its product id) into a group; `label` is its name in the window, "" for the name of the hat. No group: takes it out.
/// Seen the next time the tab opens.
pub fn set_group(hat: &str, group: &str, label: &str) {
    if hat.is_empty() { return; }
    let mut e = S.entries.borrow_mut();
    let e = e.get_or_insert_default();
    match clean(group) { Some(group) => { e.insert(hat.into(), Entry { group, label: clean(label) }); } None => { e.remove(hat); } }
}
fn clean(s: &str) -> Option<String> {
    let s: String = s.trim().chars().take(40).collect();
    (!s.is_empty() && !s.contains(|c: char| c.is_control() || c == '<')).then_some(s)
}

fn groups() -> Vec<Rc<Group>> { S.groups.borrow().clone() }
fn group_of(chip: ColorChip) -> Option<(Rc<Group>, usize)> { S.groups.borrow().iter().find_map(|g| Some((g.clone(), g.all.iter().position(|v| v.chip.get().same(chip))?))) }
/// A variant that is out of sight while nothing is searched.
pub fn hidden(chip: ColorChip) -> bool { !S.searching.get() && group_of(chip).is_some_and(|(g, i)| i != g.shown.get()) }
/// The text of the search has changed. While there is one, every variant stands for itself.
pub fn search_changed(on: bool) {
    let g = groups();
    if !g.is_empty() { close(); }
    S.searching.set(on);
    if !on { follow_worn(); }
    for g in g { if g.badge.alive() { g.badge.gameObject().SetActive(!on); } }
}
pub fn window_open() -> bool { S.window.get().alive() }
fn worn() -> Str { DataManager::Player().some().and_then(|p| p.Customization().some()).map_or(Str::NULL, |c| c.Hat()) }

patch! { BUILD = HatsTab::M_OnEnable, (this: HatsTab); postfix {
    S.tab.set(this);
    S.groups.take();
    S.searching.set(false);
    if let Err(e) = guard(|| layout(this)) { S.groups.take(); warning!("[UTS/HatVariants] layout failed: {e}"); }
} }

/// One package in the grid of The Other Roles (CreateHatPackage): `y` of its title and how many hats it shows.
#[derive(Clone, Copy)]
struct Grid { per_row: usize, step: f32, titled: bool }
impl Grid {
    fn title(&self) -> f32 { if self.titled { 0.8 * self.step } else { 0.0 } }
    /// The hats of the game stand closer than those with a caption.
    fn row(&self, own: bool) -> f32 { (if own { 1.0 } else { 1.5 }) * self.step }
    /// Column as 0..1 and height of hat `i`.
    fn place(&self, y: f32, i: usize, own: bool) -> (f32, f32) { ((i % self.per_row) as f32 / (self.per_row as f32 - 1.0), y - self.title() - (i / self.per_row) as f32 * self.row(own)) }
    /// `y` of the next package.
    fn next(&self, y: f32, count: usize, own: bool) -> f32 { y - self.title() - ((count.max(1) - 1) / self.per_row) as f32 * self.row(own) - 1.75 }
}
/// The places of equal keys (package and group), when there are at least two.
fn together<K: PartialEq>(keys: &[Option<K>]) -> Vec<Vec<usize>> {
    let mut all: Vec<Vec<usize>> = Vec::new();
    for (i, key) in keys.iter().enumerate().filter(|k| k.1.is_some()) { match all.iter_mut().find(|g| keys[g[0]] == *key) { Some(g) => g.push(i), None => all.push(vec![i]) } }
    all.retain(|g| g.len() > 1);
    all
}
fn layout(tab: HatsTab) {
    if S.entries.borrow().as_ref().is_none_or(|e| e.is_empty()) || tab.ColorChips().is_null() || !tab.scroller().alive() || ActiveInputManager::currentControlType() != ActiveInputManager_InputType::Keyboard { return; }
    let mut chips = Vec::new();
    for c in tab.ColorChips().copy() {
        let hat = if c.alive() { c.Tag().cast::<HatData>() } else { HatData::NULL };
        if !hat.alive() { return; } // not the tab of The Other Roles
        chips.push((c, hat, package_of(hat)));
    }
    let entries = S.entries.borrow();
    let entry: Vec<Option<&Entry>> = chips.iter().map(|c| entries.as_ref()?.get(&c.1.ProductId().to_string())).collect();
    let worn = worn().to_string();
    let found: Vec<Group> = together(&entry.iter().zip(&chips).map(|(e, c)| Some((c.2.as_str(), e.as_ref()?.group.as_str()))).collect::<Vec<_>>()).into_iter().map(|all| Group {
        name: entry[all[0]].map_or(String::new(), |e| e.group.clone()), shown: Cell::new(all.iter().position(|i| chips[*i].1.ProductId().is(&worn)).unwrap_or(0)), slot: Cell::new(Vector3::ZERO), badge: Gc::default(),
        all: all.iter().map(|i| { let (chip, hat, _) = &chips[*i]; Variant { chip: Gc::new(*chip), hat: Gc::new(*hat), label: entry[*i].and_then(|e| e.label.clone()).unwrap_or_else(|| hat.name().to_string()) } }).collect(),
    }).collect();
    if found.is_empty() { return; }
    let hidden = |c: ColorChip| found.iter().any(|g| g.all.iter().enumerate().any(|(i, v)| i != g.shown.get() && v.chip.get().same(c)));

    // the titles of the packages lie between the chips at x 2.25
    let list = tab.scroller().Inner();
    let titles: Vec<Transform> = (0..list.childCount()).map(|i| list.GetChild(i)).filter(|t| !t.get::<ColorChip>().alive() && t.get::<TextMeshPro>().alive() && (t.localPosition().x - 2.25).abs() < 0.05).collect();
    // the grid once as it was built and once without the hidden variants
    let grid = Grid { per_row: tab.NumPerRow().max(2) as usize, step: tab.YOffset(), titled: !titles.is_empty() };
    let (mut old, mut new, mut from) = (tab.YStart(), tab.YStart(), 0);
    let mut moves: Vec<(Transform, Vector3)> = Vec::new();
    while from < chips.len() {
        let package = &chips[from].2;
        let to = from + chips[from..].iter().take_while(|c| c.2 == *package).count();
        let own = package.is_empty();
        for t in &titles { let at = t.localPosition(); if (at.y - old).abs() < 0.01 { moves.push((*t, v3(at.x, new, at.z))); } }
        let mut shown = 0;
        for (i, (chip, ..)) in chips[from..to].iter().enumerate() {
            let (x, y) = grid.place(old, i, own);
            let at = chip.transform().localPosition();
            if (at.x - tab.XRange().Lerp(x)).abs() > 0.01 || (at.y - y).abs() > 0.01 {
                if !S.warned.replace(true) { warning!("[UTS/HatVariants] hats tab layout differs from TOR's grid, variants are not grouped."); }
                return;
            }
            if hidden(*chip) { continue; }
            let (x, y) = grid.place(new, shown, own);
            moves.push((chip.transform(), v3(tab.XRange().Lerp(x), y, at.z)));
            shown += 1;
        }
        (old, new) = (grid.next(old, to - from, own), grid.next(new, shown, own));
        from = to;
    }
    for (t, at) in moves { t.set_localPosition(at); }
    let mut done = Vec::new();
    for mut g in found {
        let shown = *g.all[g.shown.get()].chip;
        g.slot.set(shown.transform().localPosition());
        for v in &g.all {
            let chip = *v.chip;
            if !chip.same(shown) { chip.transform().set_localPosition(g.slot.get()); chip.gameObject().SetActive(false); }
            if !chip.Button().alive() || chip.Button().OnClick().is_null() { continue; }
            let click = UnityEvent(chip.Button().OnClick().0);
            click.RemoveAllListeners();
            let kept = Gc::new(chip);
            click.AddListener(unity_action(move || clicked(*kept)));
        }
        g.badge = Gc::new(badge(shown, g.all.len() - 1));
        done.push(Rc::new(g));
    }
    *S.groups.borrow_mut() = done;
    tab.scroller().ContentYBounds().set_max(-(new + 4.1));
}
/// A copy of the caption that The Other Roles puts under a chip: it has the font and the mask of the list.
fn badge(chip: ColorChip, more: usize) -> TextMeshPro {
    let t = chip.transform();
    let Some(source) = (0..t.childCount()).find_map(|i| t.GetChild(i).get::<TextMeshPro>().live()) else { return TextMeshPro::NULL };
    let b = instantiate(source, t);
    b.gameObject().set_name(BADGE);
    if let Some(t) = b.get::<TextTranslatorTMP>().live() { UObject::DestroyImmediate(t); }
    b.transform().set_localPosition(v3(0.36, 0.36, -1.5));
    b.transform().set_localScale(Vector3::ONE * 0.8);
    b.set_alignment(Align::Center);
    b.set_enableAutoSizing(false);
    b.set_enableWordWrapping(false);
    let text = format!("<b><color=#FFD84A>+{more}</color></b>");
    b.set_text(&text);
    b.set_outlineWidth(0.25);
    b.set_outlineColor(Color::BLACK.into());
    // something that starts with the copy may set its text again (The Other Roles does the same with its captions)
    let kept = Gc::new(b);
    task::spawn(async move { task::lerp(0.1, |_| if kept.alive() && !kept.text().is(&text) { kept.set_text(&text); }).await; });
    b
}
/// The worn hat has changed, on whatever way: its group shows it.
fn follow_worn() {
    let worn = worn().to_string();
    for g in groups() { if let Some(i) = g.all.iter().position(|v| v.hat.ProductId().is(&worn)) { show(&g, i); } }
}
fn show(g: &Group, i: usize) {
    let (old, new) = (*g.all[g.shown.replace(i)].chip, *g.all[i].chip);
    if old.same(new) || !old.alive() || !new.alive() { return; }
    if !S.searching.get() { new.transform().set_localPosition(g.slot.get()); old.gameObject().SetActive(false); new.gameObject().SetActive(true); }
    if g.badge.alive() {
        let t = g.badge.transform();
        let at = t.localPosition();
        t.SetParent_Transform_Boolean(new.transform(), false);
        t.set_localPosition(at);
    }
}
fn equip(hat: HatData) { if let Some(t) = S.tab.get().live() { if hat.alive() { t.SelectHat(hat); } t.ClickEquip(); } }
fn clicked(chip: ColorChip) {
    if !S.tab.get().alive() || !chip.alive() { return; }
    match group_of(chip) { Some((g, _)) if !S.searching.get() => open(&g), _ => equip(chip.Tag().cast()) }
}

// ---------------------------------------------------------------------------------------------- the window

fn close() { if let Some(w) = S.window.take().live() { UObject::Destroy(w); } }
fn open(g: &Group) {
    close();
    let (tile, gap, pad, head) = (v2(200.0, 240.0), 18.0, 40.0, 104.0);
    let columns = g.all.len().min(4);
    let rows = g.all.len().div_ceil(columns);
    let width = columns as f32 * (tile.x + gap) - gap;
    let size = v2((width + 2.0 * pad).max(480.0), head + rows as f32 * (tile.y + gap) - gap + pad);
    let root = ui::canvas("UTS_HatVariants", 620, true);
    S.window.set(root);
    ui::backdrop(root, close).get::<Image>().set_color(Color::new(0.0, 0.0, 0.0, 0.45));
    let panel = ui::center_panel(root, size);
    let title = ui_game::text(panel, &g.name, ui_game::BROOK, 42.0, Color::WHITE, Align::Left);
    title.set_fontStyle(FontStyles::UpperCase);
    shrink(title, 20.0, 42.0);
    ui::place(title.gameObject(), ui::TOP_LEFT, v2(pad, -26.0), v2(size.x - 2.0 * pad - 70.0, 56.0));
    let x = ui_game::close(panel, close).get::<RectTransform>();
    x.set_anchoredPosition(v2(-34.0, -34.0));
    x.set_sizeDelta(v2(56.0, 56.0));
    let worn = worn().to_string();
    for (i, v) in g.all.iter().enumerate() {
        let at = v2((size.x - width) / 2.0 + (i % columns) as f32 * (tile.x + gap), -(head + (i / columns) as f32 * (tile.y + gap)));
        let button = v.chip.live().map(|c| c.Button());
        variant(panel, at, tile, v, v.hat.ProductId().is(&worn), button.is_some_and(|b| !b.alive() || !b.enabled()));
    }
}
fn shrink(t: TextMeshProUGUI, min: f32, max: f32) { t.set_enableAutoSizing(true); t.set_fontSizeMin(min); t.set_fontSizeMax(max); }
/// `locked`: another mod has switched the button of the chip off.
fn variant(panel: GameObject, at: Vector2, size: Vector2, v: &Variant, worn: bool, locked: bool) {
    let frame = ui_game::sprite("BUTTON-CheckboxInactive");
    let game = frame.alive();
    let (color, sprite) = if game { (if worn { ui::GOOD } else { Color::WHITE }, frame) } else { (if worn { ui::FIELD_LIGHT } else { ui::FIELD }, ui::rounded_sprite(ui::RADIUS_BOX)) };
    let i = ui::image(panel, "Variant", sprite, color);
    i.set_type(Image_Type::Sliced);
    i.set_pixelsPerUnitMultiplier(if game { 2.2 } else { 1.0 });
    i.set_raycastTarget(true);
    let tile = i.gameObject();
    ui::place(tile, ui::TOP_LEFT, at, size);
    if let Some(s) = preview_of(*v.hat) {
        let p = ui::image(tile, "Preview", s, if locked { ui_game::DIMMED } else { Color::WHITE });
        p.set_preserveAspect(true);
        ui::offsets(p.gameObject(), v2(16.0, 54.0), v2(-16.0, -14.0));
    }
    let name = ui_game::text(tile, &v.label, ui_game::BARLOW_SEMI, 24.0, if locked { ui_game::DIMMED } else if worn { ui::GOOD } else { Color::WHITE }, Align::Center);
    shrink(name, 12.0, 24.0);
    ui::place(name.gameObject(), [v2(0.0, 0.0), v2(1.0, 0.0), v2(0.5, 0.0)], v2(0.0, 10.0), v2(-24.0, 40.0));
    if locked { return; }
    let hat = v.hat.clone();
    // like a click in the tab, so that every other mod can still say no
    ui::hover(tile, ui::RADIUS_BOX, move || { close(); if S.tab.get().alive() && hat.alive() { equip(*hat); if hat.ProductId().is(&worn_now()) { follow_worn(); } } });
}
fn worn_now() -> String { worn().to_string() }

// Escape closes this window and not the wardrobe under it with the same key press.
fn escape() -> bool {
    let frame = engine::frame_count();
    if !(window_open() || S.escape.get() == frame) || !Input::GetKeyDown(KeyCode::Escape) { return false; }
    S.escape.set(frame);
    close();
    true
}
patch! { TICK = HatsTab::M_Update, (this: HatsTab); postfix { if window_open() && this == S.tab.get() { escape(); } } }
patch! { WARDROBE = PlayerCustomizationMenu::M_Close, (this: PlayerCustomizationMenu, can_move: bool); prefix { if escape() { Skip } else { Run } } }
patch! { LEFT = InventoryTab::M_OnDisable, (this: InventoryTab); postfix { if window_open() && (!S.tab.get().alive() || this.same(S.tab.get())) { close(); } } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        assert_eq!((clean("  Mask "), clean(""), clean("a<b"), clean("a\nb")), (Some("Mask".into()), None, None, None));
        assert_eq!(clean(&"ü".repeat(50)).unwrap().chars().count(), 40);
    }
    #[test]
    fn grouping() {
        // the same name in two packages is two groups, and one hat alone is none
        let keys = [Some(("A", "Mask")), None, Some(("B", "Mask")), Some(("A", "Mask")), Some(("A", "Alone")), Some(("B", "Mask")), Some(("A", "Mask"))];
        assert_eq!(together(&keys), [vec![0, 3, 6], vec![2, 5]]);
        assert!(together::<u8>(&[None, None]).is_empty());
    }
    #[test]
    fn grid() {
        let g = Grid { per_row: 5, step: 1.5, titled: true };
        assert_eq!(g.place(1.0, 7, false), (0.5, 1.0 - 1.2 - 2.25));
        assert_eq!(g.next(1.0, 11, true), 1.0 - 1.2 - 3.0 - 1.75);
        assert_eq!((g.next(1.0, 0, false), g.next(1.0, 5, false)), (1.0 - 1.2 - 1.75, 1.0 - 1.2 - 1.75));
        assert_eq!(Grid { titled: false, ..g }.place(0.0, 0, false), (0.0, 0.0));
    }
}
