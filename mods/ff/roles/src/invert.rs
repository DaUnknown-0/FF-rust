//! The modifier Invert: the picture can be inverted too, and it can be called Drunk.
use crate::shared::*;
use ff_base::prelude::*;
use tor::{CustomOptionHolder, Helpers, Invert, RPCProcedure, RoleInfo};

static VISION: Opt = Opt::new();
static DRUNK: Opt = Opt::new();
pub fn create_options() {
    let (invert, last) = (CustomOptionHolder::modifierInvert(), CustomOptionHolder::modifierInvertDuration());
    VISION.on_off(1290, Kind::Modifier, "Inverted Vision", false, With { parent: Some(&invert), ..With::NONE });
    VISION.title("uts.invertvision.option_name");
    place_after(&last, &[&VISION]);
    DRUNK.on_off(1311, Kind::Modifier, "Rename to Drunk", false, With { parent: Some(&invert), on_change: Some(|| rename(DRUNK.bool())), ..With::NONE });
    DRUNK.always();
    DRUNK.title("uts.drunkrename.option_name");
    place_after(&last, &[&DRUNK]);
    let again = || { RENAMED.set(false); rename(DRUNK.bool()); };
    again();
    loc::on_language(again);
}

static RENAMED: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
fn rename(on: bool) {
    if !on && !RENAMED.get() { return; }
    let name = tr(if on { "uts.drunkrename.name_drunk" } else { "uts.drunkrename.name_invert_original" });
    let about = tr(if on { "uts.drunkrename.intro_desc_drunk" } else { "uts.drunkrename.intro_desc_invert" });
    CustomOptionHolder::modifierInvert().set_name(Helpers::cs(YELLOW, name.as_str()));
    CustomOptionHolder::modifierInvertQuantity().set_name(trf("uts.drunkrename.quantity_label", &[&name]).as_str());
    CustomOptionHolder::modifierInvertDuration().set_name(tr(if on { "uts.drunkrename.duration_label_drunk" } else { "uts.drunkrename.duration_label_invert" }).as_str());
    let role = RoleInfo::invert();
    role.set_name(name.as_str());
    role.set_introDescription(about.as_str());
    role.set_shortDescription(about.as_str());
    RENAMED.set(on);
    info!("[DrunkRename] Rename {}.", if on { "applied" } else { "reverted" });
}
const YELLOW: Color = Color::new(1.0, 0.92156863, 0.015686275, 1.0);

/// A white layer over everything whose blending turns every colour around. Made when it is first needed.
struct State { layer: Held<SpriteRenderer>, material: RefCell<Option<Gc<Material>>>, missing: Cell<bool>, on: Cell<bool> }
static S: MainCell<State> = MainCell::new(State { layer: Held::new(SpriteRenderer::NULL), material: RefCell::new(None), missing: Cell::new(false), on: Cell::new(false) });
patch_tor! { RESET = RPCProcedure::M_resetVariables, ();
    postfix { if let Some(l) = S.layer.replace(SpriteRenderer::NULL).live() { UObject::Destroy(l.gameObject()); } S.on.set(false); }
}
fn active() -> bool {
    if Invert::meetings() <= 0 || !VISION.bool() { return false; }
    let Some(me) = now::me().filter(|p| living(*p)) else { return false };
    Invert::invert().to_vec().iter().any(|p| p.alive() && p.PlayerId() == me.PlayerId())
}
fn material() -> Option<Material> {
    if let Some(m) = &*S.material.borrow() { return Some(m.get()); }
    if S.missing.get() { return None; }
    let shader = Shader::Find("Hidden/Internal-Colored");
    if !shader.alive() { S.missing.set(true); warning!("[InvertVision] Hidden/Internal-Colored not found, inverted vision unavailable."); return None; }
    let m = Material::new(shader);
    keep(m);
    m.SetColor("_Color", Color::WHITE);
    // one minus what is there, zero, no depth, always, both sides
    for (name, v) in [("_SrcBlend", 4), ("_DstBlend", 0), ("_ZWrite", 0), ("_ZTest", 8), ("_Cull", 0)] { m.SetInt(name, v); }
    *S.material.borrow_mut() = Some(Gc::new(m));
    Some(m)
}
every_frame! { TICK @4; {
    let on = active();
    if !on && !S.on.get() { return; }
    stay();
    let (Some(hud), Some(material)) = (now::hud(), material()) else { return };
    S.on.set(on);
    let mut layer = S.layer.get();
    if !layer.alive() || !layer.transform().parent().same(hud.transform()) {
        if !on || !hud.FullScreen().alive() { return; }
        layer = instantiate(hud.FullScreen(), hud.transform());
        layer.set_name("UsefulInvertOverlay");
        layer.set_material(material);
        layer.set_color(Color::WHITE);
        layer.gameObject().SetActive(false);
        stream::hide(layer.gameObject());
        S.layer.set(layer);
    }
    if on && !layer.enabled() { layer.set_enabled(true); }
    if engine::active_self(layer.gameObject()) != on { layer.gameObject().SetActive(on); }
} }
