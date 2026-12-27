//! Lines in the BepInEx log, under the mod's own name.
use crate::host;
fn put(level: u32, text: &str) { if let Some(h) = host::api() { unsafe { (h.log)(host::plugin(), level, text.as_ptr(), text.len() as i32) } } }
pub fn info(text: &str) { put(16, text) }
pub fn warn(text: &str) { put(4, text) }
pub fn error(text: &str) { put(2, text) }
pub fn debug(text: &str) { put(32, text) }
#[macro_export] macro_rules! info { ($($t:tt)*) => { $crate::log::info(&format!($($t)*)) } }
#[macro_export] macro_rules! warning { ($($t:tt)*) => { $crate::log::warn(&format!($($t)*)) } }
#[macro_export] macro_rules! error { ($($t:tt)*) => { $crate::log::error(&format!($($t)*)) } }
