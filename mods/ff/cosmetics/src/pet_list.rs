//! What a pet of ours is: an entry of pets/pets.json in UTS-Music, or one that another mod has handed over. Its pictures are cells
//! of one sheet. The last list and its sheets stay in BepInEx/uts-pets, so pets are there without a connection too.
use crate::png::Pixels;
use ff_base::prelude::*;
use ff_base::version::Version;
use kit::Json;
use std::{fs, path::PathBuf};

const SOURCE: &str = "https://raw.githubusercontent.com/DaUnknown-0/UTS-Music/main/pets/";
const LIST: &str = "pets.json";
const AGENT: &str = "UsefulTORStuff-Pets";
pub const MAX_FILE: u64 = 8 << 20;

/// Where the cells lie and when they are shown.
#[derive(Clone, PartialEq, Debug)]
pub struct Layout {
    cell: (usize, usize), columns: usize,
    idle: Vec<usize>, walk: Vec<usize>,
    /// While it is petted, from the first one on. Empty: as always.
    pub petted: Vec<usize>,
    fps: f32, petted_fps: f32,
    /// Height of a cell in the world, and how far its lower edge lies below the place of the pet
    height: f32, drop: f32,
    /// Above 0: this many cells further lies a white mask that gets the colour of the owner.
    pub accent: usize,
    /// The pictures look to the left.
    pub flip: bool,
}
impl Layout {
    pub fn read(j: &Json) -> Result<Layout, String> {
        let number = |key: &str, other: f64, min: f64, max: f64| if j[key].is_null() { other } else { j[key].num().clamp(min, max) };
        let cells = |key: &str| -> Vec<usize> { j[key].list().iter().filter(|n| matches!(n, Json::Num(_))).take(64).map(|n| n.int().clamp(0, 255) as usize).collect() };
        let side = |i: usize| Some(j["cell"][i].int()).filter(|n| j["cell"].list().len() == 2 && (8..=1024).contains(n)).map(|n| n as usize).ok_or("bad cell size");
        let (idle, walk) = (cells("idle"), cells("walk"));
        if idle.is_empty() { return Err("no idle frames".into()); }
        let fps = number("fps", 12.0, 1.0, 60.0) as f32;
        Ok(Layout {
            cell: (side(0)?, side(1)?), columns: number("cols", 6.0, 1.0, 64.0) as usize,
            walk: if walk.is_empty() { idle.clone() } else { walk }, idle, petted: cells("pet"),
            fps, petted_fps: number("petFps", fps as f64, 1.0, 60.0) as f32,
            height: number("height", 0.62, 0.1, 3.0) as f32, drop: number("drop", 0.0, -2.0, 2.0) as f32,
            accent: number("accent", 0.0, 0.0, 4096.0) as usize, flip: j["flip"].bool(),
        })
    }
    /// The cell for this moment. `petted`: seconds since the petting began.
    pub fn frame(&self, time: f32, moving: bool, petted: Option<f32>) -> usize {
        let (cells, at) = match petted { Some(t) if !self.petted.is_empty() => (&self.petted, t * self.petted_fps), _ => (if moving { &self.walk } else { &self.idle }, time * self.fps) };
        cells[at as usize % cells.len()]
    }
    /// Lower left corner of a cell in a sheet of this size. Numbers behind the last cell mean the last one.
    pub fn corner(&self, i: usize, height: usize) -> (usize, usize) {
        let rows = (height / self.cell.1).max(1);
        let i = i.min(self.columns * rows - 1);
        ((i % self.columns) * self.cell.0, height.saturating_sub((i / self.columns + 1) * self.cell.1))
    }
    pub fn size(&self) -> (usize, usize) { self.cell }
    pub fn fits(&self, sheet: &Pixels) -> Result<(), String> { if self.columns * self.cell.0 <= sheet.width && self.cell.1 <= sheet.height { Ok(()) } else { Err(format!("the sheet of {} x {} is too small for its cells", sheet.width, sheet.height)) } }
    /// Pivot and pixels per unit in a parent of this scale.
    pub fn world(&self, scale: f32) -> (Vector2, f32) { (v2(0.5, self.drop / self.height), self.cell.1 as f32 * scale.max(0.01) / self.height) }
    /// The same for the wardrobe: centred on the body and large enough to fill its place.
    pub fn chip(&self) -> (Vector2, f32) { (v2(0.5, 0.62), self.cell.1 as f32 / (self.height * 3.8)) }
    /// The picture in the wardrobe
    pub fn first(&self) -> usize { self.idle[0] }
}
#[derive(Clone)]
pub enum Sheet {
    File { name: String, size: u64, sha256: String },
    /// byte[] of another mod
    Handed(Managed),
}
impl PartialEq for Sheet { fn eq(&self, o: &Sheet) -> bool { match (self, o) { (Sheet::File { sha256: a, .. }, Sheet::File { sha256: b, .. }) => a == b, (Sheet::Handed(a), Sheet::Handed(b)) => a.same(b), _ => false } } }
/// The png, for another thread.
pub enum Source { File(PathBuf), Bytes(Vec<u8>) }
impl Source { pub fn read(self) -> Result<Vec<u8>, String> { match self { Source::File(p) => fs::read(p).map_err(|e| e.to_string()), Source::Bytes(b) => Ok(b) } } }
impl Sheet {
    pub fn source(&self) -> Source {
        match self {
            Sheet::File { name, .. } => Source::File(folder().join(name)),
            Sheet::Handed(array) => {
                let mut b = vec![0u8; length(array)];
                thunk!("call|System.Runtime.InteropServices.Marshal|Copy|System.Byte[],int,System.IntPtr,int" => (), array => &Managed, 0 => i32, b.as_mut_ptr() as usize => usize, b.len() as i32 => i32);
                Source::Bytes(b)
            }
        }
    }
}
/// Items of a .NET array
pub fn length(array: &Managed) -> usize { thunk!("get|System.Array|Length" => i32, array => &Managed) as usize }

#[derive(Clone)]
pub struct Pet {
    pub key: String, pub name: String,
    /// The pet of the game whose object it borrows. Players without this mod see that one.
    pub carrier: Option<String>,
    pub sheet: Sheet, pub layout: Layout,
    /// SHA-256 of the account ids and friend codes that may wear it, empty: everybody
    pub locks: Vec<String>,
}
fn is_sha(s: &str) -> bool { s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) }
fn is_key(s: &str) -> bool { (2..=24).contains(&s.len()) && s.as_bytes()[0].is_ascii_lowercase() && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) }
fn is_file(s: &str) -> bool { s.strip_prefix("pet_").and_then(|s| s.strip_suffix(".png")).is_some_and(|s| (1..=60).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')) }
impl Pet {
    pub fn new(key: &str, name: &str, carrier: Option<&str>, sheet: Sheet, layout: &Json, locks: impl Iterator<Item = String>) -> Result<Pet, String> {
        if !is_key(key) { return Err(format!("bad key '{key}'")); }
        let name = if name.trim().is_empty() || name.encode_utf16().count() > 32 { key } else { name };
        Ok(Pet {
            key: key.into(), name: name.into(), carrier: carrier.map(Into::into), sheet, layout: Layout::read(layout).map_err(|e| format!("{key}: {e}"))?,
            locks: locks.map(|l| l.trim().to_lowercase()).filter(|l| is_sha(l)).collect(),
        })
    }
}

/// The pets of a list, and why others were left out. Entries for a newer version of the mod are skipped without a word.
fn parse(json: &str, version: Version) -> Result<(Vec<Pet>, Vec<String>), String> {
    let j = Json::parse(json)?;
    if j["format"].int() != 1 { return Err(format!("format {} is not supported by this version", j["format"].int())); }
    let (mut pets, mut errors) = (Vec::new(), Vec::new());
    for e in j["pets"].list() {
        if pets.len() >= 64 { break; }
        if Version::parse(e["minVersion"].str()).is_some_and(|v| version < v) { continue; }
        match entry(e) { Ok(p) => pets.push(p), Err(e) => errors.push(e) }
    }
    Ok((pets, errors))
}
fn entry(e: &Json) -> Result<Pet, String> {
    let (key, file, sha256) = (e["key"].str(), e["sheet"]["file"].str(), e["sheet"]["sha256"].str().to_lowercase());
    let size = e["sheet"]["size"].int();
    if !is_file(file) { return Err(format!("{key}: bad file name")); }
    if !is_sha(&sha256) { return Err(format!("{key}: bad sha256")); }
    if size <= 0 || size as u64 > MAX_FILE { return Err(format!("{key}: bad size")); }
    Pet::new(key, e["name"].str(), e["carrier"].text(), Sheet::File { name: file.into(), size: size as u64, sha256 }, e, e["lockedTo"].list().iter().map(|l| l.str().to_string()))
}

fn folder() -> PathBuf { host::path(host::Dir::BepInEx).join("uts-pets") }
/// The sheet lies on the disk and is the right one.
fn there(p: &Pet) -> bool {
    let Sheet::File { name, size, sha256 } = &p.sheet else { return true };
    fs::read(folder().join(name)).is_ok_and(|b| b.len() as u64 == *size && kit::hex(&kit::sha256(&b)) == *sha256)
}
/// Pets that can be shown, and what went wrong. Both block: call them inside `kit::work(..)`.
pub type Found = Result<(Vec<Pet>, Vec<String>), String>;
pub fn from_disk() -> Found {
    let Ok(json) = fs::read_to_string(folder().join(LIST)) else { return Ok(Default::default()) };
    let (mut pets, errors) = parse(&json, ff_base::VERSION)?;
    pets.retain(there);
    Ok((pets, errors))
}
pub fn from_net() -> Found {
    // the number keeps caches on the way from answering
    let now = kit::Clock::utc();
    let r = kit::http::Request { url: &format!("{SOURCE}{LIST}?t={}{:03}", now.seconds(), now.milli), agent: AGENT, silence: 20, limit: 1 << 20, ..Default::default() }.send()?;
    if !r.ok() { return Err(format!("HTTP {}", r.status)); }
    let json = r.text();
    let (mut pets, mut errors) = parse(&json, ff_base::VERSION)?;
    pets.retain(|p| {
        let Sheet::File { name, size, sha256 } = &p.sheet else { return true };
        there(p) || match download::to_file(&format!("{SOURCE}{name}"), &folder().join(name), *size, sha256, AGENT, None) { Ok(()) => true, Err(e) => { errors.push(format!("{}: {name}: {e}", p.key)); false } }
    });
    fs::create_dir_all(folder()).and_then(|()| fs::write(folder().join(LIST), json)).map_err(|e| e.to_string())?;
    Ok((pets, errors))
}

#[cfg(test)]
mod tests {
    use super::*;
    const SHA: &str = "0999fc28aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    fn list(entry: &str) -> String { format!(r#"{{"format":1,"pets":[{entry}]}}"#) }
    fn bit(change: &[(&str, &str)]) -> String {
        let mut e = r#"{"key":"bit","name":"Bit","carrier":"pet_UFO","sheet":{"file":"pet_bit_0999fc28.png","size":392535,"sha256":"SHA"},"cell":[110,220],"cols":8,"idle":[0,1,2],"walk":[12,13],"pet":[24,25,26],"fps":12,"petFps":6,"height":0.9,"lockedTo":["SHA","x"]}"#.replace("SHA", SHA);
        for (a, b) in change { assert!(e.contains(a)); e = e.replace(a, b); }
        list(&e)
    }
    fn one(json: &str) -> Pet { let (mut p, e) = parse(json, Version([1, 9, 0, 0])).unwrap(); assert!(e.is_empty(), "{e:?}"); p.remove(0) }
    #[test]
    fn entries() {
        let p = one(&bit(&[]));
        assert_eq!((p.key.as_str(), p.name.as_str(), p.carrier.as_deref(), p.locks.len()), ("bit", "Bit", Some("pet_UFO"), 1));
        assert_eq!((p.layout.cell, p.layout.columns, p.layout.height, p.layout.drop, p.layout.accent, p.layout.flip), ((110, 220), 8, 0.9, 0.0, 0, false));
        assert_eq!(one(&bit(&[(r#""Bit""#, r#""  ""#)])).name, "bit");
        assert_eq!(one(&bit(&[(r#""walk":[12,13],"#, "")])).layout.walk, [0, 1, 2]);
        assert_eq!(one(&bit(&[(r#""idle":[0,1,2]"#, r#""idle":[-1,"a",300]"#)])).layout.idle, [0, 255]);
        let clamped = one(&bit(&[(r#""fps":12"#, r#""fps":900,"drop":-9,"accent":39,"flip":true"#), (r#","petFps":6"#, "")])).layout;
        assert_eq!((clamped.fps, clamped.petted_fps, clamped.drop, clamped.accent, clamped.flip), (60.0, 60.0, -2.0, 39, true));
    }
    #[test]
    fn refused() {
        for (a, b) in [(r#""key":"bit""#, r#""key":"Bit""#), (r#""key":"bit""#, r#""key":"b""#), ("pet_bit_0999fc28.png", "../x.png"), ("pet_bit_0999fc28.png", "pet_.png"), (SHA, "12"), ("392535", "0"), ("392535", "9000000"), ("[110,220]", "[110]"), ("[110,220]", "[4,220]"), ("[0,1,2]", "[]")] {
            let (p, e) = parse(&bit(&[(a, b)]), Version([1, 9, 0, 0])).unwrap();
            assert_eq!((p.len(), e.len()), (0, 1), "{b}");
        }
        assert!(parse(r#"{"format":2,"pets":[]}"#, Version([1, 9, 0, 0])).is_err() && parse("[", Version([1, 9, 0, 0])).is_err());
        for (min, n) in [("1.9.0", 1), ("1.9.0.1", 0), ("2.0", 0), ("soon", 1)] { assert_eq!(parse(&bit(&[(r#""fps":12"#, &format!(r#""fps":12,"minVersion":"{min}""#))]), Version([1, 9, 0, 0])).unwrap().0.len(), n, "{min}"); }
    }
    /// The formulas of UTSPets.cs (AnimPatch, Cut, MakeIcon)
    #[test]
    fn movement() {
        let l = one(&bit(&[])).layout;
        for ms in (0..20_000).step_by(37) {
            let t = ms as f32 * 0.001;
            assert_eq!(l.frame(t, false, None), [0, 1, 2][(t * 12.0) as i32 as usize % 3]);
            assert_eq!(l.frame(t, true, None), [12, 13][(t * 12.0) as i32 as usize % 2]);
            assert_eq!(l.frame(99.0, true, Some(t)), [24, 25, 26][(t * 6.0) as i32 as usize % 3]);
        }
        assert_eq!(Layout { petted: Vec::new(), ..l.clone() }.frame(0.1, true, Some(0.0)), 13);
        // 5 rows of 220 in a sheet 1100 high
        assert_eq!((l.corner(0, 1100), l.corner(9, 1100), l.corner(39, 1100), l.corner(255, 1100)), ((0, 880), (110, 660), (770, 0), (770, 0)));
        assert_eq!((l.world(1.0), l.world(0.0).1), ((v2(0.5, 0.0), 220.0 / 0.9), 220.0 * 0.01 / 0.9));
        assert_eq!(l.chip(), (v2(0.5, 0.62), 220.0 / (0.9 * 3.8)));
        assert!(l.fits(&Pixels { width: 880, height: 1100, rgba: Vec::new() }).is_ok() && l.fits(&Pixels { width: 879, height: 1100, rgba: Vec::new() }).is_err());
    }
}
