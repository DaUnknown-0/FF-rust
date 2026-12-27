//! What BepInEx has loaded, and the folders of the install.
use ff_base::prelude::*;
use ff_base::version::Version;
use host::{Dir, Thunk};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::OnceLock;

pub struct Plugin { pub guid: String, pub name: Option<String>, pub location: String, pub version: Option<Version>, pub needs: Vec<String> }

/// `Paths.*`, also for background threads once `ready` has run.
pub fn dir(d: Dir) -> &'static Path { static D: [OnceLock<PathBuf>; 4] = [const { OnceLock::new() }; 4]; D[d as usize].get_or_init(|| host::path(d)) }
pub fn ready() { for d in [Dir::Config, Dir::Plugins, Dir::BepInEx, Dir::Game] { dir(d); } }
/// Path.GetFullPath
pub fn full(p: impl AsRef<Path>) -> PathBuf { std::path::absolute(p.as_ref()).unwrap_or_else(|_| p.as_ref().into()) }
/// Case does not matter on Windows.
pub fn key(p: &Path) -> String { p.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase() }
/// Strictly inside `root`.
pub fn inside(p: &Path, root: &Path) -> bool { key(&full(p)).strip_prefix(&key(&full(root))).is_some_and(|r| r.len() > 1 && r.starts_with(['\\', '/'])) }
pub fn is_dll(p: &Path) -> bool { p.extension().is_some_and(|e| e.eq_ignore_ascii_case("dll")) }

/// Copies a .NET container, `N` handles or references per element. `t` is an `all|` thunk.
pub fn copy<const N: usize>(t: &'static Thunk, list: &Managed) -> Vec<[usize; N]> {
    if list.is_null() { return Vec::new(); }
    let v = tor::copy_all::<[usize; N]>(t.get(), list.raw());
    t.check();
    v
}
/// The text behind a reference, "" for null.
pub fn text(s: Str) -> String { if s.is_null() { String::new() } else { s.to_string() } }

fn list() -> Managed {
    let loader = thunk!("sget|BepInEx.Unity.IL2CPP.IL2CPPChainloader|Instance" => Managed);
    thunk!("get|BepInEx.Bootstrap.BaseChainloader{BepInEx.Unity.IL2CPP.BasePlugin}|Plugins" => Managed, &loader => &Managed)
}
/// Every loaded plugin. The list grows while BepInEx still loads, after that it stays.
pub fn all() -> Rc<Vec<Plugin>> {
    static KNOWN: MainCell<RefCell<Option<Rc<Vec<Plugin>>>>> = MainCell::new(RefCell::new(None));
    let r = guard(|| {
        let l = list();
        let n = thunk!("get|System.Collections.Generic.Dictionary{string,BepInEx.PluginInfo}|Count" => i32, &l => &Managed) as usize;
        if KNOWN.borrow().as_ref().is_none_or(|k| k.len() != n) { let v = Rc::new(read(&l)); *KNOWN.borrow_mut() = Some(v); }
    });
    if let Err(e) = r { warning!("[ModSync] plugin enumeration failed: {e}"); }
    let v = KNOWN.borrow().clone();
    v.unwrap_or_default()
}
fn read(list: &Managed) -> Vec<Plugin> {
    static ALL: Thunk = Thunk::new("all|System.Collections.Generic.Dictionary{string,BepInEx.PluginInfo}");
    static NEEDS: Thunk = Thunk::new("all|System.Collections.Generic.List{BepInEx.BepInDependency}");
    copy(&ALL, list).into_iter().map(|[guid, info]| {
        let (guid, info) = (text(Str(guid as _)), Managed::from_raw(info));
        let mut p = Plugin { guid, name: None, location: String::new(), version: None, needs: Vec::new() };
        if info.is_null() { return p; }
        p.location = text(thunk!("get|BepInEx.PluginInfo|Location" => Str, &info => &Managed));
        let meta = thunk!("get|BepInEx.PluginInfo|Metadata" => Managed, &info => &Managed);
        if !meta.is_null() {
            p.name = Some(text(thunk!("get|BepInEx.BepInPlugin|Name" => Str, &meta => &Managed)));
            let v = thunk!("get|BepInEx.BepInPlugin|Version" => Managed, &meta => &Managed);
            if !v.is_null() {
                let part = |t: i32| Some(t).filter(|n| *n >= 0).unwrap_or(0);
                p.version = Some(Version([part(thunk!("get|SemanticVersioning.Version|Major" => i32, &v => &Managed)), part(thunk!("get|SemanticVersioning.Version|Minor" => i32, &v => &Managed)), part(thunk!("get|SemanticVersioning.Version|Patch" => i32, &v => &Managed)), -1]));
            }
        }
        let deps = thunk!("get|BepInEx.PluginInfo|Dependencies" => Managed, &info => &Managed);
        if !deps.is_null() {
            let deps = thunk!("new|System.Collections.Generic.List{BepInEx.BepInDependency}|System.Collections.Generic.IEnumerable{BepInEx.BepInDependency}" => Managed, &deps => &Managed);
            for d in copy(&NEEDS, &deps).into_iter().map(|[d]| Managed::from_raw(d)) {
                const HARD: i32 = 1;
                if thunk!("get|BepInEx.BepInDependency|Flags" => i32, &d => &Managed) & HARD != 0 { p.needs.push(text(thunk!("get|BepInEx.BepInDependency|DependencyGUID" => Str, &d => &Managed))); }
            }
        }
        p
    }).collect()
}
/// The DLL of a loaded plugin when it lies inside the plugins folder.
pub fn dll_of(guid: &str) -> Option<PathBuf> {
    let all = all();
    let p = full(&all.iter().find(|p| p.guid == guid && !p.location.is_empty())?.location);
    (is_dll(&p) && inside(&p, dir(Dir::Plugins))).then_some(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folders() {
        let root = Path::new("C:\\Game\\BepInEx\\plugins\\");
        assert!(inside(Path::new("c:\\game\\bepinex\\PLUGINS\\a.dll"), root) && inside(Path::new("C:/Game/BepInEx/plugins/x/a.dll"), root));
        assert!(!inside(Path::new("C:\\Game\\BepInEx\\plugins"), root) && !inside(Path::new("C:\\Game\\BepInEx\\plugins2\\a.dll"), root) && !inside(Path::new("C:\\Game\\BepInEx\\plugins\\..\\a.dll"), root));
    }
}
