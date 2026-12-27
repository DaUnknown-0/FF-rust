//! The Other Roles' code that runs all the time, in Rust: `HudManager.Update` (names, buttons), `PlayerControl.FixedUpdate`
//! (targets, outlines, ticks of the roles) and `CustomButton.HudUpdate`. What everybody needs is done here; what belongs to one
//! role calls The Other Roles' own function, but only for the player who has the role, or when a role has just changed.
//! The corrections of Forgotten Fixes to these routines are part of it.
#![allow(non_upper_case_globals)]
mod buttons;
mod gates;
mod hud;
mod info;
mod outlines;
mod roles;
mod tags;
mod target;
mod tick;

use ff_base::prelude::*;
use il2::hook::Count;

il2::cfg! { DIET: bool = ("Performance", "TOR Frame Diet", true, "Run TOR's per-frame code (HUD, buttons, player FixedUpdate) from copies that do not litter the il2cpp heap. Off = TOR's original."); }

/// One step of a routine: when it fails, the others still run, and the log says so five times.
macro_rules! step { ($name:literal, $body:expr) => {{
    static COUNT: il2::hook::Count = il2::hook::Count::new();
    COUNT.run(concat!("frame ", $name), (), || { $body; })
}}; }
pub(crate) use step;
/// The same for many callers of one place (the buttons).
pub(crate) fn guarded(count: &Count, name: &str, f: impl FnOnce()) { count.run(name, (), f) }

/// The round runs, and it is not the game's own Hide N Seek.
fn running() -> bool {
    if !now::started() { return false; }
    let m = GameOptionsManager::Instance();
    !m.is_null() && m.currentGameOptions().GameMode() != GameModes::HideNSeek
}

patch_tor! { HUD = tor::HudManagerUpdatePatch::M_Postfix, (this: HudManager); when { DIET.get() } prefix @LAST { if running() { hud::frame(this); } Skip } }
patch_tor! { TICK = tor::PlayerControlFixedUpdatePatch::M_Postfix, (this: PlayerControl); when { DIET.get() } prefix @LAST { if running() { tick::tick(this); } Skip } }
patch_tor! { BUTTONS = tor::CustomButton::M_HudUpdate, (); when { DIET.get() } prefix @LAST { buttons::frame(); Skip } }
patch_tor! { TARGET = tor::PlayerControlFixedUpdatePatch::M_setTarget, (crew_only: bool, in_vents: bool, spared: tor::List_PlayerControl, from: PlayerControl) -> (result: PlayerControl); when { DIET.get() }
    prefix @LAST { result = target::nearest(crew_only, in_vents, &spared, from); Skip }
}
patch_tor! { MUSHROOM = tor::Helpers::M_MushroomSabotageActive, () -> (result: bool); prefix @LAST { result = now::mushroom_mixup(); Skip } }

/// Writes that would change nothing are left out: they mark materials, meshes and layouts as changed.
pub(crate) mod write {
    use super::*;
    pub fn active(o: GameObject, on: bool) { if o.alive() && engine::active_self(o) != on { o.SetActive(on); } }
    pub fn enabled(r: impl Is<Renderer>, on: bool) { let r: Renderer = r.up(); if r.enabled() != on { r.set_enabled(on); } }
    pub fn color(r: SpriteRenderer, c: Color) { if r.color() != c { r.set_color(c); } }
    pub fn local(t: Transform, to: Vector3) { if engine::local_position(t.obj()) != to { t.set_localPosition(to); } }
    /// The text of a label, which it may hold in another buffer after SetText(char[]).
    pub fn text(l: impl Is<TMP_Text>, units: &[u16]) {
        let l: TMP_Text = l.up();
        if l.m_IsTextBackingStringDirty() || l.m_text().units() != units { l.set_text(unsafe { Str(il2::api::string_new_utf16(units.as_ptr(), units.len() as i32)) }); }
    }
    pub fn text_color(l: impl Is<TMP_Text>, c: Color) { let l: TMP_Text = l.up(); if l.m_fontColor() != c { l.set_color(c); } }
}
