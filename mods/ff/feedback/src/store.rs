//! The notes and the files of a client in BepInEx/UnknownsFeedback, the same ones the C# mod keeps:
//! outbox.json (not yet acknowledged by the author), mine.json (the last 50 own notes, for editing them later) and, for the
//! author, inbox.jsonl (one received note per line).
use il2::{error, info, warning};
use kit::Json;
use std::collections::HashMap;
use std::fmt::Write;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub id: String,
    /// Unix seconds, clock of the sender.
    pub created: i64,
    pub map: String,
    /// In the world; the centre of an area.
    pub x: f32,
    pub y: f32,
    /// 0 own position, 1 picked point, 2 area
    pub shape: u8,
    pub w: f32,
    pub h: f32,
    pub phase: String,
    pub ghost: bool,
    /// Since the round began, -1 outside of one.
    pub round_sec: f32,
    pub category: u8,
    pub text: String,
    pub author: String,
    pub version: String,
    /// Filled in by the client of the author.
    pub received: i64,
    pub from_key: String,
    /// Unix seconds of the last change, 0 = never.
    pub edited: i64,
}
impl Default for Note {
    fn default() -> Self {
        let e = String::new;
        Note { id: e(), created: 0, map: e(), x: 0.0, y: 0.0, shape: 0, w: 0.0, h: 0.0, phase: e(), ghost: false, round_sec: -1.0, category: 0, text: e(), author: e(), version: e(), received: 0, from_key: e(), edited: 0 }
    }
}
impl Note {
    pub fn json(&self) -> Json {
        let f = |v: f32| Json::from(if v.is_finite() { v } else { 0.0 });
        let t = |s: &String| Json::from(s.as_str());
        Json::Map([
            ("Id", t(&self.id)), ("Created", self.created.into()), ("Map", t(&self.map)), ("X", f(self.x)), ("Y", f(self.y)), ("Shape", (self.shape as i32).into()), ("W", f(self.w)), ("H", f(self.h)),
            ("Phase", t(&self.phase)), ("Ghost", self.ghost.into()), ("RoundSec", f(self.round_sec)), ("Category", (self.category as i32).into()), ("Text", t(&self.text)), ("Author", t(&self.author)),
            ("Version", t(&self.version)), ("Received", self.received.into()), ("FromKey", t(&self.from_key)), ("Edited", self.edited.into()),
        ].into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }
    pub fn of(j: &Json) -> Option<Note> {
        if !matches!(j, Json::Map(_)) { return None; }
        let (s, n) = (|k: &str| j[k].str().to_string(), |k: &str| j[k].num() as f32);
        Some(Note {
            id: s("Id"), created: j["Created"].int(), map: s("Map"), x: n("X"), y: n("Y"), shape: n("Shape") as u8, w: n("W"), h: n("H"), phase: s("Phase"), ghost: j["Ghost"].bool(),
            round_sec: if j.has("RoundSec") { n("RoundSec") } else { -1.0 }, category: n("Category") as u8, text: s("Text"), author: s("Author"), version: s("Version"), received: j["Received"].int(), from_key: s("FromKey"), edited: j["Edited"].int(),
        })
    }
    fn line(line: &str) -> Option<Note> { Note::of(&Json::parse(line).ok()?) }
}

/// JSON like C# writes it with the relaxed encoder: umlauts stay readable. `indent`: with \r\n and two spaces.
pub fn json_text(j: &Json, indent: bool) -> String { let mut o = String::new(); put(j, &mut o, indent, 0); o }
fn put(j: &Json, o: &mut String, indent: bool, depth: usize) {
    let line = |o: &mut String, d: usize| if indent { o.push_str("\r\n"); for _ in 0..d { o.push_str("  "); } };
    match j {
        Json::Str(s) => quote(s, o),
        Json::List(l) if !l.is_empty() => { o.push('['); for (i, v) in l.iter().enumerate() { if i > 0 { o.push(','); } line(o, depth + 1); put(v, o, indent, depth + 1); } line(o, depth); o.push(']'); }
        Json::Map(m) if !m.is_empty() => { o.push('{'); for (i, (k, v)) in m.iter().enumerate() { if i > 0 { o.push(','); } line(o, depth + 1); quote(k, o); o.push_str(if indent { ": " } else { ":" }); put(v, o, indent, depth + 1); } line(o, depth); o.push('}'); }
        other => o.push_str(&other.write(false)),
    }
}
fn quote(s: &str, o: &mut String) {
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""), '\\' => o.push_str("\\\\"), '\n' => o.push_str("\\n"), '\r' => o.push_str("\\r"), '\t' => o.push_str("\\t"), '\u{8}' => o.push_str("\\b"), '\u{c}' => o.push_str("\\f"),
            // Also spaces other than the plain one, private letters and everything beyond 16 bits
            c if c.is_control() || (c != ' ' && c.is_whitespace()) || ('\u{e000}'..='\u{f8ff}').contains(&c) || c as u32 > 0xffff => for u in c.encode_utf16(&mut [0; 2]) { let _ = write!(o, "\\u{u:04X}"); },
            c => o.push(c),
        }
    }
    o.push('"');
}
/// Through a second file, so a crash never leaves half of one.
pub fn replace(path: &Path, text: &str) -> std::io::Result<()> { let mut t = path.as_os_str().to_owned(); t.push(".tmp"); fs::write(&t, text)?; fs::rename(&t, path) }
pub fn save(path: &Path, list: impl Iterator<Item = Json>) -> bool {
    let r = replace(path, &json_text(&Json::List(list.collect()), true));
    if let Err(e) = &r { error!("[Feedback] {} save failed: {e}", path.file_name().unwrap_or_default().to_string_lossy()); }
    r.is_ok()
}
/// Editors and tools may put a mark in front, that one goes.
fn read(path: &Path) -> std::io::Result<String> { Ok(String::from_utf8_lossy(&fs::read(path)?).trim_start_matches('\u{feff}').to_string()) }
/// The objects of a list in a file; an empty list when there is no file.
pub fn read_list(path: &Path) -> Result<Vec<Json>, String> {
    if !path.exists() { return Ok(Vec::new()); }
    match Json::parse(&read(path).map_err(|e| e.to_string())?)? { Json::List(l) => Ok(l), Json::Null => Ok(Vec::new()), _ => Err("not a list".into()) }
}

pub fn unix_now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }
/// 12 hex digits by chance.
pub fn new_id() -> String { use std::hash::{BuildHasher, Hasher}; format!("{:012x}", std::collections::hash_map::RandomState::new().build_hasher().finish() & 0xffff_ffff_ffff) }

const MINE_MAX: usize = 50;
#[derive(Default)]
pub struct Store { pub dir: PathBuf, pub outbox: Vec<Note>, pub mine: Vec<Note>, inbox: HashMap<String, i64> }
impl Store {
    /// Reads the files. Runs beside the game.
    pub fn open(dir: PathBuf) -> Result<Store, String> {
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let mut s = Store { dir, ..Store::default() };
        let file = s.path("outbox.json");
        match read_list(&file) {
            Ok(l) => { s.outbox = l.iter().filter_map(Note::of).collect(); if !s.outbox.is_empty() { info!("[Feedback] outbox: {} note(s) waiting for delivery", s.outbox.len()); } }
            // Kept for a look, or the next note would write over it
            Err(e) => { error!("[Feedback] outbox unreadable, kept as outbox.broken.json: {e}"); let _ = fs::copy(&file, s.path("outbox.broken.json")); }
        }
        s.read_ids();
        match read_list(&s.path("mine.json")) { Ok(l) => s.mine = l.iter().filter_map(Note::of).collect(), Err(e) => warning!("[Feedback] mine.json unreadable: {e}") }
        Ok(s)
    }
    fn path(&self, name: &str) -> PathBuf { self.dir.join(name) }
    fn inbox_text(&self) -> std::io::Result<String> { let p = self.path("inbox.jsonl"); if p.exists() { read(&p) } else { Ok(String::new()) } }
    /// Old inboxes hold account ids as they are: written once more with their hashes.
    fn read_ids(&mut self) {
        let text = match self.inbox_text() { Ok(t) => t, Err(e) => return error!("[Feedback] inbox unreadable: {e}") };
        let (mut out, mut changed) = (String::with_capacity(text.len()), false);
        for line in lines(&text) {
            let mut n = Note::line(line);
            if let Some(n) = &mut n {
                if let Some((kind @ ("puid" | "fc"), id)) = n.from_key.split_once(':') { n.from_key = format!("{kind}#{}", hash(id)); changed = true; out += &json_text(&n.json(), false); } else { out += line; }
                if !n.id.is_empty() { self.inbox.insert(n.id.clone(), n.edited); }
            } else { out += line; }
            out.push('\n');
        }
        if !changed { return; }
        match replace(&self.path("inbox.jsonl"), &out) { Ok(()) => info!("[Feedback] inbox: plain account ids replaced by hashes"), Err(e) => warning!("[Feedback] inbox key migration skipped: {e}") }
    }

    /// Own notes, for editing them later.
    pub fn remember(&mut self, n: &Note) {
        self.mine.retain(|x| x.id != n.id);
        self.mine.push(n.clone());
        let extra = self.mine.len().saturating_sub(MINE_MAX);
        self.mine.drain(..extra);
        save(&self.path("mine.json"), self.mine.iter().map(Note::json));
    }
    fn save_outbox(&self) { save(&self.path("outbox.json"), self.outbox.iter().map(Note::json)); }
    /// A note that is still waiting is replaced by its new version.
    pub fn add_to_outbox(&mut self, n: Note) { self.outbox.retain(|x| x.id != n.id); self.outbox.push(n); self.save_outbox(); }
    pub fn remove_from_outbox(&mut self, id: &str) -> bool { let n = self.outbox.len(); self.outbox.retain(|x| x.id != id); let gone = self.outbox.len() < n; if gone { self.save_outbox(); } gone }

    pub fn inbox_count(&self) -> usize { self.inbox.len() }
    /// When the note in the inbox was last changed, None when it is not there.
    pub fn inbox_edited(&self, id: &str) -> Option<i64> { self.inbox.get(id).copied() }
    pub fn read_inbox(&self) -> Vec<Note> { match self.inbox_text() { Ok(t) => lines(&t).filter_map(Note::line).collect(), Err(e) => { warning!("[Feedback] inbox unreadable: {e}"); Vec::new() } } }
    /// False when it is already there or could not be written. A newer edit takes the place of the old line.
    pub fn add_to_inbox(&mut self, n: &Note) -> bool {
        if n.id.is_empty() { return false; }
        if let Some(edited) = self.inbox_edited(&n.id) { return n.edited > edited && self.replace_in_inbox(n); }
        let line = json_text(&n.json(), false) + "\n";
        if let Err(e) = fs::OpenOptions::new().create(true).append(true).open(self.path("inbox.jsonl")).and_then(|mut f| f.write_all(line.as_bytes())) { error!("[Feedback] inbox write failed: {e}"); return false; }
        self.inbox.insert(n.id.clone(), n.edited);
        true
    }
    fn replace_in_inbox(&mut self, n: &Note) -> bool {
        let r = self.inbox_text().and_then(|text| {
            let mut out = String::with_capacity(text.len());
            for line in lines(&text) {
                if let Some(old) = Note::line(line).filter(|o| o.id == n.id) {
                    // Somebody who got to know the id may not change the note
                    if !old.from_key.is_empty() && !n.from_key.is_empty() && old.from_key != n.from_key { warning!("[Feedback] edit of note {} from another sender - ignored", n.id); return Ok(false); }
                    continue;
                }
                out += line;
                out.push('\n');
            }
            out += &json_text(&n.json(), false);
            out.push('\n');
            replace(&self.path("inbox.jsonl"), &out).map(|()| true)
        });
        match r { Ok(true) => { self.inbox.insert(n.id.clone(), n.edited); true } Ok(false) => false, Err(e) => { error!("[Feedback] inbox rewrite failed: {e}"); false } }
    }
}
fn lines(text: &str) -> impl Iterator<Item = &str> { text.lines().filter(|l| !l.trim().is_empty()) }
pub fn hash(s: &str) -> String { kit::hex(&kit::sha256(s.as_bytes())) }

#[cfg(test)]
pub mod tests {
    use super::*;
    /// An empty folder of its own for a test.
    pub fn temp(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("ff-feedback-{name}-{}", std::process::id())); let _ = fs::remove_dir_all(&d); d }
    fn note(id: &str, text: &str) -> Note { Note { id: id.into(), created: 1_798_000_000, map: "polus".into(), x: 1.5, y: -0.1, phase: "round".into(), round_sec: 12.25, category: 4, text: text.into(), author: "Jörg".into(), version: "1.9.0".into(), ..Note::default() } }

    #[test]
    fn as_in_csharp() {
        let n = note("0011223344ff", "a \"b\" <c> & 'ü' +\n\u{a0}😀\\");
        assert_eq!(json_text(&n.json(), false), concat!(r#"{"Id":"0011223344ff","Created":1798000000,"Map":"polus","X":1.5,"Y":-0.1,"Shape":0,"W":0,"H":0,"Phase":"round","Ghost":false,"RoundSec":12.25,"Category":4,"#,
            r#""Text":"a \"b\" <c> & 'ü' +\n\u00A0\uD83D\uDE00\\","Author":"Jörg","Version":"1.9.0","Received":0,"FromKey":"","Edited":0}"#));
        assert_eq!(Note::line(&json_text(&n.json(), true)), Some(n));
        assert_eq!(json_text(&Json::List(vec![Json::parse(r#"{"A":1}"#).unwrap()]), true), "[\r\n  {\r\n    \"A\": 1\r\n  }\r\n]");
        assert_eq!(Note::line(r#"{"Id":"x","Text":null}"#), Some(Note { id: "x".into(), ..Note::default() }));
        assert_eq!((new_id().len(), new_id() != new_id()), (12, true));
    }
    #[test]
    fn files() {
        let d = temp("files");
        let mut s = Store::open(d.clone()).unwrap();
        s.add_to_outbox(note("a", "eins"));
        s.add_to_outbox(note("b", "zwei"));
        s.add_to_outbox(note("a", "drei"));
        for i in 0..60 { s.remember(&note(&format!("m{i}"), "x")); }
        let t = Store::open(d.clone()).unwrap();
        assert_eq!((t.outbox.iter().map(|n| n.text.as_str()).collect::<Vec<_>>(), t.mine.len(), t.mine[0].id.as_str()), (vec!["zwei", "drei"], 50, "m10"));
        assert!(s.remove_from_outbox("a") && !s.remove_from_outbox("a"));
        fs::write(d.join("mine.json"), "\u{feff}[{\"Id\":\"q\"}]").unwrap();
        assert_eq!(Store::open(d.clone()).unwrap().mine[0].id, "q");
        fs::write(d.join("outbox.json"), "[{").unwrap();
        assert!(Store::open(d.clone()).unwrap().outbox.is_empty() && fs::read_to_string(d.join("outbox.broken.json")).unwrap() == "[{");
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn inbox() {
        let d = temp("inbox");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("inbox.jsonl"), "{\"Id\":\"old\",\"FromKey\":\"puid:abc\",\"Text\":\"t\"}\r\nbroken\n\n{\"Id\":\"n\",\"FromKey\":\"name:Bo\",\"Edited\":5}\n").unwrap();
        let mut s = Store::open(d.clone()).unwrap();
        let key = format!("puid#{}", hash("abc"));
        assert_eq!((s.inbox_count(), s.inbox_edited("n"), s.read_inbox()[0].from_key.clone()), (2, Some(5), key.clone()));
        let from = |id: &str, k: &str, edited| Note { from_key: k.into(), edited, ..note(id, "neu") };
        assert!(s.add_to_inbox(&from("c", "name:C", 0)) && !s.add_to_inbox(&from("c", "name:C", 0)));
        assert!(!s.add_to_inbox(&from("old", "name:other", 9)) && s.add_to_inbox(&from("old", &key, 9)) && !s.add_to_inbox(&from("old", &key, 9)));
        let text = fs::read_to_string(d.join("inbox.jsonl")).unwrap();
        assert_eq!((text.lines().count(), text.starts_with("broken\n"), text.ends_with("}\n"), Store::open(d.clone()).unwrap().inbox_edited("old")), (4, true, true, Some(9)));
        fs::remove_dir_all(d).unwrap();
    }
}
