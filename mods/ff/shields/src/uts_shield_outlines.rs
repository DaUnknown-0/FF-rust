//! Outlines of all shielded players, those of The Other Roles included; who has several changes the colour twice a second.
use crate::shield::Ids;
use crate::{anti_start_kill, early_death_shield, newcomer_shield};
use ff_base::prelude::*;
use tor::{Armored, Camouflager, Medic, Morphling, TORMapOptions};

icall! { fn fixed_time() -> f32 = "UnityEngine.Time::get_fixedTime" }
static DRAWN: MainCell<Cell<(f32, i32)>> = MainCell::new(Cell::new((-1.0, 0)));
/// Whose outline we have painted: only those are switched off again.
static PAINTED: MainCell<Cell<Ids>> = MainCell::new(Cell::new(Ids::NONE));
static NAMES: MainCell<Cell<Option<(i32, i32)>>> = MainCell::new(Cell::new(None));
pub fn reset() { PAINTED.set(Ids::NONE) }

// While nobody has a shield, only every fourth frame looks whether that is still so.
late_frame! { PAINT @4; {
    let mut painted = PAINTED.get();
    let ours = newcomer_shield::LIST.active() || anti_start_kill::LIST.active() || early_death_shield::LIST.active();
    // nearly always nobody has a shield: only the holders are read then, not whether they still exist
    let (medic, armored) = (Medic::shielded(), Armored::armored());
    let first = if TORMapOptions::shieldFirstKill() { TORMapOptions::firstKillPlayer() } else { PlayerControl::NULL };
    if !ours && medic.is_null() && first.is_null() && armored.is_null() && painted.is_empty() { return; }
    stay();
    let Some(me) = now::me() else { return };
    // The Other Roles paints outlines in FixedUpdate only: between two of them ours stay as they are.
    let step = (engine::time() / 0.5) as i32;
    let at = (fixed_time(), step);
    if DRAWN.replace(at) == at { return; }
    let (medic, first, armored) = (medic.live(), first.live(), armored.live());
    if !ours && medic.is_none() && first.is_none() && armored.is_none() && painted.is_empty() { return; }

    let mixup = ports::mixup_active();
    let hidden = mixup || Camouflager::camouflageTimer() > 0.0 || now::mushroom_mixup();
    let (outline, outline_color) = NAMES.get().unwrap_or_else(|| { let n = (Shader::PropertyToID("_Outline"), Shader::PropertyToID("_OutlineColor")); NAMES.set(Some(n)); n });
    let armored = armored.filter(|_| now::dead(me) && !Armored::isBrokenArmor());
    let morphed = if Morphling::morphTimer() > 0.0 { Morphling::morphling().live().zip(Morphling::morphTarget().live()) } else { None };
    for p in PlayerControl::AllPlayerControls().iter().filter(|p| p.alive()) {
        let id = p.PlayerId();
        if hidden {
            painted.remove(id);
            if mixup { if let Some(m) = material(p) { m.SetFloat_Int32_Single(outline, 0.0); } }
            continue;
        }
        let mut colors = [Color::WHITE; 6];
        let mut n = 0;
        let mut add = |on: bool, c: Color| if on { colors[n] = c; n += 1; };
        if crate::living(p) {
            // A morphed Morphling shows the shields of the player he looks like.
            let shown = morphed.filter(|m| m.0 == p).map_or(id, |m| m.1.PlayerId());
            add(medic.is_some_and(|m| m.PlayerId() == shown) && Medic::shieldVisible(p), Medic::shieldedColor());
            add(first.is_some_and(|f| f.PlayerId() == shown), Color::BLUE);
            add(armored == Some(p), Color::YELLOW);
            add(newcomer_shield::LIST.has(shown), newcomer_shield::COLOR);
            add(anti_start_kill::LIST.has(shown), anti_start_kill::COLOR);
            add(early_death_shield::LIST.has(shown), early_death_shield::COLOR);
        }
        if n == 0 && !painted.has(id) { continue; }
        let Some(m) = material(p) else { continue };
        m.SetFloat_Int32_Single(outline, if n > 0 { 1.0 } else { 0.0 });
        if n == 0 { painted.remove(id); continue; }
        m.SetColor_Int32_Color(outline_color, colors[step as usize % n]);
        painted.add(id);
    }
    PAINTED.set(painted);
} }
fn material(p: PlayerControl) -> Option<Material> { p.cosmetics().live()?.currentBodySprite().some()?.BodySprite().live()?.material().live() }
