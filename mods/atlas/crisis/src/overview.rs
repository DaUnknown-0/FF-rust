//! The overview of the map: buttons for the impostors, and for the crew two dots where the running one is repaired.
use crate::kinds::{self, KINDS};
use crate::{crisis, paint::Pic, tools::*};
use atlas_base::prelude::*;

#[derive(Default)]
struct State { buttons: Vec<(u8, Thing)>, dots: Vec<Thing>, dots_for: u8 }
static S: MainCell<RefCell<Option<State>>> = MainCell::new(RefCell::new(None));
/// From the ship to the overview. The mirrored Skeld lies the other way round.
fn on_map(ship: ShipStatus, p: Vector2) -> Vector2 { let s = ship.MapScale(); v2(p.x / s * ship.transform().localScale().x.signum(), p.y / s) }

patch! { SHOW = MapBehaviour::M_Show, (this: MapBehaviour, o: MapOptions); while { now::ship() && !place::active() && crisis::ready() } postfix { bind(this); DOTS.wake(); TINT.wake(); } }
fn bind(map: MapBehaviour) {
    let (Some(over), Some(ship)) = (map.infectedOverlay().live(), ShipStatus::Instance().live()) else { return };
    if over.rooms().is_null() { return; }
    let rooms: Vec<(SystemTypes, SpriteRenderer)> = over.rooms().iter().filter(|r| r.alive()).filter_map(|r| Some((r.room(), r.special().live()?))).collect();
    for (room, r) in &rooms { let (o, hide) = (r.gameObject(), crisis::replaced(*room)); if o.activeSelf() == hide { o.SetActive(!hide); } }
    let Some(&(_, model)) = rooms.first() else { return };
    let parent = map.HerePoint().live().map_or(map.transform(), |h| h.transform().parent());
    let mut buttons = Vec::new();
    for k in &KINDS {
        let name = format!("Atlas_VCrisis_{}", k.id);
        let there = over.transform().Find(&name).live();
        let Some(p) = k.on(crisis::map()).filter(|_| crisis::allowed(k)) else { if let Some(t) = there { t.gameObject().SetActive(false); } continue };
        let t = there.unwrap_or_else(|| { let o = instantiate(model.gameObject(), over.transform()); o.set_name(&name); o.transform() });
        t.gameObject().SetActive(true);
        t.set_position(parent.TransformPoint(on_map(ship, p.button).xy0()).with_z(model.transform().position().z));
        let Some(r) = t.get::<SpriteRenderer>().live() else { continue };
        if let Some(s) = model.sprite().live() { let s = art::own(k.icon, s.bounds().extents.x * 2.0, art::Look { mips: true, blocks: true, ..Default::default() }); if s.alive() { r.set_sprite(s); } }
        if let Some(b) = t.get::<ButtonBehavior>().live() {
            let id = k.id;
            b.set_OnClick(Button_ButtonClickedEvent::new());
            b.OnClick().AddListener(unity_action(move || crisis::request(id)));
        }
        buttons.push((k.id, Thing::of(r)));
    }
    let mut s = S.borrow_mut();
    s.get_or_insert_with(Default::default).buttons = buttons;
}
fn open() -> Option<MapBehaviour> { MapBehaviour::Instance().live().filter(|m| m.IsOpen()) }
// red: runs. Grey: not now
every_frame! { TINT @4; while { crisis::ready() && open().is_some() } {
    stay();
    let (s, now, busy) = (S.borrow(), crisis::running().map(|k| k.id), crisis::busy());
    for (id, t) in s.iter().flat_map(|s| &s.buttons) { if t.alive() { t.color(if now == Some(*id) { Color::rgb(1.0, 0.4, 0.4) } else if busy { Color::GRAY } else { Color::WHITE }); } }
} }
every_frame! { DOTS; while { crisis::running().is_some() && open().is_some() } {
    stay();
    let (Some(map), Some(k), Some(p), Some(ship)) = (open(), crisis::running(), crisis::place(), ShipStatus::Instance().live()) else { return };
    let mut all = S.borrow_mut();
    let s = all.get_or_insert_with(Default::default);
    let show = !frame::meeting() && map.HerePoint().alive() && !map.infectedOverlay().live().is_some_and(|o| o.gameObject().activeSelf());
    if show && (s.dots_for != k.id || !s.dots.first().is_some_and(|d| d.alive())) {
        for d in s.dots.drain(..) { d.destroy(); }
        let here = map.HerePoint();
        s.dots = p.stations.iter().enumerate().map(|(i, at)| {
            let o = place::child(here.transform().parent().gameObject(), &format!("Atlas_VCrisisStation_{i}"), here.gameObject().layer());
            o.transform().set_localPosition(on_map(ship, *at).xy0().with_z(-0.95));
            let r = o.add::<SpriteRenderer>();
            r.set_sprite(Pic::MapDot.get());
            Thing::of(r)
        }).collect();
        s.dots_for = k.id;
    }
    let pulse = if calm::on() { 1.1 } else { 1.1 + 0.2 * (engine::time() * 5.0).sin() };
    for (i, d) in s.dots.iter().enumerate().filter(|d| d.1.alive()) {
        d.show(show);
        let on = crisis::works(i);
        if show { d.size(if on { 1.0 } else { pulse }).color(if on { Color::rgb(0.35, 1.0, 0.4) } else { Color::rgb(1.0, 0.62, 0.15) }); }
    }
} }
pub fn begin() { DOTS.wake(); }
/// The crisis is over.
pub fn end() { if let Some(s) = &mut *S.borrow_mut() { for d in s.dots.drain(..) { d.destroy(); } s.dots_for = 0; } }
/// The ship is gone, and the overview with it.
pub fn gone() { S.take(); }

/// Tests: clicks this button.
pub fn press(id: u8) -> String {
    let (Some(k), Some(map)) = (kinds::find(id), open()) else { return "the overview is closed".into() };
    let Some(b) = map.infectedOverlay().transform().Find(&format!("Atlas_VCrisis_{id}")).live().filter(|t| t.gameObject().activeInHierarchy()).and_then(|t| t.get::<ButtonBehavior>().live()) else { return format!("{} has no button", k.key) };
    b.OnClick().Invoke();
    format!("{} clicked", k.key)
}
pub fn state() -> String { S.borrow().as_ref().map_or(String::new(), |s| format!("buttons {:?} dots {}", s.buttons.iter().map(|b| b.0).collect::<Vec<_>>(), s.dots.len())) }
