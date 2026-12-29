//! What one part of Cold Case needs from another (the parts do not know each other). The one that has the function hands it in with
//! `cc_base::provide!`, the others call it here; without a provider the answer is the value after `=`. The name in C# stands above each.
//! ```ignore
//! cc_base::provide! { drop_snow = drop_snow; }      // in the part that has it, at top level
//! ports::drop_snow(p, 0.6, 3.0)                     // anywhere else
//! ```
use season::prelude::*;

#[macro_export]
macro_rules! provide { ($($n:ident = $f:expr;)*) => { il2::on_load! { $($crate::ports::slot::$n.set(Some($f));)* } }; }

common::ports! {
    // ---- cc-looks
    /// WinterCostumes.HatsRegistered, their ids: "hat_Winter_Elf", ..
    fn costume_hats() -> Vec<String> = Vec::new();
    /// WinterBody.BodylessHats: the picture of this hat is the whole figure.
    fn bodyless(hat: &str) -> bool = false;
    /// WinterBoots.Wanted: the boots of St. Nicholas are part of this game, so the effects of the cookies run even without cookies.
    fn boots_wanted() -> bool = false;
    /// WinterBoots.OnOpened: the gift of this player has been resolved (every client, before the card of the effect).
    fn boot_opened(player: u8) = ();
    /// WinterBoots.CardSprite: the rod or a gift, for the card.
    fn boot_picture(rod: bool) -> Sprite = Sprite::NULL;

    // ---- cc-cookies
    /// CookieSettings.Enabled: the menu switch, for everybody in the lobby. `set_cookies` is the host's.
    fn cookies_on() -> bool = false;
    fn set_cookies(on: bool) = ();
    /// WinterCookies.Running: effects can be at work in this round.
    fn cookies_running() -> bool = false;
    /// WinterCookies.poisoned: the Burnt Cookie took him in this round.
    fn poisoned(player: u8) -> bool = false;
    /// WinterCookies.HostResolve with index 252: what was in his boot. The rod is ExtraChore, a gift CinnamonStick or PeekAPop. Host only.
    fn boot_gift(player: PlayerControl, gift: BootGift) = ();
    /// CookieWinter.CanThrow, UseCharge, OnBallHit: the Snowball Pocket lets him throw in a round.
    fn may_throw(player: PlayerControl) -> bool = false;
    fn use_ball(player: u8) -> bool = false;
    fn ball_hit(player: PlayerControl) = ();

    // ---- cc-extras
    /// WinterSnowballs.WhitenFor: snow sticks to him.
    fn whiten(player: u8, seconds: f32) = ();
    /// WinterSnowballs.Puff: so many drifting puffs, colour, life, size.
    fn puff(at: Vector2, n: i32, tint: Color, life: f32, scale: f32) = ();
    /// WinterSnowballs.DropOn: a big ball falls on him, `fall` seconds later he is white for `white` seconds.
    fn drop_snow(on: PlayerControl, fall: f32, white: f32) = ();
    /// WinterSnowmen.BaseSprite, ScarfSprite
    fn snowman() -> Sprite = Sprite::NULL;
    fn snowman_scarf() -> Sprite = Sprite::NULL;
    /// WinterKrampus.HostHunt: he comes for this one, 20 seconds. False: he is out already. Host only.
    fn krampus_hunts(prey: PlayerControl) -> bool = false;

    // ---- cc-maps
    /// GlacierIceWorld.Current.OnIce: the rink of Glacier Lodge has its own rule for sliding.
    fn on_rink(at: Vector2) -> bool = false;
    /// WinterManorWorld.IsIndoor, PolarWinterWorld.IsIndoor: under a roof of Hollowmere Winter, in a car of the train.
    fn manor_indoor(at: Vector2) -> bool = false;
    fn train_indoor(at: Vector2) -> bool = false;
}
/// What lies in a boot of St. Nicholas (WinterBoots.HostOpen).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BootGift { CinnamonStick, PeekAPop, Rod }
