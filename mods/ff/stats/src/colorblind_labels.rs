//! In the game's mode for the colour-blind: the name of the colour under the dots on the map and under the icons of the
//! Hacker's admin table.
use ff_base::prelude::*;
use std::rc::Rc;
use tor::{Hacker, MapBehaviourPatch, Trapper};

pub fn on() -> bool { DataManager::Settings().Accessibility().ColorBlindMode() }

/// What a label says: the number of a colour or one of these.
const HIDDEN: i32 = -1;
const LIGHT: i32 = 1000;
const DARK: i32 = 1001;
/// `scale`: the size of the icon it was fitted to.
struct Label { icon: Gc<Transform>, text: Gc<TextMeshPro>, says: Cell<i32>, scale: Cell<f32> }
static LABELS: MainCell<RefCell<Vec<Rc<Label>>>> = MainCell::new(RefCell::new(Vec::new()));

/// A copy of the game's own label for the colour-blind, so that it looks the same.
fn make(icon: Transform) -> Option<Rc<Label>> {
    let t = instantiate(now::me()?.cosmetics().live()?.colorBlindText().live()?, icon);
    t.set_name("UTSColorblindLabel");
    t.gameObject().set_layer(icon.gameObject().layer());
    t.set_enableWordWrapping(false);
    t.set_alignment(TextAlignmentOptions::Center);
    t.set_color(Color::WHITE);
    if let (Some(s), Some(m)) = (icon.get::<SpriteRenderer>().live(), t.get::<MeshRenderer>().live()) { m.set_sortingLayerID(s.sortingLayerID()); m.set_sortingOrder(s.sortingOrder() + 5); }
    let x = Rc::new(Label { icon: Gc::new(icon), text: Gc::new(t), says: Cell::new(HIDDEN), scale: Cell::new(0.0) });
    let mut l = LABELS.borrow_mut();
    l.retain(|x| x.text.get().alive());
    l.push(x.clone());
    Some(x)
}
/// Puts the label under an icon, changes or hides it. Free of charge while nothing changes.
fn label(icon: Transform, says: i32, size: f32, y: f32) {
    let known = LABELS.borrow().iter().find(|x| x.icon.get() == icon && x.text.get().alive()).cloned();
    if says == HIDDEN && known.is_none() { return; }
    let Some(x) = known.or_else(|| make(icon)) else { return };
    let t = x.text.get();
    if x.says.replace(says) != says {
        t.gameObject().SetActive(says != HIDDEN);
        match says { HIDDEN => {} LIGHT => t.set_text(tr("uts.colorblind.light")), DARK => t.set_text(tr("uts.colorblind.dark")), c => t.set_text(Palette::GetColorName(c)) }
    }
    if says == HIDDEN { return; }
    let scale = icon.lossyScale().x.abs();
    if x.scale.replace(scale) == scale { return; }
    // the same size on screen whatever the size of the icon
    let k = if scale > 0.0001 { 1.0 / scale } else { 1.0 };
    t.transform().set_localScale(v3(size * k, size * k, 1.0));
    t.transform().set_localPosition(v3(0.0, y * k, -0.05));
}
/// Nothing to write and nothing to hide.
fn idle(on: bool) -> bool { !on && LABELS.borrow().is_empty() }

// Both after The Other Roles, which makes the dots and gives the icons their colours.
patch! { MAP = MapBehaviour::M_FixedUpdate, (this: MapBehaviour); postfix @LOW {
    let on = on();
    if idle(on) { return; }
    // the Trapper's anonymous map has grey dots
    let show = on && !(Trapper::anonymousMap() && now::me().is_some_and(|m| Trapper::trapper().live() == Some(m)));
    for (id, dot) in MapBehaviourPatch::herePoints().to_vec() {
        if !dot.alive() { continue; }
        // the colour the dot has: a Morphling shows another one than his own
        let color = now::player(id).filter(|_| show).map(|p| p.CurrentOutfit()).filter(|o| !o.is_null()).map_or(HIDDEN, |o| o.ColorId());
        label(dot.transform(), if (0..Palette::PlayerColors().len() as i32).contains(&color) { color } else { HIDDEN }, 0.55, -0.32);
    }
} }
patch! { ADMIN = CounterArea::M_UpdateCount, (this: CounterArea, count: i32); postfix @LOW {
    let on = on();
    if idle(on) { return; }
    let hacking = on && Hacker::hackerTimer() > 0.0 && now::me().is_some_and(|m| Hacker::hacker().live() == Some(m));
    for icon in this.myIcons().copy() {
        if !icon.alive() { continue; }
        let says = if hacking && icon.gameObject().activeSelf() { icon_color(icon.get()) } else { HIDDEN };
        label(icon.transform(), says, 0.45, -0.28);
    }
} }
fn icon_color(r: SpriteRenderer) -> i32 {
    let Some(m) = r.live().and_then(|r| r.sharedMaterial().live()).filter(|m| m.HasProperty_String("_BodyColor")) else { return HIDDEN };
    let color = nearest(m.GetColor("_BodyColor"), Palette::PlayerColors().slice());
    if !Hacker::onlyColorType() { color } else if color == 7 { LIGHT } else { DARK }
}
/// The number of the colour, -1 when none is close.
fn nearest(c: Color, all: &[Color32]) -> i32 {
    let distance = |p: &Color32| { let p = Color::from(*p); (p.r - c.r).abs() + (p.g - c.g).abs() + (p.b - c.b).abs() };
    all.iter().map(distance).enumerate().filter(|d| d.1 < 0.02).min_by(|a, b| a.1.total_cmp(&b.1)).map_or(-1, |d| d.0 as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colors() {
        let c = |r, g, b| Color32 { r, g, b, a: 255 };
        let all = [c(255, 0, 0), c(0, 255, 0), c(1, 255, 0)];
        assert_eq!((nearest(Color::rgb(0.0, 1.0, 0.0), &all), nearest(Color::rgb(0.004, 1.0, 0.0), &all), nearest(Color::rgb(0.5, 0.5, 0.0), &all)), (1, 2, -1));
    }
}
