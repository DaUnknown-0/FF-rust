//! The cameras of Skeld and Mira: textures and materials The Other Roles makes for the Security Guard, and the end of its night vision.
use ff_base::prelude::*;
use tor::{Camouflager, Helpers, Morphling, Ninja, SurveillanceMinigamePatch};

/// The copy of the material that each screen has now. TOR makes a new one with every page.
static COPIES: MainCell<RefCell<Vec<Gc<Material>>>> = MainCell::new(RefCell::new(Vec::new()));
fn destroy_copies() { for m in COPIES.take() { if m.alive() { UObject::Destroy(*m); } } }
/// The game's own cameras; TOR asks for one more texture for each camera behind them.
const OWN: usize = 4;
fn give_back_textures(cams: SurveillanceMinigame) {
    let all = cams.textures();
    if all.len() <= OWN { return; }
    for t in &all.slice()[OWN..] { if t.alive() { RenderTexture::ReleaseTemporary(*t); } }
    cams.set_textures(Arr::refs(&all.slice()[..OWN])); // the game must not release them a second time
}
patch! { GONE = SurveillanceMinigame::M_OnDestroy, (this: SurveillanceMinigame); prefix { give_back_textures(this); destroy_copies(); Run } }
patch! { BEGIN = SurveillanceMinigame::M_Begin, (this: SurveillanceMinigame, task: PlayerTask); prefix { destroy_copies(); Run } }
patch! { SCREENS = SurveillanceMinigame::M_Update, (this: SurveillanceMinigame); postfix {
    let shared = [this.DefaultMaterial(), this.StaticMaterial()];
    for (i, screen) in this.ViewPorts().iter().enumerate() {
        if !screen.alive() { continue; }
        let now = screen.sharedMaterial(); // `material` would make a copy
        let old = COPIES.borrow().get(i).map_or(Material::NULL, |m| m.get());
        if old.same(now) { continue; }
        let mut copies = COPIES.borrow_mut();
        if copies.len() <= i { copies.resize_with(i + 1, Gc::default); }
        copies[i].set(if shared.iter().any(|s| s.same(now)) { Material::NULL } else { now });
        drop(copies);
        if old.alive() { UObject::Destroy(old); }
    }
} }

/// Everybody and every body looks as before the lights went out. TOR stops at the first body whose player has left.
fn normal_looks() {
    let (hidden, morphed) = (Camouflager::camouflageTimer() > 0.0, Morphling::morphTimer() > 0.0);
    let target = now::data(Morphling::morphTarget());
    for p in now::players() {
        if now::data(p).is_none() { continue; }
        if hidden { Helpers::setLook(p, "", 6, "", "", "", "", false); }
        else if let (true, Some(t)) = (morphed && p.same(Morphling::morphling()), target) {
            let o = t.DefaultOutfit();
            Helpers::setLook(p, t.PlayerName(), o.ColorId(), o.HatId(), o.VisorId(), o.SkinId(), o.PetId(), false);
        } else if !(p.same(Ninja::ninja()) && Ninja::invisibleTimer() > 0.0) { Helpers::setDefaultLook(p, false); }
    }
    let Some(game) = GameData::Instance().live() else { return };
    let (front, back) = (Palette::PlayerColors(), Palette::ShadowColors());
    for body in UObject::find_all::<DeadBody>(false).iter() {
        let owner = game.GetPlayerById(body.ParentId());
        if owner.is_null() { continue; }
        let color = owner.DefaultOutfit().ColorId() as usize;
        let (Some(front), Some(back)) = (front.slice().get(color), back.slice().get(color)) else { continue };
        let Some(r) = body.bodyRenderers().iter().next().filter(|r| r.alive()) else { continue };
        r.material().SetColor("_BackColor", (*back).into());
        r.material().SetColor("_BodyColor", (*front).into());
    }
}
patch_tor! { NIGHT_VISION = SurveillanceMinigamePatch::M_resetNightVision, (); prefix {
    let result = guard(|| {
        for o in SurveillanceMinigamePatch::nightVisionOverlays().to_vec() { if o.alive() { UObject::Destroy(o); } }
        SurveillanceMinigamePatch::set_nightVisionOverlays(&tor::List_GameObject::NULL);
        if SurveillanceMinigamePatch::nightVisionIsActive() { SurveillanceMinigamePatch::set_nightVisionIsActive(false); normal_looks(); }
    });
    match result { Ok(()) => Skip, Err(e) => { warning!("[TorCrashGuards] resetNightVision rebuild failed, falling back to TOR's own: {e}"); Run } }
} }
