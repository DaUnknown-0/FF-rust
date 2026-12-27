//! What several role features share: the place of an option in the list, buttons on TOR's grid, marks on the map.
use ff_base::prelude::*;
use il2::hook::Count;
use il2::host::{Managed, Thunk};
use tor::{CustomButton, CustomOption};

/// Shows `options` right below `anchor` in the settings (at the end of the list without it).
pub fn place_after(anchor: &CustomOption, options: &[&Opt]) {
    let all = CustomOption::options();
    for o in options { all.remove(o.opt()); }
    let at = all.to_vec().iter().position(|o| o.same(anchor)).map_or(all.len(), |i| i + 1);
    for (i, o) in options.iter().enumerate() { all.insert(at + i, o.opt()); }
}

/// The holder of a role is the local player.
pub fn is_me(p: PlayerControl) -> bool { p.alive() && p.same(PlayerControl::LocalPlayer()) }
pub fn living(p: PlayerControl) -> bool { now::data(p).is_some_and(|d| !d.IsDead()) }
pub fn living_me(p: PlayerControl) -> bool { is_me(p) && living(p) }
pub fn i_can_move() -> bool { now::me().is_some_and(|p| p.CanMove()) }

static TOGETHER: MainCell<Cell<Option<bool>>> = MainCell::new(Cell::new(None));
/// Everybody had the mod when this round's intro ended. `otherwise`: the answer before that and in freeplay, which has no intro.
pub fn together(otherwise: bool) -> bool { TOGETHER.get().unwrap_or(otherwise) }
patch! { INTRO = IntroCutscene::M_OnDestroy, (this: IntroCutscene); prefix @MAX { TOGETHER.set(Some(ports::everyone_has_mod())); Run } }
patch! { JOIN = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix @FIRST { TOGETHER.set(None); } }

static CALLS: Count = Count::new();
extern "C" fn run(f: usize) { let f: fn() = unsafe { core::mem::transmute(f) }; CALLS.run("role button", (), f) }
extern "C" fn ask(f: usize) -> i32 { let f: fn() -> bool = unsafe { core::mem::transmute(f) }; CALLS.run("role button", false, f) as i32 }
pub fn action(f: fn()) -> Managed { host::action(run, f as usize) }
pub fn question(f: fn() -> bool) -> Managed { host::func_bool(ask, f as usize) }
pub fn nothing() {}

pub const KEY_C: i32 = 99;
pub const KEY_G: i32 = 103;
pub const KEY_H: i32 = 104;
pub const KEY_L: i32 = 108;
/// A button of a role without a cooldown. The HUD is new in every lobby and round, and so are the buttons.
pub struct RoleButton<'a> { pub click: fn(), pub shown: fn() -> bool, pub usable: fn() -> bool, pub meeting_ends: fn(), pub icon: Sprite, pub at: Vector3, pub key: i32, pub text: &'a str }
impl RoleButton<'_> {
    pub fn add(self, hud: HudManager) -> CustomButton {
        let b = CustomButton::new(&action(self.click), &question(self.shown), &question(self.usable), &action(self.meeting_ends), self.icon, self.at, hud, Some(self.key), false, self.text);
        b.set_MaxTimer(0.0);
        b.set_Timer(-1.0);
        stream::hide(b.actionButtonGameObject());
        b
    }
}
pub type Kept = MainCell<RefCell<Option<CustomButton>>>;
pub const fn kept() -> Kept { MainCell::new(RefCell::new(None)) }
/// The button for a call into .NET, without a borrow that the call could run into.
pub fn get(b: &Kept) -> Option<CustomButton> { b.borrow().clone() }
/// Ends a running effect of a button and starts its cooldown.
pub fn stop_effect(b: &CustomButton) {
    b.set_isEffectActive(false);
    b.set_Timer(b.MaxTimer());
    if let Some(a) = b.actionButton().live() { a.cooldownTimerText().set_color(Palette::EnabledColor()); }
}

/// A member of a mod that may be missing: looked up once, when it is first needed (all mods are loaded by then).
pub struct Optional { member: Thunk, there: MainCell<Cell<Option<bool>>> }
impl Optional {
    pub const fn new(what: &'static str) -> Self { Self { member: Thunk::new(what), there: MainCell::new(Cell::new(None)) } }
    pub fn there(&self) -> bool {
        self.there.get().unwrap_or_else(|| { let t = guard(|| self.member.get()).is_ok(); self.there.set(Some(t)); t })
    }
}

/// A point of the world, below the parent of the map's HerePoint. `z`: smaller is in front.
pub fn on_map(world: Vector3, z: f32) -> Option<Vector3> {
    let ship = ShipStatus::Instance().live()?;
    let p = world / ship.MapScale();
    Some(v3(if ship.transform().localScale().x < 0.0 { -p.x } else { p.x }, p.y, z))
}
/// A copy of the player dot of the map.
pub fn dot(map: MapBehaviour, name: &str) -> SpriteRenderer {
    let m = instantiate(map.HerePoint(), map.HerePoint().transform().parent());
    m.set_name(name);
    m
}
/// One centred line of text in the world, drawn `above` a sprite.
pub fn world_text(parent: Transform, name: &str, at: Vector3, size: f32, like: SpriteRenderer, above: i32) -> TextMeshPro {
    let go = GameObject::named(name);
    go.set_layer(like.gameObject().layer());
    go.transform().SetParent_Transform_Boolean(parent, false);
    go.transform().set_localPosition(at);
    let t = go.add::<TextMeshPro>();
    t.set_fontSize(size);
    t.set_enableWordWrapping(false);
    t.set_alignment(TextAlignmentOptions::Center);
    if let Some(r) = go.get::<MeshRenderer>().live() { r.set_sortingLayerID(like.sortingLayerID()); r.set_sortingOrder(like.sortingOrder() + above); }
    t
}
