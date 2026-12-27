//! The config file of The Other Roles, where every preset keeps its options.
use ff_base::prelude::*;
use tor::{CustomOption, TheOtherRolesPlugin};

/// typeof, written as in `thunk!`
pub fn type_of(name: &str) -> Managed { thunk!("call|TorRust.Thunks|Find" => Managed, Str::new(name) => Str) }
fn file() -> Managed { thunk!("get|BepInEx.Unity.IL2CPP.BasePlugin|Config" => Managed, &TheOtherRolesPlugin::Instance().0 => &Managed) }
/// The section of the preset that is chosen now.
pub fn section() -> String { format!("Preset{}", CustomOption::preset()) }
pub fn in_section(entry: &Managed, section: &str) -> bool {
    if entry.is_null() { return false; }
    let d = thunk!("get|BepInEx.Configuration.ConfigEntryBase|Definition" => Managed, entry => &Managed);
    thunk!("get|BepInEx.Configuration.ConfigDefinition|Section" => Str, &d => &Managed).is(section)
}
pub fn int(entry: &Managed) -> i32 { thunk!("get|BepInEx.Configuration.ConfigEntry{int}|Value" => i32, entry => &Managed) }
pub fn set_int(entry: &Managed, v: i32) { thunk!("set|BepInEx.Configuration.ConfigEntry{int}|Value" => (), entry => &Managed, v => i32) }
pub fn text(entry: &Managed) -> String { thunk!("get|BepInEx.Configuration.ConfigEntry{string}|Value" => Str, entry => &Managed).to_string() }
pub fn set_text(entry: &Managed, v: &str) { thunk!("set|BepInEx.Configuration.ConfigEntry{string}|Value" => (), entry => &Managed, Str::new(v) => Str) }
/// Runs `f` with a single write of the file at the end instead of one for each value.
pub fn saved_once(f: impl FnOnce()) -> Result<(), String> {
    let c = file();
    let save = thunk!("get|BepInEx.Configuration.ConfigFile|SaveOnConfigSet" => bool, &c => &Managed);
    let set = |on: bool| thunk!("set|BepInEx.Configuration.ConfigFile|SaveOnConfigSet" => (), &c => &Managed, on => bool);
    set(false);
    let r = guard(|| { f(); if save { thunk!("call|BepInEx.Configuration.ConfigFile|Save|" => (), &c => &Managed); } });
    set(save);
    r
}
/// object[]
pub fn objects(items: &[&Managed]) -> tor::Array_Managed {
    let list = thunk!("new|System.Collections.Generic.List{System.Object}|" => Managed);
    for v in items { thunk!("call|System.Collections.Generic.List{System.Object}|Add" => (), &list => &Managed, *v => &Managed); }
    thunk!("call|System.Collections.Generic.List{System.Object}|ToArray" => tor::Array_Managed, &list => &Managed)
}
/// ConfigFile.Bind(section, key, default). It is generic, so it is called through reflection: `kind` is "int" or "string".
pub fn bind(section: &str, key: &str, default: &Managed, kind: &'static str) -> Managed {
    static MADE: MainCell<RefCell<Vec<(&str, Managed)>>> = MainCell::new(RefCell::new(Vec::new()));
    let known = MADE.borrow().iter().find(|m| m.0 == kind).map(|m| m.1.clone());
    let method = known.unwrap_or_else(|| {
        let all = thunk!("call|System.Type|GetMethods|" => tor::Array_Managed, &type_of("BepInEx.Configuration.ConfigFile") => &Managed).to_vec();
        let open = all.into_iter().find(|m| { let t = m.show(); t.contains(" Bind[T](") && t.ends_with("ConfigDescription)") && !t.contains("ConfigDefinition") }).expect("ConfigFile.Bind not found");
        let types = thunk!("call|System.Array|CreateInstance|System.Type,int" => Managed, &type_of("System.Type") => &Managed, 1 => i32);
        thunk!("call|System.Array|SetValue|System.Object,int" => (), &types => &Managed, &type_of(kind) => &Managed, 0 => i32);
        let m = thunk!("call|System.Reflection.MethodInfo|MakeGenericMethod|System.Type[]" => Managed, &open => &Managed, &types => &Managed);
        MADE.borrow_mut().push((kind, m.clone()));
        m
    });
    let args = objects(&[&Managed::text(section), &Managed::text(key), default, &Managed::NULL]);
    thunk!("call|System.Reflection.MethodBase|Invoke|System.Object,System.Object[]" => Managed, &method => &Managed, &file() => &Managed, &args => &tor::Array_Managed)
}
