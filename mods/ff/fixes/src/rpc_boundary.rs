//! Every message of The Other Roles and of this mod passes `rpc_rules` before anybody reads it. A refused one disappears.
use crate::companion_roles;
use crate::rpc_rules::{self, Bomb, Now, On, Past, Rules, Trap, Who, World};
use ff_base::{opt, payload::Payload};
use ff_base::prelude::*;
use tor::{Armored, Arsonist, Bloody, Bomber, BountyHunter, Camouflager, Cleaner, CustomOption, CustomOptionHolder, Eraser, EventUtility, HandleGuesser, Helpers, HideNSeek, Hunter, Jackal, Medic, Medium, Mini,
    Morphling, Ninja, PropHunt, Pursuer, RPCProcedure, RoleDraft, RoleInfo, SecurityGuard, Shifter, Sidekick, Spy, Swapper, TheOtherRoles_Deputy as Deputy, TheOtherRoles_Detective as Detective,
    TheOtherRoles_Engineer as Engineer, TheOtherRoles_Janitor as Janitor, TheOtherRoles_Mayor as Mayor, TheOtherRoles_Portalmaker as Portalmaker, TheOtherRoles_Sheriff as Sheriff, Thief, TimeMaster,
    Tracker, Trapper, Trickster, Vampire, Vulture, Warlock, Witch, Yoyo};

pub struct Game;
fn first_role(p: PlayerControl) -> RoleInfo { RoleInfo::getRoleInfoForPlayer(p, false).to_vec().into_iter().next().unwrap_or(RoleInfo::NULL) }
fn listed(id: u8, l: tor::List_PlayerControl) -> bool { l.to_vec().into_iter().any(|p| p.alive() && p.PlayerId() == id) }
fn timed(id: u8, d: tor::Dict_u8_f32) -> bool { !d.is_null() && d.has(&id) }
impl World for Game {
    type P = PlayerControl;
    fn now(&self, what: Now) -> bool {
        match what {
            Now::Playing => now::started(),
            Now::Meeting => now::meeting(),
            Now::Exile => now::exile(),
            Now::Intro => IntroCutscene::Instance().alive(),
            Now::HideNSeek => HideNSeek::isHideNSeekGM(),
            Now::PropHunt => PropHunt::isPropHuntGM(),
            Now::Event => EventUtility::isEnabled(),
            Now::AnyoneStopsStart => CustomOptionHolder::anyPlayerCanStopStart().getBool(),
            Now::ArmorBroken => Armored::isBrokenArmor(),
            Now::BlackoutRuns => PropHunt::blackOutTimer() > 0.0,
            Now::BombExists => !Bomber::bomb().is_null(),
            Now::DeputyPromotes => Deputy::promotesToSheriff() > 0,
            Now::Garlics => Vampire::garlicsActive(),
            Now::GuessKillsThroughShield => HandleGuesser::killsThroughShield(),
            Now::GuessOften => HandleGuesser::hasMultipleShotsPerMeeting(),
            Now::HandcuffsLeft => Deputy::remainingHandcuffs() > 0.0,
            Now::JackalRecruits => Jackal::canCreateSidekick(),
            Now::MarkSet => !Yoyo::markedLocation().is_null(),
            Now::MiniGrown => Mini::isGrownUp(),
            Now::RemoteMeeting => Mayor::meetingButton() && Mayor::remoteMeetingsLeft() > 0,
            Now::PropInvisible => PropHunt::enableInvis(),
            Now::PropSpeed => PropHunt::enableSpeedboost(),
            Now::PropTimer => PropHunt::timerRunning(),
            Now::RepairLeft => Engineer::remainingFixes() > 0,
            Now::ShieldGiven => Medic::usedShield(),
            Now::SheriffKillsNeutrals => Sheriff::canKillNeutrals(),
            Now::SidekickKills => Sidekick::canKill(),
            Now::SidekickPromotes => Sidekick::promotesToJackal(),
            Now::SpyDiesToSheriff => Sheriff::spyCanDieToSheriff(),
            Now::TimeShield => TimeMaster::shieldActive(),
            Now::TrackerUsed => Tracker::usedTracker(),
            Now::Voting => matches!(MeetingHud::Instance().state(), MeetingHud_VoteStates::Voted | MeetingHud_VoteStates::NotVoted | MeetingHud_VoteStates::Discussion),
        }
    }
    fn who(&self, role: Who) -> Option<PlayerControl> {
        match role {
            Who::Armored => Armored::armored(),
            Who::Arsonist => Arsonist::arsonist(),
            Who::Bitten => Vampire::bitten(),
            Who::Bomber => Bomber::bomber(),
            Who::BountyHunter => BountyHunter::bountyHunter(),
            Who::Camouflager => Camouflager::camouflager(),
            Who::Cleaner => Cleaner::cleaner(),
            Who::CurseVictim => Warlock::curseVictim(),
            Who::Deputy => Deputy::deputy(),
            Who::Detective => Detective::detective(),
            Who::Engineer => Engineer::engineer(),
            Who::Eraser => Eraser::eraser(),
            Who::FormerDeputy => Sheriff::formerDeputy(),
            Who::FormerThief => Thief::formerThief(),
            Who::Jackal => Jackal::jackal(),
            Who::Janitor => Janitor::janitor(),
            Who::Mayor => Mayor::mayor(),
            Who::Medic => Medic::medic(),
            Who::Medium => Medium::medium(),
            Who::Mini => Mini::mini(),
            Who::Morphling => Morphling::morphling(),
            Who::Ninja => Ninja::ninja(),
            Who::NinjaMarked => Ninja::ninjaMarked(),
            Who::Portalmaker => Portalmaker::portalmaker(),
            Who::Pursuer => Pursuer::pursuer(),
            Who::Revenger => return ports::revenger().0.and_then(now::player),
            Who::SecurityGuard => SecurityGuard::securityGuard(),
            Who::Sheriff => Sheriff::sheriff(),
            Who::Shielded => Medic::shielded(),
            Who::Shifter => Shifter::shifter(),
            Who::Sidekick => Sidekick::sidekick(),
            Who::Spy => Spy::spy(),
            Who::Swapper => Swapper::swapper(),
            Who::Thief => Thief::thief(),
            Who::TimeMaster => TimeMaster::timeMaster(),
            Who::Tracker => Tracker::tracker(),
            Who::Trapper => Trapper::trapper(),
            Who::Trickster => Trickster::trickster(),
            Who::Vampire => Vampire::vampire(),
            Who::Vulture => Vulture::vulture(),
            Who::Warlock => Warlock::warlock(),
            Who::Witch => Witch::witch(),
            Who::Yoyo => Yoyo::yoyo(),
        }.live()
    }
    fn on(&self, list: On, id: u8) -> bool {
        match list {
            On::Bloody => listed(id, Bloody::bloody()),
            On::Doused => listed(id, Arsonist::dousedPlayers()),
            On::Erased => listed(id, Eraser::futureErased()),
            On::Handcuffed => Deputy::handcuffedPlayers().contains(&id),
            On::Invisible => timed(id, PropHunt::invisPlayers()),
            On::Revealed => timed(id, PropHunt::isCurrentlyRevealed()),
            On::Speedy => timed(id, PropHunt::speedboostActive()),
            On::Spelled => listed(id, Witch::futureSpelled()),
        }
    }
    fn time(&self) -> f32 { engine::time() }

    fn players(&self) -> Vec<PlayerControl> { now::players() }
    fn player(&self, id: u8) -> Option<PlayerControl> { now::player(id) }
    fn id(&self, p: PlayerControl) -> u8 { p.PlayerId() }
    fn name(&self, p: PlayerControl) -> String { people::name(p) }
    fn note(&self, line: String) { rlog!("{line}") }
    fn client(&self, p: PlayerControl) -> i32 { p.OwnerId() }
    fn host(&self, p: PlayerControl) -> bool { net::is_host(p) }
    fn known(&self, p: PlayerControl) -> bool { now::data(p).is_some() }
    fn alive(&self, p: PlayerControl) -> bool { net::alive(p) }
    fn impostor(&self, p: PlayerControl) -> Option<bool> { Some(now::data(p)?.Role().live()?.IsImpostor()) }
    fn at(&self, p: PlayerControl) -> Vector2 { p.GetTruePosition() }
    fn emergencies(&self, p: PlayerControl) -> i32 { p.RemainingEmergencies() }
    fn neutral(&self, p: PlayerControl) -> bool { Helpers::isNeutral(p) }
    fn can_vent(&self, p: PlayerControl) -> bool { Helpers::roleCanUseVents(p) }
    fn author(&self, p: PlayerControl) -> bool { people::is_author(p) }
    fn thief_fails(&self, victim: PlayerControl, thief: PlayerControl) -> bool { Thief::isFailedThiefKill(victim, thief, &first_role(victim)) }
    fn mixer(&self, p: PlayerControl) -> bool { companion_roles::mixer(p) }

    fn companion(&self, source: PlayerControl, target: PlayerControl) -> Option<bool> { companion_roles::attack(source, target) }
    fn guess(&self, killer: u8, target: u8, role: u8) -> Option<(u8, bool)> { companion_roles::guess(killer, target, role) }
    fn guesser(&self, id: u8) -> bool { HandleGuesser::isGuesser(id) }
    fn shots_left(&self, id: u8) -> i32 { HandleGuesser::remainingShots(id, false) }
    fn revenge(&self) -> (u8, i32) { let (_, prey, mode) = ports::revenger(); (prey, mode) }
    fn revenger_message(&self, sender: PlayerControl, d: &mut Payload) -> bool { ports::revenger_message_ok(sender, d) }

    fn bodies(&self) -> Vec<(u8, Vector2)> { UObject::find_all::<DeadBody>(false).iter().filter(|b| b.alive()).map(|b| (b.ParentId(), b.TruePosition())).collect() }
    fn vent(&self, id: u32) -> bool { ShipStatus::Instance().live().is_some_and(|s| s.AllVents().iter().any(|v| v.alive() && v.Id() as i64 == id as i64)) }
    fn room(&self, id: u8) -> bool { SystemTypes(id).name().is_some() }
    fn bomb(&self) -> Option<Bomb> {
        let b = Bomber::bomb().some()?.bomb().live()?;
        Some(Bomb { at: b.transform().position().xy(), range: Bomber::destructionRange(), active: Bomber::isActive() })
    }
    fn trap(&self, id: u8, visitor: u8) -> Option<Trap> {
        let t = tor::Trap::traps().to_vec().into_iter().find(|t| t.instanceId() == id as i32)?;
        let caught = t.trappedPlayer();
        Some(Trap { at: t.trap().live()?.transform().position().xy(), triggerable: t.triggerable(), caught: caught.is_null() || caught.contains(&visitor) })
    }
    fn role(&self, id: u8, modifier: bool) -> Option<bool> {
        RoleInfo::allRoleInfos().to_vec().into_iter().find(|r| !r.is_null() && r.roleId().0 as u8 == id && r.isModifier() == modifier).map(|r| r.isImpostor())
    }
    fn drafting(&self) -> Option<u8> { let order = RoleDraft::pickOrder(); if order.len() > 0 { Some(order.get(0)) } else { None } }
    fn drafted(&self, role: u8) -> bool { RoleDraft::alreadyPicked().contains(&role) }
    fn punishments(&self) -> [f32; 3] { [Hunter::lightPunish(), Hunter::AdminPunish(), Hunter::ArrowPunish()] }
    fn mixup(&self) -> Option<(f32, f32)> {
        let on = opt::by_id(1300)?.bool() && ports::everyone_has_mod() && !ports::mixup_active() && Camouflager::camouflageTimer() <= 0.0 && Trickster::lightsOutTimer() <= 0.0;
        if on { Some((opt::by_id(1302)?.num(), opt::by_id(1301)?.num())) } else { None }
    }
}

struct Gate { rules: Rules<Game>, ours: Cell<bool>, next_log: Cell<f32> }
static GATE: MainCell<Gate> = MainCell::new(Gate { rules: Rules { w: Game, past: RefCell::new(Past::NONE) }, ours: Cell::new(false), next_log: Cell::new(0.0) });

/// A shield or an armor of `target` may just have been hit by `sender`.
fn armor_attempt(sender: PlayerControl, target: u8) -> bool { sender.alive() && GATE.rules.armor(sender, target) == Ok(true) }
provide! { armor_attempt = armor_attempt; }

/// For `main`, after every package has registered its messages: a module without a rule would never be heard by anybody.
pub fn warn_unchecked_modules() {
    for m in rpc::modules() {
        if guard(|| GATE.rules.uts(m, PlayerControl::NULL, &mut Payload::new(&[]))) == Ok(Err(rpc_rules::UNCHECKED)) {
            warning!("[Audit A] module {m} on channel 240 has no check in ValidateUts, every receiver drops its messages.");
        }
    }
}

fn let_in(sender: PlayerControl, call: u8, reader: MessageReader) -> bool {
    sender.alive() && now::client().is_some() && Payload::peek(reader).is_ok_and(|mut d| GATE.rules.accept(call, sender, &mut d))
}
/// The log names the sender only after the round: who has sent it often gives away a role.
#[cold]
fn refused(sender: PlayerControl, call: u8, reader: MessageReader) {
    let t = engine::unscaled_time();
    if t < GATE.next_log.get() { return; }
    GATE.next_log.set(t + 2.0);
    let kind = || { let mut d = Payload::peek(reader).ok()?; d.byte().ok()?; tor::RPCProcedure_GhostInfoTypes(d.byte().ok()? as i32).name() };
    let what = rpc_rules::name(call).map(|n| format!(" ({n}{})", if call as i32 == tor::CustomRPC::ShareGhostInfo.0 { kind().map(|k| format!(" {k}")).unwrap_or_default() } else { String::new() }));
    warning!("[Audit A] RPC {call} verworfen.");
    rlog!("[Audit A] RPC {call}{} von Spieler {} verworfen.", what.unwrap_or_default(), if sender.is_null() { String::new() } else { sender.PlayerId().to_string() });
}
// The reader stays where it is. Skipping does not stop the postfixes (TOR reads its messages in one), so the call id becomes
// 0, which nobody knows.
patch! { RECEIVE = PlayerControl::M_HandleRpc, (this: PlayerControl, call_id: u8, reader: MessageReader);
    prefix @MAX {
        if call_id == 230 { companion_roles::observe(this, reader); }
        let ours = rpc_rules::ours(call_id);
        GATE.ours.set(ours);
        if !ours || guard(|| let_in(this, call_id, reader)).unwrap_or(false) { return Run; }
        let refused_call = std::mem::replace(&mut call_id, 0);
        let _ = guard(|| refused(this, refused_call, reader));
        Skip
    }
}
// the last net for what the receivers of the .NET mods throw
patch_tor! { RECEIVE_NET = "PlayerControl|HandleRpc", (this: PlayerControl, call_id: u8, reader: MessageReader);
    finalizer |e| {
        let (Some(e), true) = (e, GATE.ours.get()) else { return false };
        warning!("[Audit A] RPC-Verarbeitung begrenzt: {e}");
        true
    }
}

patch_tor! { SHOT = RPCProcedure::M_guesserShoot, (killer: u8, dying: u8, target: u8, role: u8); state (alive: bool);
    prefix @MAX { companion_roles::prepare_shot(killer, &mut dying, target, role); alive = now::player(dying).is_some_and(net::alive); Run }
    postfix { if alive && !now::player(dying).is_some_and(net::alive) { GATE.rules.past.borrow_mut().shot.push(killer); } }
}
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); prefix { GATE.rules.past.borrow_mut().shot.clear(); Run } }
patch! { MEETING_ENDS = MeetingHud::M_Close, (this: MeetingHud); postfix { companion_roles::clear(); } }
fn clear() { companion_roles::clear(); *GATE.rules.past.borrow_mut() = Past::NONE; }
patch_tor! { RESET = RPCProcedure::M_resetVariables, (); postfix { clear(); } }
patch! { JOIN = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { clear(); } }

/// The victims' own messages may arrive when the bomb is already gone.
pub fn bomb_goes_off(at: Vector2) {
    let mut past = GATE.rules.past.borrow_mut();
    past.bomb = Some((at, Bomber::destructionRange(), engine::time() + 3.0));
    past.bomber = Bomber::bomber().live();
}
patch! { MURDER = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, flags: MurderResultFlags); state (alive: bool);
    prefix @MAX { alive = net::alive(target); Run }
    postfix {
        if alive && now::dead(target) {
            let (id, time) = (target.PlayerId(), engine::time());
            let mut past = GATE.rules.past.borrow_mut();
            past.died.retain(|d| d.0 != id);
            past.died.push((id, time));
        }
    }
}

// a guest never sends options, not even through TOR's own functions
patch_tor! { SEND_ALL = CustomOption::M_ShareOptionSelections, (); prefix @MAX { if now::am_host() { Run } else { Skip } } }
patch_tor! { SEND_ONE = CustomOption::M_ShareOptionChange, (id: u32); prefix @MAX { if now::am_host() { Run } else { Skip } } }

il2::on_test! {
    // yoyo_blink <who>: he becomes the Yo-Yo and blinks, without a mark and with one
    "yoyo_blink" => |a| {
        let Some(p) = a.first().and_then(|n| n.parse().ok()).and_then(now::player) else { return "no player".into() };
        Yoyo::set_yoyo(p);
        let at = p.GetTruePosition();
        let message = [&[255u8, 8][..], &at.x.to_le_bytes(), &at.y.to_le_bytes()].concat();
        let ask = || GATE.rules.accept(tor::CustomRPC::YoyoBlink.0 as u8, p, &mut Payload::new(&message));
        let without = ask();
        il2::thunk!("call|TheOtherRoles.Yoyo|markLocation|UnityEngine.Vector3" => (), Vector3::new(at.x, at.y, 0.0) => Vector3);
        format!("without {without} with {}", ask())
    };
}
