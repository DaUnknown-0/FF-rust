//! What one package needs from another. The packages do not know each other: the one that has the function hands it in with
//! `provide!`, the others call it here. Without a provider the call answers with the value after `=`.
//! ```ignore
//! provide! { draft_running = running; }         // in the package that has it, at top level
//! if ports::draft_running() { .. }              // anywhere else
//! ```
//! A new one is one line here. Keep them few: a small pure helper belongs into this crate instead.
use crate::payload::Payload;
use crate::version::Version;
use game::*;
use il2::prelude::*;
use tor::DeadPlayer;

macro_rules! ports { ($($(#[$m:meta])* fn $n:ident($($a:ident : $t:ty),*) $(-> $r:ty)? = $d:expr;)*) => {
    #[doc(hidden)]
    #[allow(non_upper_case_globals)]
    pub mod slot { use super::*; $(pub static $n: MainCell<Cell<Option<fn($($t),*) $(-> $r)?>>> = MainCell::new(Cell::new(None));)* }
    $($(#[$m])* #[allow(clippy::unused_unit)] pub fn $n($($a: $t),*) $(-> $r)? { match slot::$n.get() { Some(f) => f($($a),*), None => { $(let _ = &$a;)* $d } } })*
}; }
#[macro_export]
macro_rules! provide { ($($n:ident = $f:expr;)*) => { il2::on_load! { $($crate::ports::slot::$n.set(Some($f));)* } }; }

ports! {
    // ---- lobby
    /// UsefulVersionHandshake.EveryoneHasMod: every connected player runs this same build.
    fn everyone_has_mod() -> bool = false;
    /// BuildMismatchMessage: who does not, one line each, "" when all are fine.
    fn mismatch_message() -> String = String::new();
    /// Has this client announced the mod (playerVersions.ContainsKey)?
    fn client_has_mod(client: i32) -> bool = false;
    /// The host of this lobby has announced the mod.
    fn host_has_mod() -> bool = false;
    /// UTSRejoin.RememberCurrentLobby
    fn remember_lobby() = ();
    /// UTSModSync.AnythingFetched
    fn mods_fetched() -> bool = false;
    /// UTSModInventory.inventories: catalog id, state (0 missing, 1 active, 2 switched off) and version of every mod this client has reported
    fn mod_inventory(client: i32) -> Option<Vec<(u8, u8, Option<Version>)>> = None;
    /// UTSModSync.Rows: catalog id and version of every mod the host runs. None: the host has sent no inventory.
    fn host_mods() -> Option<Vec<(u8, Version)>> = None;
    /// LobbyMenuUI.Instance.Close
    fn close_lobby_menu() = ();
    // ---- music
    /// DraftMusic.DraftRunning: TOR's role draft is on screen.
    fn draft_running() -> bool = false;
    /// DraftEndPacing.Skipping
    fn draft_skipping() -> bool = false;
    /// The intro or the trailer film is playing (IntroFilm.IsPlaying).
    fn film_playing() -> bool = false;
    // ---- roles
    /// MayorSplitVote.SplitFor: the player the Mayor's second vote went to, 255 for none.
    fn split_vote(states: Arr<MeetingHud_VoterState>) -> u8 = 255;
    /// BomberArmoredFix.InSelfCheck
    fn armor_self_check() -> bool = false;
    /// DraftLawyerConflict.SelectionForSync: the selection an option is sent with.
    fn selection_for_sync(option: &tor::CustomOption) -> i32 = option.selection();
    /// TrapperExtras.LogViewOpen
    fn trapper_log_open() -> bool = false;
    /// TricksterAvatarSabotage.IsMixupActive
    fn mixup_active() -> bool = false;
    // ---- modifiers
    /// LoverRevenger.revenger, killerId and revengerMode
    fn revenger() -> (Option<u8>, u8, i32) = (None, 255, 0);
    /// LoverRevenger.ValidateIncoming, for AuditFixA_RpcBoundary
    fn revenger_message_ok(sender: PlayerControl, data: &mut Payload) -> bool = true;
    /// MultiModifiers.AnyWholeArmor
    fn any_whole_armor() -> bool = false;
    /// MultiModifiers.BlockAtKillButton
    fn block_at_kill_button(target: PlayerControl) -> bool = false;
    /// MultiModifiers.IsYoungExtraMini
    fn young_extra_mini(p: PlayerControl) -> bool = false;
    /// MultiModifiers.Size, for TorFrameDiet: the size of an extra Mini. Asked every physics step for every player.
    /// Some(growing progress 0..1) when this player is drawn as an extra Mini right now (camouflage, morph and mixup checked).
    fn mini_size(p: PlayerControl) -> Option<f32> = None;
    /// What MultiModifiers.miniUpdate appends to a name, as UTF-16. Asked every frame for every name: answer without an allocation.
    fn name_suffix(player: u8, out: &mut Vec<u16>) = ();
    // ---- shields
    /// NewcomerShield.IsShielded
    fn newcomer_shielded(player: u8) -> bool = false;
    /// NewcomerShield.Active, BlocksVotes, BlocksGuesses
    fn newcomer_shield() -> ShieldState = ShieldState::default();
    /// EarlyDeathShield.IsShielded
    fn early_death_shielded(player: u8) -> bool = false;
    /// EarlyDeathShield.Active, BlocksVotes, BlocksGuesses
    fn early_death_shield() -> ShieldState = ShieldState::default();
    /// FFKillCheckGuard.Ensure
    fn ensure_kill_check(who: &str, always: bool) -> bool = false;
    /// UTSAttackRules.Evaluate: Some(true) the attack is allowed, Some(false) it is not, None no rule has an opinion
    fn attack_rule(source: PlayerControl, target: PlayerControl) -> Option<bool> = None;
    /// ShieldNotice.ResetRound
    fn reset_shield_notices() = ();
    // ---- stats
    /// SessionStats.RoundCaptured
    fn round_captured(round: &Round) = ();
    /// SessionStats.CountShield
    fn count_shield(player: u8) = ();
    /// SessionStats.RenameKey
    fn rename_stats_key(old: &str, new: &str) -> bool = false;
    /// SessionStats.ClearRoundCounts
    fn clear_round_counts() = ();
    /// SessionStatsUI.LinkName: a name in a list that opens the player's page.
    fn link_name(row: GameObject, top_left: Vector2, size: Vector2, player: u8) = ();
    /// GhostKillFeed.CauseOf, Describe, Who
    fn cause_of(dead: &DeadPlayer) -> String = String::new();
    fn describe_death(dead: &DeadPlayer, roles: bool) -> String = String::new();
    fn who(p: PlayerControl, roles: bool) -> String = { let n = crate::people::name(p); if n.is_empty() { "?".into() } else { n } };
    /// ColorblindLabels.On
    fn colorblind_on() -> bool = false;
    // ---- replay
    /// RoundReplay.ShouldShowButton
    fn replay_button() -> bool = false;
    fn open_replay() = ();
    fn close_replay() = ();
    /// LobbyReturnWatch.VisibleHeight: the space its card takes at the top left, 0 while hidden.
    fn return_card_height() -> f32 = 0.0;
    // ---- settings
    /// SettingsOverlayView.OverlayOpen: TOR's F1 list is on screen.
    fn overlay_open() -> bool = false;
    /// SettingsOverlayView.SubPage
    fn overlay_sub_page() -> i32 = 0;
    /// PacedOptionSync.QueueFullSync
    fn queue_full_sync() = ();
    /// The switch "hard input lock" in the config of the search window.
    fn hard_input_lock() -> bool = true;
    // ---- manager
    /// AuditFixD_PluginInstall.Install: writes a plugin DLL, "" when done, else the error.
    fn install_plugin(path: &str, bytes: &[u8], mod_name: &str, version: &str) -> String = "not available".into();
    /// ModManagerUI is open (it stands above the other menus).
    fn mod_manager_open() -> bool = false;
    /// ModManagerButton.Current in the main menu, and where the config puts it (parts of the screen)
    fn mod_manager_button() -> (GameObject, f32, f32) = (GameObject::NULL, 0.8, 0.21);
    /// Short tag of the mod whose options come from this assembly ("UC"), for the settings list and the search (SettingsOverlayView.TagByAssembly).
    fn option_tag(assembly: &str) -> Option<&'static str> = None;
    // ---- cosmetics
    /// StartupHats.Loading
    fn hats_loading() -> bool = false;
    /// UTSPets.LiveIds
    fn live_pet_ids() -> Vec<String> = Vec::new();
    // ---- frame
    /// Counts up whenever somebody gets, loses or changes a role of The Other Roles. 0: nobody is looking.
    fn role_version() -> u32 = 0;
    // ---- fixes
    /// AuditFixA_RpcBoundary.ArmorAttempt
    fn armor_attempt(sender: PlayerControl, target: u8) -> bool = true;
}
/// A shield that is given out for a round.
#[derive(Clone, Copy, Default)]
pub struct ShieldState { pub active: bool, pub blocks_votes: bool, pub blocks_guesses: bool }
/// One player in one finished round (SessionStats.RoundEntry).
#[derive(Clone, Debug)]
pub struct RoundEntry {
    pub code: String, pub name: String,
    /// 0 crew, 1 impostor, 2 neutral
    pub team: u8,
    pub role: String,
    /// `RoundEntry::SURVIVED` or the number of DeadPlayer.CustomDeathReason
    pub reason: i32,
    pub killer_code: String, pub meetings: i32, pub kills: i32,
    /// Survived share of the gameplay time, -1 unknown (disconnect)
    pub share: f32,
    pub won: bool,
    /// Counters of other mods' titles: id and count
    pub extra: Vec<(String, i32)>,
    /// Gameplay seconds (meetings left out) at death, -1 survived or unknown
    pub death_seconds: f32,
}
impl RoundEntry { pub const SURVIVED: i32 = -1; }
impl Default for RoundEntry { fn default() -> Self { RoundEntry { code: String::new(), name: String::new(), team: 0, role: String::new(), reason: 0, killer_code: String::new(), meetings: 0, kills: 0, share: 0.0, won: false, extra: Vec::new(), death_seconds: -1.0 } } }
/// SessionStats.RoundRecord without the parts that the end screen adds. Times are UTC, seconds since 1970.
#[derive(Clone, Debug, Default)]
pub struct Round { pub entries: Vec<RoundEntry>, pub start: i64, pub end: i64, pub gameplay_seconds: f32, pub map_id: i32, pub map_name: String }
