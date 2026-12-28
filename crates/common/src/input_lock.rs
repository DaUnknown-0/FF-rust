//! While a text is being typed into one of our panels, the game sees no keys at all. Below the engine functions, so it also
//! covers other mods. Our own code reads the keys inside `input_lock::own(|| ..)`.
use il2::meta::Icall;
use il2::prelude::*;
use std::cell::OnceCell;

struct State { owner: Cell<Option<&'static str>>, own: Cell<u32>, old: OnceCell<[usize; 11]>, empty: OnceCell<Gc<Str>> }
static S: MainCell<State> = MainCell::new(State { owner: Cell::new(None), own: Cell::new(0), old: OnceCell::new(), empty: OnceCell::new() });
/// Who holds the lock. Only the owner may release it.
pub fn owner() -> Option<&'static str> { S.owner.get() }
pub fn engaged() -> bool { S.owner.get().is_some() }
/// The real keys for our own reading.
pub fn own<R>(f: impl FnOnce() -> R) -> R { struct Back; impl Drop for Back { fn drop(&mut self) { S.own.set(S.own.get() - 1) } } S.own.set(S.own.get() + 1); let _back = Back; f() }
static ALLOWED: MainCell<Cell<Option<fn() -> bool>>> = MainCell::new(Cell::new(None));
/// The player can switch the lock off: `f` says whether it is on.
pub fn allow(f: fn() -> bool) { ALLOWED.set(Some(f)) }
/// Does nothing while somebody else holds the lock, and when the player switched it off.
pub fn engage(owner: &'static str) {
    if engaged() || !ALLOWED.get().is_none_or(|f| f()) { return; }
    S.old.get_or_init(install);
    S.owner.set(Some(owner));
}
pub fn release() { S.owner.set(None) }
#[inline(always)]
fn shut() -> bool { S.owner.get().is_some() && S.own.get() == 0 }
fn old(i: usize) -> usize { S.old.get().map_or(0, |o| o[i]) }

macro_rules! hooks { ($($i:literal $name:literal ($($a:ident : $t:ty),*) -> $r:ty = $none:expr;)*) => {
    fn install() -> [usize; 11] {
        [$({
            unsafe extern "C" fn hook($($a: $t),*) -> $r { if shut() { return $none; } let f: unsafe extern "C" fn($($t),*) -> $r = core::mem::transmute(old($i)); f($($a),*) }
            static AT: Icall = Icall::new(concat!("UnityEngine.Input::", $name, "\0"));
            match guard(|| unsafe { il2::x86::detour(AT.get() as *const u8, hook as *const u8) }) { Ok(Ok(old)) => old as usize, Ok(Err(e)) | Err(e) => { warning!("input lock: {} {e} - that input stays live", $name); 0 } }
        }),*]
    }
}; }
hooks! {
    0 "GetKeyInt" (k: i32) -> u8 = 0;
    1 "GetKeyDownInt" (k: i32) -> u8 = 0;
    2 "GetKeyUpInt" (k: i32) -> u8 = 0;
    3 "get_anyKey" () -> u8 = 0;
    4 "get_anyKeyDown" () -> u8 = 0;
    5 "GetButton" (n: usize) -> u8 = 0;
    6 "GetButtonDown" (n: usize) -> u8 = 0;
    7 "GetButtonUp" (n: usize) -> u8 = 0;
    8 "GetAxis" (n: usize) -> f32 = 0.0;
    9 "GetAxisRaw" (n: usize) -> f32 = 0.0;
    10 "get_inputString" () -> usize = S.empty.get_or_init(|| Gc::new(Str::new(""))).get().0 as usize;
}
