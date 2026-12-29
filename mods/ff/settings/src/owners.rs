//! Which mod does an option belong to? Not to be told by its id: The Other Roles uses numbers inside the ranges of other mods. But
//! every mod keeps its options in static fields, so the fields of each mod are looked through. That reads some thousand fields
//! and happens once, in the lobby, when all mods are loaded.
use crate::config::type_of;
use ff_base::prelude::*;
use std::collections::{HashMap, HashSet};
use tor::{Array_Managed, CustomOption};

const OPTION: &str = "TheOtherRoles.CustomOption";
const OWN: &str = "UsefulTORStuff";
/// `group`: -1 The Other Roles, then one number for each mod
struct Owners { count: usize, group: HashMap<i32, i32>, next: i32, tag: HashMap<i32, &'static str> }
static S: MainCell<RefCell<Option<Owners>>> = MainCell::new(RefCell::new(None));

pub fn resolve() {
    let n = crate::options::all().list.len();
    if S.borrow().as_ref().is_some_and(|o| o.count == n) { return; }
    let found = look(n);
    info!("[SettingsOverlayView] option owners resolved for {} option(s).", found.tag.len());
    *S.borrow_mut() = Some(found);
}
/// Options of one group may share a packet: a player who does not have the mod loses only that packet. An option without a known
/// owner gets a group of its own. Ask `resolve()` first.
pub fn group(id: i32) -> i32 {
    let mut s = S.borrow_mut();
    let Some(o) = s.as_mut() else { return -1 };
    *o.group.entry(id).or_insert_with(|| { o.next += 1; o.next - 1 })
}
/// " [UC]", empty for The Other Roles and before the first lobby.
pub fn tag(id: i32) -> String { S.borrow().as_ref().and_then(|o| o.tag.get(&id)).map_or(String::new(), |t| format!(" [{t}]")) }

fn look(count: usize) -> Owners {
    let mut o = Owners { count, group: HashMap::new(), next: 0, tag: HashMap::new() };
    if il2::own::active() {
        for (name, ids) in ff_base::opt::owners() {
            let tor = name == "TheOtherRoles";
            if let Some(t) = ports::option_tag(&name).filter(|_| !tor) { o.tag.extend(ids.iter().map(|id| (*id, t))); }
            for id in ids { o.group.entry(id).or_insert(if tor { -1 } else { o.next }); }
            if !tor { o.next += 1; }
        }
        return o;
    }
    if let Err(e) = guard(|| fields(&type_of("TheOtherRoles.CustomOptionHolder"), |f, kind| if kind == OPTION { harvest(&value(f), 0, &mut |id| { o.group.insert(id, -1); }); })) { warning!("[OptionSync] The Other Roles: {e}"); }
    let mut mods: Vec<(String, Option<Managed>)> = assemblies().into_iter().map(|(n, a)| (n, Some(a))).filter(|m| m.0 != OWN).collect();
    mods.push((OWN.into(), None));
    mods.sort_by_cached_key(|m| m.0.to_lowercase());
    for (name, assembly) in mods {
        let tag = ports::option_tag(&name);
        // everything reachable for the packets, only plain fields for the tag
        let (mut ids, mut plain) = (HashSet::new(), Vec::new());
        match &assembly {
            None => { ids.extend(ff_base::opt::of(il2::mods::plugin_of(module_path!())).iter().map(|o| o.id())); plain.extend(&ids); }
            Some(a) => if let Err(e) = guard(|| {
                if tag.is_none() && !uses_tor(a) { return; }
                for t in types(a) { let _ = guard(|| fields(&t, |f, kind| {
                    let direct = kind.strip_prefix(OPTION).is_some_and(|r| r.is_empty() || r == "[]");
                    if direct || holds_options(kind) { let _ = guard(|| harvest(&value(f), 0, &mut |id| { ids.insert(id); if direct { plain.push(id); } })); }
                })); }
            }) { warning!("[OptionSync] owner of the options in {name}: {e}"); }
        }
        if let Some(t) = tag { o.tag.extend(plain.into_iter().map(|id| (id, t))); }
        let before = o.group.len();
        for id in ids { o.group.entry(id).or_insert(o.next); }
        if o.group.len() > before { o.next += 1; }
        // It keeps its option as a plain object, so that it also runs without The Other Roles.
        if name == "Nightfall" { if let Ok(id) = guard(|| thunk!("sget|Nightfall.NightfallOptions|OptionId" => i32)) { o.tag.insert(id, "NF"); } }
    }
    o
}
/// Mods and libraries, without what belongs to the game and the runtime.
fn assemblies() -> Vec<(String, Managed)> {
    const NO_MODS: [&str; 8] = ["System.", "Microsoft.", "UnityEngine", "Unity.", "Il2Cpp", "BepInEx.", "MonoMod.", "Mono."];
    let domain = thunk!("sget|System.AppDomain|CurrentDomain" => Managed);
    let all = thunk!("call|System.AppDomain|GetAssemblies|" => Array_Managed, &domain => &Managed).to_vec();
    all.into_iter().filter_map(|a| {
        let full = guard(|| thunk!("get|System.Reflection.Assembly|FullName" => Str, &a => &Managed).to_string()).ok()?;
        let name = full.split(',').next()?.to_string();
        (name != "TheOtherRoles" && !NO_MODS.iter().any(|p| name.starts_with(p))).then_some((name, a))
    }).collect()
}
fn uses_tor(assembly: &Managed) -> bool {
    let refs = guard(|| thunk!("call|System.Reflection.Assembly|GetReferencedAssemblies" => Array_Managed, assembly => &Managed).to_vec()).unwrap_or_default();
    refs.iter().any(|r| thunk!("get|System.Reflection.AssemblyName|Name" => Str, r => &Managed).is("TheOtherRoles"))
}
fn types(assembly: &Managed) -> Vec<Managed> {
    if let Ok(t) = guard(|| thunk!("call|System.Reflection.Assembly|GetTypes" => Array_Managed, assembly => &Managed).to_vec()) { return t; }
    // One type needs a mod that is not installed: ask for them one by one, until no more come.
    let module = thunk!("get|System.Reflection.Assembly|ManifestModule" => Managed, assembly => &Managed);
    let (mut all, mut token, mut misses) = (Vec::new(), 0x0200_0001, 0);
    while misses < 50 {
        match guard(|| thunk!("call|System.Reflection.Module|ResolveType|int" => Managed, &module => &Managed, token => i32)) { Ok(t) => { all.push(t); misses = 0; } Err(_) => misses += 1 }
        token += 1;
    }
    all
}
/// Calls `f` with every static field and its type as text: "TheOtherRoles.CustomOption[]", "System.Collections.Generic.List`1[..]".
fn fields(class: &Managed, mut f: impl FnMut(&Managed, &str)) {
    const STATIC_PUBLIC_PRIVATE: i32 = 8 | 16 | 32;
    for x in thunk!("call|System.Type|GetFields|System.Reflection.BindingFlags" => Array_Managed, class => &Managed, STATIC_PUBLIC_PRIVATE => i32).to_vec() {
        let text = x.show();
        if let Some((kind, _)) = text.rsplit_once(' ') { f(&x, kind); }
    }
}
/// A generic container with options in it.
fn holds_options(kind: &str) -> bool { kind.match_indices(OPTION).any(|(i, _)| matches!(kind[..i].chars().last(), Some('[' | ',')) && matches!(kind[i + OPTION.len()..].chars().next(), Some(']' | ','))) }
fn value(field: &Managed) -> Managed { thunk!("call|System.Reflection.FieldInfo|GetValue|System.Object" => Managed, field => &Managed, &Managed::NULL => &Managed) }
fn harvest(v: &Managed, depth: i32, add: &mut dyn FnMut(i32)) {
    if v.is_null() || depth > 2 || v.is("string") || v.same(&CustomOption::options().0) { return; }
    if v.is(OPTION) { add(CustomOption(v.clone()).id()); return; }
    let values = if v.is("System.Collections.IDictionary") { thunk!("get|System.Collections.IDictionary|Values" => Managed, v => &Managed) } else { v.clone() };
    if !values.is("System.Collections.IEnumerable") { return; }
    let e = thunk!("call|System.Collections.IEnumerable|GetEnumerator" => Managed, &values => &Managed);
    while thunk!("call|System.Collections.IEnumerator|MoveNext" => bool, &e => &Managed) { harvest(&thunk!("get|System.Collections.IEnumerator|Current" => Managed, &e => &Managed), depth + 1, add); }
}

#[cfg(test)]
mod tests {
    #[test]
    fn containers() {
        let h = super::holds_options;
        assert!(h("System.Collections.Generic.List`1[TheOtherRoles.CustomOption]") && h("System.Collections.Generic.Dictionary`2[System.Int32,TheOtherRoles.CustomOption]"));
        assert!(!h("System.Collections.Generic.List`1[TheOtherRoles.CustomOption+CustomOptionType]") && !h("TheOtherRoles.CustomOption") && !h("System.Int32"));
    }
}
