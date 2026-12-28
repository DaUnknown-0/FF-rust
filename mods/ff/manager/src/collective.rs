//! Our line at the ping counter (`common::collective`), and in a round the logo to the left of the shared line (CollectiveIcon.cs).
use common::collective::{self, item};
use ff_base::prelude::*;
use ff_base::VERSION;
use il2::meta::ClassRef;

on_load! { collective::show(GUID, || Some(own_line())); }
/// "Forgotten Fixes v1.9.0" in colour. The translations still have the link from before the names were collected.
fn own_line() -> String {
    let l = trf("uts.plugin.version_line", &[&VERSION.name()]);
    l.strip_prefix("<link=\"usefulTORStuffCredits\">").and_then(|r| r.strip_suffix("</link>")).map(String::from).unwrap_or(l)
}

patch! { LOGO_LINE = PingTracker::M_Update, (this: PingTracker); postfix @LOW { if let Some(t) = this.text().live() { icon(t); } } }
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
