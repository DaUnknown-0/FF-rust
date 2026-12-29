//! Until the first meeting the Sheriff (and the Thief, if the host wants it) may only shoot whom they, or their Lover, have
//! seen doing it: a kill, a morph, a body being cleaned and the like. A shot without proof is refused and costs a cooldown;
//! the host reads all refused shots in the chat after the round. Module 227.
//! What counts as seen: in the light and in the line of sight, without a task or the map over the screen, or on a camera.
use crate::shield::Ids;
use crate::{chase_mode, living, round, tell_me};
use ff_base::collection::{self, Deed, What};
use ff_base::prelude::*;
use tor::{Chameleon, CustomButton, HudManagerStartPatch, Lovers, Morphling, Ninja, RPCProcedure, TheOtherRoles_Sheriff as Sheriff, Thief, Vampire, Yoyo};

const MODULE: u8 = 227;
static ON: Opt = Opt::new();
static COOLDOWN: Opt = Opt::new();
static THIEF_TOO: Opt = Opt::new();
pub fn create_options() {
    ON.on_off(1353, Kind::General, "Sheriff Needs Hard Proof Before The First Meeting", false, With::HEADER);
    let under = With { parent: Some(ON.opt()), ..With::NONE };
    COOLDOWN.number(1354, Kind::General, "Cooldown After A Refused Shot", 8.0, 5.0, 10.0, 1.0, under);
    THIEF_TOO.on_off(1355, Kind::General, "Also For The Thief", false, under);
    ON.title("uts.sheriffproof.option_name");
    COOLDOWN.title("uts.sheriffproof.option_cooldown");
    THIEF_TOO.title("uts.sheriffproof.option_thief");
}

const NOBODY: u8 = 255;
struct State {
    /// whom we may shoot, and whom we have reported to the Lover who shoots
    caught: Cell<Ids>, reported: Cell<Ids>,
    meeting: Cell<bool>, morphed: Cell<bool>,
    /// who has handed us the bomb; who carried it before
    bomber: Cell<u8>, carrier: Cell<u8>,
    round_start: Cell<f32>, next_wolf: Cell<f32>,
    /// host: the refused shots of the round
    refused: RefCell<Vec<String>>,
}
static S: MainCell<State> = MainCell::new(State { caught: Cell::new(Ids::NONE), reported: Cell::new(Ids::NONE), meeting: Cell::new(false), morphed: Cell::new(false), bomber: Cell::new(NOBODY), carrier: Cell::new(NOBODY), round_start: Cell::new(0.0), next_wolf: Cell::new(0.0), refused: RefCell::new(Vec::new()) });
pub fn reset() {
    S.caught.set(Ids::NONE);
    S.reported.set(Ids::NONE);
    S.meeting.set(false);
    S.morphed.set(false);
    S.bomber.set(NOBODY);
}
pub fn round_starts() { hook_collection(); S.round_start.set(engine::time()); S.refused.borrow_mut().clear(); }
pub fn meeting_starts() { if !S.meeting.replace(true) && ON.bool() { info!("[SheriffHardProof] first meeting: the Sheriff shoots freely from now on."); } }
/// Adds an id and says whether it is new.
fn add(set: &Cell<Ids>, id: u8) -> bool { let mut l = set.get(); let new = !l.has(id); l.add(id); set.set(l); new }

fn active() -> bool { !S.meeting.get() && ON.bool() && now::started() && !chase_mode() }
fn same(a: PlayerControl, b: PlayerControl) -> bool { a.alive() && b.alive() && a.PlayerId() == b.PlayerId() }
fn partner(p: PlayerControl) -> Option<PlayerControl> { let (a, b) = (Lovers::lover1().live()?, Lovers::lover2().live()?); if same(a, p) { Some(b) } else if same(b, p) { Some(a) } else { None } }
fn is_shooter(p: PlayerControl) -> bool { same(Sheriff::sheriff(), p) || THIEF_TOO.bool() && same(Thief::thief(), p) }

// ---------------------------------------------------------------------------------------------- seeing

/// `actor` does something incriminating at `at`. If we shoot and see it, we may shoot him; if our Lover shoots, we tell.
fn witness(actor: PlayerControl, at: Vector2, what: &str) {
    if !actor.alive() || !active() { return; }
    let Some(me) = now::me().filter(|p| living(*p)) else { return };
    let shooter = if is_shooter(me) { me } else { match partner(me).filter(|p| living(*p) && is_shooter(*p)) { Some(p) => p, None => return } };
    if same(actor, me) || same(actor, shooter) { return; }
    let Some(how) = sees(me, actor, at) else { return };
    if shooter == me { catch(actor, &format!("{what} ({how})")); return; }
    if add(&S.reported, actor.PlayerId()) && rpc::can_send() {
        rpc::send(MODULE, |w| { w.Write_Byte(0); w.Write_Byte(actor.PlayerId()); });
        rlog!("[SheriffHardProof] told the Sheriff: {}, {what} ({how}).", people::name(actor));
    }
}
fn stands(actor: PlayerControl, what: &str) { if actor.alive() { witness(actor, actor.GetTruePosition(), what); } }
fn catch(actor: PlayerControl, why: &str) { if add(&S.caught, actor.PlayerId()) { rlog!("[SheriffHardProof] caught {}: {why}.", people::name(actor)); } }

fn sees(me: PlayerControl, actor: PlayerControl, at: Vector2) -> Option<&'static str> { if !drawn(actor) { None } else if in_sight(me, at) { Some("sight") } else if on_camera(at) { Some("camera") } else { None } }
fn in_sight(me: PlayerControl, at: Vector2) -> bool {
    let Some(ship) = ShipStatus::Instance().live() else { return false };
    if Minigame::Instance().alive() || MapBehaviour::Instance().live().is_some_and(|m| m.IsOpen()) { return false; }
    let light = guard(|| ship.CalculateLightRadius(me.Data())).unwrap_or(1.0);
    now::can_see(me.GetTruePosition(), light, at)
}
/// Not in a vent, no invisible Ninja, no Chameleon that is more than half gone.
fn drawn(p: PlayerControl) -> bool { !(p.inVent() || Ninja::isInvisble() && same(Ninja::ninja(), p) || Chameleon::chameleon().to_vec().iter().any(|c| same(*c, p)) && Chameleon::visibility(p.PlayerId()) < 0.5) }
fn on_camera(at: Vector2) -> bool {
    let (Some(ship), Some(open)) = (ShipStatus::Instance().live(), Minigame::Instance().live()) else { return false };
    const REACH: f32 = 4.2;
    let shows = |c: SurvCamera| c.live().is_some_and(|c| { let eye = c.transform().position().xy(); (at - eye).sqr_magnitude() <= REACH * REACH && !PhysicsHelpers::AnythingBetween(eye, at, Constants::ShadowMask(), false) });
    let all = ship.AllCameras();
    let polus = open.obj().cast::<PlanetSurveillanceMinigame>();
    if !polus.is_null() { return all.slice().get(polus.currentCamera() as usize).is_some_and(|c| shows(*c)); }
    if open.obj().cast::<SurveillanceMinigame>().is_null() && open.obj().cast::<FungleSurveillanceMinigame>().is_null() { return false; }
    all.iter().any(shows)
}

// ---------------------------------------------------------------------------------------------- what incriminates

/// Kills from afar (curse, bite, bomb) prove nothing about the killer: he has to stand this close.
const NEAR: f32 = 3.2;
fn near(a: Vector2, b: Vector2) -> bool { (a - b).sqr_magnitude() <= NEAR * NEAR }
patch! { MURDER = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, flags: MurderResultFlags);
    state (bite: bool);
    prefix { bite = active() && same(this, Vampire::vampire()) && same(target, Vampire::bitten()); Run }
    postfix {
        if !active() || !this.alive() || !target.alive() || same(this, target) { return; }
        let body = target.GetTruePosition();
        body_dropped(target, body);
        if !bite && near(this.GetTruePosition(), body) { witness(this, body, "kill"); }
    }
}
/// Somebody falls and exactly one other living player stands there: that one it was, even if the kill itself was not seen.
fn body_dropped(victim: PlayerControl, body: Vector2) {
    let Some(me) = now::me() else { return };
    let mut close = now::players().into_iter().filter(|p| living(*p) && !same(*p, victim) && *p != me && near(p.GetTruePosition(), body));
    let (Some(only), None) = (close.next(), close.next()) else { return };
    if in_sight(me, body) || on_camera(body) { stands(only, "alone at a body that fell"); }
}
patch_tor! { MORPH = RPCProcedure::M_morphlingMorph, (player: u8); postfix { stands(Morphling::morphling(), "morph"); } }
patch_tor! { NINJA = RPCProcedure::M_placeNinjaTrace, (buff: tor::Array_u8); postfix {
    if !active() { return; }
    let b = buff.to_vec();
    let float = |i: usize| b.get(i..i + 4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    if let (Some(x), Some(y)) = (float(0), float(4)) { witness(Ninja::ninja(), v2(x, y), "ninja jump"); }
} }
patch_tor! { YOYO = RPCProcedure::M_yoyoBlink, (first: bool, buff: tor::Array_u8);
    prefix { stands(Yoyo::yoyo(), "yoyo blink"); Run }
    postfix { stands(Yoyo::yoyo(), "yoyo blink"); }
}
patch_tor! { CLEAN = RPCProcedure::M_cleanBody, (player: u8, cleaner: u8); prefix {
    if !active() { return Run; }
    if let Some(c) = now::player(cleaner) {
        let body = UObject::find_all::<DeadBody>(false).iter().find(|b| b.alive() && b.ParentId() == player);
        witness(c, body.map_or_else(|| c.GetTruePosition(), |b| b.TruePosition()), "body cleaned");
    }
    Run
} }

every_frame! { TICK @4; {
    if !S.refused.borrow().is_empty() { print_refused(); }
    if !active() { S.morphed.set(false); return; }
    let morphed = Morphling::morphTimer() > 0.0 && Morphling::morphling().alive();
    if S.morphed.replace(morphed) && !morphed { stands(Morphling::morphling(), "morph ends"); }
    if S.bomber.get() != NOBODY && !collection::here() { bomb_noticed(); }
    let t = engine::time();
    let here = collection::here();
    if !here && !HAS_WOLF.get() || t < S.next_wolf.get() { return; }
    S.next_wolf.set(t + 0.2);
    let beast = if here { collection::beast() } else if wolf_form() { Some(werewolf()) } else { None };
    if let Some(w) = beast.filter(|w| living(*w)) { stands(w, "werewolf form"); }
} }

// ---------------------------------------------------------------------------------------------- Unknown's Collection

on_load! { collection::on_deed(seen); }
fn seen(d: Deed) {
    let me = || now::me().is_some_and(|m| m.PlayerId() == d.on);
    match d.what {
        What::Changed => stands(d.by, if d.role == "copycat" { "morph (Copycat)" } else { "skin (Skinwalker)" }),
        What::BodyLaid => witness(d.by, d.at, "fake body (Faker)"),
        What::Raised => stands(d.by, "raise (Necromancer)"),
        What::BombGiven => { S.bomber.set(NOBODY); if me() { bomb_arrived(); } }
        What::BombNoticed => if me() && S.bomber.get() != NOBODY { bomb_blamed(); },
        What::BombGone => S.bomber.set(NOBODY),
    }
}

// Its version in C#. The mod loads after this one, so its methods are patched at the end of the first intro.
managed! {
    fn maniac_carrier() -> PlayerControl = "sget|UnknownsCollection.Maniac|bombCarrier";
    fn bomb_detected() -> bool = "sget|UnknownsCollection.Maniac|bombDetected";
    fn skinwalker() -> PlayerControl = "sget|UnknownsCollection.Skinwalker|skinwalker";
    fn faker() -> PlayerControl = "sget|UnknownsCollection.Faker|faker";
    fn copycat() -> PlayerControl = "sget|UnknownsCollection.Copycat|copycat";
    fn necromancer() -> PlayerControl = "sget|UnknownsCollection.Necromancer|necromancer";
    fn werewolf() -> PlayerControl = "sget|UnknownsCollection.Werewolf|werewolf";
    fn wolf_form() -> bool = "sget|UnknownsCollection.Werewolf|wolfForm";
}
static LOOKED: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
static HAS_WOLF: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
fn there<T>(field: fn() -> T) -> bool { LOOKED.get() && guard(field).is_ok() }
patch_tor! { PLANT = "UnknownsCollection.Maniac|ApplyPlantBomb", (); when { there(maniac_carrier) && there(bomb_detected) } prefix { bomb_moves(); Run } postfix { bomb_moved(); } }
patch_tor! { PASS = "UnknownsCollection.Maniac|ApplyPassBomb", (); when { there(maniac_carrier) && there(bomb_detected) } prefix { bomb_moves(); Run } postfix { bomb_moved(); } }
patch_tor! { SKIN = "UnknownsCollection.Skinwalker|ApplySkin", (); when { there(skinwalker) } postfix { stands(skinwalker(), "skin (Skinwalker)"); } }
patch_tor! { FAKE = "UnknownsCollection.Faker|ApplyPlace", (victim: u8, at: Vector2); when { there(faker) } postfix { witness(faker(), at, "fake body (Faker)"); } }
patch_tor! { COPY = "UnknownsCollection.Copycat|ApplyUseAbility", (ability: i32); when { there(copycat) } postfix { if ability == 1 { stands(copycat(), "morph (Copycat)"); } } }
patch_tor! { RAISE = "UnknownsCollection.Necromancer|ApplyRaise", (); when { there(necromancer) } postfix { stands(necromancer(), "raise (Necromancer)"); } }
fn hook_collection() {
    if collection::here() || LOOKED.replace(true) { return; }
    let n = [&PLANT, &PASS, &SKIN, &FAKE, &COPY, &RAISE].into_iter().filter(|p| p.when.is_none_or(|w| w()) && p.install()).count();
    HAS_WOLF.set(there(werewolf) && there(wolf_form));
    info!("[SheriffHardProof] Collection hooks: {n} of 6, werewolf {}.", HAS_WOLF.get());
}

/// The bomb of the Maniac reaches us while exactly one player is close enough: once we notice it, that one is caught.
fn bomb_moves() { S.carrier.set(maniac_carrier().live().map_or(NOBODY, |p| p.PlayerId())) }
fn bomb_moved() {
    if !active() { return; }
    if now::me().is_some_and(|me| same(maniac_carrier(), me) && S.carrier.get() != me.PlayerId()) { bomb_arrived(); }
}
/// We carry it now.
fn bomb_arrived() {
    if !active() { return; }
    let Some(me) = now::me().filter(|p| living(*p) && is_shooter(*p)) else { return };
    let at = me.GetTruePosition();
    let close: Vec<_> = now::players().into_iter().filter(|p| living(*p) && *p != me && !p.inVent() && near(p.GetTruePosition(), at)).collect();
    let only = if let [p] = close[..] { Some(p) } else { None };
    S.bomber.set(only.map_or(NOBODY, |p| p.PlayerId()));
    rlog!("[SheriffHardProof] the bomb reached the Sheriff with {} player(s) in reach{}", close.len(), only.map_or(", nobody to blame.".into(), |p| format!(": {} is the suspect.", people::name(p))));
}
fn bomb_noticed() {
    if !now::me().is_some_and(|me| is_shooter(me) && same(maniac_carrier(), me)) { S.bomber.set(NOBODY); return; }
    if bomb_detected() { bomb_blamed(); }
}
fn bomb_blamed() {
    if let Some(p) = now::player(S.bomber.replace(NOBODY)) { catch(p, "handed the shooter the bomb (Maniac)"); }
}

// ---------------------------------------------------------------------------------------------- the shot

patch_tor! { SHOT = CustomButton::M_onClickEvent, (this: CustomButton); prefix @FIRST {
    if !active() { return Run; }
    let Some(me) = now::me().filter(|p| living(*p) && is_shooter(*p)) else { return Run };
    let (target, thief) = if same(Sheriff::sheriff(), me) && HudManagerStartPatch::sheriffKillButton().same(&this) { (Sheriff::currentTarget(), false) }
        else if same(Thief::thief(), me) && HudManagerStartPatch::thiefKillButton().same(&this) { (Thief::currentTarget(), true) }
        else { return Run };
    let says_yes = |f: Managed| !f.is_null() && thunk!("call|ask|Invoke" => bool, &f => &Managed);
    // a click that would do nothing anyway stays free
    if this.Timer() >= 0.0 || !says_yes(this.HasButton()) || !says_yes(this.CouldUse()) || !target.alive() || S.caught.get().has(target.PlayerId()) { return Run; }
    this.set_Timer(COOLDOWN.num());
    tell_me(&tr("uts.sheriffproof.refused"));
    rlog!("[SheriffHardProof] refused the {}'s shot on {}: no hard proof seen before the first meeting.", role(thief), people::name(target));
    if now::am_host() { note(me, target.PlayerId(), thief); }
    else if let Some(c) = now::client() { rpc::send_to(c.HostId(), MODULE, |w| { w.Write_Byte(1); w.Write_Byte(target.PlayerId()); w.Write_Byte(thief as u8); }); }
    Skip
} }
fn role(thief: bool) -> &'static str { if thief { "Thief" } else { "Sheriff" } }

on_load! { rpc::register(MODULE, receive); }
fn receive(r: MessageReader, sender: PlayerControl) {
    match r.ReadByte() {
        0 => {
            let offender = r.ReadByte();
            let Some(me) = now::me().filter(|p| active() && is_shooter(*p) && offender != p.PlayerId()) else { return };
            if !partner(me).is_some_and(|p| same(p, sender)) { return; }
            if add(&S.caught, offender) { rlog!("[SheriffHardProof] the Lover {} saw proof against player {offender}.", people::name(sender)); }
        }
        1 => {
            let (target, thief) = (r.ReadByte(), r.ReadByte() == 1);
            if now::am_host() && same(if thief { Thief::thief() } else { Sheriff::sheriff() }, sender) { note(sender, target, thief); }
        }
        _ => {}
    }
}

/// Host: remembers a refused shot for the chat after the round.
fn note(shooter: PlayerControl, target: u8, thief: bool) {
    if S.refused.borrow().len() >= 30 { return; }
    let name = |p: Option<PlayerControl>| p.map(people::name).filter(|n| !n.is_empty()).unwrap_or("?".into());
    let line = format!("{} {} → {} ({} s)", role(thief), name(Some(shooter)), name(now::player(target)), round(engine::time() - S.round_start.get()).max(0));
    rlog!("[SheriffHardProof] host log: {line}");
    S.refused.borrow_mut().push(line);
}
fn print_refused() {
    let back = now::client().is_some_and(|c| c.GameState() == InnerNetClient_GameStates::Joined);
    if !back || !now::am_host() || !now::lobby() || now::me().is_none() || !now::hud().is_some_and(|h| h.Chat().alive()) { return; }
    tell_me(&format!("{}\n{}", tr("uts.sheriffproof.log_header"), S.refused.take().join("\n")));
}

il2::on_test! {
    // proof [clear]: whom we may shoot
    "proof" => |a| {
        let l: Vec<u8> = (0..20).filter(|i| S.caught.get().has(*i)).collect();
        let s = format!("active {} caught {l:?} bomber {}", active(), S.bomber.get());
        if a.first() == Some(&"clear") { S.caught.set(Ids::NONE); S.bomber.set(NOBODY); }
        s
    };
}
