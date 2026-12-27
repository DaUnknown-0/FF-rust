//! Who may wear the costumes: "The Unknown" only the author of the mod, the Feeling Cute ones also one other player. For everybody else
//! they are missing in the wardrobe, cannot be put on and are taken out of the saved outfit. Known by the hash of the account id.
use crate::{costume_hats::COSTUMES, feeling_cute_skin as skin};
use ff_base::prelude::*;

const SUSPECT: &str = "6000e7a041af292fa9c437cf6d85c0c0d813f67d354b55298fe25f5cb9c8a124";
const NO_HAT: &str = "hat_NoHat";
pub const NO_SKIN: &str = "skin_None";
/// Up to 1.7.6.3 cat and overalls were one hat.
const OLD_OVERALLS: &str = "hat_Feeling_Cute_Overalls";
const OVERALLS_CAT: &str = "hat_Feeling_Cute_Overalls_Cat";

struct State { author: Cell<bool>, suspect: RefCell<(String, bool)> }
static S: MainCell<State> = MainCell::new(State { author: Cell::new(false), suspect: RefCell::new((String::new(), false)) });

/// The account of this game. In the main menu there is no player yet, then the login knows it.
pub fn my_id() -> String {
    let id = now::my_data().map_or(Str::NULL, |d| d.Puid());
    if id.is_empty() { EOSManager::InstanceRaw().live().map_or(Str::NULL, |e| e.ProductUserId()).to_string() } else { id.to_string() }
}
fn i_am_author() -> bool { S.author.get() || { let yes = people::is_author_id(&my_id()); S.author.set(yes); yes } }
fn i_am_suspect() -> bool {
    let id = my_id();
    let mut s = S.suspect.borrow_mut();
    if s.0 != id { *s = (id.clone(), !id.is_empty() && kit::hex(&kit::sha256(id.as_bytes())) == SUSPECT); }
    s.1
}
fn cute(id: Str) -> bool { id.is(skin::ID) || COSTUMES[1..].iter().any(|c| id.is(c.id)) }
fn locked(id: Str) -> bool { id.is(COSTUMES[0].id) || cute(id) }
fn can_wear(id: Str) -> bool { if id.is(COSTUMES[0].id) { i_am_author() } else { !cute(id) || people::is_author_id(&my_id()) || i_am_suspect() } }
/// A Feeling Cute piece stays on until the account is known.
fn forbidden(id: Str) -> bool { !(can_wear(id) || cute(id) && my_id().is_empty()) }

// The wardrobe is built from these lists: what is missing here leaves no gap there.
patch! { HATS = HatManager::M_GetUnlockedHats, (this: HatManager) -> (list: Arr<HatData>);
    prefix { for c in COSTUMES[1..].iter().filter(|c| c.registered.get() && c.view().is_none()) { this.GetHatById(c.id); } Run }
    postfix {
        if list.is_null() { return; }
        let kept: Vec<_> = list.iter().filter(|h| h.alive() && can_wear(h.ProductId())).collect();
        if kept.len() != list.len() { list = Arr::refs(&kept); }
    }
}
patch! { SKINS = HatManager::M_GetUnlockedSkins, (this: HatManager) -> (list: Arr<SkinData>); postfix {
    if list.is_null() { return; }
    let kept: Vec<_> = list.iter().filter(|s| s.alive() && { let id = s.ProductId(); can_wear(id) && (skin::loaded() || !id.is(skin::ID)) }).collect();
    if kept.len() != list.len() { list = Arr::refs(&kept); }
} }
// With a controller choosing and putting on are two buttons.
patch! { EQUIP_HAT = HatsTab::M_ClickEquip, (this: HatsTab); prefix { if this.currentHat().live().is_some_and(|h| !can_wear(h.ProductId())) { Skip } else { Run } } }
patch! { EQUIP_SKIN = SkinsTab::M_ClickEquip, (this: SkinsTab); prefix { if can_wear(this.skinId()) { Run } else { Skip } } }
// An id out of the saved outfit or of another mod must not be announced.
patch! { SEND_HAT = PlayerControl::M_RpcSetHat, (this: PlayerControl, id: Str); prefix {
    if locked(id) && this == PlayerControl::LocalPlayer() && !can_wear(id) { id = Str::new(NO_HAT); info!("[UnknownHat] locked costume replaced with no hat."); }
    Run
} }
patch! { SEND_SKIN = PlayerControl::M_RpcSetSkin, (this: PlayerControl, id: Str); prefix {
    if locked(id) && this == PlayerControl::LocalPlayer() && !can_wear(id) { id = Str::new(NO_SKIN); info!("[UnknownHat] locked skin replaced with no skin."); }
    Run
} }
patch! { OPEN_HATS = HatsTab::M_OnEnable, (this: HatsTab); postfix { clean_outfit(); } }
patch! { OPEN_SKINS = SkinsTab::M_OnEnable, (this: SkinsTab); postfix { clean_outfit(); } }

/// The saved outfit and the one on the player.
pub fn clean_outfit() {
    let saved = DataManager::Player().some().and_then(|p| p.Customization().some());
    let me = now::me().and_then(|p| Some((p, now::data(p)?.DefaultOutfit())));
    split_overalls(saved, me);
    if let Some(s) = saved {
        if forbidden(s.Hat()) { s.set_Hat(NO_HAT); }
        if forbidden(s.Skin()) { s.set_Skin(NO_SKIN); }
    }
    if let Some((p, o)) = me {
        if forbidden(o.HatId()) { p.RpcSetHat(NO_HAT); }
        if forbidden(o.SkinId()) { p.RpcSetSkin(NO_SKIN); }
    }
}
/// The old hat becomes the cat and the overalls for those who may wear them, else nothing.
fn split_overalls(saved: Option<PlayerCustomizationData>, me: Option<(PlayerControl, NetworkedPlayerInfo_PlayerOutfit)>) {
    let (saved, me) = (saved.filter(|s| s.Hat().is(OLD_OVERALLS)), me.filter(|m| m.1.HatId().is(OLD_OVERALLS)));
    if saved.is_none() && me.is_none() || my_id().is_empty() { return; }
    let allowed = can_wear(Str::new(OVERALLS_CAT));
    let hat = if allowed { OVERALLS_CAT } else { NO_HAT };
    if let Some(s) = saved { s.set_Hat(hat); if allowed && s.Skin().is(NO_SKIN) { s.set_Skin(skin::ID); } }
    if let Some((p, o)) = me { p.RpcSetHat(hat); if allowed && o.SkinId().is(NO_SKIN) { p.RpcSetSkin(skin::ID); } }
    info!("[UnknownHat] Feeling Cute Overalls auf Katzenhut + Skin umgestellt.");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accounts() {
        assert!(SUSPECT.len() == 64 && SUSPECT.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))); // as kit::hex writes it
        for id in ["", "000212340000000000000000deadbeef", SUSPECT] { assert!(!people::is_author_id(id)); }
    }
}
