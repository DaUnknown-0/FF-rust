//! Strings and colors of TOR: ids it shares with the game and other mods, its messages on the screen, the kill distance.
use ff_base::prelude::*;
use il2::meta::ClassRef;
use tor::{CustomColors, CustomMessage, CustomOption, Helpers};

static OPTION_IDS: MainCell<RefCell<(usize, Vec<i32>)>> = MainCell::new(RefCell::new((0, Vec::new())));
fn is_option(id: i32) -> bool {
    let all = CustomOption::options();
    let mut known = OPTION_IDS.borrow_mut();
    if known.0 != all.len() {
        *known = (all.len(), all.to_vec().into_iter().filter(|o| !o.is_null()).map(|o| o.id()).collect());
        known.1.sort_unstable();
    }
    known.1.binary_search(&id).is_ok()
}
// A foreign id goes on to the next translator, TOR would answer null for the one and throw for the other. `goes_on` is the
// answer of TOR's own prefix.
patch_tor! { OPTION_NAME = "TheOtherRoles.Patches.GetStringPatch|Prefix", (controller: TranslationController, id: StringNames, text: Str) -> (goes_on: bool); prefix {
    if id.0 < 6000 || is_option(id.0 - 6000) { return Run; }
    goes_on = true;
    Skip
} }
patch_tor! { COLOR_NAME = "TheOtherRoles.Modules.CustomColors+CustomColorPatches+ColorStringPatch|Prefix", (text: Str, id: StringNames) -> (goes_on: bool); when { !il2::own::active() } prefix {
    if id.0 < 50000 || CustomColors::ColorStrings().has(&id.0) { return Run; }
    goes_on = true;
    Skip
} }

// ---------------------------------------------------------------------------------------------- light and dark colors

/// By the color of the costume. TOR takes the player id for a color id.
fn is_light(player: NetworkedPlayerInfo) -> bool { player.alive() && CustomColors::lighterColors().contains(&player.DefaultOutfit().ColorId()) }
patch_tor! { LIGHT_BY_ID = Helpers::M_isD, (player: u8) -> (light: bool); prefix { light = GameData::Instance().live().is_some_and(|g| is_light(g.GetPlayerById(player))); Skip } }
patch_tor! { LIGHT_BY_PLAYER = Helpers::M_isLighterColor, (player: PlayerControl) -> (light: bool); prefix { light = now::data(player).is_some_and(is_light); Skip } }

// ---------------------------------------------------------------------------------------------- the kill distance in the vanilla options

static C_STRING_NAMES: ClassRef = ClassRef::new("Assembly-CSharp.dll\0", "\0", "StringNames\0");
const VERY_SHORT: StringNames = StringNames(49999);
// four values before the menu reads the number, so that "Long" stays; TOR sets it back to "Short"
patch_tor! { KILL_DISTANCE = "TheOtherRoles.AddToKillDistanceSetting|Prefix|StringOption", (option: StringOption); prefix {
    if option.Title() == StringNames::GameKillDistance && option.Values().len() == 3 {
        option.set_Values(Arr::values(C_STRING_NAMES.get(), &[VERY_SHORT, StringNames::SettingShort, StringNames::SettingMedium, StringNames::SettingLong]));
    }
    Skip
} }

// ---------------------------------------------------------------------------------------------- messages on the screen

patch_tor! { MESSAGE = "TheOtherRoles.Objects.CustomMessage+<>c__DisplayClass2_0|<.ctor>b__0", (this: Managed, p: f32); when { !il2::own::active() } prefix {
    let message = thunk!("get|TheOtherRoles.Objects.CustomMessage+<>c__DisplayClass2_0|<>4__this" => CustomMessage, &this => &Managed);
    if message.text().alive() { return Run; }
    CustomMessage::customMessages().remove(&message);
    Skip
} }
pub fn clear_messages() {
    let all = CustomMessage::customMessages();
    for text in all.to_vec().iter().filter_map(|m| m.text().live()) { UObject::Destroy(text.gameObject()); }
    all.clear();
}
