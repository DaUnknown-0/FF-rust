//! The host's answer per player to "who does not run my mods (correctly)?". Two sources: the mod inventory every client with this mod
//! sends (exact versions, on or off), and the handshake columns in the AppDomain (TORMods.Handshake.*), which cover players without
//! this mod and know "modified build". Every player is compared with the host, only those with a problem are listed.
use crate::mod_catalog::{self, LocalModState};
use crate::{plugins, release_feed, rust_switch};
use ff_base::prelude::*;
use ff_base::version::Version;
use host::Thunk;
use std::collections::HashMap;
use std::rc::Rc;

/// What the player can do about it: nothing (a mod switched off on their side), use the Mod-Sync, switch it on again (they have this
/// mod), or install by hand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ModCheckFix { None, Sync, SyncOff, Manual }
pub struct ModCheckPlayer { pub client: i32, pub name: String, pub issues: Vec<String>, pub fix: ModCheckFix, /** A mod that is on here and there, but not the same build of it. One that is missing or switched off is no such thing: each mod knows by itself how to play without */ pub differs: bool, /** One of those runs in Rust here and in C# there or the other way round: the Mod-Sync cannot change that, only the button in the Mod Manager */ pub rust: bool }
#[derive(Clone, Default)]
pub struct ModCheck { /** Players that differ from the host, empty when all are fine */ pub players: Rc<Vec<ModCheckPlayer>>, /** Guests looked at */ pub checked: usize }

static CACHE: MainCell<RefCell<Option<(f32, ModCheck)>>> = MainCell::new(RefCell::new(None));
/// Looked at again 4 times a second at most.
pub fn current() -> ModCheck {
    let now = engine::real_time();
    if let Some((at, c)) = &*CACHE.borrow() { if now - at < 0.25 { return c.clone(); } }
    let c = guard(evaluate).unwrap_or_else(|e| { warning!("[ModCheck] evaluation failed: {e}"); ModCheck::default() });
    *CACHE.borrow_mut() = Some((now, c.clone()));
    c
}
/// Cheap enough for every frame.
pub fn has_issues(client: i32) -> bool { current().players.iter().any(|p| p.client == client) }
pub fn invalidate() { *CACHE.borrow_mut() = None; }

fn evaluate() -> ModCheck {
    let Some(ac) = AmongUsClient::Instance().live() else { return ModCheck::default() };
    let clients = ac.allClients();
    if clients.is_null() { return ModCheck::default(); }
    let (board, me, own) = (read_board(), PlayerControl::LocalPlayer(), ac.ClientId());
    let mods: Vec<_> = mod_catalog::inventory().rows.iter().filter(|r| r.state == LocalModState::Active && !r.entry.not_shared() && (!r.entry.board_gated || board.contains_key(r.entry.guid))).filter_map(|r| Some((r.entry, r.version?))).collect();
    let (mut players, mut checked) = (Vec::new(), 0);
    for c in clients.iter() {
        if c.is_null() || !c.Character().alive() || !c.Character().Data().alive() || c.Id() == own || c.Character().same(me) { continue; }
        checked += 1;
        let (id, inventory) = (c.Id(), ports::mod_inventory(c.Id()));
        let (mut issues, mut syncable, mut differs, mut native) = (Vec::new(), false, false, false);
        for (e, host) in &mods {
            let (before, ours, mut lacks) = (issues.len(), rust_switch::is_rust(e.guid), false);
            let column = board.get(e.guid);
            let (code, board_version) = column.and_then(|c| c.get(&id)).map_or((None, "?"), |t| t.split_once('\u{1f}').map_or((Some(t.as_str()), "?"), |(c, v)| (Some(c), v)));
            let l = &e.short;
            // the kind is changed by the button in the Mod Manager, for all mods at once
            let theirs = inventory.as_ref().and_then(|i| i.iter().find(|x| x.0 == e.id)).is_some_and(|x| x.3);
            // An inventory has every catalog entry its build knows. No line for this one means an older build that has never heard of
            // the mod: the mod's own handshake speaks for it then.
            if let Some((_, state, v, rust)) = inventory.as_ref().and_then(|i| i.iter().find(|x| x.0 == e.id)) {
                if *state == LocalModState::Missing as u8 { lacks = true; issues.push(trf("uts.modcheck.missing", &[l])); syncable |= !ours && e.allows(Some(*host)); }
                else if *state == LocalModState::Disabled as u8 { lacks = true; issues.push(trf("uts.modcheck.off", &[l])); }
                else if v.is_none_or(|v| release_feed::compare(v, *host).is_ne()) { issues.push(if theirs == ours { trf("uts.modcheck.version", &[l, &full(*v), &full(Some(*host))]) } else { trf("uts.modcheck.version", &[l, &kind(*v, *rust), &kind(Some(*host), ours)]) }); syncable |= theirs == ours && e.allows(Some(*host)); }
                // the same number of the other kind is not the same mod
                else if *rust != ours { issues.push(trf("uts.modcheck.version", &[l, &kind(*v, *rust), &kind(Some(*host), !*rust)])); }
                else if code == Some("mod") { issues.push(trf("uts.modcheck.modified", &[l, &full(*v)])); }
            } else if column.is_some() {
                match code {
                    None => { lacks = true; issues.push(trf("uts.modcheck.missing", &[l])); }
                    Some("old" | "new") => issues.push(trf("uts.modcheck.version", &[l, &board_version, &full(Some(*host))])),
                    Some("mod") => issues.push(trf("uts.modcheck.modified", &[l, &board_version])),
                    _ => {}
                }
            } // neither: nothing is known, so nothing is claimed
            if issues.len() > before && !lacks { differs = true; native |= theirs != ours; }
        }
        if issues.is_empty() { continue; }
        let fix = match inventory { Some(_) if syncable => ModCheckFix::Sync, Some(_) => ModCheckFix::None, _ if board.get(GUID).is_some_and(|c| c.contains_key(&id)) => ModCheckFix::SyncOff, _ => ModCheckFix::Manual };
        players.push(ModCheckPlayer { client: id, name: c.Character().Data().PlayerName().to_string(), issues, fix, differs, rust: native });
    }
    ModCheck { players: Rc::new(players), checked }
}
/// Per mod: client id -> "verdict<0x1f>version"
fn read_board() -> HashMap<String, HashMap<i32, String>> {
    static ALL: Thunk = Thunk::new("all|System.Collections.Generic.Dictionary{int,string}");
    let names = host::data("TORMods.Handshake.Registry").as_text().unwrap_or_default();
    names.split(',').filter(|g| !g.is_empty()).map(|g| {
        let d = host::data(&format!("TORMods.Handshake.{g}.status"));
        let rows = if d.is("System.Collections.Generic.Dictionary{int,string}") { plugins::copy(&ALL, &d) } else { Vec::new() };
        (g.to_string(), rows.into_iter().map(|[k, v]| (k as i32, Str(v as _))).filter(|r| !r.1.is_null()).map(|(k, v)| (k, v.to_string())).collect())
    }).collect()
}
/// "1.7.1.1 (Rust)"
pub fn kind(v: Option<Version>, rust: bool) -> String { format!("{} ({})", full(v), if rust { "Rust" } else { "C#" }) }
/// The fourth number is what tells test builds apart, so it is always shown here.
pub fn full(v: Option<Version>) -> String { v.map_or("?".into(), |v| v.name()) }
