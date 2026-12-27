//! A scream when a VIP gets killed. TOR flashes the screen of every player at that moment, so it gives nothing away. Like the
//! flash it covers kills only, not votes and guesses.
use ff_base::prelude::*;

il2::cfg! { ON: bool = ("Sounds", "VipDeathScream", true, "Play a scream when a player with the VIP modifier gets killed. Everybody already sees TOR's VIP flash at that moment, so the sound gives nothing away. Only affects your own game."); }
static SCREAM: Cue = Cue::new("uts_vipdeath", asset!("uts_vipdeath.ogg"));

on_load! { menu::external_toggle(|| tr("uts.options.vip_scream_toggle"), || ON.get(), |on| ON.set(on)); }
patch! { KILL = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, flags: MurderResultFlags);
    postfix {
        // A blocked kill leaves the target alive.
        if !ON.get() || !target.alive() || !now::dead(target) { return; }
        if tor::Vip::vip().to_vec().iter().any(|p| p.alive() && p.PlayerId() == target.PlayerId()) { SCREAM.play(0.8); }
    }
}
// Decoded before anybody can die.
patch! { ROUND = IntroCutscene::M_OnDestroy, (this: IntroCutscene); postfix { if ON.get() && tor::Vip::vip().len() > 0 { SCREAM.warm(); } } }
