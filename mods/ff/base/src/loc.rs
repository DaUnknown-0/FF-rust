//! The language of all our mods is chosen here: that of the game, or the one in the config (ModLanguage), which also knows ten
//! languages the game does not have. Other mods read it from the AppDomain ("UTS.Loc.ActiveCode") and watch "UTS.Loc.Epoch".
//! Tables: `res/loc/<code>.gz`.
pub use common::loc::*;
use game::*;
use il2::host::{self, Managed};
use il2::prelude::*;

il2::cfg! {
    pub LANGUAGE: String = ("Localization", "ModLanguage", "auto", "Language for all mod texts (and, for languages Among Us itself does not offer, also the vanilla texts). \"auto\" follows the game language. Codes: en, latam, brazilian, portuguese, korean, russian, dutch, filipino, french, german, italian, japanese, spanish, schinese, tchinese, irish (game languages), tr, pl, cs, hu, ro, sv, fi, uk, id, vi (extra languages).");
    pub DUMP: bool = ("Localization", "WriteVanillaDumpForTranslators", false, "Translators only: write a one-time dump of all vanilla StringNames texts (current game language) to BepInEx/config/UTSLocalization/. Skipped while an extra (non-vanilla) language is active, because the dump would then contain translated text.");
}
common::texts! { "/../../ff_res/loc/" }
il2::on_load! { source(Source { packed, keys: "", tag: "Loc" }); lead(); }

fn resolve() -> String {
    let own = LANGUAGE.get().trim().to_lowercase();
    if own != "auto" && known(&own) { own } else { game_language().into() }
}
/// Tables only, nothing in the game or The Other Roles is touched: for the mod manager of a mod that is switched off.
pub fn load_only() { load(&resolve(), true) }
pub fn apply(reason: &str) {
    load_only();
    il2::lap("language: tables");
    rebind();
    il2::lap("language: own options");
    if let Err(e) = guard(super::loc_tor::apply) { warning!("[Loc] TOR apply failed: {e}"); }
    il2::lap("language: The Other Roles");
    host::set_data("UTS.Loc.ActiveCode", &Managed::text(&code()));
    host::set_data("UTS.Loc.Epoch", &Managed::int(host::data("UTS.Loc.Epoch").as_int().unwrap_or(0) + 1));
    announce(reason);
}
patch! { LANG = TranslationController::M_SetLanguage, (this: TranslationController, lang: TranslatedImageSet); postfix { apply("vanilla SetLanguage"); } }
// the config entry was changed (mod manager)
static SEEN: MainCell<RefCell<String>> = MainCell::new(RefCell::new(String::new()));
pub fn watch_config() { let now = LANGUAGE.get(); if *SEEN.borrow() == now { return; } let first = SEEN.borrow().is_empty(); *SEEN.borrow_mut() = now; if !first { apply("config change"); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tables() { for c in GAME.iter().chain(&EXTRA) { let d = kit::zip::gunzip(packed(c)).unwrap(); assert!(kit::Json::parse(&String::from_utf8(d).unwrap()).unwrap().map().len() > 1000, "{c}"); } }
}
