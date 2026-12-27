//! What became of a note: the author lists finished notes in done.json, their writers get a short line and keep it in replies.json.
use crate::store::{read_list, save, unix_now};
use crate::text::{fmt, get, plain};
use ff_base::prelude::*;
use kit::Json;
use std::path::PathBuf;
use std::time::SystemTime;

pub const MAX_VERSION: usize = 40;
pub const MAX_REPLY: usize = 160;
pub const MAX_SNIPPET: usize = 90;
const MAX_KEPT: usize = 300;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reply {
    /// Of the note.
    pub id: String,
    /// For the author: who wrote the note.
    pub from_key: String,
    /// Where it went in, like "Halloween 1.0.4".
    pub version: String,
    pub reply: String,
    /// The first words of the note.
    pub snippet: String,
    pub delivered: bool,
    pub received: i64,
}
impl Reply {
    fn json(&self) -> Json {
        let t = |s: &String| Json::from(s.as_str());
        Json::Map([("Id", t(&self.id)), ("FromKey", t(&self.from_key)), ("Version", t(&self.version)), ("Reply", t(&self.reply)), ("Snippet", t(&self.snippet)), ("Delivered", self.delivered.into()), ("Received", self.received.into())].into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }
    fn of(j: &Json) -> Reply { let s = |k: &str| j[k].str().to_string(); Reply { id: s("Id"), from_key: s("FromKey"), version: s("Version"), reply: s("Reply"), snippet: s("Snippet"), delivered: j["Delivered"].bool(), received: j["Received"].int() } }
}

#[derive(Default)]
pub struct Replies { dir: PathBuf, done: Vec<Reply>, stamp: Option<SystemTime>, next_look: f32, pub list: Vec<Reply>, arrived: u32, last_at: f32, author: String }
impl Replies {
    pub fn open(dir: PathBuf) -> Replies {
        let list = read_list(&dir.join("replies.json")).unwrap_or_else(|e| { warning!("[Feedback] replies.json unreadable: {e}"); Vec::new() }).iter().map(Reply::of).collect();
        Replies { dir, list, ..Replies::default() }
    }
    pub fn has(&self, id: &str) -> bool { !id.is_empty() && self.list.iter().any(|r| r.id == id) }

    // ---- author ----

    /// Reads done.json again when it has changed, every five seconds at most.
    pub fn reload_done(&mut self, now: f32) {
        if now < self.next_look { return; }
        self.next_look = now + 5.0;
        let file = self.dir.join("done.json");
        let stamp = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
        if stamp.is_none() { self.done.clear(); self.stamp = None; return; }
        if stamp == self.stamp { return; }
        match read_list(&file) {
            Ok(l) => { self.done = l.iter().map(Reply::of).collect(); self.stamp = stamp; info!("[Feedback] done.json: {} entries, {} still to tell", self.done.len(), self.done.iter().filter(|r| !r.delivered).count()); }
            Err(e) => { warning!("[Feedback] done.json unreadable: {e}"); self.stamp = None; }
        }
    }
    pub fn any_pending(&self) -> bool { self.done.iter().any(|r| !r.delivered) }
    /// What a player has not been told yet, oldest first.
    pub fn pending_for<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a Reply> { self.done.iter().filter(move |r| !key.is_empty() && !r.delivered && r.from_key == key && !r.id.is_empty()) }
    /// The player has it. Counts for his own entries only.
    pub fn mark_delivered(&mut self, key: &str, id: &str) {
        let Some(r) = self.done.iter_mut().find(|r| r.id == id && r.from_key == key).filter(|r| !r.delivered) else { return };
        r.delivered = true;
        let file = self.dir.join("done.json");
        if save(&file, self.done.iter().map(Reply::json)) { self.stamp = std::fs::metadata(&file).and_then(|m| m.modified()).ok(); }
    }

    // ---- player ----

    /// False for one that is already here (its answer was lost, so it came again) and when it could not be written.
    pub fn store(&mut self, r: Reply, author: &str, now: f32) -> bool {
        if r.id.is_empty() || self.has(&r.id) { return false; }
        self.list.push(Reply { from_key: String::new(), delivered: false, received: unix_now(), ..r });
        let extra = self.list.len().saturating_sub(MAX_KEPT);
        if !save(&self.dir.join("replies.json"), self.list[extra..].iter().map(Reply::json)) { self.list.pop(); return false; }
        self.list.drain(..extra);
        self.arrived += 1;
        self.last_at = now;
        self.author = author.into();
        true
    }
    /// One line for all that came in a row, once nothing has come for a moment.
    pub fn news(&mut self, now: f32) -> Option<String> {
        if self.arrived == 0 || now - self.last_at < 2.5 { return None; }
        let (n, who) = (core::mem::take(&mut self.arrived), plain(&self.author));
        let last = self.list.last()?;
        Some(if n == 1 { fmt("reply.one", &[&who, &plain(&last.version), &plain(&last.snippet)]) } else { fmt("reply.many", &[&who, &n]) })
    }
    /// For the view "Done", newest first.
    pub fn list_text(&self) -> String {
        if self.list.is_empty() { return get("done.empty").into(); }
        self.list.iter().rev().map(|r| {
            let more = if r.reply.trim().is_empty() { String::new() } else { format!("\n      <color=#B9C1C5>{}</color>", plain(&r.reply)) };
            format!("<color=#9BE89B>[OK]</color> <b>{}</b>  {}{more}\n", plain(&r.version), plain(&r.snippet))
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{json_text, tests::temp};
    fn text_of(r: &Reply) -> String { json_text(&r.json(), false) }
    #[test]
    fn files() {
        let d = temp("replies");
        std::fs::create_dir_all(&d).unwrap();
        let r = |id: &str| Reply { id: id.into(), from_key: "name:Bö".into(), version: "UC 1.7".into(), snippet: "Tür".into(), ..Reply::default() };
        assert_eq!(text_of(&r("a")), r#"{"Id":"a","FromKey":"name:Bö","Version":"UC 1.7","Reply":"","Snippet":"Tür","Delivered":false,"Received":0}"#);
        save(&d.join("done.json"), [r("a"), r("b"), Reply { from_key: "name:C".into(), ..r("c") }].iter().map(Reply::json));
        let mut s = Replies::open(d.clone());
        s.reload_done(6.0);
        assert_eq!(s.pending_for("name:Bö").map(|r| r.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        s.mark_delivered("name:C", "a");
        s.mark_delivered("name:Bö", "a");
        s.reload_done(20.0);
        assert_eq!((s.pending_for("name:Bö").count(), s.any_pending(), s.pending_for("").count()), (1, true, 0));
        for i in 0..305 { assert!(s.store(r(&format!("r{i}")), "Moe", 1.0)); }
        assert!(!s.store(r("r304"), "Moe", 1.0) && !s.store(r(""), "Moe", 1.0));
        let t = Replies::open(d.clone());
        assert_eq!((t.list.len(), t.has("r4"), t.has("r5"), t.list[0].from_key.as_str(), t.list[0].received > 0), (300, false, true, "", true));
        std::fs::remove_dir_all(d).unwrap();
    }
}
