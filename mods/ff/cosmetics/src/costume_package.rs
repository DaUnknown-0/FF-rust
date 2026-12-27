//! A costume archive from UTS-Music/costumes. The copy on disk counts when its size and checksum fit, else it is loaded in the
//! background; what failed is tried once more when the player enters a lobby. The pictures in it are only made while somebody
//! wears them.
use crate::{costume_hats, feeling_cute_skin};
use ff_base::prelude::*;
use kit::zip::Zip;
use std::path::{Path, PathBuf};
use tor::CustomHatManager;

const SOURCE: &str = "https://raw.githubusercontent.com/DaUnknown-0/UTS-Music/main/costumes/";

pub struct Archive {
    pub label: &'static str,
    file: &'static str,
    size: u64,
    sha256: &'static str,
    /// Pictures that The Other Roles reads itself: name in the archive, name in its hat folder.
    pub disk: &'static [(&'static str, &'static str)],
    ready: fn(&'static Archive),
    failed: MainCell<Cell<bool>>,
}
impl Archive {
    pub const fn new(label: &'static str, file: &'static str, size: u64, sha256: &'static str, disk: &'static [(&'static str, &'static str)], ready: fn(&'static Archive)) -> Self { Self { label, file, size, sha256, disk, ready, failed: MainCell::new(Cell::new(false)) } }
    fn path(&self) -> PathBuf { host::path(host::Dir::BepInEx).join("uts-costumes").join(self.file) }
    pub fn load(&'static self) {
        self.failed.set(false);
        let folder = PathBuf::from(CustomHatManager::HatsDirectory().to_string());
        task::spawn(async move {
            match kit::work(move || self.fetch(&folder)).await.and_then(|r| r) {
                Ok(()) => (self.ready)(self),
                Err(e) => { self.failed.set(!download::pointless(&e)); warning!("[{}] Das Kostüm konnte nicht geladen werden. {e}", self.label); }
            }
        });
    }
    fn checked(&self) -> Option<Vec<u8>> { std::fs::read(self.path()).ok().filter(|d| d.len() as u64 == self.size && kit::hex(&kit::sha256(d)) == self.sha256) }
    fn fetch(&self, hats: &Path) -> Result<(), String> {
        let data = match self.checked() {
            Some(d) => d,
            None => { download::to_file(&format!("{SOURCE}{}", self.file), &self.path(), self.size, self.sha256, &crate::agent(), None)?; std::fs::read(self.path()).map_err(|e| e.to_string())? }
        };
        let zip = Zip::open(data)?;
        for (entry, file) in self.disk {
            let (new, to) = (zip.get(entry).ok_or(*entry)?, hats.join(file));
            if std::fs::read(&to).is_ok_and(|old| old == new) { continue; }
            std::fs::create_dir_all(hats).and_then(|()| std::fs::write(&to, new)).map_err(|e| format!("{file}: {e}"))?;
        }
        Ok(())
    }
    /// Files out of the copy on disk, whose checksum has been compared.
    pub fn files(&self, names: &[String]) -> Result<Vec<Vec<u8>>, String> {
        let zip = Zip::open(std::fs::read(self.path()).map_err(|e| e.to_string())?)?;
        names.iter().map(|n| zip.get(n).ok_or_else(|| n.clone())).collect()
    }
}
patch! { JOIN = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { for p in packages() { if p.failed.get() { p.load(); } } } }
pub fn packages() -> impl Iterator<Item = &'static Archive> { costume_hats::COSTUMES.iter().map(|c| &c.package).chain([&feeling_cute_skin::PACKAGE]) }

/// A sprite of the whole picture that survives scene changes, without a copy in main memory. Null when the file is damaged.
pub fn picture(png: &[u8], pivot: Vector2, per_unit: impl Fn(f32) -> f32) -> Sprite {
    let t = Texture2D::new_Int32_Int32_TextureFormat_Boolean(2, 2, TextureFormat::ARGB32, false);
    if !ImageConversion::LoadImage_Texture2D_Array_Boolean(t, bytes(png), true) { UObject::Destroy(t); return Sprite::NULL; }
    keep(t);
    let (w, h) = (t.width() as f32, t.height() as f32);
    let s = Sprite::Create_Texture2D_Rect_Vector2_Single(t, Rect::new(0.0, 0.0, w, h), pivot, per_unit(w));
    keep(s);
    s
}
/// On the canvas of The Other Roles' hats (CreateHatSprite), so that the pictures lie on each other.
fn on_hat_canvas(png: &[u8]) -> Sprite { picture(png, v2(0.53, 0.575), |w| w * 0.375) }
pub fn walk_names(prefix: &str) -> impl Iterator<Item = String> + '_ { (1..=crate::figures::WALK).map(move |i| format!("{prefix}walk_{i:02}.png")) }

/// How far something is that gets loaded when it is needed
#[derive(Clone, Copy, PartialEq)]
pub enum Is { Out, Coming, There, Broken }
/// The pictures that show a costume in motion.
pub struct Pictures { names: fn() -> Vec<String>, list: MainCell<RefCell<Vec<Gc<Sprite>>>>, state: MainCell<Cell<Is>>, used: MainCell<Cell<f32>> }
impl Pictures {
    pub const fn new(names: fn() -> Vec<String>) -> Self { Self { names, list: MainCell::new(RefCell::new(Vec::new())), state: MainCell::new(Cell::new(Is::Out)), used: MainCell::new(Cell::new(0.0)) } }
    /// Picture `i`. The first call loads all of them, one per frame; None until then.
    pub fn get(&'static self, package: &'static Archive, i: usize) -> Option<Sprite> {
        match self.state.get() {
            Is::There => self.list.borrow().get(i).and_then(|s| s.get().live()),
            Is::Out => { self.load(package); None }
            _ => None,
        }
    }
    fn load(&'static self, package: &'static Archive) {
        self.state.set(Is::Coming);
        task::spawn(async move {
            let names = (self.names)();
            let read = kit::work(move || package.files(&names)).await.and_then(|r| r);
            let files = match read { Ok(f) => f, Err(e) => return self.broken(package, &e) };
            let mut list = Vec::with_capacity(files.len());
            for f in files {
                let s = on_hat_canvas(&f);
                if s.is_null() { return self.broken(package, "Ein Kostümbild konnte nicht gelesen werden."); }
                list.push(Gc::new(s));
                task::next_frame().await;
            }
            *self.list.borrow_mut() = list;
            self.state.set(Is::There);
        });
    }
    fn broken(&self, package: &Archive, why: &str) { self.state.set(Is::Broken); warning!("[{}] {why}", package.label); }
    /// Asked once a second. A minute after the last wearer is gone the pictures are given back.
    pub fn in_use(&self, worn: bool) {
        let now = engine::real_time();
        if worn { self.used.set(now); }
        if self.state.get() != Is::There || now - self.used.get() < 60.0 { return; }
        self.state.set(Is::Out);
        for s in self.list.take() { free(*s); }
    }
}
pub fn free(s: Sprite) {
    let Some(s) = s.live() else { return };
    if let Some(t) = s.texture().live() { UObject::Destroy(t); }
    UObject::Destroy(s);
}
