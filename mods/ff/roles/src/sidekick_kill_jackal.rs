//! A Sidekick who can kill may also kill the Jackal, when no impostor can become a Sidekick.
use crate::shared::*;
use ff_base::prelude::*;
use tor::{CustomOptionHolder, Jackal, List_PlayerControl, Mini, PlayerControlFixedUpdatePatch as Tor, Sidekick};

static ON: Opt = Opt::new();
pub fn create_options() {
    let anchor = CustomOptionHolder::jackalCanCreateSidekickFromImpostor();
    ON.on_off(1240, Kind::Neutral, "Sidekick Can Kill Jackal (Needs Sidekick Can Kill)", false, With { parent: Some(&anchor), inverted: true, ..With::NONE });
    ON.title("uts.sidekickkilljackal.option_name");
    place_after(&anchor, &[&ON]);
}
// TOR leaves the Jackal out of the Sidekick's targets: this looks once more, without that
patch_tor! { TARGET = Tor::M_sidekickSetTarget, ();
    postfix {
        if !ON.bool() || !is_me(Sidekick::sidekick()) || !Sidekick::canKill() || Jackal::canCreateSidekickFromImpostor() || !living(Jackal::jackal()) { return; }
        let not = List_PlayerControl::new();
        let mini = Mini::mini();
        if mini.alive() && !Mini::isGrownUp() { not.add(&mini); }
        let target = Tor::setTarget(false, false, &not, PlayerControl::NULL);
        Sidekick::set_currentTarget(target);
        Tor::setPlayerOutline(target, Palette::ImpostorRed());
    }
}
