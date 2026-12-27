//! The blood trail of the Bloody modifier: fewer drops, and in the colour of the latest victim.
use ff_base::prelude::*;
use std::collections::HashMap;

il2::cfg! { MIN_DISTANCE: f32 = ("Bloody", "MinDropDistance", 0.35, "Minimum distance (in world units) a bloody player must travel before a new blood trail drop is spawned. Higher = fewer blood objects = less lag. 0 disables throttling."); }
static LAST: MainCell<RefCell<Option<HashMap<u8, Vector2>>>> = MainCell::new(RefCell::new(None));

patch_tor! { DROP = tor::Bloodytrail::M_new, (this: tor::Bloodytrail, player: PlayerControl, victim: PlayerControl);
    prefix {
        let min = MIN_DISTANCE.get();
        if !player.alive() || min <= 0.0 { return Run; }
        let at = player.transform().position().xy();
        let mut l = LAST.borrow_mut();
        let l = l.get_or_insert_default();
        if l.get(&player.PlayerId()).is_some_and(|p| p.distance(at) < min) { return Skip; }
        l.insert(player.PlayerId(), at);
        Run
    }
}
patch_tor! { RESET = tor::RPCProcedure::M_resetVariables, (); postfix { *LAST.borrow_mut() = None; } }
// TOR keeps the first victim of a killer for the whole game and drops a second one while the first trail still runs.
patch_tor! { VICTIM = tor::RPCProcedure::M_bloody, (killer: u8, victim: u8);
    prefix {
        tor::Bloody::active().set(&killer, &tor::Bloody::duration());
        tor::Bloody::bloodyKillerMap().set(&killer, &victim);
        Skip
    }
}
