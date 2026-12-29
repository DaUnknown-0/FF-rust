//! After an update, the first main menu shows what is new in each updated mod: the notes of every version between the one seen last
//! ([Interface] Seen Versions) and the loaded one, from the release feed. A fresh install only remembers. No notes or no network:
//! nothing is shown for that mod, its version is remembered anyway.
//!
//! One window: the updated mods on the left, the notes of the chosen one on the right. Up/Down change the mod, PageUp/PageDown and the
//! wheel scroll. The notes are laid out in pieces, one per frame: a long text at once is a hitch, and one label cannot hold more than
//! about 16,000 characters.
use crate::mod_catalog::{CatalogEntry, ENTRIES};
use crate::release_feed::{self, Release};
use crate::{mod_manager_core, plugins};
use ff_base::prelude::*;
use ff_base::version::Version;
use std::cmp::Ordering;
use std::collections::VecDeque;
use std::rc::Rc;

il2::cfg! {
    ENABLED: bool = ("Interface", "Whats New", true, "After an update, show the release notes of each updated mod in the main menu.");
    SEEN: String = ("Interface", "Seen Versions", "", "Mod versions the what's-new panel has already handled (guid=version;...).");
}
const LOAD_SECONDS: f32 = 20.0;
const TEXT_SIZE: f32 = 19.0;
const HEAD_SIZE: f32 = 26.0;

struct Item { entry: &'static CatalogEntry, version: String, releases: Vec<Release>, read: Cell<bool>, selected: Held<GameObject>, label: Held<TextMeshProUGUI> }
struct Window {
    menu: Gc<MainMenuManager>, root: Gc<GameObject>, scroll: Gc<ScrollRect>, content: Gc<RectTransform>, width: f32, y: Cell<f32>, items: Vec<Item>, chosen: Cell<usize>,
    /// What of the chosen mod's text still has to be laid out, true for the heading of a version
    pieces: RefCell<VecDeque<(String, bool)>>,
}
static OPEN: MainCell<RefCell<Option<Rc<Window>>>> = MainCell::new(RefCell::new(None));
static STARTED: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));

patch! { MENU = MainMenuManager::M_Start, (this: MainMenuManager); postfix { if ENABLED.get() && !STARTED.replace(true) { task::spawn(collect(this)); } } }
every_frame! { WINDOW @8; {
    if OPEN.borrow().is_none() { return; }
    stay();
    let Some(w) = OPEN.borrow().clone() else { return };
    if !w.menu.alive() || !w.root.alive() || Input::GetKeyDown(KeyCode::Escape) { close(); return; }
    w.lay_out();
    let c = w.chosen.get();
    if Input::GetKeyDown(KeyCode::DownArrow) { w.choose(c + 1); }
    else if Input::GetKeyDown(KeyCode::UpArrow) { w.choose(c.wrapping_sub(1)); }
    else if Input::GetKeyDown(KeyCode::PageDown) { w.scroll_by(1.0); }
    else if Input::GetKeyDown(KeyCode::PageUp) { w.scroll_by(-1.0); }
} }
fn close() { let w = OPEN.borrow_mut().take(); if let Some(w) = w { if w.root.alive() { UObject::Destroy(*w.root); } } }

async fn collect(menu: MainMenuManager) {
    let mut seen: Vec<(String, String)> = SEEN.get().split(';').filter_map(|p| p.split_once('=')).filter(|p| !p.0.is_empty()).map(|(a, b)| (a.into(), b.into())).collect();
    let fresh = seen.is_empty();
    let (mods, loaded) = (mod_manager_core::all_mods(), plugins::all());
    let mut changed = Vec::new();
    for e in ENTRIES.iter().filter(|e| !e.external) {
        // The Rust version keeps lines of its own in the list: those of C# stay as they are for the way back.
        let rust = crate::rust_switch::is_rust(e.guid);
        if rust && e.rust.is_empty() { continue; }
        let key = if rust { format!("rust:{}", e.guid) } else { e.guid.to_string() };
        // the exact version from the registry; BepInEx keeps only three numbers
        let Some(v) = mods.iter().find(|m| m.guid == e.guid).and_then(|m| m.version).or_else(|| loaded.iter().find(|p| p.guid == e.guid)?.version) else { continue };
        let now = v.to_string();
        match seen.iter_mut().find(|s| s.0 == key) {
            Some(s) if same(&s.1, v) => {}
            Some(s) => changed.push((e, if rust { e.rust } else { e.repo }, std::mem::replace(&mut s.1, now), v)),
            None => seen.push((key, now)),
        }
    }
    // remembered right away: a crash or a closed game must not show the same notes forever
    let text = seen.iter().map(|(g, v)| format!("{g}={v}")).collect::<Vec<_>>().join(";");
    if text != SEEN.get() { SEEN.set(text); }
    // UTS_NO_WHATSNEW=1: for test runs that photograph the main menu
    if fresh || changed.is_empty() || std::env::var("UTS_NO_WHATSNEW").is_ok_and(|v| v == "1") { return; }

    let loads: Vec<_> = changed.into_iter().map(|(e, repo, old, now)| {
        let slot = Rc::new(RefCell::new(None));
        let s = slot.clone();
        task::spawn(async move { let r = kit::work(move || between(Version::parse(&old), now, |after| release_feed::page(ff_base::REPO_OWNER, repo, after, &format!("UsefulTORStuff/{}", ff_base::VERSION)))).await.and_then(|r| r); *s.borrow_mut() = Some(r); });
        (e, now, slot)
    }).collect();
    let until = engine::real_time() + LOAD_SECONDS;
    task::until(|| engine::real_time() >= until || loads.iter().all(|l| l.2.borrow().is_some())).await;
    let mut items = Vec::new();
    for (entry, now, slot) in loads {
        match slot.borrow_mut().take() {
            Some(Ok(releases)) if !releases.is_empty() => items.push(Item { entry, version: now.to_string(), releases, read: Cell::new(false), selected: Held::new(GameObject::NULL), label: Held::new(TextMeshProUGUI::NULL) }),
            Some(Err(e)) => info!("[WhatsNew] {}: {e}", entry.name),
            _ => {}
        }
    }
    if !items.is_empty() && menu.alive() { show(menu, items); }
}
fn same(seen: &str, v: Version) -> bool { Version::parse(seen).map_or(seen == v.to_string(), |s| release_feed::compare(s, v).is_eq()) }
/// The releases after `old` up to and including `now`, newest first, only those with notes. After a step back to an older version just
/// that version's own notes.
fn between(old: Option<Version>, now: Version, mut page: impl FnMut(Option<&str>) -> Result<Vec<Release>, String>) -> Result<Vec<Release>, String> {
    let old = old.unwrap_or(now);
    let (mut found, mut after) = (Vec::<(Version, Release)>::new(), None::<String>);
    for _ in 0..5 {
        let list = page(after.as_deref())?;
        let mut reached = list.len() < 10;
        after = list.last().map(|r| r.tag.clone());
        for r in list {
            let Some(v) = r.version else { continue };
            let (to_old, to_now) = (release_feed::compare(v, old), release_feed::compare(v, now));
            reached |= to_old != Ordering::Greater;
            let wanted = to_now == Ordering::Equal || to_now == Ordering::Less && to_old == Ordering::Greater;
            if wanted && !r.notes.trim().is_empty() && !found.iter().any(|f| f.1.tag == r.tag) { found.push((v, r)); }
        }
        if reached { break; }
    }
    found.sort_by(|a, b| release_feed::compare(b.0, a.0));
    Ok(found.into_iter().map(|f| f.1).collect())
}

// ---- the window

fn show(menu: MainMenuManager, items: Vec<Item>) {
    const W: f32 = 1500.0;
    const H: f32 = 900.0;
    const EDGE: f32 = 34.0;
    const FOOT: f32 = 112.0;
    let many = items.len() > 1; // one mod needs no list
    let list = if many { 350.0 } else { 0.0 };
    let root = ui::canvas("UTSWhatsNew", 9600, true);
    ui::backdrop(root, ());
    let panel = ui::center_panel(root, v2(W, H));
    let top = ui::title(panel, &tr("uts.whatsnew.header")) - 8.0;
    if many {
        let h = ((H + top - FOOT) / items.len() as f32).min(74.0);
        let size = v2(list - 14.0, h - 6.0);
        for (i, item) in items.iter().enumerate() {
            let row = ui::field(panel, v2(EDGE, top - i as f32 * h), size);
            let selected = ui::field_in(row, Vector2::ZERO, size, ui::FIELD_LIGHT, ui::RADIUS_BOX);
            ui::place(ui::rounded(selected, ui::TEAL, 4), [Vector2::ZERO, v2(0.0, 1.0), v2(0.0, 0.5)], v2(4.0, 0.0), v2(7.0, -8.0));
            let label = ui::label(row, item.entry.short, 22.0, Color::WHITE, ui::FILL, Vector2::ZERO, v2(-40.0, 0.0), TextAlignmentOptions::Left);
            let version = ui::label(row, &item.version, 17.0, ui::MUTED, ui::FILL, Vector2::ZERO, v2(-36.0, 0.0), TextAlignmentOptions::Right);
            for t in [label, version] { t.set_enableWordWrapping(false); }
            item.selected.set(selected);
            item.label.set(label);
            ui::clickable(row, move || with(|w| w.choose(i)));
        }
    }
    let area = ui::field(panel, v2(EDGE + list, top), v2(W - 2.0 * EDGE - list, H + top - FOOT));
    let (scroll, content) = ui::scroll_area(area, v2(20.0, 12.0), v2(-12.0, -12.0));
    ui::button(panel, &tr(if many { "uts.whatsnew.all_read" } else { "uts.whatsnew.close" }), v2(230.0, 30.0), v2(400.0, 60.0), ui::GREEN, close);
    ui::button(panel, &tr("uts.whatsnew.open"), v2(-230.0, 30.0), v2(400.0, 60.0), ui::BLUE, || with(|w| { let e = w.items[w.chosen.get()].entry; Application::OpenURL(format!("https://github.com/{}/{}/releases", e.owner, e.repo)); }));
    let w = Rc::new(Window { menu: Gc::new(menu), root: Gc::new(root), scroll: Gc::new(scroll), content: Gc::new(content), width: W - 2.0 * EDGE - list - 20.0 - 12.0 - ui::SCROLLBAR - 12.0, y: Cell::new(0.0), items, chosen: Cell::new(usize::MAX), pieces: RefCell::default() });
    *OPEN.borrow_mut() = Some(w.clone());
    w.choose(0);
}
fn with(f: impl FnOnce(&Window)) { let w = OPEN.borrow().clone(); if let Some(w) = w { f(&w); } }
impl Window {
    fn choose(&self, index: usize) {
        if index >= self.items.len() || index == self.chosen.get() { return; }
        self.chosen.set(index);
        for (i, item) in self.items.iter().enumerate() {
            if i == index { item.read.set(true); }
            if item.selected.get().alive() { item.selected.get().SetActive(i == index); }
            if item.label.get().alive() { item.label.get().set_color(if item.read.get() && i != index { ui::MUTED } else { Color::WHITE }); }
        }
        for i in (0..self.content.childCount()).rev() { UObject::Destroy(self.content.GetChild(i).gameObject()); }
        self.y.set(-4.0);
        self.content.set_sizeDelta(Vector2::ZERO);
        self.content.set_anchoredPosition(Vector2::ZERO);
        let item = &self.items[index];
        let mut all = VecDeque::new();
        for r in &item.releases {
            let head = trf("uts.whatsnew.title", &[&item.entry.name, &r.tag.trim_start_matches(['v', 'V'])]);
            all.push_back((format!("{head}  <size=65%><color=#B3B3B3>{}</color></size>", r.date.get(..10).unwrap_or("")), true));
            all.extend(pieces(&r.notes).into_iter().map(|p| (p, false)));
        }
        *self.pieces.borrow_mut() = all;
        self.lay_out();
        self.lay_out();
    }
    fn lay_out(&self) {
        let next = self.pieces.borrow_mut().pop_front();
        let Some((text, head)) = next else { return };
        if head && self.y.get() < -10.0 { self.y.set(self.y.get() - 26.0); }
        let t = ui::text(self.content.gameObject(), &text, if head { HEAD_SIZE } else { TEXT_SIZE }, if head { ui::TEAL_BRIGHT } else { Color::WHITE }, v2(0.0, self.y.get()), v2(self.width, 40.0));
        t.set_overflowMode(TextOverflowModes::Overflow);
        let h = t.GetPreferredValues_String_Single_Single(&text, self.width, 0.0).y + 2.0;
        t.rectTransform().set_sizeDelta(v2(self.width, h));
        self.y.set(self.y.get() - h - if head { 8.0 } else { 0.0 });
        self.content.set_sizeDelta(v2(0.0, -self.y.get() + 16.0));
    }
    fn scroll_by(&self, pages: f32) {
        let view = self.scroll.viewport().rect().height;
        let room = self.content.rect().height - view;
        if room > 0.0 { self.scroll.set_verticalNormalizedPosition((self.scroll.verticalNormalizedPosition() - pages * view * 0.9 / room).clamp(0.0, 1.0)); }
    }
}
/// The notes in pieces of a few lines, without blank runs and without anything that would be read as markup.
fn pieces(notes: &str) -> Vec<String> {
    const LINES: usize = 24;
    const CHARS: usize = 2400;
    let (mut out, mut cur, mut lines, mut blank) = (Vec::new(), String::new(), 0, true);
    for raw in notes.replace('\r', "").split('\n') {
        let line = raw.trim_end().replace('<', "\u{2039}").replace('>', "\u{203A}");
        if line.is_empty() && blank { continue; }
        blank = line.is_empty();
        if lines > 0 && (lines >= LINES || cur.chars().count() + line.chars().count() > CHARS) { out.push(std::mem::take(&mut cur)); lines = 0; }
        if lines > 0 { cur.push('\n'); }
        lines += 1;
        cur += &line;
    }
    if !cur.is_empty() { out.push(cur.trim_end_matches('\n').into()); }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn release(tag: &str) -> Release { Release { notes: if tag.ends_with('7') { " ".into() } else { "x".into() }, ..Release::of_tag(tag) } }
    #[test]
    fn versions_between() {
        let all = ["v2.0.0", "v1.9.0.2", "v1.9.0", "nightly", "v1.8.7", "v1.8.2", "v1.8.1.4", "v1.8.1", "v1.8.0", "v1.7.0"].map(release);
        let get = |old: &str, now: &str| between(Version::parse(old), Version::parse(now).unwrap(), |a| Ok(if a.is_none() { all.to_vec() } else { vec![release("v1.6.0")] })).unwrap().into_iter().map(|r| r.tag).collect::<Vec<_>>();
        assert_eq!(get("1.8.1", "1.9.0.0"), ["v1.9.0", "v1.8.2", "v1.8.1.4"]);
        assert_eq!(get("1.9.0.2", "1.8.0"), ["v1.8.0"]); // a step back
        assert_eq!(get("?", "1.9.0"), ["v1.9.0"]);
        assert_eq!(get("1.0.0", "1.7.0"), ["v1.7.0", "v1.6.0"]); // on to the next page
        assert!(same("1.9.0", Version([1, 9, 0, 0])) && !same("1.9.0.1", Version([1, 9, 0, 0])) && !same("x", Version([1, 9, 0, 0])));
    }
    #[test]
    fn text_pieces() {
        assert_eq!(pieces("\r\n\na <b>\n\n\n\nc  \n"), ["a \u{2039}b\u{203A}\n\nc"]);
        let long = pieces(&"line\n".repeat(60));
        assert_eq!((long.len(), long[0].lines().count(), long[2].lines().count()), (3, 24, 12));
        assert_eq!(pieces(&format!("{0}\n{0}", "x".repeat(2000))).len(), 2);
    }
}
