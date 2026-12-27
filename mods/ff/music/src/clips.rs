//! Decoded tracks. A thread decodes piece by piece, the main thread copies the pieces into the clip, a few per frame: no
//! frame waits for a whole track, and no track lies in memory twice. One decode at a time, the newest three clips stay.
use crate::decode::{Reader, PIECE};
use crate::tracks::{changed, Track};
use crate::{draft_music, meeting_music, music_library as library, preview, reactor_track, theme_swap};
use ff_base::prelude::*;
use std::collections::BTreeSet;
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};

const KEEP: usize = 3;
/// Pieces that may wait for the main thread (64 KB each), and how many it copies in one frame.
const WAITING: usize = 32;
const PER_FRAME: usize = 16;

enum Message { Open { channels: u32, rate: u32, frames: u64 }, Piece(Vec<f32>), End, Failed(String) }
/// Dropping it ends the thread: nobody takes its pieces any more.
struct Job { track: Track, from: Receiver<Message>, clip: Gc<AudioClip>, channels: u32, rate: u32, at: usize }
struct State { ready: RefCell<Vec<(String, Gc<AudioClip>)>>, failed: RefCell<BTreeSet<String>>, job: RefCell<Option<Job>>, buffer: RefCell<Gc<Arr<f32>>> }
static S: MainCell<State> = MainCell::new(State { ready: RefCell::new(Vec::new()), failed: RefCell::new(BTreeSet::new()), job: RefCell::new(None), buffer: RefCell::new(Gc::empty(Arr::NULL)) });

/// This track could not be played. Forgotten when the panel opens.
pub fn failed(key: &str) -> bool { let f = S.failed.borrow(); !f.is_empty() && f.contains(key) }
pub fn forget_failures() { S.failed.borrow_mut().clear() }
pub fn forget_failure(key: &str) { S.failed.borrow_mut().remove(key); }
/// The clip when it is decoded. Otherwise decoding begins, as soon as nothing else is being decoded.
pub fn get(t: &Track) -> Option<AudioClip> {
    let key = t.key();
    let mut ready = S.ready.borrow_mut();
    if let Some(i) = ready.iter().position(|c| c.0 == key) {
        let c = ready.remove(i);
        let clip = c.1.get();
        if clip.alive() { ready.push(c); return Some(clip); }
    }
    if S.job.borrow().is_some() || failed(key) || matches!(t, Track::Version(v) if !library::ready(v)) { return None; }
    let (to, from) = sync_channel(WAITING);
    let path = t.path();
    std::thread::spawn(move || {
        let decode = || {
            let mut r = Reader::open(&path)?;
            let _ = to.send(Message::Open { channels: r.channels, rate: r.rate, frames: r.frames });
            loop {
                let p = r.piece()?;
                if p.is_empty() || to.send(Message::Piece(p)).is_err() { return Ok(()); }
            }
        };
        let _ = to.send(match decode() { Ok(()) => Message::End, Err(e) => Message::Failed(e) });
    });
    *S.job.borrow_mut() = Some(Job { track: t.clone(), from, clip: Gc::default(), channels: 0, rate: 0, at: 0 });
    changed();
    None
}
every_frame! { PUMP @4; {
    let Some(mut job) = S.job.take() else { return };
    stay();
    for _ in 0..PER_FRAME {
        match job.from.try_recv() {
            Ok(Message::Open { channels, rate, frames }) => {
                let clip = AudioClip::Create(format!("UTS draft {}", job.track.title()), frames as i32, channels as i32, rate as i32, false);
                keep(clip);
                (job.clip, job.channels, job.rate) = (Gc::new(clip), channels, rate);
            }
            Ok(Message::Piece(p)) => {
                // SetData writes the whole array, so the shorter last piece needs its own.
                let mut buffer = S.buffer.borrow_mut();
                if buffer.get().len() == p.len() { buffer.get().fill(&p); } else { *buffer = Gc::new(floats(&p)); }
                debug_assert!(p.len() <= PIECE);
                job.clip.get().SetData(buffer.get(), job.at as i32);
                job.at += p.len() / job.channels as usize;
            }
            Ok(Message::End) => {
                let key = job.track.key().to_string();
                info!("[DraftMusic] {key} ready ({:.1} s, {} ch, {} Hz)", job.at as f32 / job.rate as f32, job.channels, job.rate);
                S.ready.borrow_mut().push((key, job.clip));
                return done();
            }
            Ok(Message::Failed(e)) => return give_up(job, &e),
            Err(TryRecvError::Disconnected) => return give_up(job, "error"),
            Err(TryRecvError::Empty) => break,
        }
    }
    *S.job.borrow_mut() = Some(job);
} }
fn done() {
    *S.buffer.borrow_mut() = Gc::default();
    evict();
    changed();
}
fn give_up(job: Job, why: &str) {
    let key = job.track.key().to_string();
    warning!("[DraftMusic] {key}: cannot be played ({why})");
    S.failed.borrow_mut().insert(key);
    destroy(&job.clip);
    done();
}
fn destroy(c: &Gc<AudioClip>) { if c.get().alive() { UObject::Destroy(c.get()); } }
/// Playing, or prepared for its moment.
fn in_use(key: &str) -> bool { draft_music::uses(key) || preview::key_is(key) || theme_swap::MENU.uses(key) || theme_swap::LOBBY.uses(key) || meeting_music::uses(key) || reactor_track::uses(key) }
fn evict() {
    let mut ready = S.ready.borrow_mut();
    let mut i = 0;
    while ready.len() > KEEP && i < ready.len() { if in_use(&ready[i].0) { i += 1; } else { destroy(&ready.remove(i).1); } }
}
/// The track is gone: its clip goes too, unless it is playing right now (then it leaves the cache later).
pub fn forget(key: &str) {
    forget_failure(key);
    if preview::key_is(key) { preview::stop(); }
    if in_use(key) { return; }
    let mut ready = S.ready.borrow_mut();
    if let Some(i) = ready.iter().position(|c| c.0 == key) { destroy(&ready.remove(i).1); }
}
/// Nobody waits for this track any more: its decoding stops, unless another place uses it.
pub fn cancel(key: &str) {
    if in_use(key) || !S.job.borrow().as_ref().is_some_and(|j| j.track.key() == key) { return; }
    if let Some(job) = S.job.take() { destroy(&job.clip); changed(); }
}
