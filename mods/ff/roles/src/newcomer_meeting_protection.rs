//! In a meeting a protected player (newcomer, first victim of the last round) can neither be voted out nor guessed nor swapped.
use crate::shared::*;
use ff_base::prelude::*;
use tor::{MeetingHudPatch, RPCProcedure, SoundEffectsManager, Swapper};

const SKIP_VOTE: u8 = 253;
/// The text for whoever tries, None when the player is not protected.
fn no_vote(id: u8) -> Option<&'static str> {
    if ports::newcomer_shield().blocks_votes && ports::newcomer_shielded(id) { return Some("uts.newcomershield.vote_blocked"); }
    if ports::early_death_shield().blocks_votes && ports::early_death_shielded(id) { return Some("uts.earlydeath.vote_blocked"); }
    None
}
fn no_guess(id: u8) -> Option<&'static str> {
    if ports::newcomer_shield().blocks_guesses && ports::newcomer_shielded(id) { return Some("uts.newcomershield.kill_blocked"); }
    if ports::early_death_shield().blocks_guesses && ports::early_death_shielded(id) { return Some("uts.earlydeath.kill_blocked"); }
    None
}
fn tell_me(key: &str) {
    if let (Some(chat), Some(me)) = (now::hud().and_then(|h| h.Chat().live()), now::me()) { chat.AddChat(me, tr(key).as_str(), true); }
}

patch_tor! { SWAP = RPCProcedure::M_swapperSwap, (first: u8, second: u8);
    prefix {
        if no_vote(first).or_else(|| no_vote(second)).is_none() || !ports::everyone_has_mod() { return Run; }
        rlog!("[NewcomerMeetingProtection] a swap with a protected newcomer ({first}/{second}) was refused.");
        if is_me(Swapper::swapper()) { Swapper::set_charges(Swapper::charges() + 1); }
        Skip
    }
}
// Runs where votes are counted, on the host: one player with the mod is enough. A vote of somebody else becomes a skip.
patch! { VOTE = MeetingHud::M_CastVote, (this: MeetingHud, voter: u8, suspect: u8);
    prefix {
        if suspect == SKIP_VOTE { return Run; }
        let Some(key) = no_vote(suspect) else { return Run };
        rlog!("[NewcomerMeetingProtection] refused a vote by {voter} against protected newcomer {suspect}.");
        if now::me().is_some_and(|p| p.PlayerId() == voter) { tell_me(key); return Skip; }
        suspect = SKIP_VOTE;
        Run
    }
}
// Only for the eye: the buttons of a protected player are grey. They are visible on the chosen plate only.
patch! { GREY = MeetingHud::M_Update, (this: MeetingHud);
    postfix {
        if !ports::newcomer_shield().active && !ports::early_death_shield().active { return; }
        for plate in this.playerStates().iter().filter(|p| p.alive() && engine::active_self(p.Buttons())) {
            if no_vote(plate.TargetPlayerId()).is_none() { continue; }
            let buttons = plate.Buttons().transform();
            for i in 0..buttons.childCount() {
                let b = buttons.GetChild(i);
                if b.name().is("CancelButton") { continue; }
                if let Some(p) = b.get::<PassiveButton>().live() { p.set_enabled(false); }
                if let Some(r) = b.get::<SpriteRenderer>().live() { r.set_color(Palette::DisabledClear()); }
            }
        }
    }
}
// Every client kills a guessed player by itself, so the shot has to be stopped before it is sent.
patch_tor! { GUESS = MeetingHudPatch::M_guesserOnClick, (target: i32, meeting: MeetingHud);
    prefix {
        if !meeting.alive() { return Run; }
        let Some(plate) = meeting.playerStates().slice().get(target as usize).copied().and_then(|p| p.live()) else { return Run };
        let id = plate.TargetPlayerId();
        let Some(key) = no_guess(id) else { return Run };
        if !stream::mute_sound() { let _ = guard(|| SoundEffectsManager::play("fail", 0.8, false, false)); }
        tell_me(key);
        rlog!("[NewcomerMeetingProtection] refused to open the guess UI on protected newcomer {id}.");
        Skip
    }
}
patch_tor! { SHOT = RPCProcedure::M_guesserShoot, (killer: u8, dying: u8, guessed: u8, role: u8);
    prefix {
        if dying == killer || no_guess(dying).is_none() { return Run; }
        if !ports::everyone_has_mod() {
            rlog!("[NewcomerMeetingProtection] a protected newcomer ({dying}) was guessed, but not every client has this mod - letting the shot through to avoid a life/death desync.");
            return Run;
        }
        rlog!("[NewcomerMeetingProtection] blocked a guesser shot on protected newcomer {dying}.");
        Skip
    }
}
