//! Commands for test games, by the word `do` in a plan (tools/plans): `do tormods role beacon 0`. They are only in FAST builds
//! (debug assertions), a released DLL answers nothing.
//! ```ignore
//! il2::on_test! { "beacon_radius" => |a| format!("{}", RADIUS.num()); }      // at top level; a: the words after the name
//! ```
use crate::MainCell;
use core::cell::RefCell;

pub type Command = fn(&[&str]) -> String;
static ALL: MainCell<RefCell<Vec<(&'static str, Command)>>> = MainCell::new(RefCell::new(Vec::new()));
pub fn add(name: &'static str, f: Command) { ALL.borrow_mut().push((name, f)) }
pub fn run(line: &str) -> String {
    let words: Vec<&str> = line.split_whitespace().collect();
    let Some((name, rest)) = words.split_first() else { return "nothing asked".into() };
    let f = ALL.borrow().iter().find(|c| c.0 == *name).map(|c| c.1);
    match f { None => format!("no command {name}, there are: {}", ALL.borrow().iter().map(|c| c.0).collect::<Vec<_>>().join(" ")), Some(f) => crate::hook::guard(|| f(rest)).unwrap_or_else(|e| format!("FAILED: {e}")) }
}
#[macro_export]
macro_rules! on_test { ($($name:literal => $f:expr;)*) => { #[cfg(debug_assertions)] $crate::on_load! { $($crate::testing::add($name, $f);)* } }; }
