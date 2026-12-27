//! Who gets the notes: the author of the mod, found in the lobby by his account.
use crate::store::hash;
use ff_base::prelude::*;

pub fn is_me() -> bool { now::me().is_some_and(people::is_author) }
/// The author among the others in this lobby.
pub fn find() -> Option<PlayerControl> { let me = PlayerControl::LocalPlayer(); PlayerControl::AllPlayerControls().iter().find(|p| p.alive() && !p.same(me) && people::is_author(*p)) }
/// The key of a player in the files. Accounts only as SHA-256.
pub fn key_of(p: PlayerControl) -> String {
    let Some(d) = now::data(p) else { return String::new() };
    let (puid, code) = (d.Puid().to_string(), people::friend_code(p));
    if !puid.is_empty() { format!("puid#{}", hash(&puid)) } else if !code.is_empty() { format!("fc#{}", hash(&code)) } else { format!("name:{}", people::name(p)) }
}
