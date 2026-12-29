//! The Krampus (C# WinterKrampus): at most once a game, in one of the early rounds. A dark figure with bells walks towards the nearest player
//! at three quarters of the player speed. Whoever he reaches goes into the sack: in the next meeting he can neither chat nor vote, and nobody
//! can pick him. He does not kill.
//! The host decides everything (when, where, whom) and sends the position about five times a second; every client smooths it and draws. The
//! meeting rule holds on every client (no click, no chat) and again on the host, who counts the votes.
//! As in C# the sack does not stop a guesser or the swapper.
use crate::{art, info, name, notice, rnd, Frame};
use cc_base::prelude::*;
use common::net;
use season::sdf::{self, Paint};

const APPEAR: u8 = 20;
const MOVE: u8 = 21;
const GONE: u8 = 22;
const CAUGHT: u8 = 23;

const WAIT: f32 = 2.5;
const CATCH_RADIUS: f32 = 0.55;
const SPEED_FACTOR: f32 = 0.75;
const TALL: f32 = 1.75;
const SACK_TIME: f32 = 2.6;
const FADE: f32 = 0.5;
/// VotedFor of the sacked player: counts as voted, shows nowhere.
const NO_VOTE: u8 = 252;
const MARK_TAG: &str = "<color=#D9B26A>";
const WALK: usize = 12;

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
enum Phase { #[default] None, Waiting, Hunting, Catching, Leaving }

#[derive(Default)]
struct State {
    // every client
    phase: Phase, phase_at: f32, last_heard: f32,
    pos: Vector2, net_pos: Vector2, last_shown: Vector2,
    alpha: f32, face_left: bool, caught: u8,
    root: Gc<GameObject>, pic: Gc<SpriteRenderer>, shadow: Gc<SpriteRenderer>,
    sack: Gc<GameObject>, sack_pic: Gc<SpriteRenderer>,
    frozen: bool, load_next: usize, next_bell: f32, in_meeting: bool,
    // the host's plan
    armed: bool, happened: bool, round: u32, can_move_since: Option<f32>, planned: Option<f32>,
    hunt_end: f32, next_send: f32, target: Option<u8>,
    /// Naughty List: he hunts only this player.
    forced: Option<u8>,
}
static S: MainCell<RefCell<Option<State>>> = MainCell::new(RefCell::new(None));
/// The meeting after a catch; 255 nobody. The patches of the meeting read these two.
static SACKED: MainCell<Cell<u8>> = MainCell::new(Cell::new(255));
static SEEN: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
static MARK: MainCell<Held<GameObject>> = MainCell::new(Held::new(GameObject::NULL));
/// Self test: no roll of its own, hunt this player.
static NO_ROLL: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
static PREY: MainCell<Cell<Option<u8>>> = MainCell::new(Cell::new(None));

/// The state is taken out while it works: everything here calls into the game.
fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut s = S.borrow_mut().take().unwrap_or_default();
    let r = f(&mut s);
    *S.borrow_mut() = Some(s);
    r
}
fn drop_mark() { if let Some(go) = MARK.replace(GameObject::NULL).live() { UObject::Destroy(go); } }
fn wanted() -> bool { options::KRAMPUS.bool() }
fn am_host() -> bool { now::me().is_some() && (now::free_play() || now::am_host()) }
fn log(text: impl AsRef<str>) { info(format!("krampus: {}", text.as_ref())) }

pub(crate) fn start() {
    module().on(APPEAR, |_, r, sender| {
        let at = v2(r.ReadSingle(), r.ReadSingle());
        if !net::require_host(sender, "krampus appear") || !finite(at) || !season::place::in_round() || now::meeting() { return; }
        with(|s| appear(s, at));
    });
    module().on(MOVE, |_, r, sender| {
        let at = v2(r.ReadSingle(), r.ReadSingle());
        if !net::require_host(sender, "krampus move") || !finite(at) { return; }
        with(|s| if matches!(s.phase, Phase::Waiting | Phase::Hunting) {
            s.net_pos = at;
            s.last_heard = engine::time();
            s.phase = Phase::Hunting;
        });
    });
    module().on(GONE, |_, r, sender| {
        let reason = r.ReadByte();
        if !net::require_host(sender, "krampus gone") { return; }
        with(|s| gone(s, reason));
    });
    module().on(CAUGHT, |_, r, sender| {
        let id = r.ReadByte();
        let at = v2(r.ReadSingle(), r.ReadSingle());
        if !net::require_host(sender, "krampus caught") || !finite(at) || !season::place::in_round() { return; }
        with(|s| {
            if matches!(s.phase, Phase::Waiting | Phase::Hunting) { s.net_pos = at; }
            caught(s, id);
        });
    });
}
fn finite(v: Vector2) -> bool { v.x.is_finite() && v.y.is_finite() }

pub(crate) fn tick(f: &Frame) {
    with(|s| {
        if !f.round {
            if s.phase != Phase::None || s.armed || s.happened || s.round != 0 || SACKED.get() != 255 || s.frozen || s.in_meeting { reset(s); }
            return;
        }
        if f.meeting_hud && !s.in_meeting { s.in_meeting = true; meeting_starts(s); }
        else if !f.meeting_hud && s.in_meeting {
            s.in_meeting = false;
            if SEEN.get() { SACKED.set(255); SEEN.set(false); }
            drop_mark();
        }
        if f.host { host_tick(s, f); }
        view(s, f);
    });
}
fn reset(s: &mut State) {
    remove_view(s);
    unfreeze(s);
    (s.armed, s.happened, s.round, s.in_meeting) = (false, false, 0, false);
    (s.can_move_since, s.planned, s.target, s.forced) = (None, None, None, None);
    SACKED.set(255);
    SEEN.set(false);
    drop_mark();
}

// ---------------------------------------------------------------------------------------------- host

fn host_tick(s: &mut State, f: &Frame) {
    if f.meeting {
        (s.armed, s.can_move_since) = (false, None);
        if matches!(s.phase, Phase::Waiting | Phase::Hunting) { host_gone(s, 1); }
        return;
    }
    let Some(me) = f.me else { return };
    if !s.armed {
        // a round begins once the intro or the exile scene lets go of the player
        if !me.CanMove() { s.can_move_since = None; return; }
        if f.now - *s.can_move_since.get_or_insert(f.now) < 0.4 { return; }
        s.armed = true;
        s.round += 1;
        s.planned = None;
        if !s.happened && !NO_ROLL.get() && wanted() {
            if rnd(0.0, 1.0) < if s.round == 1 { 0.5 } else { 0.7 } {
                let at = f.now + options::KRAMPUS_EARLIEST.num() + rnd(0.0, 30.0);
                s.planned = Some(at);
                log(format!("round {}: comes in {:.0} s", s.round, at - f.now));
            } else {
                log(format!("round {}: stays away", s.round));
            }
        }
    }
    if s.planned.is_some_and(|at| f.now >= at) && s.phase == Phase::None {
        s.planned = None;
        if wanted() && !s.happened {
            s.happened = true;
            host_spawn(s, spawn_point(None), None);
        }
    }
    if s.phase == Phase::Waiting && f.now - s.phase_at >= WAIT { (s.phase, s.next_send) = (Phase::Hunting, 0.0); }
    if s.phase != Phase::Hunting { return; }
    if f.now >= s.hunt_end { return host_gone(s, 0); }
    if let Some(id) = s.forced {
        let there = now::player(id).and_then(now::data).is_some_and(|d| !d.IsDead() && !d.Disconnected());
        if !there { return host_gone(s, 0); }
    }
    if let Some(t) = pick_target(s, f) {
        let to = t.GetTruePosition();
        let speed = SPEED_FACTOR * player_speed(me);
        s.pos = s.pos.move_towards(to, speed * f.dt);
        s.net_pos = s.pos;
        if s.pos.distance(to) <= CATCH_RADIUS { return host_catch(s, t); }
    }
    if f.now >= s.next_send {
        s.next_send = f.now + 0.2;
        let p = s.pos;
        module().send(MOVE, |w| { w.Write_Single(p.x); w.Write_Single(p.y); });
    }
}
fn player_speed(p: PlayerControl) -> f32 {
    let v = p.MyPhysics().live().map_or(0.0, |ph| ph.TrueSpeed());
    if v > 0.5 && v < 12.0 { v } else { 2.5 }
}
fn valid(p: PlayerControl) -> bool {
    now::data(p).is_some_and(|d| !d.IsDead() && !d.Disconnected()) && !p.inVent() && !p.onLadder() && !p.inMovingPlat()
}
/// The nearest player he can reach; he keeps his prey unless somebody else is clearly nearer (no dithering between two players at the same
/// distance).
fn pick_target(s: &mut State, f: &Frame) -> Option<PlayerControl> {
    if let Some(id) = PREY.get().or(s.forced) { return now::player(id).filter(|p| valid(*p)); }
    let (mut best, mut current) = (None::<(f32, u8, PlayerControl)>, None::<(f32, PlayerControl)>);
    for p in f.players().iter().filter(|p| p.alive && !p.in_vent && valid(p.p)) {
        let d = p.at.distance(s.pos);
        if best.is_none_or(|b| d < b.0) { best = Some((d, p.id, p.p)); }
        if s.target == Some(p.id) { current = Some((d, p.p)); }
    }
    if let (Some(c), Some(b)) = (current, best) { if c.0 <= b.0 + 1.5 { return Some(c.1); } }
    s.target = best.map(|b| b.1);
    best.map(|b| b.2)
}
/// A vent some way from everybody (about 8 units from the nearest player): far enough to hear him coming, near enough that he gets somewhere
/// in his time. Maps without vents: a point that far from the players' middle. `only`: the distance to this one player counts (Naughty List).
fn spawn_point(only: Option<PlayerControl>) -> Vector2 {
    let mut players: Vec<Vector2> = match only {
        Some(p) => vec![p.GetTruePosition()],
        None => now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.IsDead() && !d.Disconnected())).map(|p| p.GetTruePosition()).collect(),
    };
    if players.is_empty() { players.extend(now::me().map(|p| p.GetTruePosition())); }
    if players.is_empty() { return Vector2::ZERO; }
    let mut best: Option<(f32, Vector2)> = None;
    if let Some(ship) = ShipStatus::Instance().live() {
        for v in ship.AllVents().iter().filter(|v| v.alive()) {
            let at = v.transform().position().xy();
            let near = players.iter().fold(f32::MAX, |m, p| m.min(p.distance(at)));
            let score = (near - 8.0).abs() + if near < 4.5 { 20.0 } else { 0.0 };
            if best.is_none_or(|b| score < b.0) { best = Some((score, at)); }
        }
    }
    if let Some((_, at)) = best { return at; }
    let mid = players.iter().fold(Vector2::ZERO, |a, p| a + *p) / players.len() as f32;
    let a = rnd(0.0, std::f32::consts::TAU);
    mid + v2(a.cos(), a.sin()) * 8.0
}
fn host_spawn(s: &mut State, at: Vector2, hunt: Option<f32>) {
    s.hunt_end = engine::time() + WAIT + hunt.unwrap_or_else(|| options::KRAMPUS_HUNT.num());
    (s.target, s.forced) = (None, None);
    log(format!("appears at {:.1},{:.1}", at.x, at.y));
    appear(s, at);
    module().send(APPEAR, |w| { w.Write_Single(at.x); w.Write_Single(at.y); });
}
fn host_gone(s: &mut State, reason: u8) {
    s.forced = None;
    log(format!("gone, reason {reason}"));
    gone(s, reason);
    module().send(GONE, |w| w.Write_Byte(reason));
}
fn host_catch(s: &mut State, p: PlayerControl) {
    let (id, at) = (p.PlayerId(), s.pos);
    s.forced = None;
    log(format!("caught {} ({id})", name(p)));
    caught(s, id);
    module().send(CAUGHT, |w| { w.Write_Byte(id); w.Write_Single(at.x); w.Write_Single(at.y); });
}
/// Host, the cookies' Naughty List: he comes at once and hunts only this player for 20 s. Does not use up the round event. False while he is
/// out already.
pub(crate) fn hunts(prey: PlayerControl) -> bool {
    if !am_host() || !prey.alive() || now::meeting_or_exile() { return false; }
    with(|s| {
        if s.phase != Phase::None { return false; }
        host_spawn(s, spawn_point(Some(prey)), Some(20.0));
        s.forced = Some(prey.PlayerId());
        true
    })
}

// ---------------------------------------------------------------------------------------------- every client

fn appear(s: &mut State, at: Vector2) {
    remove_view(s);
    (s.pos, s.net_pos) = (at, at);
    s.phase = Phase::Waiting;
    s.phase_at = engine::time();
    s.last_heard = s.phase_at;
    (s.alpha, s.caught, s.next_bell) = (0.0, 255, 0.0);
    let root = GameObject::named("ColdCase_Krampus");
    root.set_layer(11);
    let shadow = art::child(root.transform(), "shadow", shadow_sprite(), v3(0.0, 0.02, 0.0002));
    let body = art::child(root.transform(), "body", idle(), Vector3::ZERO);
    (s.root, s.shadow, s.pic) = (Gc::new(root), Gc::new(shadow), Gc::new(body));
    // frames that were not loaded yet at his last visit: ask again
    s.load_next = 0;
    place(s);
    notice(say("Der Krampus geht um. Lauf!", "The Krampus is on the prowl. Run!"));
}
fn gone(s: &mut State, reason: u8) {
    if !matches!(s.phase, Phase::Waiting | Phase::Hunting) { return; }
    (s.phase, s.phase_at) = (Phase::Leaving, engine::time());
    if reason == 0 { notice(say("Der Krampus zieht weiter.", "The Krampus moves on.")); }
}
fn caught(s: &mut State, id: u8) {
    SACKED.set(id);
    SEEN.set(false);
    let p = now::player(id);
    let who = p.map_or_else(|| "?".into(), name);
    cc_base::titles::sacked(id);
    notice(&if de() { format!("Der Krampus hat {who} im Sack.") } else { format!("The Krampus sacked {who}.") });
    notice(say("Nächstes Meeting: stumm, nicht wählbar.", "Next meeting: muted, not votable."));
    if matches!(s.phase, Phase::Waiting | Phase::Hunting) {
        (s.phase, s.phase_at, s.caught) = (Phase::Catching, engine::time(), id);
        if let Some(p) = p {
            let r = art::free("ColdCase_KrampusSack", 11, sack_sprite());
            (s.sack, s.sack_pic) = (Gc::new(r.gameObject()), Gc::new(r));
            s.face_left = p.GetTruePosition().x < s.pos.x;
        }
        sound(s, thud(), 1.0);
    }
    if let Some(p) = p { if now::me() == Some(p) { freeze(s, p); } }
}
fn freeze(s: &mut State, me: PlayerControl) {
    if let Some(m) = Minigame::Instance().live() { m.ForceClose(); }
    me.set_moveable(false);
    if let Some(b) = me.MyPhysics().live().and_then(|p| p.body().live()) { b.set_velocity(Vector2::ZERO); }
    s.frozen = true;
}
fn unfreeze(s: &mut State) {
    if !std::mem::replace(&mut s.frozen, false) { return; }
    if let Some(me) = now::me() { me.set_moveable(true); }
}
fn meeting_starts(s: &mut State) {
    unfreeze(s);
    remove_view(s);
    let id = SACKED.get();
    if id == 255 { return; }
    let p = now::player(id).filter(|p| now::data(*p).is_some_and(|d| !d.IsDead() && !d.Disconnected()));
    // the dead have no vote anyway
    let Some(p) = p else { return SACKED.set(255) };
    SEEN.set(true);
    if now::me() == Some(p) {
        // the notifier is hidden behind the meeting, the chat is not
        if let Some(chat) = now::hud().and_then(|h| h.Chat().live()) {
            chat.AddChat(p, say("Du steckst im Sack des Krampus: kein Chat, keine Stimme, und niemand kann dich wählen.",
                "You are in the Krampus' sack: no chat, no vote, and nobody can vote for you."), false);
        }
    }
}
fn remove_view(s: &mut State) {
    art::destroy(std::mem::take(&mut s.root));
    art::destroy(std::mem::take(&mut s.sack));
    (s.pic, s.shadow, s.sack_pic) = (Gc::default(), Gc::default(), Gc::default());
    (s.phase, s.caught) = (Phase::None, 255);
}
fn place(s: &State) {
    let Some(root) = s.root.live() else { return };
    root.transform().set_position(v3(s.pos.x, s.pos.y, (s.pos.y + 0.3) / 1000.0));
    if let Some(p) = s.pic.live() { p.set_flipX(s.face_left); p.set_color(Color::new(1.0, 1.0, 1.0, s.alpha)); }
    if let Some(r) = s.shadow.live() { r.set_color(Color::new(0.0, 0.0, 0.0, 0.32 * s.alpha)); }
}
fn view(s: &mut State, f: &Frame) {
    if s.phase == Phase::None { return; }
    if !s.root.alive() || !s.pic.alive() { remove_view(s); unfreeze(s); return; }
    // one walk frame per tick while he stands and waits, so his arrival does not stall the game
    if s.load_next < WALK { walk_frame(s.load_next); s.load_next += 1; }
    let Some(me) = f.me else { return };
    let mut moving = false;
    match s.phase {
        Phase::Waiting | Phase::Hunting => {
            if !f.host {
                // the host fell silent
                if f.now - s.last_heard > 4.0 { gone(s, 1); } else {
                    let before = s.pos;
                    let gap = s.pos.distance(s.net_pos);
                    s.pos = s.pos.move_towards(s.net_pos, (SPEED_FACTOR * player_speed(me) * 1.4).max(gap * 4.0) * f.dt);
                    moving = s.pos.distance(before) > 3e-4;
                    if (s.pos.x - before.x).abs() > 0.0005 { s.face_left = s.pos.x < before.x; }
                }
            } else {
                moving = s.phase == Phase::Hunting && s.pos.distance(s.last_shown) > 3e-4;
                if (s.pos.x - s.last_shown.x).abs() > 0.0005 { s.face_left = s.pos.x < s.last_shown.x; }
            }
            if s.phase != Phase::Leaving {
                s.last_shown = s.pos;
                s.alpha = (s.alpha + f.dt / 0.7).clamp(0.0, 1.0);
                if f.now >= s.next_bell {
                    s.next_bell = f.now + if moving { 0.85 } else { 1.6 };
                    sound(s, bells(), if moving { 0.8 } else { 0.55 });
                }
            }
        }
        Phase::Catching => {
            let t = f.now - s.phase_at;
            s.pos = s.pos.move_towards(s.net_pos, 4.0 * f.dt);
            s.alpha = 1.0;
            if let (Some(sack), Some(p)) = (s.sack.live(), now::player(s.caught)) {
                let k = (t / 0.28).clamp(0.0, 1.0);
                let squash = 1.0 + 0.18 * (((t - 0.28) / 0.3).clamp(0.0, 1.0) * std::f32::consts::PI).sin();
                let feet = p.GetTruePosition();
                sack.transform().set_position(v3(feet.x, feet.y - 0.08 + (1.0 - k) * 1.1, p.transform().position().z - 0.0005));
                sack.transform().set_localScale(v3(squash, 2.0 - squash, 1.0));
                if let Some(r) = s.sack_pic.live() { r.set_color(Color::new(1.0, 1.0, 1.0, k)); }
            }
            if t >= SACK_TIME || f.meeting { (s.phase, s.phase_at) = (Phase::Leaving, f.now); unfreeze(s); }
        }
        Phase::Leaving => {
            let k = 1.0 - ((f.now - s.phase_at) / FADE).clamp(0.0, 1.0);
            s.alpha = s.alpha.min(k);
            if let Some(r) = s.sack_pic.live() { r.set_color(Color::new(1.0, 1.0, 1.0, k)); }
            if k <= 0.0 { remove_view(s); unfreeze(s); return; }
        }
        Phase::None => (),
    }
    let Some(pic) = s.pic.live() else { return };
    let frame = if moving { walk_frame((f.now * 10.0) as usize % WALK) } else { Sprite::NULL };
    pic.set_sprite(if frame.alive() { frame } else { idle() });
    place(s);
}

// ---------------------------------------------------------------------------------------------- the meeting

fn sack_active() -> bool { SACKED.get() != 255 && SEEN.get() && now::meeting() }
fn local_sacked() -> bool { now::me().is_some_and(|p| p.PlayerId() == SACKED.get()) }

// after TOR has rebuilt the names of the vote areas for this frame: tag and sack on the area of the caught player
patch! { MARK_AREA = HudManager::M_Update, (this: HudManager); while { SACKED.get() != 255 } postfix @LAST {
    if !sack_active() { return; }
    let Some(mh) = MeetingHud::Instance().live() else { return };
    for c in mh.playerStates().iter().filter(|c| c.alive() && c.TargetPlayerId() == SACKED.get()) {
        if let Some(t) = c.NameText().live() {
            let text = t.text().to_string();
            if !text.contains(MARK_TAG) { t.set_text(format!("{text} <size=70%>{MARK_TAG}{}</color></size>", say("[im Sack]", "[sacked]")).as_str()); }
        }
        if MARK.get().alive() { continue; }
        let go = GameObject::named("ColdCase_SackMark");
        go.set_layer(c.gameObject().layer());
        go.transform().SetParent_Transform_Boolean(c.transform(), false);
        let at = c.PlayerIcon().live().map_or_else(|| c.transform().position() + v3(-0.9, 0.0, 0.0), |i| i.transform().position());
        go.transform().set_position(v3(at.x, at.y, c.transform().position().z - 0.6));
        go.add::<SpriteRenderer>().set_sprite(sack_icon());
        MARK.set(go);
    }
} }
// counts as "has voted", so the meeting can end without him
patch! { COUNTED = MeetingHud::M_Update, (this: MeetingHud); while { SACKED.get() != 255 && SEEN.get() } postfix {
    for c in this.playerStates().iter() { if c.alive() && c.TargetPlayerId() == SACKED.get() && c.VotedFor() == 255 { c.set_VotedFor(NO_VOTE); } }
} }
// he cannot pick anybody (not even skip), and nobody can pick him
patch! { SELECT = PlayerVoteArea::M_Select, (this: PlayerVoteArea); while { SACKED.get() != 255 } prefix @HIGH {
    if sack_active() && (local_sacked() || this.TargetPlayerId() == SACKED.get()) { Skip } else { Run }
} }
// the host counts the votes: nothing from him, nothing on him, whatever a client sends
patch! { VOTE = MeetingHud::M_CastVote, (this: MeetingHud, from: u8, on: u8); while { SACKED.get() != 255 && SEEN.get() } prefix @HIGH {
    if from == SACKED.get() || on == SACKED.get() { Skip } else { Run }
} }
patch! { CHAT = ChatController::M_SendChat, (this: ChatController); while { SACKED.get() != 255 } prefix @HIGH {
    if !(sack_active() && local_sacked()) { return Run; }
    if let Some(f) = this.freeChatField().live() { f.Clear(); }
    if let Some(q) = this.quickChatMenu().live() { q.Clear(); }
    Skip
} }

// ---------------------------------------------------------------------------------------------- pictures

/// The frames of the costume are 600 x 562 with the figure about 316 pixels tall, its feet at about 14 % from the bottom and its middle a
/// little right of the centre.
fn frame(file: &str) -> Sprite { art::packed(file, 316.0 / TALL, v2(0.53, 0.14)) }
fn idle() -> Sprite { frame("hats.hw_krampus_1.png") }
fn walk_frame(i: usize) -> Sprite { frame(&format!("hats.hw_krampus_walk_{}.png", i + 1)) }
fn sack_sprite() -> Sprite { SEASON.sprite("cookies.krampus_sack.png", 1.25, v2(0.5, 0.09)) }
fn sack_icon() -> Sprite { SEASON.sprite("cookies.krampus_sack_icon.png", 0.62, v2(0.5, 0.5)) }
fn shadow_sprite() -> Sprite {
    art::made("cc_krampus_shadow", || {
        let mut c = Paint::new(1.4, 0.5, 96.0, 0.7, 0.25);
        c.fill(|x, y| sdf::ellipse(x, y, 0.0, 0.0, 0.5, 0.13), Color::WHITE, 0.1);
        c.sprite()
    })
}

// ---------------------------------------------------------------------------------------------- sounds

/// Louder the nearer he is, from the side he comes from.
fn sound(s: &State, clip: AudioClip, vol: f32) {
    let Some(me) = now::me() else { return };
    let at = me.GetTruePosition();
    let near = (1.0 - at.distance(s.pos) / 11.0).clamp(0.0, 1.0);
    let v = vol * near * near;
    if v < 0.02 { return; }
    season::hud::play(clip, v, ((s.pos.x - at.x) / 6.0).clamp(-0.8, 0.8));
}
fn kept(at: &'static MainCell<Held<AudioClip>>, make: impl FnOnce() -> AudioClip) -> AudioClip {
    at.get().live().unwrap_or_else(|| { let c = make(); at.set(c); c })
}
/// The bells on his chain: two shakes, a few bright partials each, a little rattle underneath.
fn bells() -> AudioClip {
    static CLIP: MainCell<Held<AudioClip>> = MainCell::new(Held::new(AudioClip::NULL));
    kept(&CLIP, || {
        let mut noise = season::dice::Seeded::new(7);
        let mut low = 0.0f32;
        season::hud::make_clip("cc_krampus_bells", 0.55, move |t, _| {
            let mut s = 0.0f32;
            for t0 in [0.0f32, 0.17, 0.3] {
                let u = t - t0;
                if u < 0.0 { continue; }
                let env = (-u * 16.0).exp();
                for (i, hz) in [2093.0f32, 2637.0, 3136.0, 4186.0, 5274.0].into_iter().enumerate() {
                    s += env * (std::f32::consts::TAU * hz * (1.0 + 0.013 * t0 * i as f32) * u).sin() / (1.0 + i as f32);
                }
            }
            low += (noise.unit() as f32 * 2.0 - 1.0 - low) * 0.25;
            0.22 * s + low * (-t * 7.0).exp() * 0.5
        })
    })
}
/// The sack comes down.
fn thud() -> AudioClip {
    static CLIP: MainCell<Held<AudioClip>> = MainCell::new(Held::new(AudioClip::NULL));
    kept(&CLIP, || {
        let mut noise = season::dice::Seeded::new(5);
        let (mut phase, mut low) = (0.0f64, 0.0f32);
        season::hud::make_clip("cc_krampus_thud", 0.4, move |t, _| {
            phase += std::f64::consts::TAU * crate::lerp(150.0, 55.0, t / 0.2) as f64 / 44100.0;
            low += (noise.unit() as f32 * 2.0 - 1.0 - low) * 0.12;
            0.8 * phase.sin() as f32 * (-t * 11.0).exp() + 0.6 * low * (-t * 18.0).exp()
        })
    })
}

il2::on_test! {
    // cxkrampus [spawn [x y] | hunt <id> | prey <id>|off | noroll | roll | gone]
    "cxkrampus" => |a| {
        let n = |i: usize| a.get(i).and_then(|v| v.parse::<f32>().ok());
        match a.first().copied() {
            Some("spawn") if am_host() => with(|s| {
                s.happened = true;
                let at = match (n(1), n(2)) { (Some(x), Some(y)) => v2(x, y), _ => spawn_point(None) };
                host_spawn(s, at, None);
            }),
            Some("hunt") => { let ok = n(1).and_then(|id| now::player(id as u8)).is_some_and(hunts); log(format!("test hunt {ok}")); }
            Some("prey") => PREY.set(n(1).map(|v| v as u8)),
            Some("noroll") => NO_ROLL.set(true),
            Some("roll") => NO_ROLL.set(false),
            Some("gone") if am_host() => with(|s| host_gone(s, 0)),
            _ => (),
        }
        let b = S.borrow();
        let fresh = State::default();
        let s = b.as_ref().unwrap_or(&fresh);
        // in a meeting: its state and every area as id:voted for:did vote
        let meeting = MeetingHud::Instance().live().map_or(String::new(), |m| format!(" meeting {:?} [{}]", m.state(), m.playerStates().iter()
            .filter(|c| c.alive()).map(|c| format!("{}:{}:{}{}", c.TargetPlayerId(), c.VotedFor(), c.DidVote() as u8, if c.AmDead() { "x" } else { "" })).collect::<Vec<_>>().join(" ")));
        format!("phase {:?} at {:.2},{:.2} sacked {} seen {} frozen {} alpha {:.2} pic {}{meeting}", s.phase, s.pos.x, s.pos.y, SACKED.get(), SEEN.get(), s.frozen, s.alpha, s.pic.alive())
    };
}
