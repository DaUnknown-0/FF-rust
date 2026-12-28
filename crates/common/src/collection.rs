//! What our other mods in this DLL ask Unknown's Collection, and what it tells them on its own. It hands its answers in with `for_others!`,
//! without it every answer is the value after `=`. Its version in C# is no part of this: who still works with that one asks `here()` first.
//! ```ignore
//! if collection::holder("hunter").is_some_and(net::alive) { .. }
//! on_load! { collection::on_deed(|d| if d.what == What::Changed { stands(d.by, d.role); }); }
//! ```
//! Roles go by their key (`role.rs` in uc-base): "cursed_pirate", "sixth_sense".
use game::*;
use il2::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Team { Impostor, Crew, Neutral, Modifier }
/// `name`: in the language of the player.
#[derive(Clone, PartialEq, Debug)]
pub struct Entry { pub key: &'static str, pub name: String, pub team: Team }

#[macro_export]
macro_rules! for_others { ($($n:ident = $f:expr;)*) => { il2::on_load! { $($crate::collection::slot::$n.set(Some($f));)* } }; }

crate::ports! {
    /// It runs in this DLL (also when it is switched off in its config: then nobody has a role).
    fn here() -> bool = false;
    /// Who has the role, alive or not, as long as he is connected.
    fn holder(key: &str) -> Option<PlayerControl> = None;
    /// The roles of a player, modifiers last.
    fn roles_of(player: u8) -> Vec<Entry> = Vec::new();
    /// The role a message on its channel belongs to. None: no role (hats, colours, handshake).
    fn by_module(module: u8) -> Option<Entry> = None;
    /// The Werewolf, while he is the beast.
    fn beast() -> Option<PlayerControl> = None;
    /// May he kill this one? None: he has none of its roles that kill by rules of their own. The source as its own target: a shot that failed.
    fn may_kill(source: PlayerControl, target: PlayerControl) -> Option<bool> = None;
    /// The Mixer has made him somebody else, and he has his one shot in this meeting (known to everybody).
    fn may_avenge(player: u8) -> bool = false;
    /// What the guesser clicked last in the grid, when it is one of its roles.
    fn guessed(guesser: u8) -> Option<tor::RoleInfo> = None;
    /// A question of Unknown's Smokescreen, type and method as in C#: ("Werewolf", "IsLocalWerewolf"), ("Werewolf", "WolfDarkActive").
    fn ask(kind: &str, what: &str) -> bool = false;
    /// How far a Crewmate sees in the night of the Werewolf.
    fn torch(ship: ShipStatus) -> f32 = 0.0;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What {
    /// `on` carries the bomb now, `by` gave it to him.
    BombGiven,
    /// `on` hears the fuse.
    BombNoticed,
    /// Nobody carries it any more.
    BombGone,
    /// `by` looks like `on` from now on.
    Changed,
    /// `by` laid a body of the living `on`.
    BodyLaid,
    /// `by` brought `on` back.
    Raised,
}
/// Somebody has just used his role; told on every client. `by` can be null, `on` 255. `at`: where it is to be seen.
#[derive(Clone, Copy)]
pub struct Deed { pub role: &'static str, pub what: What, pub by: PlayerControl, pub on: u8, pub at: Vector2 }

static WATCHERS: MainCell<RefCell<Vec<fn(Deed)>>> = MainCell::new(RefCell::new(Vec::new()));
pub fn on_deed(f: fn(Deed)) { WATCHERS.borrow_mut().push(f) }
/// Only for the Collection itself. An error of a listener stays with him.
pub fn tell(d: Deed) {
    let l = WATCHERS.borrow().clone();
    for f in l { if let Err(e) = guard(|| f(d)) { error!("[Collection] a listener failed at {:?} of {}: {e}", d.what, d.role); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Without the Collection everything goes on as if nobody had one of its roles.
    #[test]
    fn nobody_answers() {
        assert!(!here() && holder("hunter").is_none() && roles_of(3).is_empty() && by_module(236).is_none() && beast().is_none());
        assert!(may_kill(PlayerControl::NULL, PlayerControl::NULL).is_none() && !may_avenge(3) && guessed(3).is_none() && !ask("Werewolf", "IsLocalWerewolf"));
    }
    #[test]
    fn everybody_hears_it() {
        static HEARD: MainCell<Cell<u32>> = MainCell::new(Cell::new(0));
        on_deed(|d| HEARD.set(HEARD.get() + d.on as u32));
        on_deed(|d| if d.what == What::Changed { HEARD.set(HEARD.get() + 100); });
        for what in [What::Raised, What::Changed] { tell(Deed { role: "copycat", what, by: PlayerControl::NULL, on: 4, at: Vector2::ZERO }); }
        assert_eq!(HEARD.get(), 108);
    }
}
