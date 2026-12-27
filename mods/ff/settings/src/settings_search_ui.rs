//! Search in the settings: one more tab behind the tabs of The Other Roles, in the edit menu of the host and in the list that everybody
//! can open. Ctrl+F or the lobby menu opens it. What is found keeps the look of the menu it stands in.
use crate::options::{self, All, One};
use crate::settings_overlay_view::{game_mode, mod_tag};
use crate::{config, paced_option_sync};
use ff_base::prelude::*;
use std::rc::Rc;
use tor::{CustomGamemodes, CustomOption, GameOptionsMenuStartPatch, LobbyViewSettingsPatch};

#[derive(Clone, Copy, PartialEq, PartialOrd, Default)]
pub enum Redraw { #[default] None, Values, Hits, All }
/// Something has changed. Drawn when the search is on screen.
pub fn raise(need: Redraw) { EDIT.tab.raise(need); VIEW.tab.raise(need); }

/// More is not a search any more, the number says so.
const MOST: usize = 150;
const LONGEST: usize = 40;
const PAUSE: f32 = 0.15;
const BLINK: f32 = 0.5;
const LOCK: &str = "settingssearch";

// ---------------------------------------------------------------------------------------------- what is searched

struct Hay { all: Rc<All>, text: Vec<Option<String>>, section: Vec<Option<usize>> }
struct Query { text: RefCell<String>, hay: RefCell<Option<Rc<Hay>>>, typed: Cell<f32>, blink: Cell<f32>, caret: Cell<bool> }
static Q: MainCell<Query> = MainCell::new(Query { text: RefCell::new(String::new()), hay: RefCell::new(None), typed: Cell::new(-1.0), blink: Cell::new(0.0), caret: Cell::new(false) });
#[derive(Default)]
struct Found { groups: Vec<(String, Vec<usize>)>, total: usize }

fn hay() -> Rc<Hay> {
    let all = options::all();
    if let Some(h) = Q.hay.borrow().as_ref().filter(|h| Rc::ptr_eq(&h.all, &all)) { return h.clone(); }
    let n = all.list.len();
    let (mut text, mut section, mut current) = (vec![None; n], vec![None; n], [None; 16]);
    for (i, o) in all.iter() {
        let c: &mut Option<usize> = &mut current[o.kind.0.clamp(0, 15) as usize];
        if o.header { *c = Some(i); }
        section[i] = *c;
        if o.is_preset() || o.size() == 0 { continue; }
        // its name and those of its parents, the section, the kind, the mod
        let mut s = o.clean().to_string();
        let mut add = |t: &str| { s.push(' '); s.push_str(t); };
        let mut up = o.parent;
        for _ in 0..16 { let Some(p) = up else { break }; add(all.list[p].clean()); up = all.list[p].parent; }
        if let Some(h) = *c { add(all.list[h].clean()); add(all.list[h].heading()); }
        add(o.kind.name().unwrap_or_default());
        add(&mod_tag(o.id));
        add(o.heading());
        text[i] = Some(options::strip_tags(&s).to_lowercase());
    }
    let h = Rc::new(Hay { all, text, section });
    *Q.hay.borrow_mut() = Some(h.clone());
    h
}
fn kind_shown(k: Kind, mode: CustomGamemodes) -> bool {
    match mode {
        CustomGamemodes::HideNSeek => k == Kind::HideNSeekMain || k == Kind::HideNSeekRoles,
        CustomGamemodes::PropHunt => k == Kind::PropHunt,
        _ => (0..=4).contains(&k.0) || (k == Kind::Guesser && mode == CustomGamemodes::Guesser),
    }
}
/// Options with all words, and everything below them.
fn find(mode: CustomGamemodes) -> Found {
    let q = Q.text.borrow().to_lowercase();
    let words: Vec<&str> = q.split(' ').filter(|w| !w.is_empty()).collect();
    if words.is_empty() { return Found::default(); }
    let h = hay();
    let shown = |i: usize, o: &One| kind_shown(o.kind, mode) && !(mode == CustomGamemodes::Guesser && (310..=318).contains(&o.id)) && h.text[i].is_some();
    let hit: Vec<bool> = h.all.list.iter().enumerate().map(|(i, o)| shown(i, o) && h.text[i].as_ref().is_some_and(|t| words.iter().all(|w| t.contains(w)))).collect();
    let mut f = Found::default();
    let mut last: Option<(Option<usize>, Kind)> = None;
    for (i, o) in h.all.iter() {
        if !shown(i, o) || !(hit[i] || above(&h.all, i, |p| hit[p])) { continue; }
        f.total += 1;
        if f.total > MOST { continue; }
        let section = h.section[i];
        if last.is_none_or(|(s, k)| s != section || (section.is_none() && k != o.kind)) {
            last = Some((section, o.kind));
            let title = match section.map(|s| &h.all.list[s]) { Some(s) if s.heading().is_empty() => s.name(), Some(s) => s.heading(), None => o.kind.name().unwrap_or_default() };
            f.groups.push((title.to_string(), Vec::new()));
        }
        f.groups.last_mut().unwrap().1.push(i);
    }
    f
}
fn above(all: &All, mut i: usize, f: impl Fn(usize) -> bool) -> bool { for _ in 0..16 { let Some(p) = all.list[i].parent else { break }; if f(p) { return true; } i = p; } false }
fn row_title(o: &One) -> String {
    if o.header && o.heading().is_empty() && (1..=4).contains(&o.kind.0) { tr("tor.misc.spawnChanceLabel") } else { o.name().to_string() }
}
fn value_text(all: &All, i: usize, chosen: i32) -> String { if all.values(i).switch { options::switch_text(chosen == 1) } else { options::raw_value(&all.list[i].opt, chosen).unwrap_or_default() } }
fn field_text(caret: bool) -> String {
    let q = Q.text.borrow();
    if q.is_empty() { format!("<color=#9AA3AD>{}</color>", tr("uts.settingssearch.hint")) } else { format!("{}{}", q.replace(['<', '>'], ""), if caret { '|' } else { ' ' }) }
}
fn count_text(total: usize) -> String { if Q.text.borrow().trim().is_empty() { String::new() } else if total > MOST { format!("{MOST}+") } else { total.to_string() } }

// ---------------------------------------------------------------------------------------------- one of the two tabs

/// A row on screen. `buttons`: minus and plus, only for the host in the edit menu.
struct Shown { id: i32, title: Gc<TMP_Text>, value: Gc<TMP_Text>, colors: [Color; 2], chosen: i32, live: bool, buttons: Option<[Gc<GameOptionButton>; 2]> }
impl Shown {
    fn new(o: &One, chosen: i32, title: TMP_Text, value: TMP_Text) -> Shown { Shown { id: o.id, title: Gc::new(title), value: Gc::new(value), colors: [title.color(), value.color()], chosen, live: true, buttons: None } }
    fn refresh(&mut self, all: &All, chosen: &[i32], first: bool) {
        let Some(i) = all.find(self.id) else { return };
        let live = all.visible(i, chosen);
        if live != self.live {
            self.live = live;
            for (t, c) in [&self.title, &self.value].into_iter().zip(self.colors) { t.set_color(if live { c } else { Color::WHITE.alpha(0.45) }); }
        }
        if self.chosen == chosen[i] && !first { return; }
        self.chosen = chosen[i];
        if !first { self.value.set_text(value_text(all, i, chosen[i])); }
        if let Some([minus, plus]) = &self.buttons {
            if let Some(b) = minus.live() { b.SetInteractable(self.chosen > 0); }
            if let Some(b) = plus.live() { b.SetInteractable(self.chosen + 1 < all.list[i].size() as i32); }
        }
    }
}
struct Tab { need: Cell<Redraw>, ids: RefCell<Vec<i32>>, mode: Cell<CustomGamemodes>, rows: RefCell<Vec<Shown>>, field: Held<TMP_Text>, count: Held<TMP_Text> }
impl Tab {
    const fn new() -> Tab { Tab { need: Cell::new(Redraw::None), ids: RefCell::new(Vec::new()), mode: Cell::new(CustomGamemodes::Classic), rows: RefCell::new(Vec::new()), field: Held::new(TMP_Text::NULL), count: Held::new(TMP_Text::NULL) } }
    fn raise(&self, need: Redraw) { if need > self.need.get() { self.need.set(need); } }
    /// Draws what is needed: new values, the count, or with `draw` everything.
    fn render(&self, draw: impl FnOnce(&Found, &All, &[i32])) {
        let need = self.need.replace(Redraw::None);
        let mode = game_mode();
        let built = self.field.get().alive() && mode == self.mode.get();
        let refresh = || { let (all, chosen) = options::chosen(); for r in self.rows.borrow_mut().iter_mut() { r.refresh(&all, &chosen, false); } };
        if built && need == Redraw::Values { return refresh(); }
        let found = find(mode);
        let (all, chosen) = options::chosen();
        let ids: Vec<i32> = found.groups.iter().flat_map(|g| &g.1).map(|i| all.list[*i].id).collect();
        if built && need != Redraw::All && ids == *self.ids.borrow() {
            self.caret(true);
            if let Some(c) = self.count.get().live() { c.set_text(count_text(found.total)); }
            return refresh();
        }
        *self.ids.borrow_mut() = ids;
        self.mode.set(mode);
        self.rows.borrow_mut().clear();
        draw(&found, &all, &chosen);
    }
    fn caret(&self, on: bool) { if let Some(t) = self.field.get().live() { t.set_text(field_text(on)); } }
    fn add(&self, mut row: Shown, all: &All, chosen: &[i32]) { row.refresh(all, chosen, true); self.rows.borrow_mut().push(row); }
}
fn title_style(h: CategoryHeaderMasked, title: &str, mask: i32) {
    h.SetHeader(StringNames::ImpostorsCategory, mask);
    let t = h.Title();
    t.set_text(title);
    t.set_outlineColor(Color32::from(Color::WHITE));
    t.set_outlineWidth(0.2);
}
/// The text of a copied tab button. The game writes its own on it for a while.
fn label_button(button: GameObject) {
    let text = button.transform().Find("FontPlacer").live().map_or(TextMeshPro::NULL, |f| f.gameObject().get_in_children::<TextMeshPro>(false));
    if !text.alive() { return; }
    let (label, text) = (tr("uts.settingssearch.tab"), Gc::new(text));
    text.set_text(&label);
    let t = text.clone();
    task::spawn_while(move || t.alive(), task::lerp(2.0, move |_| text.set_text(&label)));
}
fn rewire(b: PassiveButton, click: impl Fn() + 'static) {
    b.OnClick().RemoveAllListeners();
    b.OnClick().AddListener(unity_action(click));
    b.OnMouseOut().RemoveAllListeners();
    b.OnMouseOver().RemoveAllListeners();
}

// ---------------------------------------------------------------------------------------------- the edit menu

struct Edit { tab: Tab, menu: Held<GameSettingMenu>, page: Held<GameObject>, button: Held<PassiveButton>, list: Held<GameOptionsMenu>, switching: Cell<bool>, ours: RefCell<Vec<Gc<StringOption>>> }
static EDIT: MainCell<Edit> = MainCell::new(Edit { tab: Tab::new(), menu: Held::new(GameSettingMenu::NULL), page: Held::new(GameObject::NULL), button: Held::new(PassiveButton::NULL), list: Held::new(GameOptionsMenu::NULL), switching: Cell::new(false), ours: RefCell::new(Vec::new()) });
fn active(g: GameObject) -> bool { g.alive() && g.activeInHierarchy() }

patch! { EDIT_STARTS = GameSettingMenu::M_Start, (this: GameSettingMenu); postfix @LOW { if let Err(e) = guard(|| create_edit(this)) { warning!("[SettingsSearch] edit tab: {e}"); } } }
patch! { EDIT_TAB = GameSettingMenu::M_ChangeTab, (this: GameSettingMenu, tab: i32, preview: bool); postfix {
    if preview || EDIT.switching.get() { return; }
    if let Some(p) = EDIT.page.get().live() { p.SetActive(false); }
    if let Some(b) = EDIT.button.get().live() { b.SelectButton(false); }
} }
// Our rows are no options of the game: their values would be looked up.
patch! { EDIT_ROW = StringOption::M_Initialize, (this: StringOption); prefix { if EDIT.ours.borrow().iter().any(|o| o.get().same(this)) { Skip } else { Run } } }

fn create_edit(menu: GameSettingMenu) {
    EDIT.menu.set(menu);
    EDIT.ours.borrow_mut().clear();
    let tabs = GameOptionsMenuStartPatch::currentButtons();
    // the game's own Hide and Seek: The Other Roles adds nothing
    if tabs.0.is_null() || tabs.len() == 0 { return; }
    let [page, button, left] = ["GAME SETTINGS TAB", "GameSettingsButton", "LeftPanel"].map(GameObject::Find);
    if !page.alive() || !button.alive() || !left.alive() { return; }
    let page = instantiate(page, page.transform().parent());
    page.set_name("UTSSearchSettings");
    EDIT.page.set(page);
    EDIT.list.set(page.get::<GameOptionsMenu>());
    clear_edit();
    page.SetActive(false);
    let button = instantiate(button, left.transform());
    button.set_name("UTSSearchSettingsButton");
    let places: Vec<Vector3> = tabs.to_vec().iter().filter(|b| b.alive()).map(|b| b.transform().localPosition()).collect();
    match places[..] {
        [.., a, b] => button.transform().set_localPosition(b + (b - a)),
        [a] => button.transform().set_localPosition(a + v3(0.0, -0.5, 0.0)),
        [] => {}
    }
    let press = button.get::<PassiveButton>();
    EDIT.button.set(press);
    label_button(button);
    rewire(press, show_edit);
    press.SelectButton(false);
    EDIT.tab.raise(Redraw::All);
}
fn show_edit() {
    let (Some(menu), Some(page)) = (EDIT.menu.get().live(), EDIT.page.get().live()) else { return };
    // hides the tabs of The Other Roles and of the game, shows its first one
    EDIT.switching.set(true);
    let _ = guard(|| menu.ChangeTab(3, false));
    EDIT.switching.set(false);
    for t in GameOptionsMenuStartPatch::currentTabs().to_vec() { if t.alive() { t.SetActive(false); } }
    for b in GameOptionsMenuStartPatch::currentButtons().to_vec() { if b.alive() { b.SelectButton(false); } }
    page.SetActive(true);
    if let Some(b) = EDIT.button.get().live() { b.SelectButton(true); }
    EDIT.tab.raise(Redraw::Hits);
}
fn clear_edit() {
    let list = EDIT.list.get();
    for c in list.Children().iter() { if c.alive() { UObject::Destroy(c.gameObject()); } }
    list.Children().clear();
    let c = list.settingsContainer();
    for i in (0..c.childCount()).rev() { UObject::Destroy(c.GetChild(i).gameObject()); }
    EDIT.ours.borrow_mut().clear();
    EDIT.tab.rows.borrow_mut().clear();
    EDIT.tab.field.set(TMP_Text::NULL);
}
fn upright<T: Is<UObject> + Typed>(original: T, parent: Transform) -> T { UObject::Instantiate_Object_Vector3_Quaternion_Transform(original, Vector3::ZERO, Quaternion::IDENTITY, parent).obj().cast() }
fn edit_row(list: GameOptionsMenu, title: &str, value: &str, y: f32) -> StringOption {
    let row = upright(list.stringOptionOrigin(), list.settingsContainer());
    EDIT.ours.borrow_mut().push(Gc::new(row));
    row.transform().set_localPosition(v3(0.952, y, -2.0));
    row.SetClickMask(list.ButtonClickMask());
    let go = row.gameObject();
    for s in go.all_in_children::<SpriteRenderer>(true).iter() { s.material().SetInt_Int32_Int32(PlayerMaterial::MaskLayer(), 20); }
    for t in go.all_in_children::<TextMeshPro>(true).iter() {
        t.fontMaterial().SetFloat("_StencilComp", 3.0);
        t.fontMaterial().SetFloat("_Stencil", 20.0);
    }
    let t = row.TitleText();
    t.set_text(title);
    match title.encode_utf16().count() { 0..=25 => {} 26..=40 => t.set_fontSize(2.2), _ => t.set_fontSize(2.0) }
    row.set_oldValue(0);
    row.set_Value(0);
    row.ValueText().set_text(value);
    list.Children().add(row.up());
    row
}
fn draw_edit(found: &Found, all: &All, chosen: &[i32]) {
    clear_edit();
    let list = EDIT.list.get();
    let header = |title: &str, y: f32| {
        let h = upright(list.categoryHeaderOrigin(), list.settingsContainer());
        title_style(h, title, 20);
        h.transform().set_localScale(Vector3::ONE * 0.63);
        h.transform().set_localPosition(v3(-0.903, y, -2.0));
    };
    let host = now::am_host();
    let mut y = 1.5;
    header(&tr("uts.settingssearch.title"), y);
    y -= 0.63;
    let field = edit_row(list, &field_text(true), &count_text(found.total), y);
    for b in [field.MinusBtn(), field.PlusBtn()] { if b.alive() { b.gameObject().SetActive(false); } }
    let t = field.TitleText();
    t.set_enableAutoSizing(true);
    t.set_fontSizeMin(1.6);
    t.set_fontSizeMax(2.6);
    EDIT.tab.field.set(t.up());
    EDIT.tab.count.set(field.ValueText().up());
    y -= 0.45;
    for (title, rows) in &found.groups {
        y -= 0.15;
        header(title, y);
        y -= 0.63;
        for &i in rows {
            let o = &all.list[i];
            let row = edit_row(list, &row_title(o), &value_text(all, i, chosen[i]), y);
            let mut shown = Shown::new(o, chosen[i], row.TitleText().up(), row.ValueText().up());
            if host {
                let buttons = [(row.MinusBtn(), -1), (row.PlusBtn(), 1)];
                for (b, way) in buttons {
                    if !b.alive() { continue; }
                    let opt = o.opt.clone();
                    b.set_OnClick(Button_ButtonClickedEvent::new());
                    UnityEvent(b.OnClick().0).AddListener(unity_action(move || { step(&opt, way); EDIT.tab.raise(Redraw::Values); }));
                }
                shown.buttons = Some(buttons.map(|b| Gc::new(b.0)));
            } else { row.SetAsPlayer(); }
            EDIT.tab.add(shown, all, chosen);
            y -= 0.45;
        }
    }
    list.scrollBar().SetYBoundsMax((-y - 1.65).max(0.0));
}
/// One step of the host. The buttons of The Other Roles stop at the ends too.
fn step(o: &CustomOption, way: i32) {
    let (id, to) = (o.id(), o.selection() + way);
    if !now::am_host() || id == 0 || to < 0 || to >= o.selections().len() as i32 { return; }
    let has_row = o.optionBehaviour().alive();
    if let Err(e) = guard(|| o.updateSelection(to, true)) { if o.selection() != to { info!("[SettingsSearch] updateSelection({id}): {e}"); o.set_selection(to); } }
    if has_row { return; }
    // Without a row of its own The Other Roles neither saves nor sends it.
    let entry = o.entry();
    if !entry.is_null() { let _ = guard(|| config::set_int(&entry, o.selection())); }
    paced_option_sync::send_paced(&[id]);
}

// ---------------------------------------------------------------------------------------------- the list for everybody

/// Not a tab of the game, so the patches of The Other Roles leave it alone.
const CATEGORY: StringNames = StringNames(770_077);
/// `row`: the first tab button of The Other Roles when the row of tabs was made narrower.
struct View { tab: Tab, pane: Held<LobbyViewSettingsPane>, button: Held<PassiveButton>, row: Held<PassiveButton> }
static VIEW: MainCell<View> = MainCell::new(View { tab: Tab::new(), pane: Held::new(LobbyViewSettingsPane::NULL), button: Held::new(PassiveButton::NULL), row: Held::new(PassiveButton::NULL) });
fn view_visible() -> bool { VIEW.pane.get().live().is_some_and(|p| p.currentTab() == CATEGORY && p.gameObject().activeInHierarchy()) }

patch! { VIEW_UPDATES = LobbyViewSettingsPane::M_Update, (this: LobbyViewSettingsPane); postfix @LOW {
    if !VIEW.pane.get().same(this) { VIEW.pane.set(this); }
    if !VIEW.button.get().alive() || !VIEW.row.get().alive() { create_view(this); }
} }
patch! { VIEW_TAB = LobbyViewSettingsPane::M_ChangeTab, (this: LobbyViewSettingsPane, category: StringNames); postfix {
    if let Some(b) = VIEW.button.get().live() { b.SelectButton(category == CATEGORY); }
    if category == CATEGORY { if let Some(b) = this.taskTabButton().live() { b.SelectButton(false); } VIEW.tab.raise(Redraw::Hits); }
} }
patch! { VIEW_DRAWS = LobbyViewSettingsPane::M_SetTab, (this: LobbyViewSettingsPane); postfix {
    if this.currentTab() != CATEGORY { return; }
    VIEW.pane.set(this);
    VIEW.tab.raise(Redraw::All);
    if let Err(e) = guard(render_view) { warning!("[SettingsSearch] view: {e}"); }
} }
fn create_view(pane: LobbyViewSettingsPane) {
    let tabs = LobbyViewSettingsPatch::currentButtons();
    if tabs.0.is_null() { return; }
    let tabs: Vec<PassiveButton> = tabs.to_vec().into_iter().filter(|b| b.alive()).collect();
    // The Other Roles has not built its row yet
    let Some(template) = tabs.last().map(|b| b.gameObject()) else { return };
    if let Some(b) = VIEW.button.get().live() { UObject::Destroy(b.gameObject()); }
    let button = instantiate(template, template.transform().parent());
    button.set_name("ViewUTSSearch");
    let mut row: Vec<Transform> = tabs.iter().map(|b| b.transform()).collect();
    let n = row.len() as f32;
    // one more in the same width
    let first = row[0].localPosition();
    let wide = if row.len() >= 2 { row[1].localPosition().x - first.x } else { 1.75 };
    let f = n / (n + 1.0);
    row.push(button.transform());
    for (i, t) in row.iter().enumerate() {
        t.set_localPosition(Vector3 { x: first.x - wide / 2.0 + wide * f / 2.0 + i as f32 * wide * f, ..first });
        let s = t.localScale();
        t.set_localScale(Vector3 { x: s.x * f, ..s });
        if let Some(font) = t.Find("FontPlacer").live() { let s = font.localScale(); font.set_localScale(Vector3 { y: s.y * f, ..s }); }
    }
    let press = button.get::<PassiveButton>();
    VIEW.row.set(tabs[0]);
    VIEW.button.set(press);
    label_button(button);
    rewire(press, || if let Some(p) = VIEW.pane.get().live() { p.ChangeTab(CATEGORY); });
    press.SelectButton(pane.currentTab() == CATEGORY);
}
fn render_view() { if VIEW.pane.get().alive() { VIEW.tab.render(draw_view); } }
fn draw_view(found: &Found, all: &All, chosen: &[i32]) {
    let pane = VIEW.pane.get();
    for g in pane.settingsInfo().iter() { if g.alive() { UObject::Destroy(g); } }
    pane.settingsInfo().clear();
    let place = |go: GameObject, x: f32, y: f32| {
        let t = go.transform();
        t.SetParent(pane.settingsContainer());
        t.set_localScale(Vector3::ONE);
        t.set_localPosition(v3(x, y, -2.0));
        pane.settingsInfo().add(go);
    };
    let header = |title: &str, y: f32| {
        let h = instantiate_free(pane.categoryHeaderOrigin());
        title_style(h, title, 61);
        place(h.gameObject(), -9.77, y);
    };
    let panel = |title: &str, value: &str, x: f32, y: f32| {
        let p = instantiate_free(pane.infoPanelOrigin());
        place(p.gameObject(), x, y);
        p.SetInfo(StringNames::ImpostorsCategory, value, 61);
        p.titleText().set_text(title);
        p
    };
    let mut y = 1.44;
    // as the pane counts them to know how far it can scroll
    let (mut headers, mut lines, mut singles) = (1, 1, 1);
    header(&tr("uts.settingssearch.title"), y);
    y -= 1.05;
    let field = panel(&tr("uts.settingssearch.field"), &field_text(true), -8.95, y).settingText();
    field.set_enableAutoSizing(true);
    field.set_fontSizeMin(1.0);
    field.set_fontSizeMax(field.fontSize());
    VIEW.tab.field.set(field.up());
    VIEW.tab.count.set(panel(&tr("uts.settingssearch.found"), &count_text(found.total), -3.0, y).settingText().up());
    for (title, rows) in &found.groups {
        y -= 0.85;
        header(title, y);
        headers += 1;
        y -= 1.05;
        for (n, &i) in rows.iter().enumerate() {
            let left = n % 2 == 0;
            if left { lines += 1; if n > 0 { y -= 0.85; } }
            let p = panel(&row_title(&all.list[i]), &value_text(all, i, chosen[i]), if left { -8.95 } else { -3.0 }, y);
            VIEW.tab.add(Shown::new(&all.list[i], chosen[i], p.titleText().up(), p.settingText().up()), all, chosen);
        }
        if rows.len() % 2 != 0 { singles += 1; }
    }
    let spacing = (headers as f32 * 1.05 + lines as f32 * 0.85) / (headers + lines) as f32 * 1.01;
    pane.scrollBar().CalculateAndSetYBounds((pane.settingsInfo().len() + singles * 2 + headers) as f32, 2.0, 5.0, spacing);
}
fn open_view() {
    let info = LobbyInfoPane::InstanceRaw().live();
    let mut pane = VIEW.pane.get().live().or_else(|| info.and_then(|i| i.LobbyViewSettingsPane().live()));
    if !pane.is_some_and(|p| active(p.gameObject())) {
        let Some(info) = info else { return };
        press(if now::am_host() { info.HostViewButton() } else { info.ClientViewButton() });
        pane = pane.or(info.LobbyViewSettingsPane().live());
    }
    let Some(pane) = pane else { return };
    VIEW.pane.set(pane);
    task::spawn(async { for _ in 0..2 { task::next_frame().await; } if let Some(p) = VIEW.pane.get().live() { p.ChangeTab(CATEGORY); } });
}
fn press(b: impl Is<Obj>) { if let Some(b) = b.up().cast::<PassiveButton>().live() { b.OnClick().Invoke(); } }

// ---------------------------------------------------------------------------------------------- keys

on_load! {
    loc::on_language(|| { *Q.hay.borrow_mut() = None; raise(Redraw::All); });
    menu::add("uts.settingssearch", 12, || now::lobby_screen().is_some() && now::client().is_some(), || tr("uts.settingssearch.button"), ui::TEAL, toggle);
}
fn toggle() {
    if edit_open() { show_edit(); }
    else if now::am_host() { task::spawn(open_edit()); }
    else { open_view(); }
}
fn edit_open() -> bool { EDIT.page.get().alive() && EDIT.menu.get().live().is_some_and(|m| active(m.gameObject())) }
async fn open_edit() {
    if let Some(info) = LobbyInfoPane::InstanceRaw().live() { let _ = guard(|| press(info.EditButton())); }
    // the menu builds every row in its first frame
    let until = engine::unscaled_time() + 4.0;
    while engine::unscaled_time() < until {
        task::next_frame().await;
        if edit_open() { return show_edit(); }
    }
    open_view();
}
fn chat_open() -> bool { now::hud().and_then(|h| h.Chat().live()).is_some_and(|c| c.IsOpenOrOpening()) }
fn unlock() { if input_lock::owner() == Some(LOCK) { input_lock::release(); } }

every_frame! { TICK @16; {
    let edit = active(EDIT.page.get());
    let view = !edit && view_visible();
    if !edit && !view {
        unlock();
        if now::lobby_screen().is_none() { return; }
        stay();
        if Q.hay.borrow().is_some() { *Q.hay.borrow_mut() = None; }
        if Input::GetKeyDown(KeyCode::F) && (Input::GetKey(KeyCode::LeftControl) || Input::GetKey(KeyCode::RightControl)) && !chat_open() { toggle(); }
        return;
    }
    stay();
    if chat_open() { return unlock(); }
    input_lock::engage(LOCK);
    let t = engine::unscaled_time();
    let tab = if edit { &EDIT.tab } else { &VIEW.tab };
    let (escape, typed) = input_lock::own(|| (Input::GetKeyDown(KeyCode::Escape), Input::inputString()));
    let mut q = Q.text.borrow().clone();
    if escape {
        if q.is_empty() {
            unlock();
            if edit { if let Some(m) = EDIT.menu.get().live() { m.Close(); } } else if let Some(b) = VIEW.pane.get().backButton().live() { b.OnClick().Invoke(); }
            return;
        }
        q.clear();
    }
    if !typed.is_null() && !typed.is_empty() { type_into(&mut q, &typed.to_string()); }
    if q != *Q.text.borrow() {
        *Q.text.borrow_mut() = q;
        raise(Redraw::Hits);
        Q.typed.set(t);
        Q.blink.set(t);
        Q.caret.set(true);
        tab.caret(true);
    }
    let need = tab.need.get();
    if need == Redraw::Values || (need != Redraw::None && t - Q.typed.get() >= PAUSE) { if edit { if EDIT.list.get().alive() { tab.render(draw_edit); } } else { render_view(); } }
    if t - Q.blink.get() > BLINK { Q.blink.set(t); Q.caret.set(!Q.caret.get()); tab.caret(Q.caret.get()); }
} }
fn type_into(q: &mut String, typed: &str) {
    for c in typed.chars() { if c == '\u{8}' { q.pop(); } else if !c.is_control() && q.encode_utf16().count() < LONGEST { q.push(c); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typing() {
        let mut q = "ab".to_string();
        type_into(&mut q, "\u{8}c\r\n\u{1b} d");
        assert_eq!(q, "ac d");
        type_into(&mut q, &"x".repeat(60));
        assert_eq!(q.len(), LONGEST);
    }
    #[test]
    fn kinds() {
        assert!(kind_shown(Kind::Modifier, CustomGamemodes::Classic) && !kind_shown(Kind::Guesser, CustomGamemodes::Classic) && kind_shown(Kind::Guesser, CustomGamemodes::Guesser));
        assert!(kind_shown(Kind::PropHunt, CustomGamemodes::PropHunt) && !kind_shown(Kind::General, CustomGamemodes::HideNSeek));
    }
}
