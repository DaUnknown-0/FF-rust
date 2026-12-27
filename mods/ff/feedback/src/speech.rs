//! Dictation with the speech recognizer that is part of Windows (SAPI, offline), called directly. It runs on a thread of its
//! own for as long as somebody dictates: making it takes about a second, in which the game goes on.
use crate::reg::{wide, Key, LOCAL_MACHINE};
use crate::text::german;
use core::ffi::c_void;
use core::ptr::null_mut;
use il2::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum State { #[default] Off, Starting, Listening, Unavailable }
#[derive(Default)]
struct Heard { state: State, words: Vec<String>, /** The phrase that is being spoken. */ guess: String, problem: Option<String> }
/// What the thread and the game share.
#[derive(Default)]
struct Dictation { heard: Mutex<Heard>, stop: AtomicBool }
impl Dictation { fn heard(&self) -> MutexGuard<'_, Heard> { self.heard.lock().unwrap_or_else(|e| e.into_inner()) } }

static NOW: MainCell<RefCell<Option<Arc<Dictation>>>> = MainCell::new(RefCell::new(None));
/// No recognizer is installed. Looked up once.
static NONE: MainCell<Cell<Option<bool>>> = MainCell::new(Cell::new(None));
fn heard<R: Default>(f: impl FnOnce(&mut Heard) -> R) -> R { NOW.borrow().as_ref().map(|s| f(&mut s.heard())).unwrap_or_default() }

pub fn state() -> State { if NONE.get() == Some(true) { State::Unavailable } else { heard(|h| h.state) } }
pub fn available() -> bool {
    if NONE.get().is_none() {
        let none = recognizers().is_empty();
        if none { warning!("[Feedback] speech: no recognizer"); }
        NONE.set(Some(none));
    }
    NONE.get() == Some(false)
}
/// On the default microphone. What goes wrong comes from `problem` a moment later.
pub fn start() {
    if !available() || matches!(state(), State::Starting | State::Listening) { return; }
    let want = if german() { GERMAN } else { ENGLISH };
    let s = Arc::new(Dictation::default());
    s.heard().state = State::Starting;
    *NOW.borrow_mut() = Some(s.clone());
    std::thread::spawn(move || run(&s, want, Input::Microphone));
}
pub fn stop() { if let Some(s) = NOW.borrow().as_ref() { s.stop.store(true, Relaxed); let mut h = s.heard(); h.state = State::Off; h.guess.clear(); } }
/// The finished phrases since the last time.
pub fn drain() -> Option<String> { let w = heard(|h| core::mem::take(&mut h.words)); if w.is_empty() { None } else { Some(w.join(" ")) } }
pub fn guess() -> String { heard(|h| h.guess.clone()) }
pub fn problem() -> Option<String> { heard(|h| h.problem.take()) }

const GERMAN: u32 = 7;
const ENGLISH: u32 = 9;
const TOKENS: &str = r"SOFTWARE\Microsoft\Speech\Recognizers\Tokens";
struct Recognizer { id: String, name: String, language: u32 }
fn recognizers() -> Vec<Recognizer> {
    let Some(all) = Key::open(LOCAL_MACHINE, TOKENS) else { return Vec::new() };
    all.names().into_iter().filter_map(|n| {
        let k = all.below(&n)?;
        // Like "407" or "409;9"
        let language = k.below("Attributes").and_then(|a| a.text("Language")).and_then(|l| u32::from_str_radix(l.split(';').next()?.trim(), 16).ok()).unwrap_or(0);
        Some(Recognizer { name: k.text("").unwrap_or_default(), id: format!(r"HKEY_LOCAL_MACHINE\{TOKENS}\{n}"), language })
    }).collect()
}

// ---------------------------------------------------------------------------------------------- SAPI, places from sapi.h

#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);
const TAIL: [u8; 8] = [0x96, 0x23, 0x00, 0xC0, 0x4F, 0x8E, 0xE6, 0x28];
const RECOGNIZER: Guid = Guid(0x41B8_9B6B, 0x9399, 0x11D2, TAIL);
const I_RECOGNIZER: Guid = Guid(0xC2B5_F241, 0xDAA0, 0x4507, [0x9E, 0x16, 0x5A, 0x1E, 0xAA, 0x2B, 0x7A, 0x5C]);
const TOKEN: Guid = Guid(0xEF41_1752, 0x3736, 0x4CB4, [0x9C, 0x8C, 0x8E, 0xF4, 0xCC, 0xB5, 0x8E, 0xFE]);
const I_TOKEN: Guid = Guid(0x1405_6589, 0xE16C, 0x11D2, [0xBB, 0x90, 0x00, 0xC0, 0x4F, 0x8E, 0xE6, 0xC0]);
const MICROPHONE: Guid = Guid(0xCF3D_2E50, 0x53F2, 0x11D2, [0x96, 0x0C, 0x00, 0xC0, 0x4F, 0x8E, 0xE6, 0x28]);
const I_UNKNOWN: Guid = Guid(0, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
#[link(name = "ole32")]
unsafe extern "system" {
    fn CoInitializeEx(zero: *mut c_void, how: u32) -> i32;
    fn CoUninitialize();
    fn CoCreateInstance(class: *const Guid, outer: *mut c_void, context: u32, kind: *const Guid, out: *mut *mut c_void) -> i32;
    fn CoTaskMemFree(p: *mut c_void);
}
const END_OF_STREAM: u16 = 34;
const RECOGNITION: u16 = 38;
const HYPOTHESIS: u16 = 39;
/// The events above and the two bits that go with every such number.
const INTEREST: u64 = 1 << END_OF_STREAM | 1 << RECOGNITION | 1 << HYPOTHESIS | 1 << 30 | 1 << 33;
#[repr(C)]
#[derive(Clone, Copy)]
struct Heading { id: u16, kind: u16, stream: u32, offset: u64, w: usize, l: usize }

type Res<T> = Result<T, String>;
fn check(hr: i32) -> Res<()> { if hr >= 0 { Ok(()) } else { Err(std::io::Error::from_raw_os_error(hr).to_string()) } }
/// A COM object that is let go of at the end.
struct Com(*mut c_void);
impl Drop for Com { fn drop(&mut self) { if !self.0.is_null() { unsafe { call!(self, 2, fn() -> u32); } } } }
/// Calls the method at place `i` of the table.
macro_rules! call { ($o:expr, $i:literal, fn($($a:expr => $t:ty),*) -> $r:ty) => {{
    let o = $o.0;
    let f: unsafe extern "system" fn(*mut c_void $(, $t)*) -> $r = core::mem::transmute(*(*(o as *const *const usize)).add($i));
    f(o $(, $a)*)
}}; }
use call;
impl Com {
    fn new(class: &Guid, kind: &Guid) -> Res<Com> { let mut p = null_mut(); check(unsafe { CoCreateInstance(class, null_mut(), 1, kind, &mut p) })?; Ok(Com(p)) }
    fn made(f: impl FnOnce(*mut *mut c_void) -> i32) -> Res<Com> { let mut p = null_mut(); check(f(&mut p))?; if p.is_null() { Err("no object".into()) } else { Ok(Com(p)) } }
}

enum Input { Microphone, #[cfg(test)] File(String) }
impl Input {
    fn open(self) -> Res<Com> {
        match self {
            Input::Microphone => Com::new(&MICROPHONE, &I_UNKNOWN),
            #[cfg(test)]
            Input::File(name) => {
                let s = Com::new(&Guid(0x715D_9C59, 0x4442, 0x11D2, [0x96, 0x05, 0x00, 0xC0, 0x4F, 0x8E, 0xE6, 0x28]), &Guid(0x12E3_CCA9, 0x7518, 0x44C5, [0xA5, 0xE7, 0xBA, 0x5A, 0x79, 0xCB, 0x92, 0x9E]))?;
                check(unsafe { call!(s, 17, fn(wide(&name).as_ptr() => *const u16, 0 => i32, null_mut() => *mut c_void, null_mut() => *mut c_void, 0 => u64) -> i32) })?;
                Ok(s)
            }
        }
    }
}

/// The thread.
fn run(s: &Dictation, language: u32, input: Input) {
    unsafe { CoInitializeEx(null_mut(), 0); }
    if let Err(e) = unsafe { listen(s, language, input) } {
        warning!("[Feedback] speech: {e}");
        if !s.stop.load(Relaxed) { s.heard().problem = Some(e); }
    }
    let mut h = s.heard();
    h.state = State::Off;
    h.guess.clear();
    drop(h);
    unsafe { CoUninitialize(); }
}
unsafe fn listen(s: &Dictation, language: u32, input: Input) -> Res<()> {
    let mut all = recognizers();
    if all.is_empty() { return Err("no recognizer".into()); }
    let r = all.swap_remove(all.iter().position(|r| r.language & 0x3FF == language).unwrap_or(0));
    let token = Com::new(&TOKEN, &I_TOKEN)?;
    check(call!(token, 15, fn(null_mut() => *const u16, wide(&r.id).as_ptr() => *const u16, 0 => i32) -> i32))?;
    let engine = Com::new(&RECOGNIZER, &I_RECOGNIZER)?;
    check(call!(engine, 7, fn(token.0 => *mut c_void) -> i32))?;
    let input = input.open()?;
    check(call!(engine, 9, fn(input.0 => *mut c_void, 1 => i32) -> i32))?;
    let context = Com::made(|p| call!(engine, 12, fn(p => *mut *mut c_void) -> i32))?;
    check(call!(context, 7, fn() -> i32))?;
    check(call!(context, 10, fn(INTEREST => u64, INTEREST => u64) -> i32))?;
    let grammar = Com::made(|p| call!(context, 14, fn(0 => u64, p => *mut *mut c_void) -> i32))?;
    check(call!(grammar, 20, fn(null_mut() => *const u16, 0 => i32) -> i32))?;
    check(call!(grammar, 22, fn(1 => i32) -> i32))?;
    info!("[Feedback] speech: recognizer {}", r.name);
    { let mut h = s.heard(); if s.stop.load(Relaxed) { return Ok(()); } h.state = State::Listening; }
    let mut end = Ok(());
    'all: while !s.stop.load(Relaxed) {
        call!(context, 8, fn(100 => u32) -> i32);
        loop {
            let (mut e, mut n) = (Heading { id: 0, kind: 0, stream: 0, offset: 0, w: 0, l: 0 }, 0);
            check(call!(context, 11, fn(1 => u32, &mut e => *mut Heading, &mut n => *mut u32) -> i32))?;
            if n == 0 { break; }
            // 1 and 2: the event holds an object, 3 and 4: memory
            let object = Com(if e.kind == 1 || e.kind == 2 { e.l as _ } else { null_mut() });
            if e.kind == 3 || e.kind == 4 { CoTaskMemFree(e.l as _); }
            match e.id {
                HYPOTHESIS if !object.0.is_null() => { let t = words(&object); let mut h = s.heard(); if h.state == State::Listening { h.guess = t; } }
                RECOGNITION if !object.0.is_null() => { let t = words(&object); let mut h = s.heard(); h.guess.clear(); if !t.is_empty() && !s.stop.load(Relaxed) { h.words.push(t); } }
                // The microphone is gone
                END_OF_STREAM => { end = check(e.l as i32); break 'all; }
                _ => {}
            }
        }
    }
    call!(grammar, 22, fn(0 => i32) -> i32);
    call!(engine, 17, fn(0 => i32) -> i32);
    end
}
/// The text of a phrase.
unsafe fn words(phrase: &Com) -> String {
    let mut p: *mut u16 = null_mut();
    if call!(phrase, 5, fn(u32::MAX => u32, u32::MAX => u32, 1 => i32, &mut p => *mut *mut u16, null_mut() => *mut u8) -> i32) < 0 || p.is_null() { return String::new(); }
    let n = (0..).take_while(|i| *p.add(*i) != 0).count();
    let t = String::from_utf16_lossy(core::slice::from_raw_parts(p, n)).trim().to_string();
    CoTaskMemFree(p.cast());
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout() { assert_eq!((size_of::<Heading>(), size_of::<Guid>()), (24, 16)); }
    /// Needs the recognizer of Windows and a WAV file with German speech: set FF_SPEECH_WAV to it. No microphone.
    #[test]
    #[ignore]
    fn hears_a_file() {
        let s = Dictation::default();
        let all = recognizers();
        for r in &all { println!("{} | {} | {:x}", r.id, r.name, r.language); }
        assert!(!all.is_empty());
        run(&s, GERMAN, Input::File(std::env::var("FF_SPEECH_WAV").unwrap()));
        let h = s.heard();
        println!("{:?}, problem {:?}", h.words, h.problem);
        assert!(!h.words.is_empty() && h.problem.is_none() && h.state == State::Off);
    }
}
