//! Entries of the lobby menu (the one button in the corner of the lobby). The menu itself is drawn by the package `lobby`.
//! Other mods add theirs through the AppDomain: "UTS.LobbyMenu.Add".
use super::now;
use il2::host::{set_data, Managed};
use il2::prelude::*;
use il2::{net_fn, on_load};

pub struct Entry { pub id: String, pub order: i32, pub color: Color, visible: Box<dyn Fn() -> bool>, label: Box<dyn Fn() -> String>, click: Box<dyn Fn()> }
impl Entry {
    pub fn visible(&self) -> bool { now::gallery() || guard(|| (self.visible)()).unwrap_or(false) }
    pub fn label(&self) -> String { guard(|| (self.label)()).unwrap_or_default() }
    pub fn click(&self) { if let Err(e) = guard(|| (self.click)()) { error!("lobby menu {}: {e}", self.id); } }
}
static ALL: MainCell<RefCell<Vec<std::rc::Rc<Entry>>>> = MainCell::new(RefCell::new(Vec::new()));
static BADGES: MainCell<RefCell<Vec<(&'static str, fn() -> i32)>>> = MainCell::new(RefCell::new(Vec::new()));
/// Adds an entry or replaces the one with the same id. Lower `order` comes first.
pub fn add(id: &str, order: i32, visible: impl Fn() -> bool + 'static, label: impl Fn() -> String + 'static, color: Color, click: impl Fn() + 'static) {
    let mut a = ALL.borrow_mut();
    a.retain(|e| e.id != id);
    a.push(std::rc::Rc::new(Entry { id: id.into(), order, color, visible: Box::new(visible), label: Box::new(label), click: Box::new(click) }));
    a.sort_by_key(|e| e.order);
}
/// A number on the entry: things that want a look.
pub fn badge(id: &'static str, count: fn() -> i32) { let mut b = BADGES.borrow_mut(); b.retain(|x| x.0 != id); b.push((id, count)); }
pub fn badge_of(id: &str) -> i32 { let f = BADGES.borrow().iter().find(|b| b.0 == id).map(|b| b.1); f.map_or(0, |f| guard(f).unwrap_or(0).max(0)) }
/// The sum of all badges of visible entries.
pub fn badges() -> i32 { entries().iter().filter(|e| e.visible()).map(|e| badge_of(&e.id)).sum() }
/// All entries in order. A copy: a click may add entries.
pub fn entries() -> Vec<std::rc::Rc<Entry>> { ALL.borrow().clone() }

on_load! {
    let add_from_outside = net_fn!("System.Action{string,int,System.Func{bool},System.Func{string},System.Action,UnityEngine.Color}", |id: Str, order: i32, visible: Managed, label: Managed, click: Managed, color: Color| {
        if id.is_null() || id.is_empty() || label.is_null() || click.is_null() { return; }
        add(&id.to_string(), order,
            move || visible.is_null() || thunk!("call|System.Func{bool}|Invoke" => bool, &visible => &Managed),
            move || { let s = thunk!("call|System.Func{string}|Invoke" => Str, &label => &Managed); if s.is_null() { String::new() } else { s.to_string() } },
            color, move || thunk!("call|System.Action|Invoke" => (), &click => &Managed));
    });
    set_data("UTS.LobbyMenu.Add", &add_from_outside);
}
/// A local on/off switch on the page of Unknown's Collection in the Mod Options ("Unknowns.Options.Toggles").
pub fn external_toggle(title: impl Fn() -> String + 'static, get: impl Fn() -> bool + 'static, set: impl Fn(bool) + 'static) {
    let title = net_fn!("System.Func{string}", | | -> Str { Str::new(&title()) });
    let get = net_fn!("System.Func{bool}", | | -> bool { get() });
    let set = net_fn!("System.Action{bool}", |on: bool| { set(on) });
    thunk!("call|TorRust.Box|AddRow" => (), Str::new("Unknowns.Options.Toggles") => Str, &title => &Managed, &get => &Managed, &set => &Managed);
}
