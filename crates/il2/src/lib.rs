//! Rust runtime for BepInEx/il2cpp mods of Among Us 4.7.0 (32 bit).
pub mod abi;
pub mod api;
pub mod delegate;
pub mod frame;
pub mod hook;
pub mod host;
pub mod log;
pub mod math;
pub mod meta;
pub mod obj;
pub mod task;
#[doc(hidden)]
pub mod x86;

/// State of the main thread in a `static`. Unity calls every patch on that thread; background work must use its own types.
pub struct MainCell<T>(T);
impl<T> MainCell<T> { pub const fn new(v: T) -> Self { Self(v) } }
impl<T> core::ops::Deref for MainCell<T> { type Target = T; #[inline(always)] fn deref(&self) -> &T { &self.0 } }
unsafe impl<T> Sync for MainCell<T> {}

pub mod prelude {
    pub use crate::MainCell;
    pub use core::cell::{Cell, RefCell};
    pub use crate::abi::Abi;
    pub use crate::hook::{guard, Flow, Patch, Run, Skip};
    pub use crate::host::{Managed, Rows, Setting};
    pub use crate::math::*;
    pub use crate::obj::{Arr, Delegate, Dict, Gc, Held, IntoStr, Is, List, Obj, Ref, Str, Typed};
    pub use crate::{error, every_frame, icall, late_frame, info, managed, patch, patch_tor, thunk, warning};
}

/// Connects a mod to the game and the host. Called once by the exported entry point.
pub unsafe fn start(api: *const host::HostApi, plugin: u32) -> Result<(), String> {
    host::set(api, plugin);
    crate::api::load().map_err(|e| format!("{e} is missing"))?;
    hook::PROF.store(std::env::var_os("RUSTMOD_PROF").is_some(), core::sync::atomic::Ordering::Relaxed);
    std::panic::set_hook(Box::new(|_| {}));
    Ok(())
}

/// Version of all mods in Rust, together: the C# version of Forgotten Fixes they are based on, and the number of the test version. Who plays
/// with whom goes by it. Goes up with every build that leaves the workshop. 2.0.0 is the first full version.
pub const RUST_VERSION: [i32; 4] = [1, 10, 0, 1];

/// The first mod tells the switch between C# and Rust that the main menu stands (`Started` in the host).
#[doc(hidden)]
pub fn watch_start() {
    if host::plugin() == 0 { task::spawn(async { while !thunk!("call|TorRust.Started|Look" => bool) { task::wait(1.0).await; } }); }
}

/// With RUSTMOD_PROF=1: logs how long the part of the start since the last call took.
pub fn lap(what: &str) {
    static LAST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    if !hook::PROF.load(core::sync::atomic::Ordering::Relaxed) { return; }
    let last = LAST.lock().unwrap().replace(std::time::Instant::now());
    if let Some(t) = last { log::info(&format!("[lap] {what}: {:.1} ms", t.elapsed().as_secs_f64() * 1e3)); }
}

/// Exports the entry points of a mod DLL: `rustmod!(load);`. `load` runs when BepInEx loads the plugin and calls `hook::install_all()`.
#[macro_export]
macro_rules! rustmod {
    ($load:path) => {
        #[no_mangle]
        pub unsafe extern "C" fn rustmod_load(api: *const $crate::host::HostApi, plugin: u32) -> i32 {
            if let Err(e) = $crate::start(api, plugin) { $crate::log::error(&e); return 0; }
            $crate::lap("");
            $crate::hook::run_load();
            $crate::lap("on_load");
            match $crate::hook::guard($load) { Ok(()) => 1, Err(e) => { $crate::log::error(&format!("load: {e}")); 0 } }
        }
        /// All plugins are loaded: Harmony has built its wrappers, our detours go on top.
        #[no_mangle]
        pub extern "C" fn rustmod_ready() { $crate::hook::renew(); $crate::frame::start(); $crate::watch_start(); }
        #[no_mangle]
        pub extern "C" fn rustmod_hold() { $crate::hook::hold(); }
        /// (index, name buffer, capacity, cycles, calls) -> name length, -1 past the end. Reading resets the counters.
        #[no_mangle]
        pub unsafe extern "C" fn rustmod_prof(i: u32, name: *mut u8, cap: u32, cycles: *mut u64, calls: *mut u64) -> i32 {
            use $crate::hook::Entry;
            use core::sync::atomic::Ordering::Relaxed;
            let own = $crate::frame::counts();
            let i = i as usize;
            let (label, count) = if i < own.len() { own[i] } else {
                match $crate::hook::all().nth(i - own.len()) { Some(Entry::Game(p)) => (p.name, &p.count), Some(Entry::Net(p)) => (p.name, &p.count), Some(Entry::Frame(p)) => (p.name, &p.count), Some(_) => return 0,
                    None => match $crate::hook::STEPS.lock().unwrap().get(i - own.len() - $crate::hook::all().count()) { Some(s) => *s, None => return -1 } }
            };
            let n = label.len().min(cap as usize);
            core::ptr::copy_nonoverlapping(label.as_ptr(), name, n);
            *cycles = count.cycles.swap(0, Relaxed);
            *calls = count.calls.swap(0, Relaxed);
            n as i32
        }
        /// (index, patched function, the code below this mod's patches) -> 0 past the end. For the measuring tool.
        #[no_mangle]
        pub unsafe extern "C" fn rustmod_patch(i: u32, target: *mut usize, old: *mut usize) -> i32 {
            match $crate::hook::detour(i as usize) { Some((t, o)) => { *target = t; *old = o; 1 } None => 0 }
        }
    };
}
