//! ChaosMode.cs: after a meeting the host deals the roles (and, if wanted, the modifiers) of the living anew.
use crate::options::*;
use crate::prelude::*;
use crate::{chance, handshake, history, sounds};
use il2::host::Thunk;
use tor::*;
use tor::{TheOtherRoles_Deputy as Deputy, TheOtherRoles_Detective as Detective, TheOtherRoles_Engineer as Engineer, TheOtherRoles_Godfather as Godfather, TheOtherRoles_Janitor as Janitor, TheOtherRoles_Lighter as Lighter, TheOtherRoles_Mafioso as Mafioso, TheOtherRoles_Portalmaker as Portalmaker, TheOtherRoles_Sheriff as Sheriff};

pub const RPC_REASSIGN: u8 = 201;
pub const RPC_MODIFIER_CLEAR: u8 = 202;
/// Messages of The Other Roles that the host sends here.
const TOR_SET_ROLE: u8 = 104;
const TOR_SET_MODIFIER: u8 = 105;
const TOR_ERASE_ROLES: u8 = 139;
const NONE_ROLE: u8 = 255;

struct State {
    processed: Cell<bool>,
    /// Airship: the controller still runs when its method returns, so the reroll waits (exiled, give up at).
    airship: RefCell<Option<(Gc<NetworkedPlayerInfo>, f32)>>,
    /// The line about new modifiers comes when the messages that follow the removal have arrived (when, what there was).
    modifiers_at: RefCell<Option<(f32, String)>>,
}
static S: MainCell<State> = MainCell::new(State { processed: Cell::new(false), airship: RefCell::new(None), modifiers_at: RefCell::new(None) });

pub fn reset() {
    *S.airship.borrow_mut() = None;
    S.processed.set(false);
    history::clear();
}
fn meeting_ended() {
    if !now::am_host() || S.processed.replace(true) { return; }
    reroll_roles();
}
fn enabled() -> bool { CHAOS.created() && CHAOS.sel() == 1 }
fn only_in_play() -> bool { CHAOS_POOL.created() && CHAOS_POOL.sel() == 1 }
fn alive(p: PlayerControl) -> bool { now::data(p).is_some_and(|d| !d.Disconnected() && !d.IsDead() && d.Role().live().is_some()) }
fn impostor(p: PlayerControl) -> bool { now::data(p).is_some_and(|d| d.Role().live().is_some_and(|r| r.IsImpostor())) }
fn is(a: PlayerControl, b: PlayerControl) -> bool { a.alive() && b.alive() && a.same(b) }
fn erased() -> Vec<u8> { Eraser::alreadyErased().some().map_or_else(Vec::new, |l| l.to_vec()) }

// ---------------------------------------------------------------------------------------------- Unknown's Collection

static UC_CLAIMED: Thunk = Thunk::new("call|UnknownsCollection.UCPromotion|IsClaimed|byte");
static UC_HUNTER: Thunk = Thunk::new("sget|UnknownsCollection.Hunter|hunter");
/// Got a role of the Collection or of Halloween (in Rust or in C#): such players are not rerolled.
fn has_uc_role(p: PlayerControl) -> bool {
    let id = p.PlayerId();
    if common::collection::here() {
        return common::collection::claimed(id) || common::collection::holder("hunter").is_some_and(|h| is(h, p));
    }
    let claimed = guard(|| UC_CLAIMED.get()).is_ok() && thunk!("call|UnknownsCollection.UCPromotion|IsClaimed|byte" => bool, id => u8);
    claimed || guard(|| UC_HUNTER.get()).is_ok() && is(thunk!("sget|UnknownsCollection.Hunter|hunter" => PlayerControl), p)
}

fn protected(p: PlayerControl) -> bool {
    if !p.alive() { return false; }
    if [Godfather::godfather(), Mafioso::mafioso(), Janitor::janitor(), Deputy::deputy(), Shifter::shifter()].into_iter().any(|x| is(x, p)) { return true; }
    if Guesser::isGuesser(p.PlayerId()) { return true; }
    let deputy_lives = now::data(Deputy::deputy()).is_some_and(|d| !d.IsDead());
    if is(Sheriff::sheriff(), p) && deputy_lives { return true; }
    has_uc_role(p)
}

// ---------------------------------------------------------------------------------------------- roles

struct Role { id: RoleId, rate: CustomOption, holder: PlayerControl }
fn role(id: RoleId, rate: CustomOption, holder: PlayerControl) -> Role { Role { id, rate, holder } }
fn impostor_roles() -> Vec<Role> {
    use CustomOptionHolder as O;
    vec![
        role(RoleId::Morphling, O::morphlingSpawnRate(), Morphling::morphling()),
        role(RoleId::Camouflager, O::camouflagerSpawnRate(), Camouflager::camouflager()),
        role(RoleId::Vampire, O::vampireSpawnRate(), Vampire::vampire()),
        role(RoleId::Eraser, O::eraserSpawnRate(), Eraser::eraser()),
        role(RoleId::Trickster, O::tricksterSpawnRate(), Trickster::trickster()),
        role(RoleId::Cleaner, O::cleanerSpawnRate(), Cleaner::cleaner()),
        role(RoleId::Warlock, O::warlockSpawnRate(), Warlock::warlock()),
        role(RoleId::BountyHunter, O::bountyHunterSpawnRate(), BountyHunter::bountyHunter()),
        role(RoleId::Witch, O::witchSpawnRate(), Witch::witch()),
        role(RoleId::Ninja, O::ninjaSpawnRate(), Ninja::ninja()),
        role(RoleId::Bomber, O::bomberSpawnRate(), Bomber::bomber()),
        role(RoleId::Yoyo, O::yoyoSpawnRate(), Yoyo::yoyo()),
    ]
}
fn crew_roles() -> Vec<Role> {
    use CustomOptionHolder as O;
    vec![
        role(RoleId::Mayor, O::mayorSpawnRate(), TheOtherRoles_Mayor::mayor()),
        role(RoleId::Portalmaker, O::portalmakerSpawnRate(), Portalmaker::portalmaker()),
        role(RoleId::Engineer, O::engineerSpawnRate(), Engineer::engineer()),
        role(RoleId::Sheriff, O::sheriffSpawnRate(), Sheriff::sheriff()),
        role(RoleId::Lighter, O::lighterSpawnRate(), Lighter::lighter()),
        role(RoleId::Detective, O::detectiveSpawnRate(), Detective::detective()),
        role(RoleId::TimeMaster, O::timeMasterSpawnRate(), TimeMaster::timeMaster()),
        role(RoleId::Medic, O::medicSpawnRate(), Medic::medic()),
        role(RoleId::Swapper, O::swapperSpawnRate(), Swapper::swapper()),
        role(RoleId::Seer, O::seerSpawnRate(), Seer::seer()),
        role(RoleId::Hacker, O::hackerSpawnRate(), Hacker::hacker()),
        role(RoleId::Tracker, O::trackerSpawnRate(), Tracker::tracker()),
        role(RoleId::SecurityGuard, O::securityGuardSpawnRate(), SecurityGuard::securityGuard()),
        role(RoleId::Medium, O::mediumSpawnRate(), Medium::medium()),
        role(RoleId::Trapper, O::trapperSpawnRate(), Trapper::trapper()),
    ]
}

/// The pairs that must not be in a round together.
const BLOCKED_PAIRS: [(RoleId, RoleId); 2] = [(RoleId::Vampire, RoleId::Warlock), (RoleId::Cleaner, RoleId::Vulture)];
fn holder_of(id: RoleId) -> PlayerControl {
    match id { RoleId::Vampire => Vampire::vampire(), RoleId::Warlock => Warlock::warlock(), RoleId::Cleaner => Cleaner::cleaner(), RoleId::Vulture => Vulture::vulture(), _ => PlayerControl::NULL }
}
fn blocked_by_pair(id: RoleId, drawn: &[RoleId], players: &[u8]) -> bool {
    BLOCKED_PAIRS.iter().any(|&(a, b)| {
        let partner = if id == a { b } else if id == b { a } else { return false };
        drawn.contains(&partner) || now::data(holder_of(partner)).is_some_and(|d| !d.IsDead() && !players.contains(&holder_of(partner).PlayerId()))
    })
}

fn reroll_roles() {
    if !now::am_host() || !enabled() { return; }
    let before = erased();
    let gone = before.clone();
    let mut alive_now: Vec<PlayerControl> = now::players().into_iter().filter(|p| alive(*p) && !gone.contains(&p.PlayerId())).collect();
    if CHAOS_SCOPE.created() && CHAOS_SCOPE.sel() == 1 { alive_now.retain(|p| chance::is_chance(p.PlayerId())); }
    let spy = Spy::spy();
    let impostors: Vec<PlayerControl> = alive_now.iter().copied().filter(|p| impostor(*p) && !protected(*p)).collect();
    let crew: Vec<PlayerControl> = alive_now.iter().copied().filter(|p| !impostor(*p) && !Helpers::isNeutral(*p) && !is(*p, spy) && !is(*p, Snitch::snitch()) && !protected(*p)).collect();
    let id_or_dash = |p: PlayerControl| p.live().map_or_else(|| "-".to_string(), |p| p.PlayerId().to_string());
    info!("[Chaos] Reroll: {} impostors, {} crew (alive={}, spy={}, snitch={})", impostors.len(), crew.len(), alive_now.len(), id_or_dash(spy), id_or_dash(Snitch::snitch()));
    let cap_impostor = CustomOptionHolder::impostorRolesCountMax().getSelection();
    let cap_crew = if CustomOptionHolder::crewmateRolesFill().getBool() { i32::MAX } else { CustomOptionHolder::crewmateRolesCountMax().getSelection() };
    reroll_team(&impostors, &impostor_roles(), cap_impostor);
    reroll_team(&crew, &crew_roles(), cap_crew);
    if Eraser::alreadyErased().is_null() { Eraser::set_alreadyErased(&List_u8::new()); }
    let list = Eraser::alreadyErased();
    for id in before { if !list.contains(&id) { list.add(&id); } }
    reroll_modifiers();
}

fn reroll_team(players: &[PlayerControl], pool: &[Role], cap: i32) {
    if players.is_empty() { return; }
    let mut order: Vec<PlayerControl> = players.to_vec();
    shuffle(&mut order);
    let ids: Vec<u8> = players.iter().map(|p| p.PlayerId()).collect();
    let living = |h: PlayerControl| now::data(h).is_some_and(|d| !d.IsDead());
    let participant = |h: PlayerControl| h.alive() && ids.contains(&h.PlayerId());
    let mut result: Vec<(u8, u8)> = Vec::new();
    let mut at = 0;
    let give = |result: &mut Vec<(u8, u8)>, at: &mut usize, role: u8| { result.push((order[*at].PlayerId(), role)); *at += 1; };
    if only_in_play() {
        let mut in_play: Vec<RoleId> = pool.iter().filter(|r| living(r.holder) && participant(r.holder)).map(|r| r.id).collect();
        shuffle(&mut in_play);
        for id in in_play { if at >= order.len() { break; } give(&mut result, &mut at, id.0 as u8); }
    } else {
        let dead = |h: PlayerControl| now::data(h).is_some_and(|d| d.IsDead());
        let available: Vec<&Role> = pool.iter().filter(|r| !r.rate.is_null() && r.rate.getSelection() > 0 && !dead(r.holder) && !(living(r.holder) && !participant(r.holder))).collect();
        let mut ensured: Vec<RoleId> = available.iter().filter(|r| r.rate.getSelection() >= 10).map(|r| r.id).collect();
        shuffle(&mut ensured);
        let mut tickets: Vec<RoleId> = Vec::new();
        for r in &available { let s = r.rate.getSelection(); if (1..10).contains(&s) { tickets.extend((0..s).map(|_| r.id)); } }
        let mut drawn: Vec<RoleId> = Vec::new();
        let kept = pool.iter().filter(|r| living(r.holder) && !participant(r.holder)).count() as i32;
        let room = if cap == i32::MAX { i32::MAX } else { (cap - kept).max(0) } as usize;
        for id in ensured {
            if at >= order.len() || at >= room { break; }
            if blocked_by_pair(id, &drawn, &ids) || drawn.contains(&id) { continue; }
            drawn.push(id);
            give(&mut result, &mut at, id.0 as u8);
        }
        while at < order.len() && at < room && !tickets.is_empty() {
            let id = tickets[below(tickets.len() as i32) as usize];
            tickets.retain(|x| *x != id);
            if blocked_by_pair(id, &drawn, &ids) || drawn.contains(&id) { continue; }
            drawn.push(id);
            give(&mut result, &mut at, id.0 as u8);
        }
    }
    while at < order.len() { give(&mut result, &mut at, NONE_ROLE); }
    for (player, role) in result {
        // nothing to send when he has that role already
        if role != NONE_ROLE && pool.iter().any(|r| r.id.0 as u8 == role && r.holder.live().is_some_and(|h| h.PlayerId() == player)) { continue; }
        send_reassign(player, role);
    }
}

fn role_label(id: u8) -> String { if id == NONE_ROLE { "none/vanilla".into() } else { RoleId(id as i32).name().map_or_else(|| id.to_string(), str::to_string) } }
fn send_reassign(player: u8, role: u8) {
    info!("[Chaos] Assign: player {player} -> role {}", role_label(role));
    rpc::send_raw(RPC_REASSIGN, -1, |w| { w.Write_Byte(player); w.Write_Byte(role); });
    rpc::send_raw(TOR_ERASE_ROLES, -1, |w| w.Write_Byte(player));
    if role != NONE_ROLE { rpc::send_raw(TOR_SET_ROLE, -1, |w| { w.Write_Byte(role); w.Write_Byte(player); }); }
    apply_reassign(player, role);
}

/// On every client: the player loses his role and gets the new one.
pub fn apply_reassign(player: u8, role: u8) {
    if let Err(e) = guard(history::ensure_started) { error!("[Chaos] role-history snapshot failed: {e}"); }
    if let Err(e) = guard(|| {
        RPCProcedure::erasePlayerRoles(player, true);
        if role != NONE_ROLE { RPCProcedure::setRole(role, player); }
        if now::me().is_some_and(|m| m.PlayerId() == player) {
            sounds::CHAOS.play(0.8);
            let name = now::me().and_then(|m| guard(|| RoleInfo::getRoleInfoForPlayer(m, false).to_vec().into_iter().find(|i| !i.is_null()).map(|i| i.name().to_string())).ok().flatten());
            notice(&format!("Chaos: your role is now {}", name.unwrap_or_else(|| "none".into())));
        }
    }) { error!("[Chaos] ApplyChaosReassign failed for player {player}, role {role}: {e}"); }
    if let Err(e) = guard(|| history::record(player)) { error!("[Chaos] role-history update failed for player {player}: {e}"); }
}

// ---------------------------------------------------------------------------------------------- modifiers

struct Modifier { id: RoleId, rate: CustomOption, quantity: Option<CustomOption>, holders: Vec<PlayerControl>, crew_only: bool, not_the_spy: bool }
fn modifier(id: RoleId, rate: CustomOption, quantity: Option<CustomOption>, holders: Vec<PlayerControl>) -> Modifier { Modifier { id, rate, quantity, holders, crew_only: false, not_the_spy: false } }
fn one(p: PlayerControl) -> Vec<PlayerControl> { p.live().into_iter().collect() }
fn many(l: List_PlayerControl) -> Vec<PlayerControl> { if l.is_null() { Vec::new() } else { l.to_vec().into_iter().filter(|p| p.alive()).collect() } }
fn modifiers() -> Vec<Modifier> {
    use CustomOptionHolder as O;
    vec![
        modifier(RoleId::Tiebreaker, O::modifierTieBreaker(), None, one(Tiebreaker::tiebreaker())),
        Modifier { not_the_spy: true, ..modifier(RoleId::Mini, O::modifierMini(), None, one(Mini::mini())) },
        modifier(RoleId::Armored, O::modifierArmored(), None, one(Armored::armored())),
        Modifier { crew_only: true, not_the_spy: true, ..modifier(RoleId::Shifter, O::modifierShifter(), None, one(Shifter::shifter())) },
        modifier(RoleId::Bait, O::modifierBait(), Some(O::modifierBaitQuantity()), many(Bait::bait())),
        modifier(RoleId::Bloody, O::modifierBloody(), Some(O::modifierBloodyQuantity()), many(Bloody::bloody())),
        modifier(RoleId::AntiTeleport, O::modifierAntiTeleport(), Some(O::modifierAntiTeleportQuantity()), many(AntiTeleport::antiTeleport())),
        Modifier { crew_only: true, ..modifier(RoleId::Sunglasses, O::modifierSunglasses(), Some(O::modifierSunglassesQuantity()), many(Sunglasses::sunglasses())) },
        modifier(RoleId::Vip, O::modifierVip(), Some(O::modifierVipQuantity()), many(Vip::vip())),
        modifier(RoleId::Invert, O::modifierInvert(), Some(O::modifierInvertQuantity()), many(Invert::invert())),
        modifier(RoleId::Chameleon, O::modifierChameleon(), Some(O::modifierChameleonQuantity()), many(Chameleon::chameleon())),
    ]
}
fn allowed(m: &Modifier, p: PlayerControl) -> bool {
    !(m.crew_only && (impostor(p) || Helpers::isNeutral(p))) && !(m.not_the_spy && is(p, Spy::spy()))
}
fn gm_guesser(id: u8) -> bool { guard(|| GuesserGM::guessers().to_vec().iter().any(|g| g.guesser().live().is_some_and(|p| p.PlayerId() == id))).unwrap_or(false) }
fn everybody_has_the_mod() -> bool {
    guard(|| now::players().into_iter().all(|p| now::data(p).is_none_or(|d| d.Disconnected()) || now::mine(p) || handshake::has_my_version(p.OwnerId()))).unwrap_or(false)
}

fn reroll_modifiers() {
    if !now::am_host() || !enabled() || !(CHAOS_MODIFIERS.created() && CHAOS_MODIFIERS.sel() == 1) { return; }
    if !everybody_has_the_mod() { info!("[Chaos] Modifier reroll skipped: not every client has this Chance version."); return; }
    let lovers = [Lovers::lover1(), Lovers::lover2()];
    let mut participants: Vec<PlayerControl> = now::players().into_iter()
        .filter(|p| alive(*p) && !has_uc_role(*p))
        .filter(|p| !lovers.iter().any(|l| l.live().is_some_and(|l| l.PlayerId() == p.PlayerId())))
        .filter(|p| !(HandleGuesser::isGuesserGm() && !CustomOptionHolder::guesserGamemodeHaveModifier().getBool() && gm_guesser(p.PlayerId())))
        .collect();
    if CHAOS_MODIFIER_SCOPE.created() && CHAOS_MODIFIER_SCOPE.sel() == 1 { participants.retain(|p| chance::is_chance(p.PlayerId())); }
    if participants.is_empty() { return; }
    let ids: Vec<u8> = participants.iter().map(|p| p.PlayerId()).collect();
    for id in &ids { send_modifier_clear(*id); }
    // read after the removal above: the holders that are left are not taking part
    let list = modifiers();
    let mut free: Vec<i32> = list.iter().map(|m| {
        if m.rate.getSelection() <= 0 { return 0; }
        let limit = m.quantity.as_ref().map_or(1, |q| q.getQuantity());
        let outside = m.holders.iter().filter(|p| !ids.contains(&p.PlayerId())).count() as i32;
        (limit - outside).max(0)
    }).collect();
    let max = CustomOptionHolder::modifiersCountMax().getSelection();
    let min = CustomOptionHolder::modifiersCountMin().getSelection().min(max);
    let mut target = between(min, max + 1);
    if lovers.iter().all(|l| l.alive()) { target -= 1; }
    let target = target.clamp(0, participants.len() as i32);
    let mut order = participants.clone();
    shuffle(&mut order);
    let mut taken: Vec<u8> = Vec::new();
    let mut given = 0;
    let mut ensured: Vec<usize> = Vec::new();
    for (i, m) in list.iter().enumerate() { if m.rate.getSelection() == 10 { ensured.extend((0..free[i]).map(|_| i)); } }
    shuffle(&mut ensured);
    for i in ensured {
        if given >= target { break; }
        if free[i] <= 0 { continue; }
        let Some(p) = order.iter().copied().find(|p| !taken.contains(&p.PlayerId()) && allowed(&list[i], *p)) else { continue };
        send_modifier(p.PlayerId(), list[i].id.0 as u8, 0);
        taken.push(p.PlayerId());
        free[i] -= 1;
        given += 1;
    }
    let mut tickets: Vec<usize> = Vec::new();
    for (i, m) in list.iter().enumerate() { let s = m.rate.getSelection(); if (1..10).contains(&s) && free[i] > 0 { tickets.extend((0..s).map(|_| i)); } }
    while given < target && !tickets.is_empty() {
        let i = tickets[below(tickets.len() as i32) as usize];
        if free[i] <= 0 { tickets.retain(|x| *x != i); continue; }
        let Some(p) = order.iter().copied().find(|p| !taken.contains(&p.PlayerId()) && allowed(&list[i], *p)) else { tickets.retain(|x| *x != i); continue };
        send_modifier(p.PlayerId(), list[i].id.0 as u8, 0);
        taken.push(p.PlayerId());
        free[i] -= 1;
        given += 1;
        if free[i] <= 0 { tickets.retain(|x| *x != i); }
    }
    info!("[Chaos] Modifier reroll: {given} modifier(s) handed to {} participant(s).", participants.len());
}

fn send_modifier_clear(player: u8) {
    rpc::send_raw(RPC_MODIFIER_CLEAR, -1, |w| w.Write_Byte(player));
    apply_modifier_clear(player);
}
fn send_modifier(player: u8, modifier: u8, flag: u8) {
    info!("[Chaos] Modifier assign: player {player} -> {}", role_label(modifier));
    rpc::send_raw(TOR_SET_MODIFIER, -1, |w| { w.Write_Byte(modifier); w.Write_Byte(player); w.Write_Byte(flag); });
    if let Err(e) = guard(|| RPCProcedure::setModifier(modifier, player, flag)) { warning!("[Chaos] modifier {modifier} for player {player}: {e}"); }
}

fn my_modifiers() -> String {
    let Some(me) = now::me() else { return String::new() };
    guard(|| RoleInfo::getRoleInfoForPlayer(me, true).to_vec().iter().filter(|r| !r.is_null() && r.isModifier()).map(|r| r.name().to_string()).collect::<Vec<_>>().join(", ")).unwrap_or_default()
}

/// On every client: the player loses every modifier.
pub fn apply_modifier_clear(player: u8) {
    if now::me().is_some_and(|m| m.PlayerId() == player) && now::hud().is_some() {
        *S.modifiers_at.borrow_mut() = Some((engine::time() + 1.5, my_modifiers()));
        MODIFIER_NOTE.wake();
    }
    let out = |p: PlayerControl| p.alive() && p.PlayerId() == player;
    if let Err(e) = guard(|| {
        for l in [Bait::bait(), Bloody::bloody(), AntiTeleport::antiTeleport(), Sunglasses::sunglasses(), Vip::vip(), Invert::invert(), Chameleon::chameleon()] {
            if l.is_null() { continue; }
            for p in l.to_vec().into_iter().filter(|p| out(*p)) { l.remove(&p); }
        }
        if out(Tiebreaker::tiebreaker()) { Tiebreaker::set_tiebreaker(PlayerControl::NULL); }
        if out(Mini::mini()) { Mini::set_mini(PlayerControl::NULL); }
        if out(Armored::armored()) { Armored::set_armored(PlayerControl::NULL); }
        if out(Shifter::shifter()) { Shifter::set_shifter(PlayerControl::NULL); }
    }) { error!("[Chaos] ApplyChaosModifierClear failed for player {player}: {e}"); }
}

every_frame! { MODIFIER_NOTE @8; {
    let due = match &*S.modifiers_at.borrow() { None => return, Some((at, _)) => *at };
    stay();
    if engine::time() < due { return; }
    let Some((_, before)) = S.modifiers_at.borrow_mut().take() else { return };
    let after = my_modifiers();
    if after == before { return; }
    sounds::CHAOS.play(0.8);
    notice(&if after.is_empty() { "Chaos: you no longer have a modifier".to_string() } else { format!("Chaos: your modifier is now {after}") });
} }

// ---------------------------------------------------------------------------------------------- when

patch! { START = MeetingHud::M_Start, (this: MeetingHud); postfix { S.processed.set(false); } }
patch! { WRAP_UP = ExileController::M_WrapUp, (this: ExileController); postfix @LOW { meeting_ended(); } }
patch! { AIRSHIP = AirshipExileController::M_WrapUpAndSpawn, (this: AirshipExileController) -> (result: Obj); postfix @LOW {
    let data = this.initData();
    let exiled = if data.is_null() { NetworkedPlayerInfo::NULL } else { data.networkedPlayer() };
    *S.airship.borrow_mut() = Some((Gc::new(exiled), engine::time() + 15.0));
    AIRSHIP_WAIT.wake();
} }
every_frame! { AIRSHIP_WAIT @8; {
    let Some((exiled, give_up)) = S.airship.borrow().as_ref().map(|(e, g)| (e.get(), *g)) else { return };
    stay();
    let dead = exiled.live().is_none_or(|d| d.IsDead() || d.Disconnected());
    if !dead && engine::time() < give_up { return; }
    *S.airship.borrow_mut() = None;
    if let Err(e) = guard(|| { meeting_ended(); chance::meeting_ended(); }) { error!("[Chaos] deferred Airship wrap-up failed: {e}"); }
} }
patch_tor! { ROLES = TheOtherRoles::M_clearAndReloadRoles, (); postfix { reset(); } }
patch_tor! { VARIABLES = RPCProcedure::M_resetVariables, (); postfix { reset(); } }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { reset(); } }
