//! Texts in the player's language. Tables: `res/loc/<code>.gz`, one flat JSON map each; missing keys come from English.
//! Single texts can be replaced in `BepInEx/config/UTSLocalization/<code>.json`.
//!
//! The language is that of the game, or the one in the config (ModLanguage), which also knows ten languages the game does
//! not have. Other mods read the code from the AppDomain ("UTS.Loc.ActiveCode") and watch "UTS.Loc.Epoch".
use game::*;
use il2::host::{self, Dir, Managed};
use il2::prelude::*;
use std::fmt::Display;
use tor::CustomOption;

pub const GAME: [&str; 16] = ["en", "latam", "brazilian", "portuguese", "korean", "russian", "dutch", "filipino", "french", "german", "italian", "japanese", "spanish", "schinese", "tchinese", "irish"];
pub const EXTRA: [&str; 10] = ["tr", "pl", "cs", "hu", "ro", "sv", "fi", "uk", "id", "vi"];
il2::cfg! {
    pub LANGUAGE: String = ("Localization", "ModLanguage", "auto", "Language for all mod texts (and, for languages Among Us itself does not offer, also the vanilla texts). \"auto\" follows the game language. Codes: en, latam, brazilian, portuguese, korean, russian, dutch, filipino, french, german, italian, japanese, spanish, schinese, tchinese, irish (game languages), tr, pl, cs, hu, ro, sv, fi, uk, id, vi (extra languages).");
    pub DUMP: bool = ("Localization", "WriteVanillaDumpForTranslators", false, "Translators only: write a one-time dump of all vanilla StringNames texts (current game language) to BepInEx/config/UTSLocalization/. Skipped while an extra (non-vanilla) language is active, because the dump would then contain translated text.");
}
macro_rules! tables { ($($code:literal)*) => { fn packed(code: &str) -> &'static [u8] { match code { $($code => crate::asset!(concat!("loc/", $code, ".gz")),)* _ => &[] } } }; }
tables! { "en" "latam" "brazilian" "portuguese" "korean" "russian" "dutch" "filipino" "french" "german" "italian" "japanese" "spanish" "schinese" "tchinese" "irish" "tr" "pl" "cs" "hu" "ro" "sv" "fi" "uk" "id" "vi" }

/// One text block and a sorted index into it.
#[derive(Default)]
struct Table { text: String, index: Vec<[u32; 3]> }
impl Table {
    fn load(code: &str) -> Table {
        let mut t = Table::default();
        match kit::zip::gunzip(packed(code)) { Ok(d) if !d.is_empty() => t.add(&String::from_utf8_lossy(&d), code), Ok(_) => {} Err(e) => warning!("[Loc] embedded table {code} failed: {e}") }
        if let Ok(own) = std::fs::read_to_string(override_dir().join(format!("{code}.json"))) { t.add(&own, code); }
        // the newest entry of a key wins: sort is stable, the last one of equal keys stays
        let text = std::mem::take(&mut t.text);
        let key = |e: &[u32; 3]| &text[e[0] as usize..e[1] as usize];
        t.index.reverse();
        t.index.sort_by(|a, b| key(a).cmp(key(b)));
        t.index.dedup_by(|a, b| key(a) == key(b));
        t.index.shrink_to_fit();
        t.text = text;
        t
    }
    fn add(&mut self, json: &str, code: &str) {
        match kit::Json::parse(json.trim_start_matches('\u{feff}')) {
            Ok(j) => for (k, v) in j.map() { if let Some(v) = v.text() { let a = self.text.len() as u32; self.text += k; let b = self.text.len() as u32; self.text += v; self.index.push([a, b, self.text.len() as u32]); } },
            Err(e) => warning!("[Loc] table {code} failed: {e}"),
        }
    }
    fn get(&self, key: &str) -> Option<&str> {
        let i = self.index.binary_search_by(|e| self.text[e[0] as usize..e[1] as usize].cmp(key)).ok()?;
        let e = self.index[i];
        if e[1] == e[2] { None } else { Some(&self.text[e[1] as usize..e[2] as usize]) }
    }
}
#[derive(Default)]
struct State { english: Table, active: Table, vanilla: Table, code: String, extra: bool, epoch: i32, titles: Vec<(CustomOption, &'static str)>, values: Vec<(CustomOption, &'static [&'static str], tor::Array_Managed, usize)>, applied: Vec<fn()> }
static S: MainCell<RefCell<Option<State>>> = MainCell::new(RefCell::new(None));
fn with<R>(f: impl FnOnce(&State) -> R) -> R { f(S.borrow_mut().get_or_insert_with(|| State { english: Table::load("en"), code: "en".into(), ..State::default() })) }

/// The text of a key: this language, else English, else the key itself.
pub fn tr(key: &str) -> String { tr_or(key).unwrap_or_else(|| key.into()) }
/// None when neither this language nor English knows the key.
pub fn tr_or(key: &str) -> Option<String> { with(|s| s.active.get(key).or_else(|| s.english.get(key)).map(str::to_string)) }
/// With values for {0}, {1}, ...: `trf("uts.x", &[&name, &count])`
pub fn trf(key: &str, args: &[&dyn Display]) -> String { fill(&tr(key), args) }
/// string.Format without format codes ("{0:0.0}": format the number yourself and hand over the text).
pub fn fill(t: &str, args: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(t.len() + 16);
    let mut rest = t;
    while let Some(i) = rest.find(['{', '}']) {
        out += &rest[..i];
        let tail = &rest[i..];
        if tail.starts_with("{{") || tail.starts_with("}}") { out += &tail[..1]; rest = &tail[2..]; continue; }
        let end = tail.find('}').unwrap_or(0);
        match tail.get(1..end).and_then(|n| n.split([':', ',']).next()).and_then(|n| n.parse::<usize>().ok()).and_then(|n| args.get(n)) { Some(a) => { out += &a.to_string(); rest = &tail[end + 1..]; } None => { out += &tail[..1]; rest = &tail[1..]; } }
    }
    out + rest
}
/// Does the table of the active language itself have the key?
pub fn active_has(key: &str) -> bool { with(|s| s.active.get(key).is_some() || (s.code == "en" && s.english.get(key).is_some())) }
/// Text of the game in one of the extra languages.
pub fn vanilla(string_name: &str) -> Option<String> { with(|s| s.vanilla.get(string_name).map(str::to_string)) }
pub fn code() -> String { with(|s| s.code.clone()) }
/// A language the game itself does not have is active.
pub fn extra() -> bool { EXTRA_ON.get() }
static EXTRA_ON: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
/// Counts up with every (re)applied language: keep built texts together with it.
pub fn epoch() -> i32 { with(|s| s.epoch) }
/// All English texts whose key starts with `prefix`.
pub fn english(prefix: &str) -> Vec<(String, String)> { with(|s| s.english.index.iter().map(|e| (&s.english.text[e[0] as usize..e[1] as usize], &s.english.text[e[1] as usize..e[2] as usize])).filter(|(k, _)| k.starts_with(prefix)).map(|(k, v)| (k.into(), v.into())).collect()) }
/// Runs after every change of the language.
pub fn on_language(f: fn()) { with(|_| ()); S.borrow_mut().as_mut().unwrap().applied.push(f) }

pub fn bind_title(o: &CustomOption, key: &'static str) { with(|_| ()); title(o, key); S.borrow_mut().as_mut().unwrap().titles.push((o.clone(), key)); }
fn title(o: &CustomOption, key: &str) { if let Some(t) = tr_or(key) { let now = o.name().to_string(); o.set_name(if now.starts_with("- ") { format!("- {t}") } else { t }); } }
/// `keys`: one key whose text is a "|" list, or one key per value.
pub fn bind_values(o: &CustomOption, keys: &'static [&'static str]) {
    with(|_| ());
    let original = o.selections();
    let n = original.len();
    values(o, keys, &original, n);
    S.borrow_mut().as_mut().unwrap().values.push((o.clone(), keys, original, n));
}
fn values(o: &CustomOption, keys: &[&str], original: &tor::Array_Managed, n: usize) {
    let all = if keys.len() == 1 { tr_or(keys[0]) } else { keys.iter().map(|k| tr_or(k)).collect::<Option<Vec<_>>>().map(|v| v.join("|")) };
    // a list of the wrong length: the English originals, like a missing one
    match all { Some(t) if t.split('|').count() == n => o.set_selections(&objects(&t)), _ => o.set_selections(original) }
}
/// Texts out of a "|" list as object[].
pub fn objects(list: &str) -> tor::Array_Managed { tor::Array_Managed(tor::Array_Str::of(&list.split('|').collect::<Vec<_>>()).0) }

fn resolve() -> String {
    let own = LANGUAGE.get().trim().to_lowercase();
    if own != "auto" && (GAME.contains(&own.as_str()) || EXTRA.contains(&own.as_str())) { return own; }
    // the settings may not be there yet; SetLanguage applies the language later
    let lang = guard(|| DataManager::Settings().Language().CurrentLanguage().0).unwrap_or(0);
    GAME.get(lang as usize).unwrap_or(&"en").to_string()
}
/// Tables only, nothing in the game or The Other Roles is touched: for the mod manager of a mod that is switched off.
pub fn load_only() {
    let code = resolve();
    let extra = EXTRA.contains(&code.as_str());
    EXTRA_ON.set(extra);
    with(|_| ());
    let mut s = S.borrow_mut();
    let s = s.as_mut().unwrap();
    s.active = if code == "en" { Table::default() } else { Table::load(&code) };
    s.vanilla = if extra { Table::load(&format!("vanilla.{code}")) } else { Table::default() };
    (s.code, s.extra) = (code, extra);
    s.epoch += 1;
}
pub fn apply(reason: &str) {
    load_only();
    il2::lap("language: tables");
    let (titles, lists, applied, code, n) = with(|s| (s.titles.clone(), s.values.iter().map(|(o, k, a, n)| (o.clone(), *k, tor::Array_Managed(a.0.clone()), *n)).collect::<Vec<_>>(), s.applied.clone(), s.code.clone(), if s.code == "en" { s.english.index.len() } else { s.active.index.len() }));
    for (o, key) in titles { let _ = guard(|| title(&o, key)); }
    for (o, keys, a, n) in lists { let _ = guard(|| values(&o, keys, &a, n)); }
    il2::lap("language: own options");
    if let Err(e) = guard(super::loc_tor::apply) { warning!("[Loc] TOR apply failed: {e}"); }
    il2::lap("language: The Other Roles");
    host::set_data("UTS.Loc.ActiveCode", &Managed::text(&code));
    host::set_data("UTS.Loc.Epoch", &Managed::int(host::data("UTS.Loc.Epoch").as_int().unwrap_or(0) + 1));
    for f in applied { if let Err(e) = guard(f) { warning!("[Loc] {e}"); } }
    info!("[Loc] language \"{code}\" applied ({n} keys, {reason})");
}
pub fn override_dir() -> std::path::PathBuf {
    let d = host::path(Dir::Config).join("UTSLocalization");
    let _ = std::fs::create_dir_all(&d);
    d
}
patch! { LANG = TranslationController::M_SetLanguage, (this: TranslationController, lang: TranslatedImageSet); postfix { apply("vanilla SetLanguage"); } }
// the config entry was changed (mod manager)
static SEEN: MainCell<RefCell<String>> = MainCell::new(RefCell::new(String::new()));
pub fn watch_config() { let now = LANGUAGE.get(); if *SEEN.borrow() == now { return; } let first = SEEN.borrow().is_empty(); *SEEN.borrow_mut() = now; if !first { apply("config change"); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn format() {
        assert_eq!(fill("{0} of {1}{{x}}", &[&3, &"b"]), "3 of b{x}");
        assert_eq!(fill("no {5} { end", &[&3]), "no {5} { end");
    }
    #[test]
    fn table() {
        let mut t = Table::default();
        t.add("{\"b\":\"1\",\"a\":\"\\u00e4\\n\",\"c\":\"\"}", "x");
        t.index.sort_by_key(|e| t.text[e[0] as usize..e[1] as usize].to_string());
        assert_eq!((t.get("a"), t.get("b"), t.get("c"), t.get("d")), (Some("ä\n"), Some("1"), None, None));
        for c in GAME.iter().chain(&EXTRA) { let d = kit::zip::gunzip(packed(c)).unwrap(); let mut t = Table::default(); t.add(&String::from_utf8(d).unwrap(), c); assert!(t.index.len() > 1000, "{c}"); }
    }
}
