//! The names of our mods at the ping counter: one loaded mod shows its line, two or more fold into a clickable "Unknown's Collective
//! (N)", which opens to the full list. The click also shows or hides the shared credit line. Every one of the C# mods carries the same
//! code (UnknownsCollective.cs), so the state lies in the AppDomain, and whoever comes first in a frame writes the block. In a round the
//! logo stands to the left of that line (CollectiveIcon.cs).
use crate::plugins;
use ff_base::prelude::*;
use ff_base::VERSION;
use host::Thunk;
use il2::api;
use il2::meta::{field_offset, ClassRef, Field};

const MEMBERS: &str = "TORMods.CollectiveMembers";
const MEMBERS_VERSION: &str = "TORMods.CollectiveVersion";
const EXPANDED: &str = "TORMods.CollectiveExpanded";
const CREDIT: &str = "TORMods.DaUnknownCreditVisible";
/// Real time of the last click, so that only one of the mods takes it.
const LAST_TOGGLE: &str = "TORMods.CollectiveLastToggle";
const DICT: &str = "System.Collections.Generic.Dictionary{string,string}";

/// The last text that came in and what became of it. The game writes the same text every frame, so most frames end here.
struct Memo { before: Gc<Str>, after: Gc<Str>, until: f32, lines: Lines }
/// What the block is made of. Asked for once a second.
struct Lines { members: Vec<String>, expanded: bool, credit: bool }
static MEMO: MainCell<RefCell<Option<Memo>>> = MainCell::new(RefCell::new(None));

// Low: after TOR's own part.
patch! { VERSION_LINE = PingTracker::M_Update, (this: PingTracker); postfix @LOW { if let Some(t) = this.text().live() { line(t); icon(t); } } }
fn line(t: TextMeshPro) {
    let now = t.text();
    if now.is_empty() { return; }
    let click = Input::GetMouseButtonDown(0);
    let time = engine::real_time();
    if let Some(m) = &*MEMO.borrow() {
        if !click && time < m.until {
            let after = m.after.get();
            if now.units() == after.units() { return; }
            if now.units() == m.before.get().units() { put(t, after); return; }
        }
    }
    // The ping changes all the time, the lines of the mods hardly ever. After a click another mod may still turn the switches.
    let old = MEMO.take().filter(|m| !click && time < m.until);
    let (lines, until) = match old { Some(m) => (m.lines, m.until), None => {
        let members = contribute(&own_line());
        (Lines { members, expanded: host::data(EXPANDED).as_bool(), credit: host::data(CREDIT).as_bool() }, time + if click { 0.05 } else { 1.0 })
    } };
    let before = now.to_string();
    let keep = |after: Str, lines: Lines, until: f32| *MEMO.borrow_mut() = Some(Memo { before: Gc::new(now), after: Gc::new(after), until, lines });
    // Another mod was faster this frame, and has taken the click.
    if before.contains("unknownsCollective") { keep(now, lines, until); return; }
    let mut lines = lines;
    if click {
        if let Err(e) = guard(|| clicked(t)) { warning!("[Collective] click: {e}"); }
        (lines.expanded, lines.credit) = (host::data(EXPANDED).as_bool(), host::data(CREDIT).as_bool());
    }
    let after = Str::new(&compose(&before, &lines.members, lines.expanded, lines.credit));
    put(t, after);
    keep(after, lines, until);
}
/// The game and The Other Roles have just written the label, so it is marked as changed already: only the text goes in.
static CHANGED: Field = Field::new(&C_TMP_Text, "m_havePropertiesChanged\0");
fn put(t: TextMeshPro, text: Str) { if il2::obj::read::<u8>(t.0, CHANGED.offset(), "TMP_Text.m_havePropertiesChanged") != 0 { t.set_m_text(text); } else { t.set_text(text); } }
/// "Forgotten Fixes v1.9.0" in colour. The translations still have the link from before the names were collected.
fn own_line() -> String {
    let l = trf("uts.plugin.version_line", &[&VERSION.name()]);
    l.strip_prefix("<link=\"usefulTORStuffCredits\">").and_then(|r| r.strip_suffix("</link>")).map(String::from).unwrap_or(l)
}
/// Hands our line in and returns those of all mods.
fn contribute(own: &str) -> Vec<String> {
    static ALL: Thunk = Thunk::new("all|System.Collections.Generic.Dictionary{string,string}");
    let mut d = host::data(MEMBERS);
    if !d.is(DICT) { d = thunk!("new|System.Collections.Generic.Dictionary{string,string}|" => Managed); host::set_data(MEMBERS, &d); }
    let read = || plugins::copy(&ALL, &d).into_iter().map(|[k, v]| (Str(k as _), Str(v as _)));
    // The version tells the C# copies that a line has changed.
    if !read().any(|(k, v)| k.is(GUID) && v.is(own)) {
        thunk!("call|System.Collections.Generic.Dictionary{string,string}|set_Item" => (), &d => &Managed, Str::new(GUID) => Str, Str::new(own) => Str);
        host::set_data(MEMBERS_VERSION, &Managed::int(host::data(MEMBERS_VERSION).as_int().unwrap_or(0) + 1));
    }
    read().map(|(_, v)| plugins::text(v)).collect()
}
/// The block goes below the first line, the credit below the line with TOR's authors.
fn compose(text: &str, members: &[String], expanded: bool, credit: bool) -> String {
    const NAME: &str = "<link=\"unknownsCollectiveToggle\"><color=#B892FF>Unknown's Collective</color>";
    // ">" and "v" instead of arrows: the font of the HUD only has ASCII
    let block = match members {
        [one] => format!("<link=\"unknownsCollectiveSole\">{one}</link>"),
        _ if !expanded => format!("{NAME} ({}) ></link>", members.len()),
        _ => { let mut l = members.to_vec(); l.sort(); format!("{NAME} v</link>\n{}", l.join("\n")) }
    };
    let mut out = match text.split_once('\n') { Some((a, b)) => format!("{a}\n{block}\n{b}"), None => format!("{text}\n{block}") };
    if credit && !out.contains("DaUnknown") {
        let end = out.find("Bavari").and_then(|a| out[a..].find('\n').map(|n| a + n)).unwrap_or(out.len());
        out.insert_str(end, "\n<size=70%>Modded by <color=#FCCE03FF>DaUnknown</color></size>");
    }
    out
}
fn clicked(t: TextMeshPro) {
    let cam = match t.canvas().live() {
        Some(c) if c.renderMode() == RenderMode::ScreenSpaceOverlay => Camera::NULL,
        Some(c) if c.worldCamera().alive() => c.worldCamera(),
        _ => Camera(engine::main_camera().0),
    };
    let link = TMP_TextUtilities::FindIntersectingLink(t, Input::mousePosition(), cam);
    if link < 0 { return; }
    static INFO: ClassRef = ClassRef::new("Unity.TextMeshPro.dll\0", "TMPro\0", "TMP_LinkInfo\0");
    let links = t.textInfo().linkInfo();
    let (Some(chars), Some(len)) = (item::<Arr<u16>>(links, &INFO, link, "linkID\0"), item::<i32>(links, &INFO, link, "linkIdLength\0")) else { return };
    if chars.is_null() { return; }
    let id: String = char::decode_utf16(chars.iter().take(len as usize)).flatten().collect();
    let all = id == "unknownsCollectiveToggle";
    if !all && id != "unknownsCollectiveSole" || engine::real_time() - host::data(LAST_TOGGLE).as_float().unwrap_or(-999.0) < 0.5 { return; }
    host::set_data(LAST_TOGGLE, &Managed::float(engine::real_time()));
    let flip = |key: &str| host::set_data(key, &Managed::bool(!host::data(key).as_bool()));
    flip(CREDIT);
    if all { flip(EXPANDED); }
}
/// A field of an element in an array of structs that the bindings do not have.
fn item<T: Copy>(array: Obj, class: &'static ClassRef, i: i32, field: &str) -> Option<T> {
    const HEAD: usize = 8; // of an object: class and monitor. An array adds bounds and length.
    if array.is_null() { return None; }
    unsafe {
        let p = array.0 as *const u8;
        if i < 0 || i as usize >= *(p.add(12) as *const usize) { return None; }
        let size = api::class_instance_size(class.get()) as usize - HEAD;
        Some((p.add(16 + i as usize * size + field_offset(class.get(), field) - HEAD) as *const T).read_unaligned())
    }
}

// ---- the logo

struct Logo { icon: Held<SpriteRenderer>, owner: Held<TextMeshPro>, next: Cell<f32>, height: Cell<f32>, last: Cell<(f32, f32, f32)>, shown: Cell<bool>, failed: Cell<bool> }
static L: MainCell<Logo> = MainCell::new(Logo { icon: Held::new(SpriteRenderer::NULL), owner: Held::new(TextMeshPro::NULL), next: Cell::new(0.0), height: Cell::new(1.0), last: Cell::new((-1.0, 0.0, 0.0)), shown: Cell::new(false), failed: Cell::new(false) });
/// Five times a second: the text is parsed for it, and the line only moves when the text above it changes.
fn icon(t: TextMeshPro) {
    let now = engine::real_time();
    if L.failed.get() || now < L.next.get() { return; }
    L.next.set(now + 0.2);
    let at = guard(|| if now::ship() { place(t) } else { None });
    if let Err(e) = &at { L.failed.set(true); warning!("[CollectiveIcon] disabled after an error: {e}"); }
    let show = matches!(at, Ok(Some(())));
    if L.shown.replace(show) != show && L.icon.get().alive() { L.icon.get().set_enabled(show); }
}
fn place(t: TextMeshPro) -> Option<()> {
    static INFO: ClassRef = ClassRef::new("Unity.TextMeshPro.dll\0", "TMPro\0", "TMP_CharacterInfo\0");
    let info = t.textInfo();
    if info.is_null() { return None; }
    let needle: Vec<u16> = "Unknown's Collective".encode_utf16().collect();
    let parsed = t.GetParsedText();
    let i = parsed.units().windows(needle.len()).position(|w| w == needle)? as i32;
    let chars = info.characterInfo();
    if i >= info.characterCount() || item::<u16>(chars, &INFO, i, "character\0")? != 'U' as u16 || !item::<bool>(chars, &INFO, i, "isVisible\0")? { return None; }
    let (top, bottom) = (item::<Vector3>(chars, &INFO, i, "topLeft\0")?, item::<Vector3>(chars, &INFO, i, "bottomLeft\0")?);
    if !L.icon.get().alive() || !L.owner.get().same(t) { create(t)?; }
    // a bit taller than the line, centred on it, a small gap before the first letter
    let h = (top.y - bottom.y).max(0.01);
    let size = h * 1.7;
    let to = (size, bottom.x - size * 0.5 - h * 0.35, (top.y + bottom.y) * 0.5);
    if L.last.replace(to) != to {
        let tr = L.icon.get().transform();
        tr.set_localScale(Vector3::ONE * (size / L.height.get().max(0.0001)));
        tr.set_localPosition(Vector3::new(to.1, to.2, -0.01));
    }
    Some(())
}
fn create(t: TextMeshPro) -> Option<()> {
    if L.icon.get().alive() { UObject::Destroy(L.icon.get().gameObject()); }
    let sprite = ui::LOGO.get();
    if !sprite.alive() { L.failed.set(true); return None; }
    let go = GameObject::named("UTS_CollectiveIcon");
    go.set_layer(t.gameObject().layer());
    go.transform().SetParent_Transform_Boolean(t.transform(), false);
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(sprite);
    if let Some(text) = t.get::<Renderer>().live() { r.set_sortingLayerID(text.sortingLayerID()); r.set_sortingOrder(text.sortingOrder() + 1); }
    L.height.set(sprite.bounds().extents.y * 2.0);
    L.last.set((-1.0, 0.0, 0.0));
    L.shown.set(true);
    L.icon.set(r);
    L.owner.set(t);
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn block() {
        let m = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(compose("TOR v4\nby Bavari and more\nPing: 3", &m(&["A v1"]), true, false), "TOR v4\n<link=\"unknownsCollectiveSole\">A v1</link>\nby Bavari and more\nPing: 3");
        assert_eq!(compose("Ping", &m(&["B", "A"]), false, false), "Ping\n<link=\"unknownsCollectiveToggle\"><color=#B892FF>Unknown's Collective</color> (2) ></link>");
        let open = compose("TOR\nby Bavari\nPing", &m(&["B", "A"]), true, true);
        assert_eq!(open, "TOR\n<link=\"unknownsCollectiveToggle\"><color=#B892FF>Unknown's Collective</color> v</link>\nA\nB\nby Bavari\n<size=70%>Modded by <color=#FCCE03FF>DaUnknown</color></size>\nPing");
        assert!(compose("x DaUnknown", &m(&["A"]), false, true).ends_with("A</link>") && compose("x", &m(&["A"]), false, true).ends_with("DaUnknown</color></size>"));
    }
}
