//! The state of The Other Roles that the frame code needs, read in one call into .NET.
use ff_base::prelude::*;

il2::statics! {
    /// Who has which role, and what else the texts depend on. When it differs from the last one, every text and every role
    /// function is asked again at once; what is not in here (roles of other mods) is seen by the slow beat.
    #[derive(PartialEq)]
    pub struct Who {
        arsonist: PlayerControl = "TheOtherRoles.Arsonist.arsonist",
        bounty_hunter: PlayerControl = "TheOtherRoles.BountyHunter.bountyHunter",
        deputy: PlayerControl = "TheOtherRoles.TheOtherRoles+Deputy.deputy",
        detective: PlayerControl = "TheOtherRoles.TheOtherRoles+Detective.detective",
        engineer: PlayerControl = "TheOtherRoles.TheOtherRoles+Engineer.engineer",
        engineer_for_jackal: i32 = "TheOtherRoles.TheOtherRoles+Engineer.highlightForTeamJackal",
        engineer_for_impostors: i32 = "TheOtherRoles.TheOtherRoles+Engineer.highlightForImpostors",
        eraser: PlayerControl = "TheOtherRoles.Eraser.eraser",
        godfather: PlayerControl = "TheOtherRoles.TheOtherRoles+Godfather.godfather",
        hacker: PlayerControl = "TheOtherRoles.Hacker.hacker",
        jackal: PlayerControl = "TheOtherRoles.Jackal.jackal",
        fake_sidekick: PlayerControl = "TheOtherRoles.Jackal.fakeSidekick",
        janitor: PlayerControl = "TheOtherRoles.TheOtherRoles+Janitor.janitor",
        lawyer: PlayerControl = "TheOtherRoles.Lawyer.lawyer",
        lawyer_target: PlayerControl = "TheOtherRoles.Lawyer.target",
        lover1: PlayerControl = "TheOtherRoles.Lovers.lover1",
        lover2: PlayerControl = "TheOtherRoles.Lovers.lover2",
        mafioso: PlayerControl = "TheOtherRoles.TheOtherRoles+Mafioso.mafioso",
        medic: PlayerControl = "TheOtherRoles.Medic.medic",
        shielded: PlayerControl = "TheOtherRoles.Medic.shielded",
        medium: PlayerControl = "TheOtherRoles.Medium.medium",
        morphling: PlayerControl = "TheOtherRoles.Morphling.morphling",
        ninja: PlayerControl = "TheOtherRoles.Ninja.ninja",
        pursuer: PlayerControl = "TheOtherRoles.Pursuer.pursuer",
        security_guard: PlayerControl = "TheOtherRoles.SecurityGuard.securityGuard",
        sheriff: PlayerControl = "TheOtherRoles.TheOtherRoles+Sheriff.sheriff",
        shifter: PlayerControl = "TheOtherRoles.Shifter.shifter",
        sidekick: PlayerControl = "TheOtherRoles.Sidekick.sidekick",
        snitch: PlayerControl = "TheOtherRoles.Snitch.snitch",
        spy: PlayerControl = "TheOtherRoles.Spy.spy",
        swapper: PlayerControl = "TheOtherRoles.Swapper.swapper",
        thief: PlayerControl = "TheOtherRoles.Thief.thief",
        former_thief: PlayerControl = "TheOtherRoles.Thief.formerThief",
        time_master: PlayerControl = "TheOtherRoles.TimeMaster.timeMaster",
        tracker: PlayerControl = "TheOtherRoles.Tracker.tracker",
        trapper: PlayerControl = "TheOtherRoles.Trapper.trapper",
        vampire: PlayerControl = "TheOtherRoles.Vampire.vampire",
        vulture: PlayerControl = "TheOtherRoles.Vulture.vulture",
        warlock: PlayerControl = "TheOtherRoles.Warlock.warlock",
        witch: PlayerControl = "TheOtherRoles.Witch.witch",
        mini: PlayerControl = "TheOtherRoles.Mini.mini",
        armored: PlayerControl = "TheOtherRoles.Armored.armored",
        first_kill: PlayerControl = "TheOtherRoles.TORMapOptions.firstKillPlayer",
        jackal_red: i32 = "TheOtherRoles.Jackal.wasTeamRed",
        sidekick_red: i32 = "TheOtherRoles.Sidekick.wasTeamRed",
        knows_sheriff: i32 = "TheOtherRoles.TheOtherRoles+Deputy.knowsSheriff",
        lawyer_knows_role: i32 = "TheOtherRoles.Lawyer.lawyerKnowsRole",
        prosecutor: i32 = "TheOtherRoles.Lawyer.isProsecutor",
        baits: i32 = "TheOtherRoles.Bait.bait#",
        bloodies: i32 = "TheOtherRoles.Bloody.bloody#",
        vips: i32 = "TheOtherRoles.Vip.vip#",
        inverts: i32 = "TheOtherRoles.Invert.invert#",
        invert_meetings: i32 = "TheOtherRoles.Invert.meetings",
        chameleons: i32 = "TheOtherRoles.Chameleon.chameleon#",
        swapper_charges: i32 = "TheOtherRoles.Swapper.charges",
        eaten_bodies: i32 = "TheOtherRoles.Vulture.eatenBodies",
        hidden_names: i32 = "TheOtherRoles.TORMapOptions.hidePlayerNames",
        ghosts_see_tasks: i32 = "TheOtherRoles.TORMapOptions.ghostsSeeInformation",
        light_or_dark: i32 = "TheOtherRoles.TORMapOptions.showLighterDarker",
        moved_chameleons: i32 = "TheOtherRoles.Chameleon.lastMoved#",
        snitch_waits: i32 = "TheOtherRoles.Snitch.needsUpdate",
    }
}
il2::statics! {
    /// How many there are of the things that move by themselves.
    pub struct Things {
        garlics: i32 = "TheOtherRoles.Objects.Garlic.garlics#",
        traps: i32 = "TheOtherRoles.Objects.Trap.traps#",
        traces: i32 = "TheOtherRoles.Objects.NinjaTrace.traces#",
        silhouettes: i32 = "TheOtherRoles.Objects.Silhouette.silhouettes#",
        baits: i32 = "TheOtherRoles.Bait.active#",
        bleeding: i32 = "TheOtherRoles.Bloody.active#",
        cuffs_known: i32 = "TheOtherRoles.TheOtherRoles+Deputy.handcuffedKnows#",
        tracker_arrows: i32 = "TheOtherRoles.Tracker.localArrows#",
    }
}

/// One look at the game, taken by each of the two frame routines at its start.
#[derive(Clone, Copy)]
pub struct Look {
    pub who: Who,
    pub me: PlayerControl,
    pub dead: bool,
    pub impostor: bool,
    /// Null outside of a meeting
    pub meeting: MeetingHud,
    /// Counts up whenever `who` differs, or a meeting begins or ends, or the local player dies
    pub version: u32,
}
type Mark = (Who, MeetingHud, bool, bool, usize);
static LAST: MainCell<Cell<(Option<Mark>, u32)>> = MainCell::new(Cell::new((None, 0)));

provide! { role_version = version; }
fn version() -> u32 { LAST.get().1 }
impl Look {
    /// None while the local player or its data is missing: then The Other Roles throws at its first line.
    pub fn take() -> Option<Look> {
        let me = now::me()?;
        let data = now::data(me)?;
        let meeting = MeetingHud::Instance().live().unwrap_or(MeetingHud::NULL);
        let (dead, impostor) = (data.IsDead(), impostor(data));
        let mark = (Who::read(), meeting, dead, impostor, PlayerControl::AllPlayerControls().len());
        let (last, mut version) = LAST.get();
        if last != Some(mark) { version += 1; LAST.set((Some(mark), version)); }
        Some(Look { who: mark.0, me, dead, impostor, meeting, version })
    }
    pub fn am(&self, role: PlayerControl) -> bool { !role.is_null() && role == self.me }
    pub fn in_meeting(&self) -> bool { !self.meeting.is_null() }
}

/// A role is held by somebody who still exists.
pub fn held(p: PlayerControl) -> bool { p.alive() }
pub fn is(p: PlayerControl, role: PlayerControl) -> bool { p == role && p.alive() }
pub fn impostor(d: NetworkedPlayerInfo) -> bool { d.Role().live().is_some_and(|r| r.IsImpostor()) }
pub fn camouflage() -> bool { tor::Camouflager::camouflageTimer() > 0.0 }
/// The Morphling looks like somebody else right now.
pub fn morphed() -> bool { tor::Morphling::morphTimer() > 0.0 }

/// Counts per frame of the fixed update; the slow parts take turns with it.
pub struct Beat(MainCell<Cell<u32>>);
impl Beat {
    pub const fn new() -> Beat { Beat(MainCell::new(Cell::new(0))) }
    pub fn next(&self) -> u32 { let n = self.0.get().wrapping_add(1); self.0.set(n); n }
}
/// Remembers the version something was done for: `if seen.new(look.version) { .. }`
pub struct Seen(MainCell<Cell<u32>>);
impl Seen {
    pub const fn new() -> Seen { Seen(MainCell::new(Cell::new(0))) }
    pub fn is_new(&self, version: u32) -> bool { self.0.replace(version) != version }
}
