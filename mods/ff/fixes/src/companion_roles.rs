//! What the rules for messages ask Unknown's Collection, which may be missing: its killers, the Mixer's revenge, its guesses. In this DLL it answers
//! itself (`collection`), the rest is for its version in C#.
use ff_base::payload::{Payload, Res};
use ff_base::collection;
use ff_base::prelude::*;
use tor::RoleInfo;

/// A member of the other mod, None when this version of it does not have it.
macro_rules! theirs { ($what:literal => $($t:tt)*) => { guard(|| thunk!(concat!("sget|UnknownsCollection.", $what) => $($t)*)).ok() }; }

static THERE: MainCell<Cell<Option<bool>>> = MainCell::new(Cell::new(None));
/// All mods are loaded before the first message, so one look is enough.
fn there() -> bool { !collection::here() && THERE.get().unwrap_or_else(|| { let t = theirs!("UnknownsCollectionPlugin|MixerRpcId" => u8).is_some(); THERE.set(Some(t)); t }) }

fn legal_prey(p: PlayerControl) -> bool { thunk!("call|UnknownsCollection.Hunter|IsLegalPrey" => bool, p => PlayerControl) }
/// An attack by one of its killers. Some(false) must not fall back on another right to kill, None: none of these roles.
pub fn attack(source: PlayerControl, target: PlayerControl) -> Option<bool> {
    let is = |active: Option<bool>, holder: Option<PlayerControl>| active == Some(true) && source.alive() && holder == Some(source);
    guard(|| {
        if let Some(may) = collection::may_kill(source, target) { return Some(may); }
        if there() {
            if is(theirs!("Stalker|active" => bool), theirs!("Stalker|stalker" => PlayerControl)) {
                return Some(source != target && theirs!("Stalker|complete" => bool) == Some(true) && theirs!("Stalker|targetId" => u8) == Some(target.PlayerId()));
            }
            if is(theirs!("Hunter|active" => bool), theirs!("Hunter|hunter" => PlayerControl)) {
                // a failed shot kills the Hunter or breaks his own armor
                return Some(if source != target { legal_prey(target) }
                    else { now::players().into_iter().any(|p| net::alive(p) && p != source && source.GetTruePosition().distance(p.GetTruePosition()) <= 3.0 && !legal_prey(p)) });
            }
            if is(theirs!("Pelican|active" => bool), theirs!("Pelican|pelican" => PlayerControl)) { return Some(source != target && theirs!("Pelican|huntEnded" => bool) == Some(false)); }
        }
        ports::attack_rule(source, target)
    }).unwrap_or(Some(false))
}

/// Who may shoot in a meeting because of the Mixer, read from the host's messages to that mod.
static REVENGE: MainCell<RefCell<Vec<u8>>> = MainCell::new(RefCell::new(Vec::new()));
pub fn clear() { REVENGE.borrow_mut().clear(); }
/// A message on that mod's channel, 230.
pub fn observe(sender: PlayerControl, reader: MessageReader) {
    if !net::is_host(sender) || !there() { return; }
    let Some(module) = theirs!("UnknownsCollectionPlugin|MixerRpcId" => u8) else { return };
    if let Ok(mut d) = Payload::peek(reader) { let _ = follow(module, &mut d, &mut REVENGE.borrow_mut()); }
}
fn follow(module: u8, d: &mut Payload, revenge: &mut Vec<u8>) -> Res<()> {
    if d.byte()? != module { return Ok(()); }
    match d.byte()? {
        2 => { let (p, on) = (d.byte()?, d.bool()?); d.end()?; revenge.retain(|r| *r != p); if on { revenge.push(p); } }
        4 => { let shooter = d.byte()?; d.skip(2)?; d.end()?; revenge.retain(|r| *r != shooter); }
        0 => { d.byte()?; d.end()?; revenge.clear(); }
        _ => {}
    }
    Ok(())
}
pub fn mixer(p: PlayerControl) -> bool {
    p.alive() && (collection::may_avenge(p.PlayerId()) || REVENGE.borrow().contains(&p.PlayerId()) || there() && theirs!("Mixer|revengeHolders" => Managed)
        .is_some_and(|l| !l.is_null() && thunk!("call|System.Collections.Generic.HashSet{byte}|Contains" => bool, &l => &Managed, p.PlayerId() => u8)))
}

/// Without the colour tags.
fn plain(name: &str) -> String {
    let (mut out, mut rest) = (String::new(), name);
    while let Some((from, to)) = rest.find('<').and_then(|a| rest[a..].find('>').map(|b| (a, a + b + 1))) { out += &rest[..from]; rest = &rest[to..]; }
    (out + rest).trim().into()
}
/// What the guesser clicked in the grid of that mod: the number of its role (255: one of TOR), the name, the role itself.
fn pick(killer: u8) -> Option<(u8, Option<String>, RoleInfo)> {
    if let Some(r) = collection::guessed(killer) { return Some((r.roleId().0 as u8, None, r)); }
    if !there() { return None; }
    let all = theirs!("UCGuessNames|picks" => Managed).filter(|d| !d.is_null())?;
    if !thunk!("call|System.Collections.Generic.Dictionary{byte,UnknownsCollection.UCGuessNames+Pick}|ContainsKey" => bool, &all => &Managed, killer => u8) { return None; }
    let p = thunk!("call|System.Collections.Generic.Dictionary{byte,UnknownsCollection.UCGuessNames+Pick}|get_Item" => Managed, &all => &Managed, killer => u8);
    let name = thunk!("get|UnknownsCollection.UCGuessNames+Pick|Name" => Str, &p => &Managed);
    let infos = thunk!("call|UnknownsCollection.UCGuesser|AllInfos" => Managed);
    Some((thunk!("get|UnknownsCollection.UCGuessNames+Pick|Idx" => u8, &p => &Managed), if name.is_null() { None } else { Some(name.to_string()) },
        thunk!("call|UnknownsCollection.UCGuessNames|Resolve" => RoleInfo, &p => &Managed, &infos => &Managed)))
}
/// The victim and the verdict (1 hit, 2 miss) that mod has sent along with a guess.
fn verdict(killer: u8) -> Option<(u8, u8)> {
    if !there() { return None; }
    let all = theirs!("UCGuessNames|verdicts" => Managed).filter(|d| !d.is_null())?;
    if !thunk!("call|System.Collections.Generic.Dictionary{byte,UnknownsCollection.UCGuessNames+Verdict}|ContainsKey" => bool, &all => &Managed, killer => u8) { return None; }
    let v = thunk!("call|System.Collections.Generic.Dictionary{byte,UnknownsCollection.UCGuessNames+Verdict}|get_Item" => Managed, &all => &Managed, killer => u8);
    Some((thunk!("get|UnknownsCollection.UCGuessNames+Verdict|Target" => u8, &v => &Managed), thunk!("get|UnknownsCollection.UCGuessNames+Verdict|Value" => u8, &v => &Managed)))
}
/// Who has to die by this guess, and whether that mod's own verdict agrees with it. None: such a guess is not possible.
pub fn guess(killer: u8, target: u8, role: u8) -> Option<(u8, bool)> { guard(|| judge(killer, target, role)).ok().flatten() }
fn judge(killer: u8, target: u8, role: u8) -> Option<(u8, bool)> {
    let is_role = |r: &RoleInfo| !r.is_null() && !r.isModifier() && r.roleId().0 as u8 == role;
    let of_tor = |name: Option<String>| RoleInfo::allRoleInfos().to_vec().into_iter().find(|r| is_role(r) && name.as_ref().is_none_or(|n| plain(&r.name().to_string()) == *n));
    let selected = match pick(killer) {
        Some((_, _, info)) if !info.is_null() => info,
        // a role of TOR has to fit the name that was sent
        Some((255, name, _)) => of_tor(name)?,
        Some(_) => return None,
        None => of_tor(None)?,
    };
    if !is_role(&selected) { return None; }
    let actual = RoleInfo::getRoleInfoForPlayer(now::player(target)?, false).to_vec().into_iter().next()?.some()?;
    let expected = if actual.same(&selected) { target } else { killer };
    Some((expected, verdict(killer) == Some((target, if expected == target { 1 } else { 2 }))))
}
/// Before the shot is carried out, and before that mod looks at it: the right victim, whatever the sender believed.
/// The Mixer's revenge has the target 255 and is no guess.
pub fn prepare_shot(killer: u8, dying: &mut u8, target: u8, role: u8) {
    if target != 255 { if let Some((expected, _)) = guess(killer, target, role) { *dying = expected; } }
    if there() { if let Some(d) = theirs!("UCGuessNames|verdicts" => Managed).filter(|d| !d.is_null()) {
        thunk!("call|System.Collections.Generic.Dictionary{byte,UnknownsCollection.UCGuessNames+Verdict}|Remove" => bool, &d => &Managed, killer => u8);
    } }
}

il2::on_test! {
    // allowed <who> <whom>: may he kill him by a rule of the Collection; the shot of the Mixer. allowed <guesser> <whom> <number of the role>: who dies
    "allowed" => |a| {
        let n: Vec<u8> = a.iter().filter_map(|i| i.parse().ok()).collect();
        match n[..] {
            [who, whom] => { let (Some(p), Some(t)) = (now::player(who), now::player(whom)) else { return "no player".into() }; format!("{who} on {whom}: {:?}, avenge {}", attack(p, t), mixer(p)) }
            [who, whom, role] => format!("{who} guesses {whom}: {:?}", guess(who, whom, role)),
            _ => "allowed <who> <whom> [role]".into(),
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() { assert_eq!((plain(" <color=#FF0000>Pel<b>ican</b></color> "), plain("a < b"), plain("<x")), ("Pelican".into(), "a < b".into(), "<x".into())); }
    #[test]
    fn revenge() {
        let mut r = vec![];
        let mut see = |b: &[u8]| { let _ = follow(232, &mut Payload::new(b), &mut r); r.clone() };
        assert_eq!(see(&[232, 2, 7, 1]), [7]);
        assert_eq!(see(&[232, 2, 8, 1]), [7, 8]);
        // another module, a wrong length, a bad flag
        for b in [&[230, 0, 1][..], &[232, 0, 1, 1], &[232, 2, 9, 2], &[232, 4, 7, 1], &[232]] { assert_eq!(see(b), [7, 8]); }
        assert_eq!(see(&[232, 4, 7, 1, 1]), [8]);
        assert_eq!(see(&[232, 2, 8, 0]), []);
        see(&[232, 2, 1, 1]);
        assert_eq!(see(&[232, 0, 3]), []);
    }
}
