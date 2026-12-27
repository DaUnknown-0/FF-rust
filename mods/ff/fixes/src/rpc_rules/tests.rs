use super::*;
use std::collections::{HashMap, HashSet};

/// Players are numbers here. 0 is the host, 1 the impostor, 2..=5 crew, 6 dead, 7 has no data yet. All stand at (0, 0).
#[derive(Default)]
struct Fake {
    now: HashSet<Now>, who: HashMap<Who, u8>, on: HashSet<(On, u8)>, at: HashMap<u8, Vector2>, time: f32,
    dead: HashSet<u8>, emergencies: i32, neutral: Option<u8>, fails: HashSet<u8>, mixer: Option<u8>, companion: Option<bool>,
    guess: Option<(u8, bool)>, shots: i32, revenge: (u8, i32), bodies: Vec<(u8, Vector2)>, bomb: Option<Bomb>, trap: Option<Trap>, draft: (Option<u8>, Vec<u8>), mixup: Option<(f32, f32)>,
}
impl World for Fake {
    type P = u8;
    fn now(&self, w: Now) -> bool { self.now.contains(&w) }
    fn who(&self, r: Who) -> Option<u8> { self.who.get(&r).copied() }
    fn on(&self, l: On, id: u8) -> bool { self.on.contains(&(l, id)) }
    fn time(&self) -> f32 { self.time }
    fn players(&self) -> Vec<u8> { (0..=7).collect() }
    fn player(&self, id: u8) -> Option<u8> { (id <= 7).then_some(id) }
    fn id(&self, p: u8) -> u8 { p }
    fn name(&self, p: u8) -> String { p.to_string() }
    fn note(&self, _: String) {}
    fn client(&self, p: u8) -> i32 { 100 + p as i32 }
    fn host(&self, p: u8) -> bool { p == 0 }
    fn known(&self, p: u8) -> bool { p != 7 }
    fn alive(&self, p: u8) -> bool { !self.dead.contains(&p) && p != 7 }
    fn impostor(&self, p: u8) -> Option<bool> { (p != 7).then_some(p == 1) }
    fn at(&self, p: u8) -> Vector2 { self.at.get(&p).copied().unwrap_or(Vector2::ZERO) }
    fn emergencies(&self, _: u8) -> i32 { self.emergencies }
    fn neutral(&self, p: u8) -> bool { self.neutral == Some(p) }
    fn can_vent(&self, p: u8) -> bool { p == 1 }
    fn author(&self, p: u8) -> bool { p == 5 }
    fn thief_fails(&self, v: u8, _: u8) -> bool { self.fails.contains(&v) }
    fn mixer(&self, p: u8) -> bool { self.mixer == Some(p) }
    fn companion(&self, _: u8, _: u8) -> Option<bool> { self.companion }
    fn guess(&self, _: u8, _: u8, _: u8) -> Option<(u8, bool)> { self.guess }
    fn guesser(&self, id: u8) -> bool { id == 1 }
    fn shots_left(&self, _: u8) -> i32 { self.shots }
    fn revenge(&self) -> (u8, i32) { self.revenge }
    fn revenger_message(&self, _: u8, d: &mut Payload) -> bool { d.byte() == Ok(3) }
    fn bodies(&self) -> Vec<(u8, Vector2)> { self.bodies.clone() }
    fn vent(&self, id: u32) -> bool { id == 300 }
    fn room(&self, id: u8) -> bool { id < 40 }
    fn bomb(&self) -> Option<Bomb> { self.bomb }
    fn trap(&self, id: u8, _: u8) -> Option<Trap> { self.trap.filter(|_| id == 1) }
    fn role(&self, id: u8, modifier: bool) -> Option<bool> { if modifier { (id == 50).then_some(false) } else { (id <= 45).then_some(id == 45 || id == 19) } }
    fn drafting(&self) -> Option<u8> { self.draft.0 }
    fn drafted(&self, role: u8) -> bool { self.draft.1.contains(&role) }
    fn punishments(&self) -> [f32; 3] { [3.0, 5.0, 7.5] }
    fn mixup(&self) -> Option<(f32, f32)> { self.mixup }
}
const FAR: Vector2 = v2(50.0, 0.0);
fn round() -> Rules<Fake> { Rules { w: Fake { now: [Now::Playing].into(), dead: [6].into(), ..Default::default() }, past: RefCell::new(Past::NONE) } }
impl Rules<Fake> {
    fn set(mut self, n: Now) -> Self { self.w.now.insert(n); self }
    fn unset(mut self, n: Now) -> Self { self.w.now.remove(&n); self }
    fn role(mut self, r: Who, p: u8) -> Self { self.w.who.insert(r, p); self }
    fn stand(mut self, p: u8, at: Vector2) -> Self { self.w.at.insert(p, at); self }
    fn kill(mut self, p: u8) -> Self { self.w.dead.insert(p); self }
    fn with(mut self, f: impl FnOnce(&mut Fake)) -> Self { f(&mut self.w); self }
    /// The message `call` from player `s`, with the same rights as in the game.
    fn send(&self, call: Rpc, s: u8, bytes: &[u8]) -> bool { self.raw(call.0 as u8, s, bytes) }
    fn raw(&self, call: u8, s: u8, bytes: &[u8]) -> bool { self.accept(call, s, &mut Payload::new(bytes)) }
    /// Accepted as it is, but neither one byte shorter nor longer.
    fn exact(&self, call: u8, s: u8, bytes: &[u8]) -> bool {
        let fresh = || Past { shot: self.past.borrow().shot.clone(), died: self.past.borrow().died.clone(), bomb: self.past.borrow().bomb, bomber: self.past.borrow().bomber, ..Past::NONE };
        let clean = fresh();
        let mut long = bytes.to_vec();
        long.push(0);
        if self.raw(call, s, &long) || !bytes.is_empty() && self.raw(call, s, &bytes[..bytes.len() - 1]) { return false; }
        *self.past.borrow_mut() = clean;
        self.raw(call, s, bytes)
    }
}
fn at(x: f32, y: f32) -> Vec<u8> { [&[8u8][..], &x.to_le_bytes(), &y.to_le_bytes()].concat() }
fn cat(a: &[u8], b: &[u8]) -> Vec<u8> { [a, b].concat() }

#[test]
fn which_messages() {
    assert!([100, 114, 120, 158, 183, 240, 244, 249, 252, 255].iter().all(|c| ours(*c)));
    assert!([0, 50, 99, 115, 119, 184, 230, 239, 241, 243, 250, 251].iter().all(|c| !ours(*c)));
}
#[test]
fn only_the_host() {
    let r = round();
    for (call, b) in [(Rpc::ResetVaribles, &[][..]), (Rpc::ForceEnd, &[]), (Rpc::SetGameStarting, &[]), (Rpc::ShareOptions, &[2, 1, 5, 0x90, 0x4E, 1]), (Rpc::WorkaroundSetRoles, &[2, 1, 45, 2, 4]),
        (Rpc::SetRole, &[4, 2]), (Rpc::SetModifier, &[50, 2, 1]), (Rpc::DynamicMapOption, &[5]), (Rpc::ShareGamemode, &[3]), (Rpc::SetGuesserGm, &[2]), (Rpc::LawyerSetTarget, &[2]), (Rpc::SetFirstKill, &[2]),
        (Rpc::ShifterShift, &[2]), (Rpc::ErasePlayerRoles, &[2]), (Rpc::UncheckedExilePlayer, &[2]), (Rpc::LawyerPromotesToPursuer, &[]), (Rpc::SetTiebreak, &[]), (Rpc::DraftModePickOrder, &[3, 1, 2, 3])] {
        assert!(r.exact(call.0 as u8, 0, b), "{:?}", call.name());
        assert!(!r.send(call, 1, b), "{:?} from a guest", call.name());
    }
    // values
    for (call, b) in [(Rpc::SetRole, &[50, 2][..]), (Rpc::SetRole, &[4, 9]), (Rpc::SetRole, &[4, 7]), (Rpc::SetModifier, &[4, 2, 0]), (Rpc::SetModifier, &[50, 2, 2]), (Rpc::DynamicMapOption, &[3]), (Rpc::DynamicMapOption, &[7]),
        (Rpc::ShareGamemode, &[4]), (Rpc::SetFirstKill, &[9]), (Rpc::DraftModePickOrder, &[2, 1, 1]), (Rpc::DraftModePickOrder, &[1, 9]), (Rpc::DraftModePickOrder, &[9, 0, 1, 2, 3, 4, 5, 6, 1, 2]),
        (Rpc::WorkaroundSetRoles, &[1, 0x81, 2, 4]), (Rpc::WorkaroundSetRoles, &[1, 1, 0x84, 2]), (Rpc::WorkaroundSetRoles, &[1, 1, 50])] { assert!(!r.send(call, 0, b), "{:?} {b:?}", call.name()); }
    let many = |n: u8, one: &[u8]| cat(&[n], &one.repeat(n as usize));
    assert!(r.send(Rpc::ShareOptions, 0, &many(200, &[1, 1])) && !r.send(Rpc::ShareOptions, 0, &many(201, &[1, 1])));
    assert!(r.send(Rpc::WorkaroundSetRoles, 0, &many(60, &[1, 4])) && !r.send(Rpc::WorkaroundSetRoles, 0, &many(61, &[1, 4])));
    let lobby = round().unset(Now::Playing);
    assert!(lobby.send(Rpc::SetRole, 0, &[4, 2]) && !lobby.send(Rpc::UncheckedExilePlayer, 0, &[2]) && !lobby.send(Rpc::SetTiebreak, 0, &[]) && !lobby.send(Rpc::LightsOut, 0, &[]));
    assert!(!round().send(Rpc::Invert, 0, &[]), "a message TOR has but nobody may send");
}
#[test]
fn handshake() {
    let hello = |owner: u8, build: usize| [&[4, 7, 0][..], &1.5f32.to_le_bytes(), &[owner], &vec![9; build]].concat();
    let r = round();
    for (call, extra) in [(Rpc::VersionHandshake.0 as u8, 4), (253, 0)] {
        let hello = |owner, build| { let b = hello(owner, build); if extra == 4 { b } else { [&b[..3], &b[7..]].concat() } };
        assert!(r.raw(call, 2, &hello(102, 0)) && r.raw(call, 2, &hello(102, 17)), "with and without the build id");
        assert!(!r.raw(call, 2, &hello(103, 17)) && !r.raw(call, 2, &hello(102, 16)) && !r.raw(call, 2, &hello(102, 18)));
    }
    assert!(r.raw(Rpc::VersionHandshake.0 as u8, 7, &hello(107, 17)), "his data may come later");
    assert!(!r.raw(253, 7, &[4, 7, 0, 107]) && !r.send(Rpc::StopStart, 7, &[7]));
    let mut nan = hello(102, 17);
    nan[3..7].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(!r.send(Rpc::VersionHandshake, 2, &nan));
}
#[test]
fn lobby_and_draft() {
    let r = round().unset(Now::Playing);
    assert!(!r.send(Rpc::StopStart, 2, &[2]) && r.send(Rpc::ShareRoom, 2, &[2, 3]) && !r.send(Rpc::ShareRoom, 2, &[3, 3]) && !r.send(Rpc::ShareRoom, 2, &[2, 40]));
    let r = r.set(Now::AnyoneStopsStart);
    assert!(r.send(Rpc::StopStart, 2, &[2]) && !r.send(Rpc::StopStart, 2, &[3]));
    let r = r.with(|w| w.draft = (Some(2), vec![4, 45, 44]));
    assert!(r.send(Rpc::DraftModePick, 2, &[2, 5]) && r.send(Rpc::DraftModePick, 0, &[2, 5]), "himself or the host");
    assert!(r.send(Rpc::DraftModePick, 2, &[2, 44]), "Crewmate may be taken again");
    for (s, b) in [(3, [2, 5]), (3, [3, 5]), (2, [2, 4]), (2, [2, 45]), (2, [2, 50]), (2, [2, 99])] { assert!(!r.send(Rpc::DraftModePick, s, &b), "{b:?}"); }
    let r = r.with(|w| w.draft.0 = Some(1));
    assert!(r.send(Rpc::DraftModePick, 1, &[1, 45]) && !r.send(Rpc::DraftModePick, 1, &[1, 5]));
}
#[test]
fn role_messages() {
    let ok = |r: Rules<Fake>, call: Rpc, s: u8, b: &[u8]| { assert!(r.exact(call.0 as u8, s, b), "{:?}", call.name()); r };
    let no = |r: &Rules<Fake>, call: Rpc, s: u8, b: &[u8]| assert!(!r.send(call, s, b), "{:?} {b:?} from {s}", call.name());
    let vent = [0xAC, 2]; // 300
    // only the holder (or the host for him), alive, during the round
    for (role, call, b, need) in [(Who::Engineer, Rpc::EngineerUsedRepair, vec![], Some(Now::RepairLeft)), (Who::Engineer, Rpc::EngineerFixLights, vec![], None), (Who::Engineer, Rpc::EngineerFixSubmergedOxygen, vec![], None),
        (Who::Medic, Rpc::MedicSetShielded, vec![3], None), (Who::Medic, Rpc::SetFutureShielded, vec![3], None), (Who::TimeMaster, Rpc::TimeMasterShield, vec![], None), (Who::Shifter, Rpc::SetFutureShifted, vec![3], None),
        (Who::Swapper, Rpc::SwapperSwap, vec![3, 4], Some(Now::Meeting)), (Who::Mayor, Rpc::MayorSetVoteTwice, vec![1], Some(Now::Meeting)), (Who::Morphling, Rpc::MorphlingMorph, vec![6], None),
        (Who::Camouflager, Rpc::CamouflagerCamouflage, vec![], None), (Who::Tracker, Rpc::TrackerUsedTracker, vec![3], None), (Who::Deputy, Rpc::DeputyUsedHandcuffs, vec![3], Some(Now::HandcuffsLeft)),
        (Who::FormerDeputy, Rpc::DeputyUsedHandcuffs, vec![3], Some(Now::HandcuffsLeft)), (Who::Deputy, Rpc::DeputyPromotes, vec![], Some(Now::DeputyPromotes)), (Who::Jackal, Rpc::JackalCreatesSidekick, vec![3], Some(Now::JackalRecruits)),
        (Who::Eraser, Rpc::SetFutureErased, vec![3], None), (Who::Witch, Rpc::SetFutureSpelled, vec![3], None), (Who::Ninja, Rpc::PlaceNinjaTrace, at(90.0, 1.0), None), (Who::Portalmaker, Rpc::PlacePortal, at(4.0, 3.0), None),
        (Who::Trickster, Rpc::PlaceJackInTheBox, at(1.0, 1.0), None), (Who::Trickster, Rpc::LightsOut, vec![], None), (Who::SecurityGuard, Rpc::PlaceCamera, at(1.0, 1.0), None), (Who::SecurityGuard, Rpc::SealVent, vent.to_vec(), None),
        (Who::Arsonist, Rpc::ArsonistWin, vec![], None), (Who::Pursuer, Rpc::SetBlanked, vec![3, 255], None), (Who::Ninja, Rpc::SetInvisible, vec![2, 0], None), (Who::Thief, Rpc::ThiefStealsRole, vec![3], None),
        (Who::Trapper, Rpc::SetTrap, at(1.0, 1.0), None), (Who::Bomber, Rpc::PlaceBomb, at(1.0, 1.0), None), (Who::Yoyo, Rpc::YoyoMarkLocation, at(1.0, 1.0), None), (Who::Yoyo, Rpc::YoyoBlink, cat(&[255], &at(90.0, 1.0)), Some(Now::MarkSet))] {
        let r = round();
        no(&r, call, 2, &b);
        let mut r = r.role(role, 2);
        if let Some(n) = need { no(&r, call, 2, &b); r = r.set(n); }
        no(&r, call, 3, &b);
        assert!(call == Rpc::ThiefStealsRole || r.send(call, 0, &b) || call == Rpc::ArsonistWin, "{:?} from the host", call.name());
        let r = ok(r, call, 2, &b).unset(Now::Playing);
        no(&r, call, 2, &b);
        let r = r.set(Now::Playing).kill(2);
        if call != Rpc::SetInvisible { no(&r, call, 2, &b); }
    }
    // targets that are dead or already marked, abilities already used
    for (role, call, b, used) in [(Who::Medic, Rpc::MedicSetShielded, 3, Some(Now::ShieldGiven)), (Who::Tracker, Rpc::TrackerUsedTracker, 3, Some(Now::TrackerUsed)), (Who::Eraser, Rpc::SetFutureErased, 3, None), (Who::Witch, Rpc::SetFutureSpelled, 3, None)] {
        let r = round().role(role, 2);
        no(&r, call, 2, &[6]);
        no(&r, call, 2, &[9]);
        let r = match used { Some(n) => r.set(n), None => r.with(|w| { w.on.insert((if call == Rpc::SetFutureErased { On::Erased } else { On::Spelled }, 3)); }) };
        no(&r, call, 2, &[b]);
        assert_eq!(r.send(call, 0, &[b]), call == Rpc::MedicSetShielded, "the host may shield again");
    }
    let r = round().role(Who::Swapper, 2).set(Now::Meeting);
    no(&r, Rpc::SwapperSwap, 2, &[3, 3]);
    no(&r, Rpc::SwapperSwap, 2, &[3, 6]);
    no(&round().role(Who::TimeMaster, 2).set(Now::TimeShield), Rpc::TimeMasterShield, 2, &[]);
    no(&round().role(Who::Deputy, 2).role(Who::Sheriff, 3).set(Now::DeputyPromotes), Rpc::DeputyPromotes, 2, &[]);
    no(&round().role(Who::Yoyo, 2).set(Now::MarkSet), Rpc::YoyoBlink, 2, &cat(&[1], &at(1.0, 1.0)));
    no(&round().role(Who::Bomber, 2).set(Now::BombExists), Rpc::PlaceBomb, 2, &at(1.0, 1.0));
    // places: only the eight bytes of a point, near, on the map
    let r = round().role(Who::Trapper, 2);
    for b in [at(4.0, 3.1), at(1000.0, 0.0), at(f32::NAN, 0.0), at(f32::INFINITY, 0.0), cat(&[7], &at(1.0, 1.0)[1..]), vec![]] { no(&r, Rpc::SetTrap, 2, &b); }
    no(&round().role(Who::Ninja, 2), Rpc::PlaceNinjaTrace, 2, &at(-1000.0, 0.0));
    // vents, portals, garlic
    let r = round();
    ok(r, Rpc::UseUncheckedVent, 1, &[0xAC, 2, 1, 255]);
    let r = round();
    for (s, b) in [(1, [0xAC, 2, 1, 3]), (1, [0xAC, 2, 3, 0]), (1, [0xAC, 3, 1, 0]), (3, [0xAC, 2, 3, 0]), (0, [0xAC, 2, 1, 0])] { no(&r, Rpc::UseUncheckedVent, s, &b); }
    assert!(r.send(Rpc::UsePortal, 3, &[3, 2]) && !r.send(Rpc::UsePortal, 3, &[3, 3]) && !r.send(Rpc::UsePortal, 3, &[4, 1]));
    no(&r, Rpc::PlaceGarlic, 3, &at(1.0, 0.0));
    let r = r.set(Now::Garlics);
    assert!(r.send(Rpc::PlaceGarlic, 3, &at(1.0, 0.0)) && !r.send(Rpc::PlaceGarlic, 3, &at(1.0, 0.0)) && r.send(Rpc::PlaceGarlic, 4, &at(1.0, 0.0)), "one each");
    // blanks, blood, invisible
    let r = round().role(Who::Bomber, 4).with(|w| { w.on.insert((On::Bloody, 6)); w.on.insert((On::Bloody, 5)); });
    assert!(r.send(Rpc::SetBlanked, 3, &[3, 0]) && r.send(Rpc::SetBlanked, 4, &[3, 0]) && r.send(Rpc::SetBlanked, 0, &[3, 0]) && !r.send(Rpc::SetBlanked, 2, &[3, 0]) && !r.send(Rpc::SetBlanked, 2, &[3, 1]));
    assert!(r.send(Rpc::Bloody, 3, &[1, 6]) && !r.send(Rpc::Bloody, 3, &[1, 5]) && !r.send(Rpc::Bloody, 3, &[1, 4]) && !r.send(Rpc::Bloody, 3, &[9, 6]));
    let r = round().role(Who::Ninja, 2).kill(2);
    assert!(r.send(Rpc::SetInvisible, 2, &[2, 255]) && !r.send(Rpc::SetInvisible, 2, &[3, 255]) && !r.send(Rpc::SetInvisible, 2, &[2, 1]));
    // the Sidekick takes over when the Jackal is dead, even when he died in the same moment
    let r = round().role(Who::Jackal, 2).role(Who::Sidekick, 3).set(Now::SidekickPromotes);
    no(&r, Rpc::SidekickPromotes, 3, &[]);
    let r = r.kill(2).kill(3);
    assert!(r.send(Rpc::SidekickPromotes, 3, &[]) && r.send(Rpc::SidekickPromotes, 2, &[]) && !r.send(Rpc::SidekickPromotes, 4, &[]));
}
#[test]
fn bodies_and_traps() {
    let r = round();
    assert!(r.send(Rpc::UncheckedCmdReportDeadBody, 3, &[3, 6]) && !r.send(Rpc::UncheckedCmdReportDeadBody, 3, &[3, 4]) && !r.send(Rpc::UncheckedCmdReportDeadBody, 3, &[4, 6]) && !r.send(Rpc::UncheckedCmdReportDeadBody, 3, &[3, 255]));
    let r = r.role(Who::Mayor, 3).set(Now::RemoteMeeting);
    assert!(r.send(Rpc::UncheckedCmdReportDeadBody, 3, &[3, 255]) && !r.send(Rpc::UncheckedCmdReportDeadBody, 4, &[4, 255]));
    let r = round().role(Who::Vulture, 3).with(|w| w.bodies = vec![(6, v2(5.0, 0.0)), (4, Vector2::ZERO)]);
    assert!(r.exact(Rpc::CleanBody.0 as u8, 3, &[6, 3]) && !r.send(Rpc::CleanBody, 3, &[4, 3]) && !r.send(Rpc::CleanBody, 3, &[6, 2]) && !r.send(Rpc::CleanBody, 2, &[6, 2]));
    assert!(!r.stand(3, v2(-0.1, 0.0)).send(Rpc::CleanBody, 3, &[6, 3]), "too far");
    let trap = |triggerable, caught| round().with(|w| w.trap = Some(Trap { at: v2(3.0, 0.0), triggerable, caught }));
    let r = trap(true, false);
    assert!(r.send(Rpc::TriggerTrap, 3, &[3, 1]) && r.send(Rpc::TriggerTrap, 3, &[3, 1, 0, 0, 0]), "one or four bytes");
    for b in [&[3, 1, 0][..], &[3, 1, 0, 0, 1], &[3, 1, 0, 0, 0, 0], &[4, 1], &[3, 2], &[3]] { assert!(!r.send(Rpc::TriggerTrap, 3, b), "{b:?}"); }
    assert!(!trap(false, false).send(Rpc::TriggerTrap, 3, &[3, 1]) && !trap(true, true).send(Rpc::TriggerTrap, 3, &[3, 1]) && !r.stand(3, v2(-0.1, 0.0)).send(Rpc::TriggerTrap, 3, &[3, 1]));
    let r = round().with(|w| w.bomb = Some(Bomb { at: v2(5.0, 0.0), range: 1.0, active: false }));
    assert!(r.send(Rpc::DefuseBomb, 3, &[]) && !r.stand(3, v2(-0.1, 0.0)).send(Rpc::DefuseBomb, 3, &[]) && !round().send(Rpc::DefuseBomb, 3, &[]));
}
#[test]
fn murder() {
    const KILL: Rpc = Rpc::UncheckedMurderPlayer;
    let r = round();
    assert!(r.send(KILL, 1, &[1, 3, 255]) && r.send(KILL, 1, &[1, 3, 0]) && r.send(KILL, 1, &[1, 3, 0, 0, 0, 0]), "the flag in one or four bytes");
    for (s, b) in [(1, &[1, 3, 1][..]), (1, &[1, 3, 0, 0, 0]), (1, &[1, 3, 0, 0, 0, 1]), (1, &[1, 3]), (1, &[1, 6, 0]), (1, &[1, 9, 0]), (1, &[9, 3, 0]), (1, &[7, 3, 0]), (1, &[2, 3, 0]), (1, &[1, 1, 0]), (2, &[2, 3, 0]), (2, &[1, 2, 0])] { assert!(!r.send(KILL, s, b), "{b:?} from {s}"); }
    assert!(r.send(KILL, 0, &[2, 3, 0]) && r.send(KILL, 0, &[6, 3, 0]) && !r.send(KILL, 0, &[2, 6, 0]) && !r.send(KILL, 0, &[7, 3, 0]), "the host acts for everybody");
    let r = r.stand(3, v2(5.1, 0.0));
    assert!(!r.send(KILL, 1, &[1, 3, 0]) && r.stand(3, v2(5.0, 0.0)).send(KILL, 1, &[1, 3, 0]), "3 and 2 for the way");
    assert!(!round().set(Now::Meeting).send(KILL, 1, &[1, 3, 0]) && !round().kill(1).send(KILL, 1, &[1, 3, 0]));
    // Sheriff: right targets, and himself
    let sheriff = || round().role(Who::Sheriff, 2).role(Who::Mini, 1).role(Who::Spy, 4).role(Who::Jackal, 5);
    let r = sheriff();
    assert!(r.send(KILL, 2, &[2, 2, 0]) && r.send(KILL, 2, &[2, 5, 0]) && !r.send(KILL, 2, &[2, 3, 0]) && !r.send(KILL, 2, &[2, 4, 0]) && !r.send(KILL, 2, &[2, 1, 0]), "a young Mini lives");
    assert!(sheriff().set(Now::MiniGrown).send(KILL, 2, &[2, 1, 0]) && sheriff().set(Now::SpyDiesToSheriff).send(KILL, 2, &[2, 4, 0]));
    assert!(sheriff().set(Now::SheriffKillsNeutrals).with(|w| w.neutral = Some(3)).send(KILL, 2, &[2, 3, 0]) && !sheriff().with(|w| w.neutral = Some(3)).send(KILL, 2, &[2, 3, 0]));
    let r = round().role(Who::Sidekick, 2);
    assert!(!r.send(KILL, 2, &[2, 3, 0]) && r.set(Now::SidekickKills).send(KILL, 2, &[2, 3, 0]));
    // Revenger: his prey only, unless he has another killing role or the mode is another one
    let r = round().role(Who::Revenger, 2).with(|w| w.revenge = (3, 0));
    assert!(r.send(KILL, 2, &[2, 3, 0]) && !r.send(KILL, 2, &[2, 4, 0]) && r.send(KILL, 2, &[2, 2, 0]));
    assert!(r.with(|w| w.revenge.1 = 1).send(KILL, 2, &[2, 4, 0]));
    // marks reach any distance
    let far = || round().stand(3, FAR).stand(4, FAR);
    assert!(far().role(Who::Ninja, 1).role(Who::NinjaMarked, 3).send(KILL, 1, &[1, 3, 0]) && !far().role(Who::Ninja, 1).role(Who::NinjaMarked, 4).send(KILL, 1, &[1, 3, 0]));
    assert!(far().role(Who::Warlock, 1).role(Who::CurseVictim, 4).send(KILL, 1, &[1, 3, 0]) && !far().role(Who::Warlock, 1).role(Who::CurseVictim, 5).send(KILL, 1, &[1, 3, 0]) && !far().role(Who::Warlock, 1).role(Who::CurseVictim, 4).kill(4).send(KILL, 1, &[1, 3, 0]));
    // roles of other mods
    let theirs = |c| round().with(|w| w.companion = c);
    assert!(theirs(Some(true)).send(KILL, 2, &[2, 3, 0]) && !theirs(Some(false)).send(KILL, 1, &[1, 3, 0]) && theirs(Some(true)).send(KILL, 2, &[2, 2, 0]));
    assert!(!theirs(Some(true)).set(Now::Exile).send(KILL, 2, &[2, 3, 0]) && !theirs(Some(true)).set(Now::Intro).send(KILL, 2, &[2, 3, 0]) && !theirs(Some(true)).stand(3, FAR).send(KILL, 2, &[2, 3, 0]));
}
#[test]
fn murder_by_thief_bomb_and_bite() {
    const KILL: Rpc = Rpc::UncheckedMurderPlayer;
    // the role is gone when the kill arrives: only this victim, only once, for three seconds
    let steal = || { let mut r = round().role(Who::Thief, 2); assert!(r.send(Rpc::ThiefStealsRole, 2, &[1])); r.w.who.remove(&Who::Thief); r.stand(1, FAR) };
    let r = steal();
    assert!(!r.send(KILL, 2, &[2, 3, 0]) && r.send(KILL, 2, &[2, 1, 0]) && !r.send(KILL, 2, &[2, 1, 0]));
    assert!(steal().with(|w| w.time = 3.0).send(KILL, 2, &[2, 1, 0]) && !steal().with(|w| w.time = 3.1).send(KILL, 2, &[2, 1, 0]));
    assert!(round().role(Who::FormerThief, 2).send(KILL, 2, &[2, 3, 0]) && round().role(Who::Thief, 2).send(KILL, 2, &[2, 2, 0]));
    let r = round().role(Who::Thief, 2).with(|w| { w.fails.insert(3); });
    assert!(!r.send(Rpc::ThiefStealsRole, 2, &[3]) && !r.stand(1, FAR).send(Rpc::ThiefStealsRole, 2, &[1]));
    // bomb: the victim says so, also when the Bomber is dead or the bomb has just gone
    let bomb = |active| Some(Bomb { at: v2(3.0, 0.0), range: 1.0, active });
    let r = round().role(Who::Bomber, 6).with(|w| w.bomb = bomb(true));
    assert!(r.send(KILL, 3, &[6, 3, 0]) && !r.send(KILL, 3, &[6, 4, 0]) && !r.send(KILL, 3, &[2, 3, 0]) && !r.stand(3, v2(-0.1, 0.0)).send(KILL, 3, &[6, 3, 0]));
    assert!(!round().role(Who::Bomber, 6).with(|w| w.bomb = bomb(false)).send(KILL, 3, &[6, 3, 0]));
    let gone = |time| { let r = round().with(|w| w.time = time); { let mut p = r.past.borrow_mut(); p.bomb = Some((v2(3.0, 0.0), 1.0, 3.0)); p.bomber = Some(6); } r };
    assert!(gone(3.0).send(KILL, 3, &[6, 3, 0]) && !gone(3.1).send(KILL, 3, &[6, 3, 0]));
    // bite
    let bite = |bitten: Option<u8>| { let r = round().role(Who::Vampire, 1).stand(3, FAR); if let Some(b) = bitten { r.role(Who::Bitten, b) } else { r } };
    assert!(bite(Some(3)).send(KILL, 1, &[1, 3, 0]) && bite(None).send(KILL, 1, &[1, 3, 0]) && !bite(Some(4)).send(KILL, 1, &[1, 3, 0]), "no matter where he stands");
    assert!(bite(Some(4)).send(KILL, 3, &[1, 3, 0]) && !bite(Some(3)).send(KILL, 4, &[1, 3, 0]), "the victim itself, but not anybody");
    assert!(bite(Some(3)).with(|w| w.emergencies = 1).send(KILL, 4, &[1, 3, 0]) && bite(Some(3)).with(|w| w.bodies = vec![(6, Vector2::ZERO)]).send(KILL, 4, &[1, 3, 0]));
    assert!(!bite(Some(3)).kill(1).send(KILL, 3, &[1, 3, 0]));
    const BITE: Rpc = Rpc::VampireSetBitten;
    let r = bite(Some(3));
    assert!(r.send(BITE, 1, &[2, 0]) && !r.send(BITE, 1, &[3, 0]) && !r.send(BITE, 2, &[4, 0]) && !r.send(BITE, 1, &[6, 0]) && !r.send(BITE, 1, &[2, 1]), "8 units at most");
    assert!(r.send(BITE, 1, &[255, 255]) && r.send(BITE, 3, &[255, 255]) && !r.send(BITE, 4, &[255, 255]) && !r.send(BITE, 1, &[2, 255]) && bite(None).send(BITE, 4, &[255, 255]));
}
#[test]
fn shields_and_armor() {
    let hit = |r: &Rules<Fake>, s: u8, t: u8| r.armor(s, t) == Ok(true);
    let r = round();
    assert!(hit(&r, 1, 3) && hit(&r, 0, 3) && !hit(&r, 2, 3) && !hit(&r, 1, 6) && !hit(&r, 1, 1) && !hit(&r, 1, 9));
    assert!(!hit(&round().stand(3, v2(5.1, 0.0)), 1, 3) && hit(&round().stand(3, v2(5.0, 0.0)), 1, 3));
    assert!(!hit(&round().set(Now::Meeting), 0, 3) && !hit(&round().unset(Now::Playing), 0, 3));
    // the killer died a moment ago
    let r = round().kill(1).with(|w| w.time = 10.0);
    assert!(!hit(&r, 1, 3));
    r.past.borrow_mut().died.push((1, 9.0));
    assert!(hit(&r, 1, 3) && !hit(&r.with(|w| w.time = 10.1), 1, 3));
    let theirs = |c| round().with(|w| w.companion = Some(c)).stand(3, v2(7.0, 0.0));
    assert!(hit(&theirs(true), 2, 3) && !hit(&theirs(true).stand(3, v2(7.1, 0.0)), 2, 3) && !hit(&theirs(false), 1, 2) && hit(&theirs(true), 2, 2) && !hit(&theirs(true).set(Now::Exile), 2, 3));
    // own armor: a failed shot of the Sheriff or the Thief, with a wrong victim near
    let alone = |r: Rules<Fake>| [0, 3, 4, 5].into_iter().fold(r, |r, p| r.stand(p, FAR));
    assert!(hit(&round().role(Who::Sheriff, 2), 2, 2) && !hit(&alone(round().role(Who::Sheriff, 2)), 2, 2), "only the impostor near: that is no failure");
    assert!(hit(&round().role(Who::Thief, 2).with(|w| { w.fails.insert(3); }), 2, 2) && !hit(&round().role(Who::Thief, 2), 2, 2) && !hit(&round(), 2, 2));
    // bomb and marks
    let bomb = Some(Bomb { at: v2(3.0, 0.0), range: 1.0, active: true });
    let r = round().role(Who::Bomber, 6).with(|w| w.bomb = bomb);
    assert!(hit(&r, 6, 3) && hit(&r, 3, 3) && !hit(&r, 2, 3) && !hit(&r.stand(3, v2(-0.1, 0.0)), 6, 3));
    let far = || round().stand(3, FAR).stand(4, FAR);
    assert!(hit(&far().role(Who::Vampire, 1).role(Who::Bitten, 3), 1, 3) && hit(&far().role(Who::Ninja, 1).role(Who::NinjaMarked, 3), 1, 3) && hit(&far().role(Who::Warlock, 1).role(Who::CurseVictim, 4), 1, 3) && !hit(&far(), 1, 3));
    // the messages
    let r = round().role(Who::Shielded, 3).role(Who::TimeMaster, 4).role(Who::Armored, 5);
    for call in [Rpc::ShieldedMurderAttempt, Rpc::BreakArmor] { assert!(r.exact(call.0 as u8, 1, &[]) && !r.send(call, 2, &[]) && r.send(call, 0, &[])); }
    assert!(!r.send(Rpc::TimeMasterRewindTime, 1, &[]) && !r.send(Rpc::TimeMasterRewindTime, 0, &[]));
    let r = r.set(Now::TimeShield).set(Now::ArmorBroken);
    assert!(r.send(Rpc::TimeMasterRewindTime, 1, &[]) && !r.send(Rpc::TimeMasterRewindTime, 2, &[]) && !r.send(Rpc::BreakArmor, 0, &[]));
    assert!(!round().send(Rpc::ShieldedMurderAttempt, 0, &[]) && !round().send(Rpc::BreakArmor, 0, &[]), "nobody wears one");
    let r = round().role(Who::Shielded, 3).set(Now::Meeting).with(|w| w.mixer = Some(2));
    assert!(r.send(Rpc::ShieldedMurderAttempt, 1, &[]) && r.send(Rpc::ShieldedMurderAttempt, 2, &[]) && !r.send(Rpc::ShieldedMurderAttempt, 4, &[]));
    assert!(round().exact(245, 1, &[0, 3]) && round().exact(240, 1, &[245, 0, 3]) && !round().raw(245, 1, &[1, 3]) && !round().raw(245, 2, &[0, 3]));
}
#[test]
fn guessing() {
    const SHOOT: Rpc = Rpc::GuesserShoot;
    let meeting = || round().set(Now::Meeting).set(Now::Voting).set(Now::GuessKillsThroughShield).with(|w| { w.shots = 1; w.guess = Some((3, false)); });
    let hit = [1, 3, 3, 4];
    assert!(meeting().exact(SHOOT.0 as u8, 1, &hit));
    assert!(!meeting().send(SHOOT, 1, &[1, 1, 3, 4]) && meeting().with(|w| w.guess = Some((1, false))).send(SHOOT, 1, &[1, 1, 3, 4]), "a miss kills the guesser");
    // the correction by the other mod may say either of the two
    let fixed = || meeting().with(|w| w.guess = Some((3, true)));
    assert!(fixed().send(SHOOT, 1, &[1, 1, 3, 4]) && !fixed().send(SHOOT, 1, &[1, 2, 3, 4]));
    for (r, b) in [(meeting(), [1, 6, 6, 4]), (meeting(), [1, 1, 1, 4]), (meeting(), [2, 3, 3, 4]), (meeting().with(|w| w.shots = 0), hit), (meeting().with(|w| w.guess = None), hit), (meeting().unset(Now::Voting), hit), (meeting().unset(Now::Meeting), hit)] { assert!(!r.send(SHOOT, 1, &b)); }
    assert!(!meeting().send(SHOOT, 2, &[2, 3, 3, 4]) && !meeting().send(SHOOT, 0, &hit), "not a guesser, not for somebody else");
    let r = meeting().unset(Now::GuessKillsThroughShield).role(Who::Shielded, 3);
    assert!(!r.send(SHOOT, 1, &hit) && r.role(Who::Shielded, 4).send(SHOOT, 1, &hit));
    let r = meeting();
    r.past.borrow_mut().shot.push(1);
    assert!(!r.send(SHOOT, 1, &hit) && r.set(Now::GuessOften).send(SHOOT, 1, &hit));
}
#[test]
fn ghost_info() {
    let send = |r: &Rules<Fake>, s: u8, b: &[u8]| r.send(Rpc::ShareGhostInfo, s, b);
    let marks = |r: Rules<Fake>| r.role(Who::BountyHunter, 2).role(Who::Ninja, 2).role(Who::Warlock, 2).role(Who::Medium, 2).role(Who::Medic, 2).role(Who::Vampire, 2).role(Who::Arsonist, 2);
    let r = marks(round());
    for b in [&[2, 1][..], &[2, 2, 3], &[2, 3, 3], &[2, 3, 255], &[2, 4, 3], &[2, 5, 255], &[2, 6, 2, b'h', b'i'], &[2, 7], &[2, 8, 1, b'x'], &[2, 9, 200], &[2, 10, 6, 9, 2]] {
        assert!(send(&r, 2, b), "{b:?}");
        assert!(!send(&r, 3, b) && !send(&r, 2, &cat(b, &[0])), "{b:?}");
        let mut other = b.to_vec();
        other[0] = 3;
        assert!(!send(&r, 2, &other) && (matches!(b[1], 1 | 7) || !send(&r, 3, &other)), "{other:?}");
    }
    for b in [&[2, 0][..], &[2, 2, 6], &[2, 3, 6], &[2, 11], &[2, 6, 3, b'h', b'i'], &[2, 6, 1, 0xFF], &[2, 10, 3, 0, 2], &[2, 10, 6, 10, 2], &[2, 10, 6, 0, 3], &[2, 10, 9, 0, 2], &[2]] { assert!(!send(&r, 2, b), "{b:?}"); }
    let long = cat(&[2, 6, 0x81, 4], &[b'x'; 513]);
    let most = cat(&[2, 6, 0x80, 4], &[b'x'; 512]);
    assert!(!send(&r, 2, &long) && send(&r, 2, &most));
    assert!(send(&r, 0, &[0, 10, 6, 0, 3]), "the host knows who killed whom");
    let r = r.with(|w| w.on = [(On::Handcuffed, 2), (On::Doused, 3)].into());
    assert!(send(&r, 2, &[2, 0]) && !send(&r, 2, &[2, 2, 3]));
}
#[test]
fn hide_and_prop() {
    let hide = || round().set(Now::HideNSeek);
    let sec = |v: f32| v.to_le_bytes();
    assert!(hide().exact(Rpc::HuntedShield.0 as u8, 3, &[3]) && !hide().send(Rpc::HuntedShield, 1, &[1]) && !hide().send(Rpc::HuntedShield, 3, &[4]) && !round().send(Rpc::HuntedShield, 3, &[3]));
    assert!(hide().send(Rpc::HuntedRewindTime, 1, &[3]) && !hide().send(Rpc::HuntedRewindTime, 3, &[4]) && !hide().send(Rpc::HuntedRewindTime, 1, &[6]));
    assert!(hide().send(Rpc::ShareTimer, 1, &sec(7.5)) && !hide().send(Rpc::ShareTimer, 1, &sec(7.0)) && !hide().send(Rpc::ShareTimer, 3, &sec(7.5)));
    let prop = || round().set(Now::PropHunt);
    let r = prop();
    assert!(r.send(Rpc::PropHuntStartTimer, 1, &[1]) && !r.send(Rpc::PropHuntStartTimer, 1, &[1]) && r.send(Rpc::PropHuntStartTimer, 0, &[0]) && !r.send(Rpc::PropHuntStartTimer, 1, &[0]), "each phase once");
    assert!(!prop().send(Rpc::PropHuntStartTimer, 3, &[0]) && !prop().send(Rpc::PropHuntStartTimer, 1, &[2]) && !prop().set(Now::PropTimer).send(Rpc::PropHuntStartTimer, 1, &[0]));
    assert!(!prop().set(Now::BlackoutRuns).send(Rpc::PropHuntStartTimer, 1, &[1]) && prop().set(Now::BlackoutRuns).send(Rpc::PropHuntStartTimer, 1, &[0]));
    let dress = |id: u8, name: &str, x: f32| [&[id, name.len() as u8][..], name.as_bytes(), &sec(x)].concat();
    assert!(prop().exact(Rpc::SetProp.0 as u8, 3, &dress(3, "box", 1.0)) && !prop().send(Rpc::SetProp, 3, &dress(3, "", 1.0)) && !prop().send(Rpc::SetProp, 3, &dress(3, "box", 1000.0)) && !prop().send(Rpc::SetProp, 1, &dress(1, "box", 1.0)));
    let r = prop().set(Now::PropInvisible).set(Now::PropSpeed);
    assert!(r.send(Rpc::PropHuntSetInvis, 3, &[3]) && r.send(Rpc::PropHuntSetSpeedboost, 3, &[3]) && r.send(Rpc::SetRevealed, 1, &[3]) && !r.send(Rpc::SetRevealed, 3, &[4]) && !r.send(Rpc::SetRevealed, 1, &[1]));
    let r = r.with(|w| w.on = [(On::Invisible, 3), (On::Speedy, 3), (On::Revealed, 3)].into());
    assert!(!r.send(Rpc::PropHuntSetInvis, 3, &[3]) && !r.send(Rpc::PropHuntSetSpeedboost, 3, &[3]) && !r.send(Rpc::SetRevealed, 1, &[3]));
    assert!(!prop().send(Rpc::PropHuntSetInvis, 3, &[3]) && !prop().send(Rpc::PropHuntSetSpeedboost, 3, &[3]));
    let kick = |t: u8, d: f32| cat(&[3, t], &sec(d));
    let r = round().set(Now::Event);
    assert!(r.send(Rpc::EventKick, 3, &kick(4, 2.5)) && !r.send(Rpc::EventKick, 3, &kick(4, 2.6)) && !r.send(Rpc::EventKick, 3, &kick(4, 0.9)) && !r.send(Rpc::EventKick, 3, &kick(6, 2.0)) && !round().send(Rpc::EventKick, 3, &kick(4, 2.0)));
}
#[test]
fn own_messages() {
    let r = round().role(Who::Mayor, 2).role(Who::Trapper, 2).role(Who::Medic, 2).role(Who::Bomber, 2);
    let stats = [240, 238, 5, 1, 2, 3];
    // from everybody, or from the one it belongs to (s), and from the host unless it is a personal one
    for (s, b) in [(3u8, &[225, 0, 100][..]), (0, &[226, 0, 3, 1, b'x']), (3, &[227, 0, 4]), (3, &[227, 1, 4, 1]), (3, &[228, 0, 2]), (5, &[228, 1]), (0, &[229, 0, 9]), (3, &[229, 1, 9]), (5, &[232, 0]), (3, &[235, 0, 1, b'x', 255]),
        (3, &[235, 1, 8, 1]), (3, &[236]), (0, &[237]), (3, &[238, 0]), (3, &[239, 3]), (0, &[241, 0, 2, 3, 4]), (0, &[241, 1, 3]), (0, &[241, 2]), (0, &[242, 0, 0]), (0, &[242, 1]), (0, &[243, 1, 3]), (0, &[244, 1]), (3, &[247, 3]),
        (2, &[248, 1]), (2, &[249]), (2, &[252]), (3, &[253, 1, 9, 0, 103])] { assert!(r.exact(240, s, b), "{b:?}"); }
    for (s, b) in [(3u8, &[225, 1, 5][..]), (3, &[225, 0, 101]), (3, &[226, 0, 3, 1, b'x']), (0, &[226, 0, 4, 0]), (3, &[227, 2, 4]), (3, &[227, 0, 9]), (3, &[227, 1, 4, 2]), (3, &[228, 0, 3]), (3, &[228, 1]), (0, &[228, 1]), (3, &[229, 0, 9]),
        (3, &[232, 0]), (5, &[232, 1]), (3, &[235, 0, 0, 9]), (3, &[235, 1, 9, 1]), (3, &[235, 1, 0, 1]), (3, &[235, 2]), (3, &[237]), (3, &stats[1..]), (0, &[238, 6]), (3, &[239, 5]), (0, &[239, 6]), (3, &[241, 2]), (0, &[241, 3]), (0, &[241, 0, 2, 3, 3]),
        (0, &[241, 1, 9]), (3, &[242, 1]), (0, &[242, 2]), (3, &[243, 0]), (3, &[244, 1]), (0, &[244, 2]), (3, &[247, 4]), (3, &[248, 1]), (3, &[249]), (3, &[252]), (3, &[253, 1, 9, 0, 102]), (0, &[231]), (0, &[240, 236]), (0, &[])] { assert!(!r.raw(240, s, b), "{b:?} from {s}"); }
    assert!(r.raw(240, 0, &stats[1..]) && r.raw(240, 0, &[239, 0]) && r.raw(240, 0, &[238, 3]));
    assert!(r.raw(249, 2, &[]) && r.raw(252, 0, &[]) && !r.raw(249, 3, &[]), "the same on its own number");
    let clicks = [255, 1, 3, 4, 1, 2, 3, 0x80, 1];
    assert!(r.raw(240, 3, &clicks) && r.raw(240, 3, &cat(&clicks, &[9])) && !r.raw(240, 3, &cat(&clicks, &[9, 9])) && !r.raw(240, 3, &clicks[..8]), "one more number may follow");
    assert!(!r.raw(240, 3, &[255, 0x81, 4]), "513 of them");
    assert_eq!(r.uts(231, 0, &mut Payload::new(&[])), Err(UNCHECKED));
    for m in (225..=229).chain([232]).chain(234..=239).chain(241..=249).chain(252..=255) { assert_ne!(r.uts(m, 0, &mut Payload::new(&[])), Err(UNCHECKED), "{m}"); }
    let point = |x: f32| cat(&x.to_le_bytes(), &1f32.to_le_bytes());
    let m = round().role(Who::Mayor, 2).set(Now::Meeting);
    assert!(m.raw(254, 3, &point(999.0)) && !m.raw(254, 3, &point(1000.0)) && !m.raw(254, 6, &point(1.0)) && !r.raw(254, 3, &point(1.0)));
    for (t, ok) in [(255, true), (253, true), (4, true), (6, false), (254, false)] { assert_eq!(m.raw(240, 2, &[234, t]), ok); }
    assert!(!m.raw(240, 3, &[234, 4]) && !r.raw(240, 2, &[234, 4]));
}
#[test]
fn exchange_of_looks() {
    let r = || round().role(Who::Trickster, 2).with(|w| w.mixup = Some((10.0, 30.0)));
    let swap = |pairs: &[u8], sec: f32| [&[pairs.len() as u8 / 2][..], pairs, &sec.to_le_bytes()].concat();
    let good = swap(&[1, 2, 2, 3, 3, 1], 10.0);
    assert!(r().exact(246, 2, &good) && r().raw(240, 2, &cat(&[246], &good)) && r().raw(246, 0, &good));
    for b in [swap(&[1, 1, 2, 3], 10.0), swap(&[1, 2, 1, 2], 10.0), swap(&[1, 2, 2, 3], 10.0), swap(&[1, 6, 6, 1], 10.0), swap(&[], 10.0), swap(&[1, 2, 2, 1], 10.02), swap(&[1, 2, 2, 1], 0.0), swap(&[1, 2, 2, 1], f32::NAN)] { assert!(!r().raw(246, 2, &b), "{b:?}"); }
    assert!(!r().raw(246, 3, &good) && !r().set(Now::Meeting).raw(246, 2, &good) && !r().with(|w| w.mixup = None).raw(246, 2, &good) && !r().kill(2).raw(246, 2, &good));
    assert!(!r().with(|w| w.mixup = Some((31.0, 30.0))).raw(246, 2, &swap(&[1, 2, 2, 1], 31.0)));
    // duration and cooldown have to pass, half a second is given
    let r = r();
    assert!(r.raw(246, 2, &good));
    let r = r.with(|w| w.time = 39.4);
    assert!(!r.raw(246, 2, &good) && r.raw(246, 0, &good), "each sender for himself");
    assert!(r.with(|w| w.time = 39.5).raw(246, 2, &good));
}
