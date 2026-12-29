//! Lobby fun of the mod's author, typed into the chat: ff.trigger.music(title), pet(all|name), rename(name, nick), trailer(all|name|stop[, which]).
//! Every client checks the account of the writer, only in the lobby, and nothing runs before the host allows it (`host_consent`);
//! "music()" and "trailer(stop)" end something and need no leave. All of it is local, looks go back after the time or when a game starts.
use crate::host_consent::{ask, cancel};
use ff_base::prelude::*;
use ff_music::{music_library, preview, trailer_film};
use tor::Helpers;

struct State { last: RefCell<Vec<(String, f32)>>, /** Whose look goes back, and when */ back: RefCell<Vec<(f32, Gc<PlayerControl>)>> }
static S: MainCell<State> = MainCell::new(State { last: RefCell::new(Vec::new()), back: RefCell::new(Vec::new()) });

fn in_lobby() -> bool { now::client().is_some_and(|c| c.GameState() == InnerNetClient_GameStates::Joined) && now::lobby() }
/// `ff.trigger.<command>(<argument>)`
fn parse(text: &str) -> Option<(String, &str)> {
    let t = text.trim();
    if !t.get(..11)?.eq_ignore_ascii_case("ff.trigger.") { return None; }
    let (command, arg) = t[11..].strip_suffix(')')?.split_once('(')?;
    let command = command.trim_end();
    (!command.is_empty() && command.bytes().all(|b| b.is_ascii_alphabetic()) && !arg.contains('\n')).then(|| (command.to_ascii_lowercase(), arg.trim()))
}
patch! { CHAT = ChatController::M_AddChat, (this: ChatController, writer: PlayerControl, text: Str, censor: bool); postfix {
    if text.units().len() < 13 { return; }
    let line = text.to_string();
    let Some((command, arg)) = parse(&line) else { return };
    if !in_lobby() || !people::is_author(writer) { return; }
    let key = if command == "trailer" { command.clone() + &arg.to_lowercase() } else { command.clone() }; // "stop" right after a start must work
    let now = engine::time();
    let mut last = S.last.borrow_mut();
    match last.iter_mut().find(|l| l.0 == key) { Some(l) if now - l.1 < 3.0 => return, Some(l) => l.1 = now, None => last.push((key, now)) }
    drop(last);
    let arg = arg.to_string();
    match &*command {
        "music" => music(&line, &arg, writer),
        "pet" => if !players(&arg).is_empty() { ask(&line, writer, None, move || for p in players(&arg) { pet(p) }) },
        "rename" => if named(&arg).is_some() { ask(&line, writer, None, move || if let Some((p, nick)) = named(&arg) { look(p, Some(&nick), None, 10.0) }) },
        "trailer" => trailer(&line, &arg, writer),
        _ => {}
    }
} }

fn all() -> Vec<PlayerControl> { now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected())).collect() }
/// The one with this name, else the only one whose name starts like this.
fn find(name: &str) -> Option<PlayerControl> {
    let name = name.to_lowercase();
    let of = |f: &dyn Fn(&str) -> bool| { let l: Vec<_> = all().into_iter().filter(|p| f(people::name(*p).trim().to_lowercase().as_str())).collect(); if l.len() == 1 { Some(l[0]) } else { None } };
    of(&|n| n == name).or_else(|| of(&|n| n.starts_with(&name)))
}
fn players(arg: &str) -> Vec<PlayerControl> { if arg.is_empty() || arg.eq_ignore_ascii_case("all") { all() } else { find(arg).into_iter().collect() } }
fn named(arg: &str) -> Option<(PlayerControl, String)> {
    let (name, nick) = arg.split_once(',').filter(|a| !a.0.is_empty() && !a.1.trim().is_empty())?;
    Some((find(name.trim())?, nick.trim().chars().take(24).collect()))
}

/// The preview of the draft music, for everybody. It loops until "music()" or another song.
fn music(line: &str, title: &str, author: PlayerControl) {
    if title.is_empty() { cancel("ff.trigger.music"); preview::stop(); return; }
    let t = title.to_lowercase();
    let by = |f: &dyn Fn(&str) -> bool| music_library::all_versions().find(|v| !v.title.is_empty() && f(&v.title.to_lowercase()));
    let Some(song) = by(&|n| n == t).or_else(|| by(&|n| n.starts_with(&t))).or_else(|| by(&|n| n.contains(&t))) else { info!("[LobbyCmd] no song called '{title}'."); return };
    ask(line, author, None, || { preview::stop(); preview::toggle(song.key); });
}
fn trailer(line: &str, arg: &str, author: PlayerControl) {
    if arg.eq_ignore_ascii_case("stop") { cancel("ff.trigger.trailer"); trailer_film::stop_all(); return; }
    // (who, which one). One word alone may be either, a player goes first; who has no such trailer in his list reports that he does not take part.
    let (who, which) = arg.split_once(',').map_or((arg, ""), |(a, b)| (a.trim(), b.trim()));
    let (target, which) = match find(who) {
        _ if who.is_empty() || who.eq_ignore_ascii_case("all") => (trailer_film::EVERYBODY, which),
        Some(p) => (p.PlayerId(), which),
        None if which.is_empty() => (trailer_film::EVERYBODY, who),
        None => return,
    };
    let which = which.to_string();
    ask(line, author, Some(trf("uts.trailer.question", &[&people::name(author)])), move || trailer_film::start_shared(target, &which));
}
fn pet(p: PlayerControl) {
    let ids = ports::live_pet_ids();
    if !ids.is_empty() { look(p, None, Some(&ids[Random::Range_Int32_Int32(0, ids.len() as i32) as usize]), 15.0); }
}
/// Another name or another pet for a while.
fn look(p: PlayerControl, name: Option<&str>, pet: Option<&str>, seconds: f32) {
    let Some(d) = now::data(p) else { return };
    let o = d.DefaultOutfit();
    let (own, own_pet) = (d.PlayerName().to_string(), o.PetId().to_string());
    if let Err(e) = guard(|| Helpers::setLook(p, name.unwrap_or(&own), o.ColorId(), o.HatId(), o.VisorId(), o.SkinId(), pet.unwrap_or(&own_pet), true)) { warning!("[LobbyCmd] look: {e}"); }
    S.back.borrow_mut().push((engine::time() + seconds, Gc::new(p)));
}
fn give_back(due: impl Fn(f32) -> bool) {
    if S.back.borrow().is_empty() { return; }
    let mut l = Vec::new();
    S.back.borrow_mut().retain(|b| { let d = due(b.0); if d { l.push(b.1.clone()); } !d });
    for p in l { if p.alive() { if let Err(e) = guard(|| Helpers::setDefaultLook(p.get(), true)) { warning!("[LobbyCmd] look: {e}"); } } }
}
every_frame! { TICK @8; { if !S.back.borrow().is_empty() { let (lobby, now) = (in_lobby(), engine::time()); give_back(|until| !lobby || now >= until); } } }
patch! { START = IntroCutscene::M_CoBegin, (this: IntroCutscene) -> (result: Obj); prefix { give_back(|_| true); preview::stop(); Run } }

#[cfg(test)]
mod tests {
    #[test]
    fn command_lines() {
        let p = |s| super::parse(s).map(|(c, a)| (c, a.to_string()));
        let is = |c: &str, a: &str| Some((c.to_string(), a.to_string()));
        assert_eq!((p("ff.trigger.music(Night Drive)"), p("  FF.Trigger.Pet (all) "), p("ff.trigger.rename( a(b), c )"), p("ff.trigger.trailer()")), (is("music", "Night Drive"), is("pet", "all"), is("rename", "a(b), c"), is("trailer", "")));
        for bad in ["ff.trigger.music", "uc.trigger.music(x)", "ff.trigger.(x)", "ff.trigger.mu sic(x)", "ff.trigger.music(x) y", "say ff.trigger.music(x)", "ä", "ff.trigger"] { assert_eq!(p(bad), None, "{bad}"); }
    }
}
