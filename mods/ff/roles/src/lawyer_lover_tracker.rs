//! The Lawyer sees the client on the map, and Lovers each other, if the host wants it also in a meeting (where they were last).
use crate::shared::*;
use ff_base::prelude::*;
use tor::{CustomOptionHolder, Lawyer, Lovers, RPCProcedure};

static LAWYER: Opt = Opt::new();
/// draft_lawyer_conflict puts its option below this one.
pub static LAWYER_MEETING: Opt = Opt::new();
static LOVER: Opt = Opt::new();
static LOVER_MEETING: Opt = Opt::new();
pub fn create_options() {
    LAWYER.on_off(1280, Kind::Neutral, "Lawyer Knows Target Position", false, With { parent: Some(&CustomOptionHolder::lawyerSpawnRate()), ..With::NONE });
    LAWYER.title("uts.lawyerlovertracker.lawyer_round");
    LAWYER_MEETING.on_off(1281, Kind::Neutral, "...Last Position Visible In Meeting", false, With { parent: Some(LAWYER.opt()), ..With::NONE });
    LAWYER_MEETING.title("uts.lawyerlovertracker.meeting_suffix");
    LOVER.on_off(1282, Kind::Modifier, "Lover Knows Partner Position", false, With { parent: Some(&CustomOptionHolder::modifierLover()), ..With::NONE });
    LOVER.title("uts.lawyerlovertracker.lover_round");
    LOVER_MEETING.on_off(1283, Kind::Modifier, "...Last Position Visible In Meeting", false, With { parent: Some(LOVER.opt()), ..With::NONE });
    LOVER_MEETING.title("uts.lawyerlovertracker.meeting_suffix");
    place_after(&CustomOptionHolder::lawyerCanCallEmergency(), &[&LAWYER, &LAWYER_MEETING]);
    place_after(&CustomOptionHolder::modifierLoverEnableChat(), &[&LOVER, &LOVER_MEETING]);
}

/// `last` and `at`: whom I follow and where they were, `dressed`: player and colour the marker was painted with.
struct State { last: Held<PlayerControl>, at: Cell<Vector3>, next: Cell<f32>, marker: Held<SpriteRenderer>, dressed: Cell<Option<(u8, i32)>> }
static S: MainCell<State> = MainCell::new(State { last: Held::new(PlayerControl::NULL), at: Cell::new(Vector3::ZERO), next: Cell::new(0.0), marker: Held::new(SpriteRenderer::NULL), dressed: Cell::new(None) });
patch_tor! { RESET = RPCProcedure::M_resetVariables, (); postfix { S.last.set(PlayerControl::NULL); S.dressed.set(None); } }

/// Whom I may follow, and whether their last position may be seen in a meeting.
fn target() -> Option<(PlayerControl, bool)> {
    if LAWYER.bool() && is_me(Lawyer::lawyer()) { if let Some(t) = Lawyer::target().live() { return Some((t, LAWYER_MEETING.bool())); } }
    if !LOVER.bool() || !is_me(Lovers::lover1()) && !is_me(Lovers::lover2()) { return None; }
    Lovers::otherLover(PlayerControl::LocalPlayer()).live().map(|p| (p, LOVER_MEETING.bool()))
}
fn follow(p: PlayerControl) { S.last.set(p); S.at.set(p.transform().position()); }
every_frame! { TICK @4; {
    if !LAWYER.bool() && !LOVER.bool() { return; }
    let Some(hud) = now::hud() else { return };
    if now::meeting() {
        stay();
        // the map can be opened in a meeting when there is something to see on it
        if !S.last.get().is_null() && target().is_some_and(|t| t.1) { if let Some(b) = hud.MapButton().live() { if !engine::active_self(b.gameObject()) { b.gameObject().SetActive(true); } } }
        return;
    }
    let t = engine::time();
    if t < S.next.get() { return; }
    S.next.set(t + 0.25);
    if let Some((p, _)) = target() { follow(p); }
} }
patch! { MAP = MapBehaviour::M_FixedUpdate, (this: MapBehaviour);
    postfix {
        let target = target();
        if !now::meeting() { if let Some((p, _)) = target { follow(p); } }
        let seen = target.filter(|t| t.1 || !now::meeting()).and(S.last.get().some()).map(|p| (p, S.at.get()));
        let mut m = S.marker.get();
        let Some((player, at)) = seen else {
            if m.alive() && engine::active_self(m.gameObject()) { m.gameObject().SetActive(false); }
            return;
        };
        if !m.alive() {
            m = dot(this, "UsefulLawyerLoverMarker");
            stream::hide(m.gameObject());
            m.set_enabled(true);
            S.marker.set(m);
            S.dressed.set(None);
        }
        let Some(at) = on_map(at, -2.1) else { return };
        m.transform().set_localPosition(at);
        if player.alive() {
            let now = Some((player.PlayerId(), player.CurrentOutfit().ColorId()));
            if S.dressed.get() != now { player.SetPlayerMaterialColors(m); S.dressed.set(now); }
        }
        if !engine::active_self(m.gameObject()) { m.gameObject().SetActive(true); }
    }
}
