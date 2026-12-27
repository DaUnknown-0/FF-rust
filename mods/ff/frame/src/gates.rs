//! What has to hold before a button can be shown, read from the code of its `HasButton`: most begin with
//! `Role.role != null && Role.role == PlayerControl.LocalPlayer`. With that known, a button of somebody else's role costs a
//! comparison instead of a call. Anything that is not understood ends the reading: what was noted until then still has to hold.
use super::*;
use il2::host::{Managed, Thunk};
use std::collections::HashMap;

/// Every flag has to be true, every role field has to hold the local player, and with `alive` he has to live.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Gate { pub flags: Vec<String>, pub roles: Vec<String>, pub alive: bool }

const UNITY: &str = "UnityEngine.Object";
const PLAYER: &str = "PlayerControl";
const DATA: &str = "NetworkedPlayerInfo";
/// One instruction: opcode (two-byte ones as 0xFE00 | second), operand, where the next one starts.
#[derive(Clone, Copy)]
struct Op { code: u16, operand: i32, next: usize }
fn op(il: &[u8], at: usize) -> Option<Op> {
    let first = *il.get(at)?;
    let int = |i: usize| Some(i32::from_le_bytes(il.get(i..i + 4)?.try_into().ok()?));
    Some(match first {
        0xfe => { let second = *il.get(at + 1)?; let wide = matches!(second, 0x09..=0x0e); Op { code: 0xfe00 | second as u16, operand: if wide { *il.get(at + 2)? as i32 | (*il.get(at + 3)? as i32) << 8 } else { 0 }, next: at + if wide { 4 } else { 2 } } }
        // short operands: ldarg.s .. stloc.s, ldc.i4.s, short branches
        0x0e..=0x13 | 0x1f | 0x2b..=0x37 | 0xde => Op { code: first as u16, operand: *il.get(at + 1)? as i8 as i32, next: at + 2 },
        // tokens, long branches, ldc.i4
        0x20 | 0x22 | 0x27..=0x29 | 0x38..=0x44 | 0x6f..=0x75 | 0x79 | 0x7b..=0x81 | 0x8c | 0x8d | 0x8f | 0xa3..=0xa5 | 0xd0 | 0xdd => Op { code: first as u16, operand: int(at + 1)?, next: at + 5 },
        0x21 | 0x23 | 0x45 => return None,
        _ => Op { code: first as u16, operand: 0, next: at + 1 },
    })
}
const NOP: u16 = 0x00;
const LDNULL: u16 = 0x14;
const LDC_0: u16 = 0x16;
const CALL: u16 = 0x28;
const CALLVIRT: u16 = 0x6f;
const RET: u16 = 0x2a;
const BR_S: u16 = 0x2b;
const BR: u16 = 0x38;
const BRFALSE_S: u16 = 0x2c;
const BRFALSE: u16 = 0x39;
const BRTRUE_S: u16 = 0x2d;
const BRTRUE: u16 = 0x3a;
const CEQ: u16 = 0xfe01;
const LDSFLD: u16 = 0x7e;

/// What a token means: "*Type|name|type|arguments".
pub struct Member { pub is_static: bool, pub of: String, pub name: String, pub gives: String, pub args: u32 }
pub fn member(text: &str) -> Option<Member> {
    let (is_static, text) = match text.strip_prefix('*') { Some(t) => (true, t), None => (false, text) };
    let p: Vec<&str> = text.split('|').collect();
    Some(Member { is_static, of: p.first()?.to_string(), name: p.get(1)?.to_string(), gives: p.get(2)?.to_string(), args: p.get(3)?.parse().ok()? })
}
/// Where code and the meaning of its tokens come from (.NET, or a table in the tests).
pub trait Source {
    fn meaning(&mut self, module: &str, token: i32) -> Option<Member>;
    /// Code of a static method without arguments: its module and its bytes. None when it is patched.
    fn code(&mut self, module: &str, token: i32) -> Option<(String, Vec<u8>)>;
}

struct Body<'a> { il: &'a [u8], module: &'a str }
impl Body<'_> {
    fn skip(&self, mut at: usize) -> Option<(usize, Op)> { loop { let o = op(self.il, at)?; if o.code != NOP { return Some((at, o)); } at = o.next; } }
    fn jump(o: Op) -> usize { (o.next as i64 + o.operand as i64) as usize }
    fn returns_false(&self, at: usize) -> bool { self.skip(at).is_some_and(|(_, o)| o.code == LDC_0 && self.returns_top(o.next)) }
    /// The value on top of the stack is what the method returns (debug builds park it in a local first).
    fn returns_top(&self, mut at: usize) -> bool {
        let mut held = None;
        for _ in 0..12 {
            let Some((_, o)) = self.skip(at) else { return false };
            let local = |store: bool| match o.code { 0x0a..=0x0d if store => Some(o.code as i32 - 0x0a), 0x06..=0x09 if !store => Some(o.code as i32 - 0x06), 0x13 if store => Some(o.operand as u8 as i32), 0x11 if !store => Some(o.operand as u8 as i32), _ => None };
            match (o.code, held) {
                (RET, h) => return h.is_none(),
                (BR | BR_S, _) => { at = Self::jump(o); continue; }
                (_, None) => match local(true) { Some(s) => held = Some(s), None => return false },
                (_, Some(s)) => if local(false) == Some(s) { held = None } else { return false },
            }
            at = o.next;
        }
        false
    }
    fn called(&self, s: &mut impl Source, o: Op) -> Option<Member> { if matches!(o.code, CALL | CALLVIRT) { s.meaning(self.module, o.operand) } else { None } }
    fn field(&self, s: &mut impl Source, o: Op, kind: &str) -> Option<String> {
        if o.code != LDSFLD { return None; }
        let m = s.meaning(self.module, o.operand)?;
        (m.is_static && m.gives == kind).then(|| format!("{}.{}", m.of, m.name))
    }
    fn unity(&self, s: &mut impl Source, o: Op, name: &str) -> bool { self.called(s, o).is_some_and(|m| m.name == name && m.of == UNITY) }
    fn local_player(&self, s: &mut impl Source, o: Op) -> bool { self.called(s, o).is_some_and(|m| m.name == "get_LocalPlayer" && m.of == PLAYER || m.name == "get_Me" && m.of.ends_with("UCFast")) }
}

/// Walks over `condition; brfalse <return false>` steps. True when the whole method was understood.
pub fn read(module: &str, il: &[u8], s: &mut impl Source, g: &mut Gate, depth: u32) -> bool {
    walk(&Body { il, module }, s, g, depth).unwrap_or(false)
}
fn walk(b: &Body, s: &mut impl Source, g: &mut Gate, depth: u32) -> Option<bool> {
    let mut at = 0;
    for _ in 0..16 {
        let (_, i) = b.skip(at)?;
        let (mut flag, mut role, mut helper, mut alive) = (None, None, None, false);
        let next = if let Some(p) = b.field(s, i, PLAYER) {
            let (_, a) = b.skip(i.next)?;
            if a.code == LDNULL { let (_, n) = b.skip(a.next)?; if !b.unity(s, n, "op_Inequality") { return Some(false); } n.next }          // x != null
            else if b.unity(s, a, "op_Implicit") { a.next }                                                                                    // x
            else if b.local_player(s, a) { let (_, n) = b.skip(a.next)?; if !b.unity(s, n, "op_Equality") { return Some(false); } role = Some(p); n.next } // x == LocalPlayer
            else if b.called(s, a).is_some_and(|m| m.name == "IsMe" && m.of.ends_with("UCFast") && m.args == 1) { role = Some(p); a.next }
            else { return Some(false) }
        } else if b.local_player(s, i) {                                                                                                       // LocalPlayer == x
            let (_, f) = b.skip(i.next)?;
            if b.called(s, f).is_some_and(|m| m.name == "get_Data" && m.of == PLAYER) {                                                         // !LocalPlayer.Data.IsDead
                let (_, d) = b.skip(f.next)?;
                if !b.called(s, d).is_some_and(|m| m.name == "get_IsDead" && m.of == DATA) { return Some(false); }
                let (_, n) = b.skip(d.next)?;
                if matches!(n.code, BRTRUE | BRTRUE_S) && b.returns_false(Body::jump(n)) { g.alive = true; at = n.next; continue; }
                if n.code != LDC_0 { return Some(false); }
                let (_, n) = b.skip(n.next)?;
                if n.code != CEQ { return Some(false); }
                alive = true;
                n.next
            } else {
            let p = b.field(s, f, PLAYER)?;
            let (_, n) = b.skip(f.next)?;
            if !b.unity(s, n, "op_Equality") { return Some(false); }
            role = Some(p);
            n.next
            }
        } else if let Some(f) = b.field(s, i, "System.Boolean") { flag = Some(f); i.next }
        else if depth < 3 && b.called(s, i).is_some_and(|m| m.is_static && m.gives == "System.Boolean" && m.args == 0) { helper = Some(i.operand); i.next }
        else { return Some(false) };

        let (after, n) = b.skip(next)?;
        let branch = matches!(n.code, BRFALSE | BRFALSE_S) && b.returns_false(Body::jump(n));
        if !branch && !b.returns_top(after) { return Some(false); }
        g.flags.extend(flag);
        g.roles.extend(role);
        g.alive |= alive;
        if let Some(token) = helper {
            let (module, il) = s.code(b.module, token)?;
            if !read(&module, &il, s, g, depth + 1) { return Some(false); }
        }
        if !branch { return Some(true); }
        at = n.next;
    }
    Some(false)
}

/// The code of the running mods.
struct Net;
fn parts(code: &str) -> Option<(String, Vec<u8>)> {
    let mut p = code.splitn(3, '#');
    let (module, _, hex) = (p.next()?, p.next()?, p.next()?);
    let il = (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16)).collect::<Result<_, _>>().ok()?;
    Some((module.to_owned(), il))
}
impl Source for Net {
    fn meaning(&mut self, module: &str, token: i32) -> Option<Member> {
        let s = il2::thunk!("call|TorRust.Box|Meaning" => Str, Str::new(&format!("{module}#{token}")) => Str);
        if s.0.is_null() { None } else { member(&s.to_string()) }
    }
    fn code(&mut self, module: &str, token: i32) -> Option<(String, Vec<u8>)> {
        let s = il2::thunk!("call|TorRust.Box|Code" => Str, &Managed::text(&format!("{module}#{token}")) => &Managed);
        if s.0.is_null() { None } else { parts(&s.to_string()) }
    }
}

/// A gate ready to ask: addresses of the flags, and places of the roles in the answer of `Roles`.
#[derive(Default, Clone)]
pub struct Check { flags: Vec<usize>, roles: Vec<usize>, alive: bool, /** Nothing else is asked: an open gate is the whole answer. */ pub whole: bool }
impl Check {
    /// The place of one role that it asks for
    pub fn first(&self) -> u16 { self.roles.first().map_or(u16::MAX, |r| *r as u16) }
    pub fn open(&self, roles: &[u32], me: u32, dead: bool) -> bool { !(self.alive && dead) && self.flags.iter().all(|f| unsafe { *(*f as *const u8) != 0 }) && self.roles.iter().all(|&r| roles[r] == me) }
}
/// All role fields that any button asks for, read with one call per frame.
#[derive(Default)]
pub struct Roles { names: Vec<String>, ask: Option<&'static Thunk>, pub now: Vec<u32>, known: HashMap<String, Check> }
impl Roles {
    /// The gate of a HasButton delegate. Each lambda is read once per run.
    pub fn check(&mut self, has: &Managed) -> Check {
        let code = il2::thunk!("call|TorRust.Box|Code" => Str, has => &Managed);
        if code.0.is_null() { return Check::default(); }
        let code = code.to_string();
        let key = code.splitn(3, '#').take(2).collect::<Vec<_>>().join("#");
        if let Some(c) = self.known.get(&key) { return c.clone(); }
        let mut g = Gate::default();
        let whole = parts(&code).is_some_and(|(module, il)| read(&module, &il, &mut Net, &mut g, 0));
        let mut c = Check {
            whole: false, alive: g.alive,
            flags: g.flags.iter().filter_map(|f| { let (of, name) = f.rsplit_once('.')?; address(&format!("addr|{of}|{name}")) }).collect(),
            roles: g.roles.iter().map(|r| self.names.iter().position(|n| n == r).unwrap_or_else(|| { self.names.push(r.clone()); self.ask = None; self.names.len() - 1 })).collect(),
        };
        c.whole = whole && c.flags.len() == g.flags.len() && !c.roles.is_empty();
        self.known.insert(key, c.clone());
        c
    }
    pub fn read(&mut self) {
        if self.names.is_empty() { return; }
        // The question is part of the run: it grows a few times until every button was seen
        let t = *self.ask.get_or_insert_with(|| leak(format!("statics|{}", self.names.join(","))));
        self.now.resize(self.names.len(), 0);
        unsafe { core::mem::transmute::<usize, extern "C" fn(*mut u32)>(t.get())(self.now.as_mut_ptr()); }
        t.check();
    }
}
fn leak(what: String) -> &'static Thunk { Box::leak(Box::new(Thunk::new(Box::leak(what.into_boxed_str())))) }
fn address(what: &str) -> Option<usize> { guard(|| leak(what.to_owned()).get()).ok() }

#[cfg(test)]
mod tests {
    use super::*;
    struct Table;
    impl Source for Table {
        fn meaning(&mut self, _: &str, token: i32) -> Option<Member> {
            member(match token {
                1 => "*TheOtherRoles.Medic|medic|PlayerControl|0", 2 => "*PlayerControl|get_LocalPlayer|PlayerControl|0", 3 => "*UnityEngine.Object|op_Inequality|System.Boolean|2",
                4 => "*UnityEngine.Object|op_Equality|System.Boolean|2", 5 => "*TheOtherRoles.Medic|usedShield|System.Boolean|0", 6 => "*X.Y|Helper|System.Boolean|0", 7 | 8 => "PlayerControl|get_Data|NetworkedPlayerInfo|0", 9 => "NetworkedPlayerInfo|get_IsDead|System.Boolean|0", _ => return None,
            })
        }
        fn code(&mut self, module: &str, token: i32) -> Option<(String, Vec<u8>)> { (token == 6).then(|| (module.to_owned(), vec![0x7e, 5, 0, 0, 0, 0x2a])) }
    }
    fn sfld(t: u8) -> [u8; 5] { [0x7e, t, 0, 0, 0] }
    fn call(t: u8) -> [u8; 5] { [0x28, t, 0, 0, 0] }
    fn build(parts: &[&[u8]]) -> Vec<u8> { parts.concat() }

    #[test]
    fn role_and_more() {
        // medic != null && medic == LocalPlayer && LocalPlayer.Data...: release build, `brfalse.s` to `ldc.i4.0; ret`
        let il = build(&[&sfld(1), &[0x14], &call(3), &[0x2c, 25], &sfld(1), &call(2), &call(4), &[0x2c, 8], &call(2), &[0x6f, 7, 0, 0, 0], &[0x26, 0x17, 0x2a], &[0x16, 0x2a]]);
        // first branch stands at 11..13 and has to reach the `ldc.i4.0`
        let zero = il.len() - 2;
        let mut il = il;
        il[12] = (zero - 13) as u8;
        let second = 13 + 15;
        il[second + 1] = (zero - (second + 2)) as u8;
        let mut g = Gate::default();
        assert!(!read("0", &il, &mut Table, &mut g, 0));
        assert_eq!(g, Gate { roles: vec!["TheOtherRoles.Medic.medic".into()], ..Gate::default() });
    }
    #[test]
    fn role_and_alive() {
        // medic == LocalPlayer && !LocalPlayer.Data.IsDead: once as `ceq; ret`, once as `brtrue.s` with a flag behind it
        let dead = [call(2), [0x6f, 8, 0, 0, 0], [0x6f, 9, 0, 0, 0]].concat();
        let il = build(&[&sfld(1), &call(2), &call(4), &[0x2c, 19], &dead, &[0x16, 0xfe, 0x01, 0x2a], &[0x16, 0x2a]]);
        let mut g = Gate::default();
        assert!(read("0", &il, &mut Table, &mut g, 0));
        assert_eq!(g, Gate { roles: vec!["TheOtherRoles.Medic.medic".into()], alive: true, ..Gate::default() });
        let il = build(&[&dead, &[0x2d, 6], &sfld(5), &[0x2a], &[0x16, 0x2a]]);
        let mut g = Gate::default();
        assert!(read("0", &il, &mut Table, &mut g, 0));
        assert_eq!(g, Gate { flags: vec!["TheOtherRoles.Medic.usedShield".into()], alive: true, ..Gate::default() });
        // who has to be dead is not a case for the gate
        let il = build(&[&dead, &[0x2a]]);
        assert!(!read("0", &il, &mut Table, &mut Gate::default(), 0));
    }
    #[test]
    fn helper_and_local() {
        // debug build: nop; call Helper; stloc.0; br.s +0; ldloc.0; ret
        let il = build(&[&[0x00], &call(6), &[0x0a, 0x2b, 0, 0x06, 0x2a]]);
        let mut g = Gate::default();
        assert!(read("0", &il, &mut Table, &mut g, 0));
        assert_eq!(g.flags, ["TheOtherRoles.Medic.usedShield"]);
    }
    #[test]
    fn unknown_code() {
        let mut g = Gate::default();
        assert!(!read("0", &build(&[&call(2), &[0x6f, 7, 0, 0, 0, 0x2a]]), &mut Table, &mut g, 0));
        assert_eq!(g, Gate::default());
    }
}
