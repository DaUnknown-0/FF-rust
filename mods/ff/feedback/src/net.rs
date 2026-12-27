//! Brings the notes to the client of the author, on a call id of its own (233). The bytes are those of the C# mod.
//!
//! | first byte | content | from, to |
//! |---|---|---|
//! | 0 | the note, its first 300 letters, then the number of pieces and the time of the last change | player to author |
//! | 1 | id: the note is in the inbox | back |
//! | 2 | id, index, total, piece of a long note; sent before the note itself | player to author |
//! | 3 | id, version, reply, first words: the note went into the game | author to its writer |
//! | 4 | id: seen | back |
//! | 5, 6, 7 | the vote about the next skin | see skin_vote |
//!
//! Only in the lobby, so no position travels during a round. One message every half second, again after 20 seconds without an
//! answer: a lobby full of notes never becomes a burst, for which the server would throw players out.
use crate::multipart::{cut, join, part, parts, CHUNK, MAX_PARTS, MAX_TEXT};
use crate::replies::{Reply, MAX_REPLY, MAX_SNIPPET, MAX_VERSION};
use crate::store::{unix_now, Note};
use crate::text::{category, fmt, plain};
use crate::{module, owner, skin_vote};
use ff_base::prelude::*;
use payload::{Payload, Res};
use std::collections::HashMap;

pub const CALL_ID: u8 = 233;
const MAX_NAME: usize = 32;
const MAX_MAP: usize = 32;
const MAX_ID: usize = 16;
const MAX_PER_SENDER: u32 = 200;
/// Unfinished long notes.
const MAX_OPEN_PER_SENDER: usize = 8;
const MAX_OPEN: usize = 256;
const SEND_GAP: f32 = 0.5;
const RETRY_AFTER: f32 = 20.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    Note { note: Note, parts: usize },
    Ack(String),
    Part { id: String, index: usize, total: usize, text: String },
    Done(Reply),
    DoneAck(String),
    Vote { id: String, seconds: u8, options: Vec<String> },
    Choice { id: String, choice: u8 },
    Result { id: String, winner: u8, counts: Vec<u8> },
}
use Message::*;

struct Out(Vec<u8>);
impl Out {
    fn byte(mut self, v: u8) -> Self { self.0.push(v); self }
    fn int(mut self, v: i64) -> Self { self.0.extend((v as i32).to_le_bytes()); self }
    fn float(mut self, v: f32) -> Self { self.0.extend(v.to_le_bytes()); self }
    fn text(mut self, s: &str, max: usize) -> Self {
        let s = cut(s, max);
        let mut left = s.len();
        while left > 127 { self.0.push(left as u8 | 128); left >>= 7; }
        self.0.push(left as u8);
        self.0.extend(s.as_bytes());
        self
    }
}
impl Message {
    pub fn bytes(&self) -> Vec<u8> {
        let o = |kind: u8, id: &str| Out(vec![kind]).text(id, usize::MAX);
        match self {
            Message::Note { note: n, parts } => o(0, &n.id).int(n.created).text(&n.map, MAX_MAP).float(n.x).float(n.y).byte(n.shape).float(n.w).float(n.h).text(&n.phase, 16).byte(n.ghost as u8).float(n.round_sec).byte(n.category)
                .text(&n.text, CHUNK).text(&n.author, MAX_NAME).text(&n.version, 16).byte(*parts as u8).int(n.edited),
            Ack(id) => o(1, id),
            Part { id, index, total, text } => o(2, id).byte(*index as u8).byte(*total as u8).text(text, CHUNK),
            Done(r) => o(3, &r.id).text(&r.version, MAX_VERSION).text(&r.reply, MAX_REPLY).text(&r.snippet, MAX_SNIPPET),
            DoneAck(id) => o(4, id),
            Vote { id, seconds, options } => options.iter().fold(o(5, id).byte(*seconds).byte(options.len() as u8), |o, t| o.text(t, skin_vote::MAX_OPTION)),
            Choice { id, choice } => o(6, id).byte(*choice),
            Result { id, winner, counts } => counts.iter().fold(o(7, id).byte(*winner).byte(counts.len() as u8), |o, n| o.byte(*n)),
        }.0
    }
    /// None: nothing for us, or outside the limits.
    pub fn read(p: &mut Payload) -> Res<Option<Message>> {
        fn text(p: &mut Payload, max: usize) -> Res<String> { Ok(cut(&p.string(8192)?, max)) }
        fn int(p: &mut Payload) -> Res<i64> { Ok((p.ushort()? as u32 | (p.ushort()? as u32) << 16) as i32 as i64) }
        let kind = p.byte()?;
        if kind > 7 { return Ok(None); }
        let id = text(p, MAX_ID)?;
        Ok(Some(match kind {
            0 => {
                let mut n = Note { id, created: int(p)?, map: text(p, MAX_MAP)?, x: p.float()?, y: p.float()?, shape: p.byte()?, w: p.float()?, h: p.float()?, phase: text(p, 16)?, ghost: p.byte()? != 0, round_sec: p.float()?, category: p.byte()?, text: text(p, CHUNK)?, ..Note::default() };
                text(p, 0)?; // what the sender calls himself; the name of who sent it is what counts
                n.version = text(p, 16)?;
                let mut parts = 1;
                if p.remaining() >= 5 { parts = p.byte()? as usize; n.edited = int(p)?; }
                Message::Note { note: n, parts }
            }
            1 => Ack(id),
            2 => Part { id, index: p.byte()? as usize, total: p.byte()? as usize, text: text(p, CHUNK)? },
            3 => Done(Reply { id, version: text(p, MAX_VERSION)?, reply: text(p, MAX_REPLY)?, snippet: text(p, MAX_SNIPPET)?, ..Reply::default() }),
            4 => DoneAck(id),
            5 => {
                let (seconds, n) = (p.byte()?, p.byte()? as usize);
                if n > skin_vote::MAX_OPTIONS { return Ok(None); }
                Vote { id, seconds, options: (0..n).map(|_| text(p, skin_vote::MAX_OPTION)).collect::<Res<_>>()? }
            }
            6 => Choice { id, choice: p.byte()? },
            _ => {
                let (winner, n) = (p.byte()?, p.byte()? as usize);
                if n > skin_vote::MAX_OPTIONS { return Ok(None); }
                Result { id, winner, counts: (0..n).map(|_| p.byte()).collect::<Res<_>>()? }
            }
        }))
    }
}
/// To one client, or to all with -1.
pub fn send(to: i32, m: &Message) -> bool {
    let b = m.bytes();
    match guard(|| { let ok = rpc::can_send(); rpc::send_raw(CALL_ID, to, |w| w.Write_Array(bytes(&b))); ok }) { Ok(ok) => ok, Err(e) => { error!("[Feedback] sending message {} failed: {e}", b[0]); false } }
}

pub fn in_lobby() -> bool { now::lobby() && !now::ship() && now::me().is_some() && now::client().is_some() && !now::free_play() }

#[derive(Default)]
struct Net {
    last_sent: HashMap<String, f32>,
    /// The piece of a long note to send next.
    progress: HashMap<String, usize>,
    acked: u32,
    last_ack: f32,
    author: String,
    // The author's side
    from: HashMap<String, u32>,
    open: HashMap<(String, String), Vec<String>>,
    reply_sent: HashMap<String, f32>,
    /// Per player: replies without an answer in a row, and until when he is left alone.
    unanswered: HashMap<String, (u32, f32)>,
}
static NET: MainCell<RefCell<Option<Net>>> = MainCell::new(RefCell::new(None));
fn net<R>(f: impl FnOnce(&mut Net) -> R) -> R { f(NET.borrow_mut().get_or_insert_default()) }
static NEXT: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));

pub fn tick(now: f32) {
    if now < NEXT.get() { return; }
    NEXT.set(now + 0.25);
    // One line for all notes, once no more answers come
    let (n, who) = net(|s| if s.acked > 0 && now - s.last_ack > 2.5 { (core::mem::take(&mut s.acked), s.author.clone()) } else { (0, String::new()) });
    if n > 0 { toast::good(&fmt("delivered", &[&n, &plain(&who)])); }
    if let Some(t) = module::with(|d| d.replies.news(now)).flatten() { toast::show(&t, ui::GOOD, 8.0); }
    if !in_lobby() { return; }
    if owner::is_me() { take_own(); deliver_replies(now); } else { deliver_notes(now); }
}
/// Notes written on this machine under another account: the author keeps them.
fn take_own() {
    let Some(list) = module::with(|d| if d.store.outbox.is_empty() { None } else { Some(d.store.outbox.clone()) }).flatten() else { return };
    let key = owner::key_of(PlayerControl::LocalPlayer());
    for mut n in list {
        n.received = unix_now();
        n.from_key = key.clone();
        // It leaves the outbox only once it is in the other file
        module::with(|d| if d.store.add_to_inbox(&n) || d.store.inbox_edited(&n.id).is_some_and(|e| e >= n.edited) { d.store.remove_from_outbox(&n.id); });
    }
}
fn deliver_notes(now: f32) {
    if module::with(|d| d.store.outbox.is_empty()) != Some(false) { return; }
    let Some(author) = owner::find() else { return NEXT.set(now + 1.0) };
    let Some(n) = module::with(|d| net(|s| d.store.outbox.iter().find(|n| s.last_sent.get(&n.id).is_none_or(|t| now - t >= RETRY_AFTER)).cloned())).flatten() else { return };
    NEXT.set(now + SEND_GAP);
    let (total, client) = (parts(&n.text), author.OwnerId());
    let next = net(|s| { let next = s.progress.get(&n.id).copied().unwrap_or(1); if next < total { s.progress.insert(n.id.clone(), next + 1); } else { s.progress.remove(&n.id); } next });
    if next < total {
        send(client, &Part { id: n.id.clone(), index: next, total, text: part(&cut(&n.text, MAX_TEXT), next * CHUNK, CHUNK) });
        return;
    }
    let id = n.id.clone();
    if send(client, &Message::Note { note: n, parts: total }) {
        info!("[Feedback] sent note {id} to the author (client {client})");
        let name = people::name(author);
        net(|s| { s.last_sent.insert(id, now); s.author = name; });
    }
}
/// One reply per turn to the player it belongs to. Whose client never answers (it does not have the mod) is left alone for
/// two minutes after a few tries.
fn deliver_replies(now: f32) {
    if module::with(|d| { d.replies.reload_done(now); d.replies.any_pending() }) != Some(true) { return; }
    let me = PlayerControl::LocalPlayer();
    for p in PlayerControl::AllPlayerControls().iter() {
        if !p.alive() || p.same(me) || now::data(p).is_none_or(|d| d.Disconnected()) { continue; }
        let key = owner::key_of(p);
        if net(|s| s.unanswered.get(&key).is_some_and(|u| now < u.1)) { continue; }
        let Some(r) = module::with(|d| net(|s| d.replies.pending_for(&key).find(|r| s.reply_sent.get(&r.id).is_none_or(|t| now - t >= RETRY_AFTER)).cloned())).flatten() else { continue };
        NEXT.set(now + SEND_GAP);
        let id = r.id.clone();
        if send(p.OwnerId(), &Done(r)) { net(|s| { s.reply_sent.insert(id, now); let u = s.unanswered.entry(key).or_default(); u.0 += 1; if u.0 >= 5 { *u = (0, now + 120.0); } }); }
        return;
    }
}

on_load! { rpc::register_legacy(CALL_ID, receive); }
fn receive(r: MessageReader, sender: PlayerControl) {
    if !module::active() || !sender.alive() { return; }
    match Payload::peek(r).and_then(|mut p| Message::read(&mut p)) { Ok(Some(m)) => handle(m, sender), Ok(None) => {} Err(e) => error!("[Feedback] receive failed: {e}") }
}
fn handle(m: Message, sender: PlayerControl) {
    let author = || people::is_author(sender);
    match m {
        Message::Note { note, parts } => if owner::is_me() { receive_note(note, parts, sender); }
        Part { id, index, total, text } => if owner::is_me() { let key = owner::key_of(sender); net(|s| s.keep_part(key, id, index, total, text)); }
        Ack(id) => if author() && module::with(|d| d.store.remove_from_outbox(&id)) == Some(true) {
            let name = people::name(sender);
            net(|s| { s.last_sent.remove(&id); s.acked += 1; s.last_ack = engine::real_time(); s.author = name; });
            info!("[Feedback] note {id} delivered");
        },
        Done(r) => if author() && !r.id.is_empty() {
            let (id, version, name, now) = (r.id.clone(), r.version.clone(), people::name(sender), engine::real_time());
            // An answer only for what is really on the disk
            if module::with(|d| d.replies.store(r, &name, now) || d.replies.has(&id)) != Some(true) { return; }
            info!("[Feedback] note {id} done ({version})");
            send(sender.OwnerId(), &DoneAck(id));
        },
        DoneAck(id) => if owner::is_me() {
            let key = owner::key_of(sender);
            module::with(|d| d.replies.mark_delivered(&key, &id));
            net(|s| { s.reply_sent.remove(&id); s.unanswered.entry(key).or_default().0 = 0; });
        },
        Vote { id, seconds, options } => if author() && !owner::is_me() && in_lobby() { skin_vote::show(id, seconds, options); },
        Choice { id, choice } => if owner::is_me() { skin_vote::receive_choice(owner::key_of(sender), &id, choice); },
        Result { id, winner, counts } => if author() && !owner::is_me() && in_lobby() { skin_vote::show_result(&id, (winner != 255).then_some(winner as usize), &counts.iter().map(|n| *n as u32).collect::<Vec<_>>()); },
    }
}
impl Net {
    /// At most 8 unfinished notes per sender (his older ones go, he sends them again) and 256 in all, so invented ids cannot
    /// fill the memory.
    fn keep_part(&mut self, key: String, id: String, index: usize, total: usize, text: String) {
        if !(2..=MAX_PARTS).contains(&total) || index < 1 || index >= total { return; }
        let at = (key, id);
        if !self.open.contains_key(&at) {
            if self.open.keys().filter(|k| k.0 == at.0).count() >= MAX_OPEN_PER_SENDER { self.open.retain(|k, _| k.0 != at.0); }
            if self.open.len() >= MAX_OPEN { self.open.clear(); }
        }
        let list = self.open.entry(at).or_default();
        if list.len() != total { *list = vec![String::new(); total]; }
        list[index] = text;
    }
    /// Puts a long note together. False while pieces are missing: no answer then, the sender tries again.
    fn complete(&mut self, key: &str, n: &mut Note, parts: usize) -> bool {
        if parts == 1 { return true; }
        let at = (key.to_string(), n.id.clone());
        let Some(all) = self.open.get(&at).and_then(|l| join(&n.text, l, parts)) else { return false };
        n.text = all;
        self.open.remove(&at);
        true
    }
}
fn receive_note(mut n: Note, parts: usize, sender: PlayerControl) {
    let key = owner::key_of(sender);
    if !(1..=MAX_PARTS).contains(&parts) || !net(|s| s.complete(&key, &mut n, parts)) || n.id.is_empty() || n.text.trim().is_empty() { return; }
    if n.shape > 2 { n.shape = 0; }
    (n.w, n.h) = (n.w.clamp(0.0, 300.0), n.h.clamp(0.0, 300.0));
    let known = module::with(|d| d.store.inbox_edited(&n.id)).flatten();
    if known.is_none_or(|e| n.edited > e) {
        // Changes count as well: each one writes the whole file again
        if net(|s| { let c = s.from.entry(key.clone()).or_default(); if *c >= MAX_PER_SENDER { return true; } *c += 1; false }) {
            return warning!("[Feedback] {key} sent more than {MAX_PER_SENDER} notes this session - {}ignored", if known.is_some() { "edit " } else { "" });
        }
        (n.author, n.from_key, n.received) = (cut(&people::name(sender), MAX_NAME), key, unix_now());
        // Not written: no answer, the note comes again
        if module::with(|d| d.store.add_to_inbox(&n)) != Some(true) { return; }
        let (who, text) = (plain(&n.author), plain(&n.text));
        if known.is_some() {
            info!("[Feedback] note {} from {} edited", n.id, n.author);
            toast::info(&fmt("received.edit", &[&who, &text]));
        } else {
            info!("[Feedback] note {} from {} ({}, {})", n.id, n.author, n.map, category_key(n.category));
            toast::info(&fmt("received", &[&who, &maps::name(&n.map), &category(n.category), &text]));
        }
    }
    send(sender.OwnerId(), &Ack(n.id));
}
pub fn category_key(c: u8) -> &'static str { ["bug", "look", "balance", "idea", "other", "skin"].get(c as usize).unwrap_or(&"other") }

#[cfg(test)]
mod tests {
    use super::*;
    fn note(text: &str) -> Note { Note { id: "0a1b".into(), created: 0x0102_0304, map: "mira".into(), x: 1.0, y: -2.0, shape: 2, w: 3.0, h: 0.5, phase: "round".into(), ghost: true, round_sec: 10.0, category: 5, text: text.into(), author: "Jö".into(), version: "1.9.0".into(), edited: 7, ..Note::default() } }
    fn back(b: &[u8]) -> Option<Message> { Message::read(&mut Payload::new(b)).unwrap() }

    #[test]
    fn bytes_of_a_note() {
        let b = Message::Note { note: note("hi"), parts: 1 }.bytes();
        let want: Vec<u8> = [&[0u8, 4][..], b"0a1b", &[4, 3, 2, 1, 4], b"mira", &[0, 0, 0x80, 0x3f, 0, 0, 0, 0xc0, 2, 0, 0, 0x40, 0x40, 0, 0, 0, 0x3f, 5], b"round", &[1, 0, 0, 0x20, 0x41, 5, 2], b"hi", &[3], "Jö".as_bytes(), &[5], b"1.9.0", &[1, 7, 0, 0, 0]].concat();
        assert_eq!(b, want);
        // The name does not come from the message
        assert_eq!(back(&b), Some(Message::Note { note: Note { author: String::new(), ..note("hi") }, parts: 1 }));
        // Builds before 2026-10-28 end with the version
        let Some(Message::Note { note: n, parts }) = back(&b[..b.len() - 5]) else { panic!() };
        assert_eq!((n.edited, parts), (0, 1));
        assert!((0..b.len() - 5).all(|n| Message::read(&mut Payload::new(&b[..n])).is_err()));
    }
    #[test]
    fn other_messages() {
        let s = |t: &str| t.to_string();
        let long = "ü".repeat(300);
        for m in [Ack(s("x")), Part { id: s("a"), index: 1, total: 3, text: long.clone() }, Done(Reply { id: s("i"), version: s("UC 1.7"), reply: s("ja"), snippet: s("Tür"), ..Reply::default() }), DoneAck(s("i")),
            Vote { id: s("v"), seconds: 40, options: vec![s("A"), s("B")] }, Choice { id: s("v"), choice: 1 }, Result { id: s("v"), winner: 255, counts: vec![0, 3] }] { assert_eq!(back(&m.bytes()), Some(m)); }
        assert_eq!(Part { id: s("a"), index: 1, total: 2, text: long }.bytes()[..7], [2, 1, b'a', 1, 2, 0xd8, 4]);
        assert_eq!(Result { id: s("v"), winner: 1, counts: vec![0, 3] }.bytes(), [7, 1, b'v', 1, 2, 0, 3]);
        assert_eq!((back(&[9, 1]), back(&[5, 1, b'v', 40, 5])), (None, None));
    }
    #[test]
    fn long_notes() {
        let text: String = ('a'..='z').cycle().take(950).collect();
        let (mut net, total) = (Net::default(), parts(&text));
        let mut n = Note { text: cut(&text, CHUNK), ..note("") };
        for i in 1..total { assert!(!net.complete("k", &mut n, total)); net.keep_part("k".into(), n.id.clone(), i, total, part(&text, i * CHUNK, CHUNK)); }
        assert!(!net.complete("other", &mut n, total) && net.complete("k", &mut n, total));
        assert_eq!((n.text, net.open.len()), (text, 0));
        for i in 0..20 { net.keep_part("k".into(), format!("n{i}"), 1, 2, "x".into()); }
        assert_eq!(net.open.len(), 4);
        for i in 0..600 { net.keep_part(format!("p{i}"), "n".into(), 1, 2, "x".into()); }
        assert!(net.open.len() <= MAX_OPEN);
        net.keep_part("z".into(), "n".into(), 4, 4, "x".into());
        assert!(!net.open.contains_key(&("z".into(), "n".into())));
    }
}
