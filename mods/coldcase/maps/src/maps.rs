//! The four winter maps of Unknown's Atlas that Cold Case brings (C# WinterMaps, WinterManor.Register, ColdCaseLive). A map file travels
//! inside the DLL, its pictures come in packages of the asset repository; a map registers as soon as its packages are there.
use atlas_base::map::Def;
use atlas_base::maps::{self, Entry, Files, Reader};
use atlas_base::{live, peers};
use cc_base::{STORE, VERSION};
use common::store::Place;
use std::rc::Rc;
use cc_base::prelude::*;

/// ColdCaseLive: the corrections of the winter maps come from the asset repository of Cold Case.
const LIVE: &str = "DaUnknown-0/UnknownsColdCase-Assets";

pub const GLACIER: &str = "glacier";
pub const MARKET: &str = "krampusmarket";
pub const EXPRESS: &str = "polarwinter";
pub const MANOR: &str = "wintermanor";

struct Map {
    key: &'static str,
    label: &'static str,
    /// What the names of its packages begin with, and the folder of its pictures inside them.
    package: &'static str,
    folder: &'static str,
    button: (&'static str, &'static [u8]),
    icon: (&'static str, &'static [u8]),
    gz: &'static [u8],
    tweak: fn(&mut Def),
}

macro_rules! map {
    ($key:expr, $label:expr, $package:expr, $folder:expr, $art:literal, $gz:expr, $tweak:expr) => {
        Map { key: $key, label: $label, package: $package, folder: $folder,
            button: (concat!("button_", $art, ".png"), include_bytes!(concat!("../res/button_", $art, ".png"))),
            icon: (concat!("icon_", $art, ".png"), include_bytes!(concat!("../res/icon_", $art, ".png"))), gz: include_bytes!($gz), tweak: $tweak }
    };
}
static MAPS: [Map; 4] = [
    map!(GLACIER, "Glacier Lodge", "glacier_", "maps.glacier.", "glacier", "../res/glacier.json.gz", crate::tasks::glacier),
    map!(MARKET, "Krampus Market", "krampusmarket_", "maps.krampusmarket.", "krampusmarket", "../res/krampusmarket.json.gz", |_| ()),
    map!(EXPRESS, "Christmas Eve Express", "polarwinter_", "maps.polarwinter.", "polarwinter", "../res/polarwinter.json.gz", express),
    map!(MANOR, "Hollowmere Winter", "wmanor_", "wmanor.", "wmanor", "../data/wintermanor.json.gz", manor),
];

/// The night train is the train of Atlas (C# PolarWinterWorld wraps AtlasTrainWorld); its own snow is a second feature of this crate.
fn express(d: &mut Def) { d.world = "train".into(); }
fn manor(d: &mut Def) {
    d.camera_zoom = 1.35;
    d.tops = atlas_base::map::Table(crate::tables::MANOR_TOPS.to_vec());
    crate::tasks::manor(d);
}

impl Files for Map {
    fn open(&self, file: &str) -> Option<Reader> {
        for (name, bytes) in [self.button, self.icon] {
            if file == name { return Some(Box::new(move || Some(bytes.to_vec()))); }
        }
        let p: Place = STORE.place(&format!("{}{file}", self.folder))?;
        Some(Box::new(move || p.read()))
    }
    fn waiting(&self, file: &str) -> bool { STORE.pending(&format!("{}{file}", self.folder)) }
    // the prefix asked for is that of the file names (`villa_`, `train_`), the packages are named after the map
    fn all_ready(&self, _prefix: &str) -> bool { STORE.all_ready(self.package) }
}
struct Of(&'static Map);
impl Files for Of {
    fn open(&self, file: &str) -> Option<Reader> { self.0.open(file) }
    fn waiting(&self, file: &str) -> bool { self.0.waiting(file) }
    fn all_ready(&self, prefix: &str) -> bool { self.0.all_ready(prefix) }
}

fn add(i: usize) {
    let m = &MAPS[i];
    let gz = m.gz;
    let ok = maps::add(Entry {
        key: m.key, label: m.label,
        json: Box::new(move || kit::zip::gunzip(gz).map_err(|e| e.to_string()).and_then(|d| String::from_utf8(d).map_err(|e| e.to_string()))),
        tweak: m.tweak, content: Box::new(|| VERSION.to_string()), files: Rc::new(Of(m)), button: Some(m.button.0), icon: Some(m.icon.0), external: true,
    });
    if ok {
        live::set_source(m.key, LIVE);
        crate::intro::register(m.key);
    }
    info!("[ColdCase/Maps] {} {} Unknown's Atlas", m.label, if ok { "registered with" } else { "NOT registered with" });
    peers::again();
}

/// In the order of C#. One that waits for its packages says so.
pub fn start() {
    for (i, m) in MAPS.iter().enumerate() {
        if !STORE.all_ready(m.package) { info!("[ColdCase/Maps] {} waits for its asset packages", m.label); }
        let f: fn() = match i { 0 => || add(0), 1 => || add(1), 2 => || add(2), _ => || add(3) };
        STORE.when_ready(m.package, f);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use kit::Json;
    #[test]
    fn map_files() {
        for m in &MAPS {
            let text = String::from_utf8(kit::zip::gunzip(m.gz).unwrap()).unwrap();
            let d = Def::read(&Json::parse(&text).unwrap()).unwrap();
            assert_eq!(d.key, m.key);
            assert!(d.rooms.len() > 3 && d.consoles.0.len() > 10, "{}", m.key);
        }
    }
}
