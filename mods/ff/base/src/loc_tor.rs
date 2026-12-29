//! The texts of The Other Roles in the player's language: roles, options, headings. The originals are kept, so that every
//! change of the language starts from them.
use crate::prelude::*;
use std::collections::HashMap;
use tor::{Array_Managed, CustomOption, RoleInfo};

struct Role { role: RoleInfo, field: String, name: String, intro: String, short: String }
struct Choice { option: CustomOption, field: String, name: String, heading: String, values: Array_Managed, joined: Option<String> }
static ROLES: MainCell<RefCell<Vec<Role>>> = MainCell::new(RefCell::new(Vec::new()));
static OPTIONS: MainCell<RefCell<Vec<Choice>>> = MainCell::new(RefCell::new(Vec::new()));

fn statics(of: &str, what: &str) -> Vec<(String, Managed)> {
    if il2::own::active() { return il2::own::statics_of(of).into_iter().filter(|(_, v)| v.is(what)).map(|(n, v)| (n.to_string(), v)).collect(); }
    let names = thunk!("call|TorRust.Box|StaticNames" => Str, Str::new(of) => Str, Str::new(what) => Str).to_string();
    let values = thunk!("call|TorRust.Box|StaticValues" => Array_Managed, Str::new(of) => Str, Str::new(what) => Str).to_vec();
    names.split('|').map(str::to_string).zip(values).filter(|(_, v)| !v.is_null()).collect()
}
pub fn apply() { roles(); options(); }

fn roles() {
    let mut list = ROLES.borrow_mut();
    if list.is_empty() {
        *list = statics("TheOtherRoles.RoleInfo", "TheOtherRoles.RoleInfo").into_iter().map(|(field, r)| { let role = RoleInfo(r); Role { name: role.name().to_string(), intro: role.introDescription().to_string(), short: role.shortDescription().to_string(), field, role } }).collect();
    }
    for r in list.iter() {
        let any = |parts: &[&str], or: &str| parts.iter().flat_map(|p| [format!("tor.role.{}.{p}", r.field), format!("tor.modifier.{}.{p}", r.field)]).find_map(|k| tr_or(&k)).unwrap_or_else(|| or.to_string());
        r.role.set_name(any(&["name"], &r.name));
        r.role.set_introDescription(any(&["intro", "desc"], &r.intro));
        r.role.set_shortDescription(any(&["desc", "intro"], &r.short));
    }
}
fn options() {
    let map = |prefix: &str| loc::english(prefix).into_iter().map(|(k, v)| (v, tr(&k))).collect::<HashMap<_, _>>();
    let (headings, values) = (map("tor.heading."), map("tor.optionvalue."));
    let mut list = OPTIONS.borrow_mut();
    if list.is_empty() {
        *list = statics("TheOtherRoles.CustomOptionHolder", "TheOtherRoles.CustomOption").into_iter().map(|(field, o)| {
            let option = CustomOption(o);
            let values = option.selections();
            let joined = thunk!("call|TorRust.Box|Joined" => Str, &values.0 => &Managed);
            Choice { name: option.name().to_string(), heading: option.heading().to_string(), joined: if joined.is_null() { None } else { Some(joined.to_string()) }, values, field, option }
        }).collect();
    }
    for o in list.iter() {
        let name = match tr_or(&format!("tor.option.{}", o.field)) { Some(t) => keep_color(&o.name, if o.name.starts_with("- ") { format!("- {t}") } else { t }), None => o.name.clone() };
        o.option.set_name(name);
        if !o.heading.is_empty() { o.option.set_heading(headings.get(&o.heading).unwrap_or(&o.heading).as_str()); }
        // numbers stay as they are, and so does a list of the wrong length
        match o.joined.as_ref().and_then(|j| Some((j, values.get(j)?))) {
            Some((j, t)) if t.split('|').count() == j.split('|').count() => o.option.set_selections(&loc::objects(t)),
            _ => o.option.set_selections(&o.values),
        }
    }
}
/// The colour of the original name around the translated one.
pub fn keep_color(original: &str, translated: String) -> String {
    let (low, t) = (original.to_ascii_lowercase(), translated.to_ascii_lowercase());
    if t.contains("<color") || translated.is_empty() { return translated; }
    let Some(at) = low.find("<color=") else { return translated };
    let Some(end) = original[at..].find('>').map(|e| e + at) else { return translated };
    if !low[end..].contains("</color>") { return translated; }
    let prefix = &original[..at];
    format!("{prefix}{}{}</color>", &original[at..=end], translated.strip_prefix(prefix).unwrap_or(&translated))
}

// The texts of the game itself, for languages it does not have. The Other Roles composes some texts at runtime (who was
// ejected, how many impostors remain) and uses numbers from 6000 on for its own names: those are left alone.
patch! { GET_STRING = TranslationController::M_GetString_StringNames_Array, (this: TranslationController, id: StringNames, parts: Arr<Obj>) -> (result: Str);
    postfix {
        if !loc::extra() || id.0 >= 6000 { return; }
        if [StringNames::ExileTextPN, StringNames::ExileTextSN, StringNames::ExileTextPP, StringNames::ExileTextSP, StringNames::ImpostorsRemainP, StringNames::ImpostorsRemainS].contains(&id) { return; }
        let Some(t) = id.name().and_then(loc::vanilla) else { return };
        if parts.is_empty() { result = Str::new(&t); return; }
        let args: Vec<String> = parts.iter().map(|o| if o.0.is_null() { String::new() } else { o.show() }).collect();
        result = Str::new(&loc::fill(&t, &args.iter().map(|a| a as &dyn std::fmt::Display).collect::<Vec<_>>()));
    }
}
static DUMPED: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
patch! { DUMP = MainMenuManager::M_Start, (this: MainMenuManager); postfix { if !DUMPED.get() && loc::DUMP.get() && !loc::extra() { DUMPED.set(true); if let Err(e) = guard(dump) { warning!("[Loc] vanilla dump failed: {e}"); } } } }
/// For translators: all texts of the game in its current language.
fn dump() {
    let lang = guard(|| DataManager::Settings().Language().CurrentLanguage().name().unwrap_or("unknown").to_lowercase()).unwrap_or("unknown".into());
    let path = loc::override_dir().join(format!("vanilla_dump_{lang}.json"));
    if path.exists() || !TranslationController::InstanceExists() { return; }
    let tc = TranslationController::Instance();
    let mut j = kit::Json::Map(vec![("__language".into(), lang.as_str().into())]);
    let mut n = 0;
    for i in 0..6000 {
        let id = StringNames(i);
        let Some(name) = id.name() else { continue };
        let Ok(t) = guard(|| tc.GetString_StringNames_Array(id, Arr::<Obj>::NULL).to_string()) else { continue };
        if t.is_empty() || t == "STRMISS" { continue; }
        j.set(name, t.as_str());
        n += 1;
    }
    match std::fs::write(&path, j.write(true)) { Ok(()) => info!("[Loc] vanilla dump written: {n} strings -> {}", path.display()), Err(e) => warning!("[Loc] vanilla dump failed: {e}") }
}
#[cfg(test)]
mod tests {
    #[test]
    fn color() {
        let k = |a, b: &str| super::keep_color(a, b.into());
        assert_eq!(k("- <color=#FF0000>Mafia</color>", "- Bande"), "- <color=#FF0000>Bande</color>");
        assert_eq!(k("Mafia", "Bande"), "Bande");
    }
}
