//! TOR's buttons: a click that throws, a HUD whose buttons were only half made, the reveal button of Prop Hunt, the debug keys.
use crate::{dotnet, repaired, swallowed};
use ff_base::prelude::*;
use tor::{Bomber, CustomButton, DebugManager, HudManagerStartPatch, PropHunt, TheOtherRolesPlugin};

patch_tor! { CLICK = CustomButton::M_onClickEvent, (this: CustomButton);
    postfix {
        // a blanked plant leaves the button waiting for a bomb that does not exist
        if Bomber::isPlanted() && Bomber::bomb().is_null() && now::me().is_some_and(|me| Bomber::bomber() == me) {
            Bomber::set_isPlanted(false);
            repaired("H9", "plant was blanked but isPlanted stayed set, button re-armed");
        }
    }
    finalizer |e| { swallowed("A5", "a button click", e) }
}

/// A prop that can be revealed right now.
fn somebody_to_reveal() -> bool {
    let known = PropHunt::isCurrentlyRevealed();
    now::players().into_iter().any(|p| now::data(p).is_some_and(|d| !d.Disconnected() && !d.IsDead() && d.Role().live().is_some_and(|r| !r.IsImpostor())) && !known.has(&p.PlayerId()))
}
patch_tor! { MADE = HudManagerStartPatch::M_createButtonsPostfix, (hud: HudManager); state (old: usize);
    prefix { old = CustomButton::buttons().len(); Run }
    postfix {
        let Some(reveal) = HudManagerStartPatch::propHuntRevealButton().some() else { return };
        let (usable, click) = (reveal.CouldUse(), reveal.InitialOnClick());
        reveal.set_CouldUse(&net_fn!("ask", | | -> bool { thunk!("call|System.Func{bool}|Invoke" => bool, &usable => &Managed) && somebody_to_reveal() }));
        let guarded = net_fn!("action", | | { if somebody_to_reveal() { thunk!("call|System.Action|Invoke" => (), &click => &Managed); } });
        reveal.set_InitialOnClick(&guarded);
        reveal.set_OnClick(&guarded);
    }
    finalizer |e| {
        // TOR tries again later: what this try has made must be gone by then
        if e.is_some() {
            let all = CustomButton::buttons();
            let new = all.to_vec().split_off(old.min(all.len()));
            for _ in &new { all.remove_at(all.len() - 1); }
            dotnet::forget_statics("TheOtherRoles.HudManagerStartPatch", &new.iter().map(|b| &b.0).collect::<Vec<_>>());
            new.iter().filter(|b| !b.is_null()).for_each(take_down);
            HudManagerStartPatch::set_initialized(false);
        }
        false
    }
}
fn take_down(b: &CustomButton) {
    if let Some(a) = b.actionButton().live() { a.gameObject().SetActive(false); UObject::Destroy(a.gameObject()); }
    let (never, nothing) = (net_fn!("ask", | | -> bool { false }), net_fn!("action", | | {}));
    b.set_HasButton(&never);
    b.set_CouldUse(&never);
    for set in [CustomButton::set_OnClick, CustomButton::set_InitialOnClick, CustomButton::set_OnMeetingEnds, CustomButton::set_OnEffectEnds] { set(b, &nothing); }
    b.set_hudManager(HudManager::NULL);
}

// TOR hashes its debug password every frame. The hash is of the password of TOR's authors; a new value counts within a second.
const PASSWORD: &str = "d1f51dfdfd8d38027fd2ca9dfeb299399b5bdee58e6c0b3b5e9a45cd4e502848";
static DEBUG: MainCell<Cell<(f32, bool)>> = MainCell::new(Cell::new((0.0, false)));
patch_tor! { DEBUG_KEYS = DebugManager::M_Postfix, (keyboard: KeyboardJoystick); prefix {
    let (next, mut open) = DEBUG.get();
    let t = engine::real_time();
    if t >= next {
        open = kit::hex(&kit::sha256(thunk!("get|BepInEx.Configuration.ConfigEntry{string}|Value" => Str, &TheOtherRolesPlugin::DebugMode() => &Managed).to_string().as_bytes())) == PASSWORD;
        DEBUG.set((t + 1.0, open));
    }
    if open { Run } else { Skip }
} }
