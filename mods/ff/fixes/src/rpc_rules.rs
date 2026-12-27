//! Which messages of other players are let in. Pure rules: what they ask of the game goes through `World`, so that they can be
//! tested with bytes. A message counts only when it has exactly the expected length, the sender may send it and it makes sense
//! at this moment. An error (cut off, missing data) is a refusal.
use ff_base::payload::{Payload, Res};
use ff_base::prelude::*;
use tor::{CustomRPC as Rpc, RPCProcedure_GhostInfoTypes as Ghost, RoleId};

/// Who holds a role or is marked by one.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Who {
    Armored, Arsonist, Bitten, Bomber, BountyHunter, Camouflager, Cleaner, CurseVictim, Deputy, Detective, Engineer, Eraser, FormerDeputy, FormerThief, Jackal,
    Janitor, Mayor, Medic, Medium, Mini, Morphling, Ninja, NinjaMarked, Portalmaker, Pursuer, Revenger, SecurityGuard, Sheriff, Shielded, Shifter, Sidekick,
    Spy, Swapper, Thief, TimeMaster, Tracker, Trapper, Trickster, Vampire, Vulture, Warlock, Witch, Yoyo,
}
/// What else is true right now.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Now {
    Playing, Meeting, Exile, Intro, HideNSeek, PropHunt, Event, AnyoneStopsStart,
    ArmorBroken, BlackoutRuns, BombExists, DeputyPromotes, Garlics, GuessKillsThroughShield, GuessOften, HandcuffsLeft, JackalRecruits, MarkSet, MiniGrown,
    /// The Mayor may call a meeting from anywhere.
    RemoteMeeting,
    PropInvisible, PropSpeed, PropTimer, RepairLeft, ShieldGiven, SheriffKillsNeutrals, SidekickKills, SidekickPromotes, SpyDiesToSheriff, TimeShield, TrackerUsed,
    /// The meeting is in a phase in which guessers shoot.
    Voting,
}
/// Lists of players that TOR keeps.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum On { Bloody, Doused, Erased, Handcuffed, Invisible, Revealed, Speedy, Spelled }
#[derive(Clone, Copy)]
pub struct Bomb { pub at: Vector2, pub range: f32, pub active: bool }
#[derive(Clone, Copy)]
pub struct Trap { pub at: Vector2, pub triggerable: bool, pub caught: bool }

/// The game as the rules see it. `P` is a player object that is there.
pub trait World {
    type P: Copy + PartialEq;
    fn now(&self, what: Now) -> bool;
    fn who(&self, role: Who) -> Option<Self::P>;
    fn on(&self, list: On, id: u8) -> bool;
    fn time(&self) -> f32;

    fn players(&self) -> Vec<Self::P>;
    fn player(&self, id: u8) -> Option<Self::P>;
    fn id(&self, p: Self::P) -> u8;
    fn name(&self, p: Self::P) -> String;
    /// A line for the log of the round.
    fn note(&self, line: String);
    fn client(&self, p: Self::P) -> i32;
    fn host(&self, p: Self::P) -> bool;
    /// Its data have arrived.
    fn known(&self, p: Self::P) -> bool;
    fn alive(&self, p: Self::P) -> bool;
    /// None as long as the role is missing.
    fn impostor(&self, p: Self::P) -> Option<bool>;
    fn at(&self, p: Self::P) -> Vector2;
    fn emergencies(&self, p: Self::P) -> i32;
    fn neutral(&self, p: Self::P) -> bool;
    fn can_vent(&self, p: Self::P) -> bool;
    fn author(&self, p: Self::P) -> bool;
    /// This victim kills the Thief instead.
    fn thief_fails(&self, victim: Self::P, thief: Self::P) -> bool;
    /// The Mixer or somebody with his revenge.
    fn mixer(&self, p: Self::P) -> bool;

    /// An attack by a role of another mod: Some(allowed), None when none of them has a say.
    fn companion(&self, source: Self::P, target: Self::P) -> Option<bool>;
    /// The outcome of a guess: who has to die, and whether the correction of Unknown's Collection stands behind another victim.
    fn guess(&self, killer: u8, target: u8, role: u8) -> Option<(u8, bool)>;
    fn guesser(&self, id: u8) -> bool;
    fn shots_left(&self, id: u8) -> i32;
    /// Whom the Revenger hunts, and his mode (0: only that one).
    fn revenge(&self) -> (u8, i32);
    fn revenger_message(&self, sender: Self::P, d: &mut Payload) -> bool;

    fn bodies(&self) -> Vec<(u8, Vector2)>;
    fn vent(&self, id: u32) -> bool;
    fn room(&self, id: u8) -> bool;
    fn bomb(&self) -> Option<Bomb>;
    fn trap(&self, id: u8, visitor: u8) -> Option<Trap>;
    /// The first role (or modifier) with this number: is it one of the impostors?
    fn role(&self, id: u8, modifier: bool) -> Option<bool>;
    /// Whose turn it is in the draft; roles already taken there.
    fn drafting(&self) -> Option<u8>;
    fn drafted(&self, role: u8) -> bool;
    /// What a Hunter's ability takes off the clock (light, admin, arrow).
    fn punishments(&self) -> [f32; 3];
    /// Duration and cooldown of the exchange of looks, when the Trickster could start it now.
    fn mixup(&self) -> Option<(f32, f32)>;
}

/// What the rules remember of this round.
pub struct Past<P> {
    garlics: Vec<u8>,
    /// who has shot in this meeting
    pub shot: Vec<u8>,
    phases: [bool; 2],
    mixups: Vec<(i32, f32)>,
    /// client, victim, until: the Thief takes the role before he kills
    thefts: Vec<(i32, u8, f32)>,
    /// player, time
    pub died: Vec<(u8, f32)>,
    /// place, range, until: reports of victims may arrive after the bomb is gone
    pub bomb: Option<(Vector2, f32, f32)>,
    pub bomber: Option<P>,
}
impl<P> Past<P> { pub const NONE: Past<P> = Past { garlics: Vec::new(), shot: Vec::new(), phases: [false; 2], mixups: Vec::new(), thefts: Vec::new(), died: Vec::new(), bomb: None, bomber: None }; }

pub struct Rules<W: World> { pub w: W, pub past: RefCell<Past<W::P>> }

/// Not a message these rules know: whoever sends it is never heard.
pub const UNCHECKED: &str = "no rule";
fn small(p: Vector2) -> bool { p.x.abs() < 1000.0 && p.y.abs() < 1000.0 }
/// Messages that go through the rules. The rest belongs to the game and to other mods.
pub fn ours(call: u8) -> bool { matches!(call, 240 | 244..=249 | 252..) || name(call).is_some() }
pub fn name(call: u8) -> Option<&'static str> { Rpc(call as i32).name() }

impl<W: World> Rules<W> {
    // ------------------------------------------------------------------------------------------ small questions
    fn is(&self, p: W::P, role: Who) -> bool { self.w.who(role) == Some(p) }
    /// The holder of the role, or the host, who acts for everybody.
    fn owner(&self, s: W::P, role: Who) -> bool { self.w.who(role).is_some_and(|o| o == s || self.w.host(s)) }
    fn exists(&self, id: u8) -> bool { self.w.player(id).is_some_and(|p| self.w.known(p)) }
    fn living(&self, id: u8) -> bool { self.w.player(id).is_some_and(|p| self.w.alive(p)) }
    /// The 2 are what a player walks while the message travels.
    fn near(&self, s: W::P, at: Vector2, reach: f32) -> bool { self.w.alive(s) && self.w.at(s).distance(at) <= reach + 2.0 }
    fn near_player(&self, s: W::P, t: W::P) -> bool { self.near(s, self.w.at(t), 3.0) }
    fn curse_hits(&self, t: W::P) -> bool { self.w.who(Who::CurseVictim).is_some_and(|c| self.near_player(c, t)) }
    fn impostor(&self, p: W::P) -> Res<bool> { self.w.impostor(p).ok_or("no role yet") }
    fn attacker(&self, s: W::P) -> bool { self.w.impostor(s) == Some(true) || [Who::Sheriff, Who::Jackal, Who::Sidekick, Who::Thief, Who::Revenger].iter().any(|r| self.is(s, *r)) }
    fn sheriff_target(&self, t: W::P) -> Res<bool> {
        let w = &self.w;
        Ok(self.impostor(t)? && (!self.is(t, Who::Mini) || w.now(Now::MiniGrown))
            || w.now(Now::SpyDiesToSheriff) && self.is(t, Who::Spy) || w.now(Now::SheriffKillsNeutrals) && w.neutral(t)
            || self.is(t, Who::Jackal) || self.is(t, Who::Sidekick))
    }
    /// In the reach of the bomb, or of the one that has just gone off.
    fn bomb_near(&self, p: W::P) -> bool {
        let at = self.w.at(p);
        self.w.bomb().is_some_and(|b| b.active && at.distance(b.at) <= b.range + 2.0)
            || self.past.borrow().bomb.is_some_and(|(place, range, until)| self.w.time() <= until && at.distance(place) <= range + 2.0)
    }
    fn body_near(&self, s: W::P, of: Option<u8>) -> bool { self.w.bodies().iter().any(|(id, at)| of.is_none_or(|o| o == *id) && self.near(s, *at, 3.0)) }
    fn remote_meeting(&self, s: W::P) -> bool { self.is(s, Who::Mayor) && self.w.now(Now::RemoteMeeting) }
    /// Could have called the meeting.
    fn reporter(&self, s: W::P) -> bool { self.w.alive(s) && (self.remote_meeting(s) || self.w.emergencies(s) > 0 || self.body_near(s, None)) }
    fn place(&self, s: W::P, d: &mut Payload, near: bool) -> Res<bool> {
        if d.packed()? != 8 { return Ok(false); }
        let at = v2(d.float()?, d.float()?);
        Ok(small(at) && (!near || self.near(s, at, 3.0)))
    }
    /// A number of players, each of them once.
    fn id_list(&self, d: &mut Payload) -> Res<bool> {
        let (count, mut ids) = (d.byte()? as usize, Vec::new());
        let mut ok = count <= self.w.players().len();
        for _ in 0..count { let id = d.byte()?; ok &= self.exists(id) && !ids.contains(&id); ids.push(id); }
        Ok(ok)
    }

    // ------------------------------------------------------------------------------------------ attacks

    /// `s` may just have hit the shield or the armor of `target`.
    pub fn armor(&self, s: W::P, target: u8) -> Res<bool> {
        let w = &self.w;
        let Some(t) = w.player(target).filter(|t| w.alive(*t)) else { return Ok(false) };
        if !w.now(Now::Playing) || w.now(Now::Meeting) { return Ok(false); }
        if w.host(s) { return Ok(true); }
        if (s == t || self.is(s, Who::Bomber) || self.past.borrow().bomber == Some(s)) && self.bomb_near(t) { return Ok(true); }
        // a killer who died at the same moment has still broken the armor
        let just_died = self.past.borrow().died.iter().any(|(id, at)| *id == w.id(s) && w.time() - at <= 1.0);
        if !w.alive(s) && !just_died { return Ok(false); }
        if let Some(allowed) = w.companion(s, t) { return Ok(allowed && !w.now(Now::Exile) && !w.now(Now::Intro) && (s == t || self.near(s, w.at(t), 5.0))); }
        if s == t {
            // a failed shot breaks one's own armor
            let thief = self.is(s, Who::Thief);
            if !thief && !self.is(s, Who::Sheriff) { return Ok(false); }
            for p in w.players() {
                if w.alive(p) && p != s && self.near_player(s, p) && if thief { w.thief_fails(p, s) } else { !self.sheriff_target(p)? } { return Ok(true); }
            }
            return Ok(false);
        }
        // the bomb is judged by every victim, and its Bomber may be dead
        if let Some(b) = w.bomb().filter(|b| b.active && self.is(s, Who::Bomber)) { return Ok(w.at(t).distance(b.at) <= b.range + 2.0); }
        Ok(self.attacker(s) && (w.at(s).distance(w.at(t)) <= 5.0
            || self.is(s, Who::Vampire) && self.is(t, Who::Bitten)
            || self.is(s, Who::Ninja) && self.is(t, Who::NinjaMarked)
            || self.is(s, Who::Warlock) && self.curse_hits(t)))
    }

    fn murder(&self, sender: W::P, source: u8, target: u8) -> Res<bool> {
        let w = &self.w;
        let (Some(t), Some(s)) = (w.player(target).filter(|t| w.alive(*t)), w.player(source).filter(|s| w.known(*s))) else { return Ok(false) };
        if w.host(sender) { return Ok(true); }
        // the Thief has the new role already: the victim was noted when he took it
        if s == sender && w.alive(sender) && self.past.borrow().thefts.iter().any(|(c, victim, until)| *c == w.client(sender) && *victim == target && w.time() <= *until) { return Ok(true); }
        // deaths by the bomb are reported by the victims
        if (self.is(s, Who::Bomber) || self.past.borrow().bomber == Some(s)) && t == sender && self.bomb_near(t) { return Ok(true); }
        // Bite: the sender has already carried out the death, a refusal would only split the lobby. It comes from the Vampire
        // (perhaps this client never heard of the bite), or at the start of a meeting from the victim or the reporter.
        if self.is(s, Who::Vampire) && w.alive(s) {
            let bitten = w.who(Who::Bitten);
            if s == sender && (bitten.is_none_or(|b| b == t) || self.near_player(sender, t)) { return Ok(true); }
            if t == sender || bitten == Some(t) && self.reporter(sender) { return Ok(true); }
        }
        if s == sender && w.alive(sender) && !w.now(Now::Meeting) {
            if let Some(allowed) = w.companion(s, t) { return Ok(allowed && !w.now(Now::Exile) && !w.now(Now::Intro) && (s == t || self.near_player(s, t))); }
        }
        if s != sender || !w.alive(sender) || !(self.attacker(sender) || self.is(s, Who::FormerThief)) || w.now(Now::Meeting) { return Ok(false); }
        if s == t { return Ok(self.is(s, Who::Sheriff) || self.is(s, Who::Thief) || self.is(s, Who::Revenger)); }
        if self.is(s, Who::Sidekick) && !w.now(Now::SidekickKills) { return Ok(false); }
        if self.is(s, Who::Sheriff) && !self.sheriff_target(t)? { return Ok(false); }
        if self.is(s, Who::Revenger) && !self.impostor(s)? && ![Who::Sheriff, Who::Jackal, Who::Sidekick, Who::Thief].iter().any(|r| self.is(s, *r)) {
            let (prey, mode) = w.revenge();
            if mode == 0 && target != prey { return Ok(false); }
        }
        Ok(self.near_player(sender, t) || self.is(s, Who::Ninja) && self.is(t, Who::NinjaMarked) || self.is(s, Who::Warlock) && self.curse_hits(t))
    }

    fn guess(&self, sender: W::P, killer: u8, dying: u8, target: u8, role: u8) -> bool {
        let w = &self.w;
        if !w.now(Now::Meeting) || killer != w.id(sender) || !w.alive(sender) || !self.living(dying) || !self.living(target) || killer == target
            || !w.guesser(killer) || w.shots_left(killer) <= 0 || !w.now(Now::GuessOften) && self.past.borrow().shot.contains(&killer) { return false; }
        // Discussion too: every client leaves it by its own clock
        if !w.now(Now::Voting) { return false; }
        if !w.now(Now::GuessKillsThroughShield) && w.player(target) == w.who(Who::Shielded) { return false; }
        w.guess(killer, target, role).is_some_and(|(expected, corrected)| dying == expected || corrected && (dying == killer || dying == target))
    }

    // ------------------------------------------------------------------------------------------ messages of The Other Roles

    fn tor(&self, call: u8, s: W::P, d: &mut Payload) -> Res<bool> {
        let w = &self.w;
        let (host, me) = (w.host(s), w.id(s));
        let crew = || -> Res<bool> { Ok(!self.impostor(s)?) };
        Ok(match Rpc(call as i32) {
            Rpc::ResetVaribles | Rpc::ForceEnd | Rpc::SetGameStarting => host,
            // Sender and form only: one option unknown here must not cost the whole block, the receiver skips it.
            Rpc::ShareOptions => { let n = d.byte()?; for _ in 0..n { d.packed()?; d.packed()?; } host && n <= 200 }
            Rpc::WorkaroundSetRoles => {
                let n = d.byte()?;
                let mut ok = host && n <= 60;
                for _ in 0..n { let (p, r) = (d.packed()?, d.packed()?); ok &= p <= 254 && r <= 255 && self.exists(p as u8) && w.role(r as u8, false).is_some(); }
                ok
            }
            Rpc::SetRole => { let (r, p) = (d.byte()?, d.byte()?); host && w.role(r, false).is_some() && self.exists(p) }
            Rpc::SetModifier => { let (m, p, flag) = (d.byte()?, d.byte()?, d.byte()?); host && w.role(m, true).is_some() && self.exists(p) && flag <= 1 }
            Rpc::DynamicMapOption => { let map = d.byte()?; host && map <= 6 && map != 3 }
            Rpc::ShareGamemode => { let m = d.byte()?; host && m <= 3 }
            Rpc::SetGuesserGm | Rpc::LawyerSetTarget | Rpc::SetFirstKill => self.exists(d.byte()?) && host,
            Rpc::ShifterShift | Rpc::ErasePlayerRoles | Rpc::UncheckedExilePlayer => self.exists(d.byte()?) && host && w.now(Now::Playing),
            Rpc::LawyerPromotesToPursuer | Rpc::SetTiebreak => host && w.now(Now::Playing),
            // Form and owner only: a refused handshake throws the player out of the lobby after 10 s, a wrong timer only shows
            // a wrong countdown.
            Rpc::VersionHandshake => { d.skip(3)?; d.float()?; let owner = d.packed()?; if d.remaining() != 0 { d.skip(17)?; } owner as i64 == w.client(s) as i64 }
            Rpc::StopStart => d.byte()? == me && w.now(Now::AnyoneStopsStart),
            Rpc::DraftModePickOrder => self.id_list(d)? && host,
            Rpc::DraftModePick => { let (p, r) = (d.byte()?, d.byte()?); self.draft_pick(s, p, r) }
            Rpc::ShareGhostInfo => self.ghost(s, d)?,
            Rpc::ShareRoom => { let (p, room) = (d.byte()?, d.byte()?); p == me && w.room(room) }
            _ => {
                if !w.now(Now::Playing) || !host && !w.alive(s) && !matches!(Rpc(call as i32), Rpc::SidekickPromotes | Rpc::SetInvisible | Rpc::UncheckedMurderPlayer | Rpc::BreakArmor) { return Ok(false); }
                match Rpc(call as i32) {
                    Rpc::UncheckedMurderPlayer => {
                        let (source, target, show) = (d.byte()?, d.byte()?, d.byte()?);
                        d.optional_zero_padding()?;
                        (show == 0 || show == 255) && self.murder(s, source, target)?
                    }
                    Rpc::UncheckedCmdReportDeadBody => {
                        let (p, dead) = (d.byte()?, d.byte()?);
                        w.alive(s) && p == me && if dead == 255 { self.remote_meeting(s) } else { self.exists(dead) && !self.living(dead) }
                    }
                    Rpc::UseUncheckedVent => { let (vent, p, enter) = (d.packed()?, d.byte()?, d.byte()?); p == me && (enter == 0 || enter == 255) && w.alive(s) && w.vent(vent) && w.can_vent(s) }
                    Rpc::GuesserShoot => { let (killer, dying, target, role) = (d.byte()?, d.byte()?, d.byte()?, d.byte()?); self.guess(s, killer, dying, target, role) }
                    Rpc::CleanBody => {
                        let (dead, p) = (d.byte()?, d.byte()?);
                        p == me && w.alive(s) && [Who::Cleaner, Who::Janitor, Who::Vulture].iter().any(|r| self.is(s, *r)) && !self.living(dead) && self.body_near(s, Some(dead))
                    }
                    Rpc::EngineerUsedRepair => self.owner(s, Who::Engineer) && w.now(Now::RepairLeft),
                    // sent after EngineerUsedRepair: none may be left by now
                    Rpc::EngineerFixLights | Rpc::EngineerFixSubmergedOxygen => self.owner(s, Who::Engineer),
                    Rpc::MedicSetShielded | Rpc::SetFutureShielded => self.living(d.byte()?) && self.owner(s, Who::Medic) && (host || !w.now(Now::ShieldGiven)),
                    Rpc::ShieldedMurderAttempt => match w.who(Who::Shielded) {
                        Some(t) => host || w.now(Now::Meeting) && (w.guesser(me) || w.mixer(s)) || self.armor(s, w.id(t))?,
                        None => false,
                    },
                    Rpc::TimeMasterShield => w.alive(s) && self.owner(s, Who::TimeMaster) && !w.now(Now::TimeShield),
                    Rpc::TimeMasterRewindTime => match w.who(Who::TimeMaster) { Some(t) if w.now(Now::TimeShield) => host || self.armor(s, w.id(t))?, _ => false },
                    Rpc::SetFutureShifted => self.living(d.byte()?) && self.owner(s, Who::Shifter),
                    Rpc::SwapperSwap => { let (a, b) = (d.byte()?, d.byte()?); w.now(Now::Meeting) && self.owner(s, Who::Swapper) && self.living(a) && self.living(b) && a != b }
                    Rpc::MayorSetVoteTwice => { d.bool()?; w.now(Now::Meeting) && self.owner(s, Who::Mayor) }
                    // the sampled player may have died before the morph
                    Rpc::MorphlingMorph => self.exists(d.byte()?) && self.owner(s, Who::Morphling),
                    Rpc::CamouflagerCamouflage => self.owner(s, Who::Camouflager),
                    Rpc::TrackerUsedTracker => self.living(d.byte()?) && self.owner(s, Who::Tracker) && !w.now(Now::TrackerUsed),
                    Rpc::VampireSetBitten => {
                        let (target, reset) = (d.byte()?, d.byte()?);
                        // The reset also comes from the bitten one and from a reporter, and at every report without a bite.
                        reset == 255 && target == 255 && (self.owner(s, Who::Vampire) || w.who(Who::Bitten).is_none_or(|b| w.id(b) == me) || self.reporter(s))
                            || reset == 0 && self.living(target) && self.owner(s, Who::Vampire) && w.player(target).is_some_and(|t| self.near(s, w.at(t), 6.0))
                    }
                    Rpc::PlaceGarlic => w.alive(s) && w.now(Now::Garlics) && self.place(s, d, true)? && !self.past.borrow().garlics.contains(&me),
                    // a second pair for the same player is allowed and costs one here as well
                    Rpc::DeputyUsedHandcuffs => self.living(d.byte()?) && (self.owner(s, Who::Deputy) || self.owner(s, Who::FormerDeputy)) && w.now(Now::HandcuffsLeft),
                    Rpc::DeputyPromotes => self.owner(s, Who::Deputy) && w.now(Now::DeputyPromotes) && !w.who(Who::Sheriff).is_some_and(|p| w.alive(p)),
                    Rpc::JackalCreatesSidekick => self.living(d.byte()?) && self.owner(s, Who::Jackal) && w.now(Now::JackalRecruits),
                    Rpc::SidekickPromotes => w.now(Now::SidekickPromotes) && !w.who(Who::Jackal).is_some_and(|p| w.alive(p)) && (host || self.is(s, Who::Jackal) || self.is(s, Who::Sidekick)),
                    Rpc::SetFutureErased => { let t = d.byte()?; self.living(t) && self.owner(s, Who::Eraser) && !w.on(On::Erased, t) }
                    Rpc::SetFutureSpelled => { let t = d.byte()?; self.living(t) && self.owner(s, Who::Witch) && !w.on(On::Spelled, t) }
                    Rpc::PlaceNinjaTrace => self.owner(s, Who::Ninja) && self.place(s, d, false)?,
                    Rpc::PlacePortal => self.owner(s, Who::Portalmaker) && self.place(s, d, true)?,
                    Rpc::UsePortal => { let (p, exit) = (d.byte()?, d.byte()?); p == me && exit <= 2 && w.alive(s) }
                    Rpc::PlaceJackInTheBox => self.owner(s, Who::Trickster) && self.place(s, d, true)?,
                    Rpc::LightsOut => self.owner(s, Who::Trickster),
                    Rpc::PlaceCamera => self.owner(s, Who::SecurityGuard) && self.place(s, d, true)?,
                    Rpc::SealVent => { let vent = d.packed()?; self.owner(s, Who::SecurityGuard) && w.vent(vent) }
                    Rpc::ArsonistWin => self.arsonist_wins(s),
                    Rpc::SetBlanked => {
                        let (p, on) = (d.byte()?, d.byte()?);
                        self.exists(p) && if on == 0 { host || p == me || self.is(s, Who::Bomber) } else { on == 255 && self.owner(s, Who::Pursuer) }
                    }
                    Rpc::Bloody => { let (killer, dead) = (d.byte()?, d.byte()?); self.exists(killer) && self.exists(dead) && w.on(On::Bloody, dead) && !self.living(dead) }
                    Rpc::SetInvisible => { let (p, off) = (d.byte()?, d.byte()?); self.owner(s, Who::Ninja) && w.who(Who::Ninja).is_some_and(|n| w.id(n) == p) && (off == 0 || off == 255) }
                    Rpc::ThiefStealsRole => {
                        let t = d.byte()?;
                        let Some((t, thief)) = w.player(t).filter(|t| w.alive(*t)).zip(w.who(Who::Thief)) else { return Ok(false) };
                        self.owner(s, Who::Thief) && self.near_player(s, t) && !w.thief_fails(t, thief)
                    }
                    // No look at his charges: they are only refilled on the Trapper's own client.
                    Rpc::SetTrap => self.owner(s, Who::Trapper) && self.place(s, d, true)?,
                    Rpc::TriggerTrap => {
                        let (p, trap) = (d.byte()?, d.byte()?);
                        // TOR writes the number in 4 bytes and reads one
                        if d.remaining() == 3 && (d.byte()?, d.byte()?, d.byte()?) != (0, 0, 0) { return Ok(false); }
                        p == me && w.alive(s) && w.trap(trap, me).is_some_and(|t| !t.caught && t.triggerable && self.near(s, t.at, 1.0))
                    }
                    Rpc::PlaceBomb => self.owner(s, Who::Bomber) && !w.now(Now::BombExists) && self.place(s, d, true)?,
                    Rpc::DefuseBomb => w.alive(s) && w.bomb().is_some_and(|b| self.near(s, b.at, 3.0)),
                    Rpc::YoyoMarkLocation => self.owner(s, Who::Yoyo) && self.place(s, d, true)?,
                    Rpc::YoyoBlink => { let first = d.byte()?; (first == 0 || first == 255) && self.owner(s, Who::Yoyo) && w.now(Now::MarkSet) && self.place(s, d, false)? }
                    Rpc::BreakArmor => match w.who(Who::Armored) { Some(t) if !w.now(Now::ArmorBroken) => self.armor(s, w.id(t))?, _ => false },
                    Rpc::HuntedShield => d.byte()? == me && w.now(Now::HideNSeek) && w.alive(s) && crew()?,
                    Rpc::HuntedRewindTime => self.living(d.byte()?) && w.now(Now::HideNSeek) && !crew()?,
                    Rpc::ShareTimer => { let v = d.float()?; w.now(Now::HideNSeek) && w.alive(s) && !crew()? && w.punishments().contains(&v) }
                    // every Hunter sends it, guests too
                    Rpc::PropHuntStartTimer => {
                        let blackout = d.bool()?;
                        w.now(Now::PropHunt) && (host || !crew()?) && !self.past.borrow().phases[blackout as usize] && !w.now(Now::PropTimer) && !(blackout && w.now(Now::BlackoutRuns))
                    }
                    Rpc::SetProp => {
                        let (p, prop, x) = (d.byte()?, d.string(256)?, d.float()?);
                        w.now(Now::PropHunt) && p == me && w.alive(s) && crew()? && !prop.is_empty() && x.abs() < 1000.0
                    }
                    Rpc::SetRevealed => {
                        let id = d.byte()?;
                        let Some(t) = w.player(id).filter(|t| w.alive(*t)) else { return Ok(false) };
                        w.now(Now::PropHunt) && w.alive(s) && !crew()? && !self.impostor(t)? && !w.on(On::Revealed, id)
                    }
                    Rpc::PropHuntSetInvis => d.byte()? == me && w.now(Now::PropHunt) && w.alive(s) && crew()? && w.now(Now::PropInvisible) && !w.on(On::Invisible, me),
                    Rpc::PropHuntSetSpeedboost => d.byte()? == me && w.now(Now::PropHunt) && w.alive(s) && crew()? && w.now(Now::PropSpeed) && !w.on(On::Speedy, me),
                    Rpc::EventKick => {
                        let (p, t, distance) = (d.byte()?, d.byte()?, d.float()?);
                        w.now(Now::Event) && p == me && w.player(t).is_some_and(|t| w.alive(t) && self.near_player(s, t)) && (1.0..=2.5).contains(&distance)
                    }
                    _ => false,
                }
            }
        })
    }

    fn draft_pick(&self, s: W::P, player: u8, role: u8) -> bool {
        let w = &self.w;
        let (Some(picker), Some(for_impostors)) = (w.player(player).and_then(|p| w.impostor(p)), w.role(role, false)) else { return false };
        (w.host(s) || player == w.id(s)) && w.drafting() == Some(player) && picker == for_impostors
            // the draft gives out these two again when nothing else is left
            && (role as i32 == RoleId::Crewmate.0 || role as i32 == RoleId::Impostor.0 || !w.drafted(role))
    }

    /// His game has already exiled everybody, a refusal would only split the lobby. So a player who is not doused here is only
    /// noted; that it is the living Arsonist himself is what keeps forgeries out.
    fn arsonist_wins(&self, s: W::P) -> bool {
        let w = &self.w;
        let Some(arsonist) = w.who(Who::Arsonist).filter(|a| w.alive(*a)) else { return false };
        if !self.owner(s, Who::Arsonist) { return false; }
        let dry: Vec<String> = w.players().into_iter().filter(|p| w.alive(*p) && *p != arsonist && !w.on(On::Doused, w.id(*p))).map(|p| w.name(p)).collect();
        if !dry.is_empty() { w.note(format!("[Audit A] ArsonistWin accepted although this client has no douse for: {} (the Arsonist's game already ignited).", dry.join(", "))); }
        true
    }

    fn ghost(&self, s: W::P, d: &mut Payload) -> Res<bool> {
        let w = &self.w;
        let (id, kind) = (d.byte()?, d.byte()?);
        let same = id == w.id(s);
        let mark = |d: &mut Payload, role| -> Res<bool> { let t = d.byte()?; Ok(same && self.is(s, role) && (t == 255 || self.living(t))) };
        Ok(match Ghost(kind as i32) {
            Ghost::HandcuffNoticed => same && w.on(On::Handcuffed, id),
            Ghost::HandcuffOver | Ghost::BlankUsed => same,
            Ghost::ArsonistDouse => { let t = d.byte()?; same && self.owner(s, Who::Arsonist) && self.living(t) && !w.on(On::Doused, t) }
            Ghost::BountyTarget => mark(d, Who::BountyHunter)?,
            Ghost::NinjaMarked => mark(d, Who::Ninja)?,
            Ghost::WarlockTarget => mark(d, Who::Warlock)?,
            Ghost::MediumInfo => { d.string(512)?; same && self.is(s, Who::Medium) }
            Ghost::DetectiveOrMedicInfo => { d.string(512)?; same && (self.is(s, Who::Detective) || self.is(s, Who::Medic)) }
            Ghost::VampireTimer => { d.byte()?; same && self.is(s, Who::Vampire) }
            Ghost::DeathReasonAndKiller => {
                let (dead, reason, killer) = (d.byte()?, d.byte()?, d.byte()?);
                same && self.exists(dead) && !self.living(dead) && self.exists(killer) && reason <= 9 && (w.host(s) || dead == id || killer == id)
            }
            _ => false,
        })
    }

    // ------------------------------------------------------------------------------------------ messages of this mod

    /// The same number on its own (244 and up) or as a module of the channel 240.
    pub fn uts(&self, call: u8, s: W::P, d: &mut Payload) -> Res<bool> {
        let w = &self.w;
        let call = if call == 240 { d.byte()? } else { call };
        Ok(match call {
            // how far a guest's download is, only shown
            225 => d.byte()? == 0 && d.byte()? <= 100,
            226 => { let ok = d.byte()? == 0 && d.byte()? <= 3; d.string(512)?; ok && w.host(s) }
            // Sheriff Hard Proof knows best who may say so and checks it itself
            227 => { let kind = d.byte()?; kind <= 1 && self.exists(d.byte()?) && (kind == 0 || d.byte()? <= 1) }
            228 => match d.byte()? { 0 => d.byte()? <= 2, 1 => w.author(s), _ => false },
            229 => { let kind = d.byte()?; d.byte()?; kind == 1 || kind == 0 && w.host(s) }
            232 => d.byte()? == 0 && w.author(s),
            234 => { let t = d.byte()?; self.is(s, Who::Mayor) && w.now(Now::Meeting) && (t == 255 || t == 253 || self.living(t)) }
            235 => match d.byte()? {
                0 => { d.string(512)?; let t = d.byte()?; t == 255 || self.exists(t) }
                1 => { let device = d.byte()?; d.bool()?; (1..=8).contains(&device) }
                _ => false,
            },
            236 => true, // the open claim is checked when it is granted
            237 => w.host(s),
            // statistics and their like: the receivers read them with limits of their own
            238 => match d.byte()? { 0 => true, 1..=5 if w.host(s) => { d.skip(d.remaining())?; true } _ => false },
            239 => match d.byte()? { 3 => true, 0..=5 if w.host(s) => { d.skip(d.remaining())?; true } _ => false },
            241 => match d.byte()? { 0 => w.host(s) && self.id_list(d)?, 1 => w.host(s) && self.exists(d.byte()?), 2 => w.host(s), _ => false },
            242 => match d.byte()? { 0 => w.host(s) && self.id_list(d)?, 1 => w.host(s), _ => false },
            243 => w.host(s) && self.id_list(d)?,
            244 => { d.bool()?; w.host(s) }
            245 => d.byte()? == 0 && self.armor(s, d.byte()?)?,
            246 => self.mixup(s, d)?,
            247 => w.revenger_message(s, d),
            248 => { d.bool()?; self.owner(s, Who::Trapper) }
            249 => self.owner(s, Who::Medic),
            252 => self.owner(s, Who::Bomber),
            253 => { d.skip(3)?; let owner = d.packed()?; if d.remaining() != 0 { d.skip(17)?; } owner as i64 == w.client(s) as i64 }
            254 => { let at = v2(d.float()?, d.float()?); w.alive(s) && w.now(Now::Meeting) && small(at) }
            224 | 255 => {
                let n = d.packed()?;
                if n > 512 { return Ok(false); }
                for _ in 0..n { d.skip(2)?; for _ in 0..4 { d.packed()?; } }
                if d.remaining() != 0 { d.packed()?; }
                true
            }
            _ => return Err(UNCHECKED),
        })
    }

    /// The exchange of looks: pairs (who, whose looks), each living player at most once on each side.
    fn mixup(&self, s: W::P, d: &mut Payload) -> Res<bool> {
        let w = &self.w;
        let n = d.byte()? as usize;
        let (mut who, mut from) = (Vec::new(), Vec::new());
        let mut ok = w.now(Now::Playing) && !w.now(Now::Meeting) && w.alive(s) && self.owner(s, Who::Trickster) && (2..=w.players().len()).contains(&n);
        for _ in 0..n {
            let (a, b) = (d.byte()?, d.byte()?);
            ok &= a != b && self.living(a) && self.living(b) && !who.contains(&a) && !from.contains(&b);
            who.push(a);
            from.push(b);
        }
        let seconds = d.float()?;
        let Some((duration, cooldown)) = w.mixup() else { return Ok(false) };
        ok &= who.iter().all(|a| from.contains(a)) && seconds > 0.0 && seconds <= 30.0 && (seconds - duration).abs() < 0.01;
        Ok(ok && !self.past.borrow().mixups.iter().any(|(c, at)| *c == w.client(s) && w.time() - at < seconds + cooldown - 0.5))
    }

    // ------------------------------------------------------------------------------------------ the gate

    /// The whole message is right. Only then it is remembered.
    pub fn accept(&self, call: u8, s: W::P, d: &mut Payload) -> bool {
        // the data of a player may arrive after his handshake
        if !self.w.known(s) && call as i32 != Rpc::VersionHandshake.0 { return false; }
        let first = d.rest().first().copied().unwrap_or(0);
        if (if name(call).is_some() { self.tor(call, s, d) } else { self.uts(call, s, d) }) != Ok(true) || d.end().is_err() { return false; }
        let (me, client, time) = (self.w.id(s), self.w.client(s), self.w.time());
        let mut past = self.past.borrow_mut();
        match Rpc(call as i32) {
            Rpc::PlaceGarlic => past.garlics.push(me),
            Rpc::PropHuntStartTimer => past.phases[first as usize & 1] = true,
            Rpc::ThiefStealsRole => { past.thefts.retain(|t| t.0 != client); past.thefts.push((client, first, time + 3.0)); }
            Rpc::UncheckedMurderPlayer => past.thefts.retain(|t| t.0 != client),
            _ if call == 246 => { past.mixups.retain(|m| m.0 != client); past.mixups.push((client, time)); }
            _ => {}
        }
        true
    }
}

#[cfg(test)]
mod tests;
