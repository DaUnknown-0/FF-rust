//! Option "Delay Lover Death": when a Lover is killed, the other one lives on until the meeting ends. Then they die as well, or
//! become the Revenger: they win alone with their Lover when they kill the killer. The host decides, message 247 tells everybody.
use crate::shared::*;
use ff_base::prelude::*;
use tor::{CheckEndCriteriaPatch as End, CustomButton, CustomButton_ButtonPositions as At, CustomOptionHolder, CustomRPC, DeadPlayer_CustomDeathReason, GameHistory, Helpers, Jackal, Lawyer, List_PlayerControl, List_RoleInfo, Lovers, MurderAttemptResult, OnGameEndPatch, PlayerControlFixedUpdatePatch as Targets, PlayerStatistics, RPCProcedure, RoleId, RoleInfo, Sidekick};

static DELAY: Opt = Opt::new();
static CHANCE: Opt = Opt::new();
static MODE: Opt = Opt::new();
static COOLDOWN: Opt = Opt::new();
static RAGE_KILLS: Opt = Opt::new();
/// MODE: a wrong kill is their own death (0), or costs one of the allowed kills (1).
const BLIND_RAGE: u8 = 1;
pub fn create_options() {
    let rates: Vec<String> = CustomOptionHolder::rates().to_vec().iter().map(Str::to_string).collect();
    let rates: Vec<&str> = rates.iter().map(String::as_str).collect();
    DELAY.on_off(1294, Kind::Modifier, "Delay Lover Death (Revenger, Needs Both Lovers Die)", false, With { parent: Some(&CustomOptionHolder::modifierLover()), ..With::NONE });
    let below = With { parent: Some(DELAY.opt()), ..With::NONE };
    CHANCE.choice(1295, Kind::Modifier, "Chance Surviving Lover Becomes Revenger", &rates, below);
    MODE.choice(1296, Kind::Modifier, "Revenger Mode", &["Targeted Justice", "Blind Rage"], below);
    COOLDOWN.number(1297, Kind::Modifier, "Revenger Kill Cooldown", 30.0, 10.0, 60.0, 2.5, below);
    RAGE_KILLS.number(1298, Kind::Modifier, "Blind Rage Kills (Blind Rage Mode Only)", 1.0, 1.0, 3.0, 1.0, below);
    DELAY.title("uts.loverrevenger.option_delay");
    CHANCE.title("uts.loverrevenger.option_chance");
    MODE.title("uts.loverrevenger.option_mode");
    MODE.values(&["uts.loverrevenger.mode_targeted", "uts.loverrevenger.mode_blindrage"]);
    COOLDOWN.title("uts.loverrevenger.option_cooldown");
    RAGE_KILLS.title("uts.loverrevenger.option_ragekills");
    place_after(&CustomOptionHolder::modifierLoverEnableChat(), &[&DELAY, &CHANCE, &MODE, &COOLDOWN, &RAGE_KILLS]);
    loc::on_language(rename);
}

static ICON: Icon = Icon::new(asset!("uts_revenger.png"), 115.0);
static SOUND: Cue = Cue::new("uts_revenger", asset!("uts_revenger.ogg"));

const NOBODY: u8 = 255;
const NONE: PlayerControl = PlayerControl::NULL;
struct State {
    active: Cell<bool>,
    /// What the host said about `active`, until this client's own intro ends.
    host_active: Cell<Option<bool>>,
    revenger: Held<PlayerControl>,
    mode: Cell<u8>,
    killer: Cell<u8>,
    /// The Revenger has a kill button of their own role.
    own_kill: Cell<bool>,
    /// A Lover was killed: the fate of the other one is open until the meeting ends.
    pending: Cell<bool>,
    pending_lover: Held<PlayerControl>,
    pending_killer: Cell<u8>,
    /// Blind Rage killed somebody else than the killer.
    rage_done: Cell<bool>,
    rage_kills: Cell<i32>,
    /// `win`: end the game at the next check. `won` and `lovers` last until the end screen.
    win: Cell<bool>,
    won: Cell<bool>,
    lovers: [Held<NetworkedPlayerInfo>; 2],
    grief_shown: Cell<bool>,
    hint_shown: Cell<bool>,
    held_back: Cell<u8>,
    decided_at: Cell<f32>,
    target: Held<PlayerControl>,
    placed: Cell<bool>,
}
static S: MainCell<State> = MainCell::new(State {
    active: Cell::new(false), host_active: Cell::new(None), revenger: Held::new(NONE), mode: Cell::new(0), killer: Cell::new(NOBODY), own_kill: Cell::new(false),
    pending: Cell::new(false), pending_lover: Held::new(NONE), pending_killer: Cell::new(NOBODY), rage_done: Cell::new(false), rage_kills: Cell::new(0),
    win: Cell::new(false), won: Cell::new(false), lovers: [const { Held::new(NetworkedPlayerInfo::NULL) }; 2], grief_shown: Cell::new(false), hint_shown: Cell::new(false),
    held_back: Cell::new(NOBODY), decided_at: Cell::new(-100.0), target: Held::new(NONE), placed: Cell::new(false),
});
pub fn reset() {
    S.host_active.set(None);
    S.own_kill.set(false);
    S.held_back.set(NOBODY);
    S.decided_at.set(-100.0);
    S.revenger.set(NONE);
    S.mode.set(0);
    S.killer.set(NOBODY);
    S.pending.set(false);
    S.pending_lover.set(NONE);
    S.pending_killer.set(NOBODY);
    S.rage_done.set(false);
    S.rage_kills.set(0);
    S.win.set(false);
    S.grief_shown.set(false);
    S.hint_shown.set(false);
    S.target.set(NONE);
    set_guessable(false);
}
fn revenger() -> Option<PlayerControl> { S.revenger.get().live() }
fn revenger_is(id: u8) -> bool { is(S.revenger.get(), id) }
fn revenger_lives() -> bool { S.active.get() && !gone(S.revenger.get()) }
fn partner_of(p: PlayerControl) -> Option<PlayerControl> {
    let (a, b) = (Lovers::lover1(), Lovers::lover2());
    if !p.alive() { None } else if p.same(a) { b.live() } else if p.same(b) { a.live() } else { None }
}
fn rage_limit() -> i32 { (RAGE_KILLS.num() as i32).max(1) }
fn rage_locked() -> bool { S.rage_done.get() && S.rage_kills.get() >= rage_limit() }
fn text(kind: &str, i: usize) -> String { tr(&format!("uts.loverrevenger.{kind}_{}", i + 1)) }

// ---- the role in TOR's lists
static INFO: MainCell<RefCell<Option<RoleInfo>>> = MainCell::new(RefCell::new(None));
fn info() -> RoleInfo {
    let kept = INFO.borrow().clone();
    kept.unwrap_or_else(|| {
        let about = tr("uts.loverrevenger.role_desc");
        let i = RoleInfo::new(tr("uts.loverrevenger.role_name"), Lovers::color(), &about, &about, RoleId::Lover, true, false);
        *INFO.borrow_mut() = Some(i.clone());
        i
    })
}
fn rename() {
    let Some(i) = INFO.borrow().clone() else { return };
    let about = tr("uts.loverrevenger.role_desc");
    i.set_name(tr("uts.loverrevenger.role_name"));
    i.set_introDescription(&about);
    i.set_shortDescription(&about);
}
/// The Guesser can choose the Revenger in rounds with this option.
fn set_guessable(on: bool) {
    let kept = INFO.borrow().clone();
    if !on && kept.is_none() { return; }
    let (all, i) = (RoleInfo::allRoleInfos(), info());
    if !on { all.remove(&i); } else if !all.contains(&i) { all.add(&i); }
}
/// The Revenger is only that; the end screen shows their former role as well.
pub fn role_info(p: PlayerControl, old: &List_RoleInfo) -> Option<List_RoleInfo> {
    if !S.active.get() || !p.same(S.revenger.get()) { return None; }
    let l = List_RoleInfo::new();
    l.add(&info());
    if now::client().is_some_and(|c| c.GameState() == InnerNetClient_GameStates::Ended) {
        let lover = RoleInfo::lover();
        for r in old.to_vec() { if !r.is_null() && !r.same(&lover) && !l.contains(&r) { l.add(&r); } }
    }
    Some(l)
}

// ---- messages
const CALL: u8 = 247;
const DECISION: u8 = 0;
const RAGE_DEATH: u8 = 1;
const WIN: u8 = 2;
const RAGE_KILL: u8 = 3;
const DENIED: u8 = 4;
const ACTIVE: u8 = 5;
/// A client says that the new Revenger is already dead there.
const DESYNC: u8 = 6;
fn send(bytes: &[u8]) { rpc::send_raw(CALL, -1, |w| for b in bytes { w.Write_Byte(*b) }) }
on_load! { rpc::register_legacy(CALL, receive); }
fn receive(r: MessageReader, from: PlayerControl) {
    let byte = || r.ReadByte();
    match byte() {
        DECISION => {
            let (lover, rises, killer, mode) = (byte(), byte() != 0, byte(), byte());
            if net::require_host(from, "LoverRevenger.Decision") { decide(lover, rises, killer, mode); }
        }
        RAGE_KILL => { byte(); if net::require_owner_or_host(from, S.revenger.get(), "LoverRevenger.RageArmed") { rage_kill(); } }
        RAGE_DEATH => { let (id, i) = (byte(), byte()); if net::require_host(from, "LoverRevenger.RageDeath") { rage_death(id, i); } }
        DENIED => { let (id, i) = (byte(), byte()); if net::require_host(from, "LoverRevenger.DeniedDeath") { denied_death(id, i); } }
        ACTIVE => {
            let on = byte() != 0;
            if !net::require_host(from, "LoverRevenger.Active") { return; }
            S.host_active.set(Some(on));
            S.active.set(on);
            if !now::intro() { set_guessable(on); }
        }
        DESYNC => {
            let lover = byte();
            if now::am_host() && revenger_is(lover) && engine::time() - S.decided_at.get() <= 20.0 { warning!("[LoverRevenger] Desync-Hinweis empfangen; kein erzwungener Tod."); }
        }
        WIN => { let id = byte(); if net::require_host(from, "LoverRevenger.Win") && revenger_is(id) { win(id); } }
        _ => {}
    }
}
/// Could this message be true? Asked before `receive`, for the boundary against cheats.
fn message_ok(from: PlayerControl, m: &mut payload::Payload) -> payload::Res<bool> {
    let host = net::is_host(from);
    let there = |id: u8| now::player(id).and_then(now::data).is_some();
    Ok(match m.byte()? {
        DECISION => {
            let (id, rises, killer, mode) = (m.byte()?, m.bool()?, m.byte()?, m.byte()?);
            host && there(id) && mode <= BLIND_RAGE && (killer == NOBODY || there(killer)) && !(rises && revenger_is(id))
        }
        RAGE_DEATH | DENIED => { let (id, i) = (m.byte()?, m.byte()?); host && revenger_is(id) && i < 5 }
        ACTIVE => { m.bool()?; host }
        DESYNC => revenger_is(m.byte()?),
        WIN => { let id = m.byte()?; host && revenger_is(id) && !S.won.get() }
        RAGE_KILL => {
            let id = m.byte()?;
            revenger_is(id) && S.mode.get() == BLIND_RAGE && net::alive(S.revenger.get()) && (host || is(from, id)) && S.rage_kills.get() < rage_limit()
        }
        _ => false,
    })
}
provide! {
    revenger = || (revenger().map(|p| p.PlayerId()), S.killer.get(), S.mode.get() as i32);
    revenger_message_ok = |from, m| message_ok(from, m).unwrap_or(false);
}

// ---- what the messages do, also on the client that sends them
fn decide(lover: u8, rises: bool, killer: u8, mode: u8) {
    S.pending.set(false);
    S.pending_lover.set(NONE);
    let Some(p) = now::player(lover) else { rlog!("[LoverRevenger] ApplyDecision lover={lover} is gone."); return };
    let own_kill = now::data(p).is_some() && Helpers::isKiller(p);
    rlog!("[LoverRevenger] ApplyDecision lover={} becomeRevenger={rises} killerId={killer} mode={mode} isKiller={own_kill} isLocal={}", people::name(p), is_me(p));
    if !rises { meeting_end_death(p); return; }
    if now::dead(p) && !now::am_host() {
        rlog!("[LoverRevenger] desync: {} is already dead on this client - reporting to the host.", people::name(p));
        if let Err(e) = guard(|| send(&[DESYNC, lover])) { error!("[LoverRevenger] desync report failed: {e}"); }
    }
    S.active.set(true);
    S.own_kill.set(own_kill);
    S.revenger.set(p);
    S.mode.set(mode);
    S.killer.set(killer);
    if !is_me(p) { return; }
    let mut words = text(if mode == BLIND_RAGE { "awaken_rage" } else { "awaken_targeted" }, random(2));
    say(p, &words);
    if let Some(k) = now::player(killer).filter(|k| now::data(*k).is_some()) {
        let hint = trf("uts.loverrevenger.color_hint", &[&tr(if Helpers::isLighterColor(k) { "tor.ui.color.lighter" } else { "tor.ui.color.darker" })]);
        say(p, &hint);
        words = format!("{words}\n{hint}");
    }
    if let Err(e) = guard(|| Helpers::showFlash(Lovers::color(), 2.5, &words)) { warning!("[LoverRevenger] flash failed: {e}"); }
    SOUND.play_private(0.85);
    if own_kill { info!("[LoverRevenger] Local player is a killer: their own kill button can bring the win."); }
    else if let Some(hud) = now::hud() { add_button(hud); }
}
fn rage_kill() { S.rage_done.set(true); S.rage_kills.set(S.rage_kills.get() + 1); }
fn rage_death(id: u8, i: u8) { S.rage_done.set(false); S.rage_kills.set(0); death(id, "rage_death", i); }
fn denied_death(id: u8, i: u8) { death(id, "denied", i); }
fn death(id: u8, kind: &str, i: u8) {
    let Some(p) = now::player(id) else { return };
    meeting_end_death(p);
    if i < 5 { say(p, &text(kind, i as usize)); }
    S.revenger.set(NONE);
}
/// Dies like an exiled player: no body, no killer.
fn meeting_end_death(p: PlayerControl) {
    let Some(d) = now::data(p).filter(|d| !d.IsDead()) else { return };
    if Lawyer::lawyer().alive() && p.same(Lawyer::target()) { if let Err(e) = guard(RPCProcedure::lawyerPromotesToPursuer) { warning!("[LoverRevenger] lawyer promotion failed: {e}"); } }
    // tells our other mods that this exile is no spell of the Witch
    const NO_WITCH: &str = "TORMods.NonWitchExile";
    host::set_data(NO_WITCH, &Managed::bool(true));
    let done = guard(|| RPCProcedure::uncheckedExilePlayer(p.PlayerId()));
    host::set_data(NO_WITCH, &Managed::NULL);
    if let Err(e) = done { error!("[LoverRevenger] death failed: {e}"); }
    if let Err(e) = guard(|| GameHistory::overrideDeathReasonAndKiller(p, DeadPlayer_CustomDeathReason::LoverSuicide, NONE)) { error!("[LoverRevenger] death reason failed: {e}"); }
    rlog!("[LoverRevenger] {} dies at the meeting end (exiled, no body).", d.PlayerName());
}
fn win(id: u8) {
    if !revenger_is(id) || S.won.get() { return; }
    S.win.set(true);
    S.won.set(true);
    for (h, d) in S.lovers.iter().zip([Lovers::lover1(), Lovers::lover2()].map(|p| now::data(p).unwrap_or(NetworkedPlayerInfo::NULL))) { h.set(d); }
}

// ---- the round
pub fn round_begins() {
    S.active.set(DELAY.bool() && Lovers::bothDie() && ports::mismatch_message().is_empty());
    if now::am_host() { if let Err(e) = guard(|| send(&[ACTIVE, S.active.get() as u8])) { error!("[LoverRevenger] SendActive failed: {e}"); } }
    else if let Some(on) = S.host_active.get() { S.active.set(on); }
    set_guessable(S.active.get());
    S.won.set(false);
    for (h, d) in S.lovers.iter().zip([NetworkedPlayerInfo::NULL; 2]) { h.set(d); }
}

/// A Lover is about to die: TOR must not kill the other one. (victim, partner, killer)
type Saved = Option<(PlayerControl, PlayerControl, u8)>;
fn hold_partner(victim: PlayerControl, killer: u8) -> Saved {
    if !S.active.get() || !Lovers::bothDie() { return None; }
    let partner = partner_of(victim).filter(|p| !gone(*p) && !p.same(victim))?;
    if S.pending.get() || revenger().is_some() { return None; }
    Lovers::set_bothDie(false);
    Some((victim, partner, killer))
}
fn let_go(held: Saved, how: &str) {
    let Some((victim, partner, killer)) = held else { return };
    Lovers::set_bothDie(true);
    if !now::dead(victim) || !partner.alive() || now::dead(partner) { return; }
    S.pending.set(true);
    S.pending_lover.set(partner);
    S.pending_killer.set(killer);
    rlog!("[LoverRevenger] Delayed Lover death armed{how} (partner {}, killer id {killer}).", people::name(partner));
}
patch_tor! { MURDER = "PlayerControl|MurderPlayer|PlayerControl,MurderResultFlags", (this: PlayerControl, target: PlayerControl, flags: MurderResultFlags);
    state (held: Saved);
    prefix { if this.alive() && !this.same(target) { held = hold_partner(target, this.PlayerId()); } Run }
    finalizer |error| { let_go(held, ""); false }
}
patch_tor! { GUESS = RPCProcedure::M_guesserShoot, (killer: u8, dying: u8, guessed: u8, role: u8);
    state (held: Saved);
    prefix { if S.active.get() { if let Some(p) = now::player(dying) { held = hold_partner(p, killer); } } Run }
    finalizer |error| { let_go(held, " via guess"); false }
}
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud);
    postfix {
        if !S.pending.get() || S.grief_shown.get() || !is_me(S.pending_lover.get()) { return; }
        S.grief_shown.set(true);
        say(S.pending_lover.get(), &text("grief", random(5)));
    }
}
// The dead Lover cannot tell the living one who it was.
patch! { CHAT = ChatController::M_AddChat, (this: ChatController, from: PlayerControl, line: Str, censor: bool);
    prefix @FIRST {
        if !S.pending.get() && S.revenger.get().is_null() { return Run; }
        let (Some(me), Some(writer)) = (now::me().filter(|p| now::data(*p).is_some()), from.live().filter(|p| now::data(*p).is_some())) else { return Run };
        let partner = if S.revenger.get().is_null() { S.pending_lover.get() } else { S.revenger.get() };
        let (mine, dead) = (writer.same(me), now::dead(me));
        if !mine && !dead && me.same(partner) && now::dead(writer) && partner_of(me).is_some_and(|l| l.same(writer)) { return Skip; }
        if mine && dead && !S.hint_shown.get() && partner_of(partner).is_some_and(|l| l.same(me)) {
            S.hint_shown.set(true);
            if let Some(n) = now::hud().and_then(|h| h.Notifier().live()) { n.AddDisconnectMessage(tr("uts.loverrevenger.dead_chat_hint")); }
        }
        Run
    }
}

/// The exile is over: the host decides what happens to the Lover, or to the Revenger.
pub fn meeting_over() {
    if !now::am_host() { return; }
    let mut fresh = false;
    if S.pending.get() {
        let (p, killer) = (S.pending_lover.get(), S.pending_killer.get());
        if gone(p) {
            rlog!("[LoverRevenger] OnMeetingEnd: pending decision for {} dropped (lover already dead/disconnected/gone).", people::name(p));
            S.pending.set(false);
            S.pending_lover.set(NONE);
        } else {
            let killer_gone = is(p, killer) || now::player(killer).is_none_or(gone);
            let rises = S.active.get() && !killer_gone && chance(CHANCE.sel() * 10);
            rlog!("[LoverRevenger] OnMeetingEnd: resolving pending decision for {} (active={}, chance selection={}, killerId={killer}, killerGone={killer_gone}) -> becomeRevenger={rises}", people::name(p), S.active.get(), CHANCE.sel());
            S.decided_at.set(engine::time());
            let (id, mode) = (p.PlayerId(), MODE.sel() as u8);
            send(&[DECISION, id, rises as u8, killer, mode]);
            decide(id, rises, killer, mode);
            fresh = rises;
        }
    }
    if S.rage_done.get() {
        match revenger().filter(|p| now::data(*p).is_some_and(|d| !d.IsDead())) {
            None => { S.rage_done.set(false); S.rage_kills.set(0); }
            Some(p) => { let (id, i) = (p.PlayerId(), random(5) as u8); send(&[RAGE_DEATH, id, i]); rage_death(id, i); }
        }
    }
    if fresh || S.rage_done.get() || S.killer.get() == NOBODY || gone(S.revenger.get()) { return; }
    // somebody else got the killer: nothing left to avenge
    if now::player(S.killer.get()).is_none_or(gone) { let (id, i) = (S.revenger.get().PlayerId(), random(5) as u8); send(&[DENIED, id, i]); denied_death(id, i); }
}

// ---- the win
patch! { KILLED = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, flags: MurderResultFlags);
    state (right: bool);
    prefix @FIRST {
        right = S.active.get() && !S.won.get() && revenger().is_some_and(|r| r.same(this)) && net::alive(this) && net::alive(target) && target.PlayerId() == S.killer.get() && flags.0 & MurderResultFlags::Succeeded.0 != 0;
        Run
    }
    postfix @LAST {
        if !right || !now::dead(target) || !now::am_host() { return; }
        let id = this.PlayerId();
        if !S.active.get() || !revenger_is(id) || !net::alive(this) || !now::player(S.killer.get()).is_some_and(now::dead) || S.won.get() { return; }
        send(&[WIN, id]);
        win(id);
    }
}
const REASON: GameOverReason = GameOverReason(17);
patch_tor! { LOVERS_WIN = End::M_CheckAndEndGameForLoverWin, (ship: ShipStatus, statistics: PlayerStatistics) -> (result: bool);
    prefix {
        if !S.win.replace(false) { return Run; }
        GameManager::Instance().RpcEndGame(REASON, false);
        result = true;
        Skip
    }
}
/// The other killers do not win by numbers while the Revenger can still win.
fn hold_back(team: &str) {
    let p = S.revenger.get();
    if S.held_back.replace(p.PlayerId()) != p.PlayerId() { rlog!("[LoverRevenger] {team} parity win held back: Revenger {} is alive.", people::name(p)); }
}
patch_tor! { IMPOSTORS_WIN = End::M_CheckAndEndGameForImpostorWin, (ship: ShipStatus, statistics: PlayerStatistics) -> (result: bool);
    prefix { if !revenger_lives() || impostor(S.revenger.get()) { return Run; } hold_back("Impostor"); result = false; Skip }
}
patch_tor! { JACKAL_WINS = End::M_CheckAndEndGameForJackalWin, (ship: ShipStatus, statistics: PlayerStatistics) -> (result: bool);
    prefix {
        let r = S.revenger.get();
        if !revenger_lives() || r.same(Jackal::jackal()) || r.same(Sidekick::sidekick()) { return Run; }
        hold_back("Jackal");
        result = false;
        Skip
    }
}
pub fn winners() {
    if !S.won.get() || OnGameEndPatch::gameOverReason() != REASON { return; }
    let l: Vec<NetworkedPlayerInfo> = S.lovers.each_ref().map(Held::get).into_iter().filter(|d| d.alive()).collect();
    set_winners(&l);
}
patch! { END_SCREEN = EndGameManager::M_SetEverythingUp, (this: EndGameManager);
    postfix @LAST {
        if OnGameEndPatch::gameOverReason() != REASON { return; }
        this.BackgroundBar().material().SetColor("_Color", Lovers::color());
        let t = instantiate_free(this.WinText().gameObject());
        t.transform().set_position(this.WinText().transform().position() - v3(0.0, 0.5, 0.0));
        t.transform().set_localScale(v3(0.7, 0.7, 1.0));
        let t = t.get::<TextMeshPro>();
        t.set_text(tr("uts.loverrevenger.endscreen_lovers_win"));
        t.set_color(Lovers::color());
    }
}

// ---- the kill button of a Revenger whose role has none
static BUTTON: MainCell<RefCell<Option<CustomButton>>> = MainCell::new(RefCell::new(None));
fn button() -> Option<CustomButton> { BUTTON.borrow().clone().filter(|b| b.actionButton().alive()) }
fn i_am_it() -> bool { S.active.get() && is_me(S.revenger.get()) && !now::i_am_dead() }
// Nightfall gives it the same key in every round.
on_load! { ff_base::link::slot::ff_revenger_button.set(Some(|| button().map_or(Managed::NULL, |b| b.0))); }
fn shown() -> bool { i_am_it() && !S.own_kill.get() }
fn usable() -> bool { !rage_locked() && S.target.get().alive() && now::me().is_some_and(|p| p.CanMove()) }
fn cool_down() { if let Some(b) = button() { b.set_Timer(b.MaxTimer()); } }
extern "C" fn ask(f: usize) -> i32 { let f: fn() -> bool = unsafe { core::mem::transmute(f) }; guard(f).unwrap_or(false) as i32 }
extern "C" fn run(f: usize) { let f: fn() = unsafe { core::mem::transmute(f) }; if let Err(e) = guard(f) { error!("[LoverRevenger] button: {e}"); } }
fn add_button(hud: HudManager) {
    if !hud.KillButton().alive() { return; }
    if button().is_none() {
        const KEY_Q: i32 = 113;
        let question = |f: fn() -> bool| host::func_bool(ask, f as usize);
        let action = |f: fn()| host::action(run, f as usize);
        let b = CustomButton::new(&action(kill), &question(shown), &question(usable), &action(cool_down), ICON.get(), At::upperRowRight(), hud, Some(KEY_Q), false, "");
        stream::hide(b.actionButtonGameObject());
        *BUTTON.borrow_mut() = Some(b);
    }
    // The button may be as old as the lobby: the option counts as it is now.
    if let Some(b) = button() { b.set_MaxTimer(COOLDOWN.num()); b.set_Timer(COOLDOWN.num()); }
}
patch! { HUD = HudManager::M_Start, (this: HudManager); postfix { add_button(this); } }
fn murder(source: u8, target: u8) {
    rpc::send_raw(CustomRPC::UncheckedMurderPlayer.0 as u8, -1, |w| for b in [source, target, 255] { w.Write_Byte(b) });
    RPCProcedure::uncheckedMurderPlayer(source, target, 255);
}
fn kill() {
    let (me, target) = (S.revenger.get(), S.target.get());
    if !i_am_it() || !target.alive() || rage_locked() { return; }
    if Helpers::checkMuderAttempt(me, target, false, false, false, false) != MurderAttemptResult::PerformKill { return; }
    let (me, target) = (me.PlayerId(), target.PlayerId());
    if target == S.killer.get() { murder(me, target); }
    else if S.mode.get() != BLIND_RAGE { murder(me, me); }
    else { murder(me, target); send(&[RAGE_KILL, me]); rage_kill(); }
    cool_down();
    S.target.set(NONE);
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Row { mirror: u32, object: GameObject, at: Vector3 }
static BUTTONS: Rows<Row> = Rows::new("rows|TheOtherRoles.Objects.CustomButton|buttons|mirror,actionButtonGameObject,PositionOffset");
fn taken(slot: Vector3, others: &[Vector3]) -> bool { others.iter().any(|o| (o.x - slot.x).abs() < 0.25 && (o.y - slot.y).abs() < 0.25) }
/// The first free place of the button grid, when somebody else's button stands there.
fn place(b: &CustomButton) {
    let (mine, at) = (b.actionButtonGameObject(), b.PositionOffset());
    let mut others = Vec::new();
    BUTTONS.each(|r| if r.mirror == 0 && !r.object.same(mine) && engine::active_self(r.object) { others.push(r.at); });
    if !taken(at, &others) && S.placed.get() { return; }
    let slots = [At::upperRowRight, At::upperRowCenter, At::upperRowLeft, At::upperRowFarLeft, At::lowerRowRight, At::lowerRowCenter, At::lowerRowLeft, At::highRowRight];
    let slot = slots.into_iter().map(|f| f()).find(|s| !taken(*s, &others)).unwrap_or(at);
    b.set_PositionOffset(slot);
    if !S.placed.replace(true) { info!("[LoverRevenger] Revenger button at ({}, {}), {} other visible button(s).", slot.x, slot.y, others.len()); }
}
every_frame! { TICK @4; {
    if S.revenger.get().is_null() || !shown() { S.target.set(NONE); S.placed.set(false); return; }
    stay();
    if now::meeting_or_exile() { return; }
    let target = Targets::setTarget(false, false, &List_PlayerControl::NULL, NONE);
    S.target.set(target);
    Targets::setPlayerOutline(target, Lovers::color());
    if let Some(b) = button() { place(&b); }
} }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slots() {
        let others = [v3(-2.0, 1.0, 0.0), v3(-1.0, 1.1, -9.0)];
        assert!(taken(v3(-2.2, 0.9, 0.0), &others) && taken(v3(-1.0, 1.0, 0.0), &others));
        assert!(!taken(v3(-3.0, 1.0, 0.0), &others) && !taken(v3(-2.0, 1.25, 0.0), &others));
    }
}
