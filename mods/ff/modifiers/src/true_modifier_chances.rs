//! Option "True Modifier Chances": every copy of a modifier rolls its own percentage. TOR draws from a pool of tickets instead,
//! where 10% can be certain. The host rolls before the assignment, and TOR then sees 100% for what won and 0% for the rest.
use crate::{multi_modifiers, shared::*, tiebreaker_multiple};
use ff_base::prelude::*;
use tor::{CustomOption, CustomOptionHolder as Holder, EventUtility, RoleId};

static ON: Opt = Opt::new();
pub fn create_options() {
    ON.on_off(1375, Kind::Modifier, "True Modifier Chances", false, With::HEADER);
    ON.title("uts.truemodifierchances.enabled");
    let all = CustomOption::options();
    all.remove(ON.opt());
    let hidden = Holder::modifiersAreHidden();
    all.insert(all.to_vec().iter().position(|o| o.same(&hidden)).unwrap_or(all.len()), ON.opt());
}
pub fn active() -> bool { ON.bool() }

/// One modifier of this assignment: copies that won, copies that were given.
#[derive(Clone, Copy)]
struct Rolled { role: RoleId, won: i32, given: i32 }
/// Filled only while TOR assigns.
static ROLLED: MainCell<RefCell<Vec<Rolled>>> = MainCell::new(RefCell::new(Vec::new()));
pub fn reset() { ROLLED.borrow_mut().clear(); }

/// Every modifier but the Lovers: (role, tenths of its chance, copies).
fn modifiers() -> [(RoleId, i32, i32); 11] {
    let mut mini = Holder::modifierMini().getSelection();
    if EventUtility::isEnabled() { mini = if mini == 0 && Holder::eventReallyNoMini().getBool() { 0 } else { 10 }; }
    let of = |role: RoleId, chance: CustomOption, copies: CustomOption| (role, chance.getSelection(), copies.getQuantity());
    [
        (RoleId::Tiebreaker, Holder::modifierTieBreaker().getSelection(), tiebreaker_multiple::quantity()),
        (RoleId::Mini, mini, multi_modifiers::mini_quantity()),
        of(RoleId::Bait, Holder::modifierBait(), Holder::modifierBaitQuantity()),
        of(RoleId::Bloody, Holder::modifierBloody(), Holder::modifierBloodyQuantity()),
        of(RoleId::AntiTeleport, Holder::modifierAntiTeleport(), Holder::modifierAntiTeleportQuantity()),
        of(RoleId::Sunglasses, Holder::modifierSunglasses(), Holder::modifierSunglassesQuantity()),
        of(RoleId::Vip, Holder::modifierVip(), Holder::modifierVipQuantity()),
        of(RoleId::Invert, Holder::modifierInvert(), Holder::modifierInvertQuantity()),
        of(RoleId::Chameleon, Holder::modifierChameleon(), Holder::modifierChameleonQuantity()),
        (RoleId::Armored, Holder::modifierArmored().getSelection(), multi_modifiers::armored_quantity()),
        (RoleId::Shifter, Holder::modifierShifter().getSelection(), 1),
    ]
}
fn name(r: RoleId) -> &'static str { r.name().unwrap_or("?") }
pub fn roll() {
    reset();
    if !active() || !now::am_host() { return; }
    let (mut won, mut lost, mut rolled) = (Vec::new(), Vec::new(), Vec::new());
    for (role, tenths, copies) in modifiers() {
        let hits = (0..copies).filter(|_| chance(tenths * 10)).count() as i32;
        rolled.push(Rolled { role, won: hits, given: 0 });
        if tenths <= 0 { continue; }
        if hits > 0 { won.push(format!("{} {hits}/{copies} @ {}%", name(role), tenths * 10)); } else { lost.push(format!("{} @ {}%", name(role), tenths * 10)); }
    }
    *ROLLED.borrow_mut() = rolled;
    info!("[TrueModifierChances] Rolled - won: [{}], lost: [{}].", won.join(", "), lost.join(", "));
}
/// The chance TOR shall use, None for its own.
pub fn selection(role: RoleId, multiply: bool) -> Option<i32> {
    let won = ROLLED.borrow().iter().find(|r| r.role == role)?.won;
    Some(if won <= 0 { 0 } else if multiply { 10 * won } else { 10 })
}
pub fn given(role: RoleId) { if let Some(r) = ROLLED.borrow_mut().iter_mut().find(|r| r.role == role) { r.given += 1; } }
pub fn report() {
    let mut l = ROLLED.take();
    if l.is_empty() { return; }
    l.retain(|r| r.won > 0);
    let lines: Vec<String> = l.iter().map(|r| format!("{} {}/{}", name(r.role), r.given, r.won)).collect();
    info!("[TrueModifierChances] Assigned (actual/won): [{}].", lines.join(", "));
    let dropped: i32 = l.iter().map(|r| r.won - r.given).sum();
    if dropped > 0 { info!("[TrueModifierChances] Modifier max-count cap discarded {dropped} winning copy/copies (raise \"Maximum Modifiers\" to fit them all)."); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_tor_sees() {
        assert_eq!(selection(RoleId::Bait, true), None);
        *ROLLED.borrow_mut() = vec![Rolled { role: RoleId::Bait, won: 2, given: 0 }, Rolled { role: RoleId::Vip, won: 0, given: 0 }];
        assert_eq!([(RoleId::Bait, true), (RoleId::Bait, false), (RoleId::Vip, true), (RoleId::Lover, true)].map(|(r, m)| selection(r, m)), [Some(20), Some(10), Some(0), None]);
        given(RoleId::Bait);
        assert_eq!(ROLLED.borrow()[0].given, 1);
        reset();
        assert_eq!(selection(RoleId::Vip, true), None);
    }
}
