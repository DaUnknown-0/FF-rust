//! For the living Trapper: his own traps with their numbers on the map, and what the traps caught can be read again in the chat
//! during the round.
use crate::shared::*;
use ff_base::prelude::*;
use il2::host::Rows;
use tor::{CustomButton_ButtonPositions as Grid, CustomOptionHolder, Helpers, RPCProcedure, RoleInfo, Trap, Trapper};

static MARKS: Opt = Opt::new();
static LOG: Opt = Opt::new();
pub fn create_options() {
    let rate = CustomOptionHolder::trapperSpawnRate();
    let w = With { parent: Some(&rate), ..With::NONE };
    MARKS.on_off(1346, Kind::Crewmate, "Show Own Traps On The Map", true, w);
    MARKS.title("uts.trapperextras.option_map");
    LOG.on_off(1347, Kind::Crewmate, "Trap Log Stays Available", true, w);
    LOG.title("uts.trapperextras.option_log");
    let info = CustomOptionHolder::trapperInfoType();
    place_after(if info.is_null() { &rate } else { &info }, &[&MARKS, &LOG]);
}

/// `entries`: one text per trap, `posted`: how many of them the chat has, `open`: the chat shows the log.
struct State { entries: RefCell<Vec<String>>, posted: Cell<usize>, open: Cell<bool>, marks: RefCell<Vec<(i32, Gc<GameObject>)>> }
static S: MainCell<State> = MainCell::new(State { entries: RefCell::new(Vec::new()), posted: Cell::new(0), open: Cell::new(false), marks: RefCell::new(Vec::new()) });
provide! { trapper_log_open = || S.open.get(); }

// ---- traps on the map
#[repr(C)]
#[derive(Clone, Copy)]
struct Row { id: i32, trap: GameObject }
static TRAPS: Rows<Row> = Rows::new("rows|TheOtherRoles.Objects.Trap|traps|instanceId,trap");
/// The traps of the Trapper are invisible for everybody else: after a shift they change sides.
pub fn set_traps_visible(on: bool) { TRAPS.each(|t| if t.trap.alive() { t.trap.SetActive(on) }) }

fn clear_marks() { for (_, m) in S.marks.take() { if m.alive() { UObject::Destroy(*m); } } }
patch! { MAP = MapBehaviour::M_FixedUpdate, (this: MapBehaviour);
    postfix {
        if !this.HerePoint().alive() || !ShipStatus::Instance().alive() || !living_me(Trapper::trapper()) || !MARKS.bool() {
            if !S.marks.borrow().is_empty() { clear_marks(); }
            return;
        }
        let mut old = S.marks.take();
        let mut now = Vec::with_capacity(old.len());
        TRAPS.each(|t| {
            if !t.trap.alive() { return; }
            let i = old.iter().position(|(id, m)| *id == t.id && m.alive());
            let mark = match i { Some(i) => old.swap_remove(i).1, None => mark(this, t.id).into() };
            // a trap does not move, but the map does when it is another one
            if let (None, Some(p)) = (i, on_map(t.trap.transform().position(), -2.2)) { mark.transform().set_localPosition(p); }
            now.push((t.id, mark));
        });
        for (_, m) in old { if m.alive() { UObject::Destroy(*m); } }
        *S.marks.borrow_mut() = now;
    }
}
/// The picture of the trap on the floor, a bit larger than the player dot, with its number.
fn mark(map: MapBehaviour, id: i32) -> GameObject {
    let (here, sprite) = (map.HerePoint(), Trap::getTrapSprite());
    let r = if sprite.alive() {
        let go = GameObject::named("UTS_TrapMarker");
        go.transform().SetParent_Transform_Boolean(here.transform().parent(), false);
        let r = go.add::<SpriteRenderer>();
        r.set_sprite(sprite);
        let (want, own) = (here.bounds().extents.y, sprite.bounds().extents.y);
        go.transform().set_localScale(Vector3::ONE * if own > 0.00005 && want > 0.00005 { want / own } else { 0.55 } * 1.6);
        r
    } else {
        let r = dot(map, "UTS_TrapMarker");
        r.set_enabled(true);
        r.set_color(Trapper::color());
        r
    };
    r.set_sortingLayerID(here.sortingLayerID());
    r.set_sortingOrder(here.sortingOrder() + 1);
    let go = r.gameObject();
    go.SetActive(true);
    let t = world_text(go.transform(), "TrapNumber", v3(0.0, 0.0, -0.1), 2.2, r, 1);
    let scale = go.transform().localScale().x;
    let back = if scale > 0.001 { 1.0 / scale } else { 1.0 };
    t.transform().set_localScale(v3(back, back, 1.0));
    t.set_text(id.to_string().as_str());
    t.set_color(Color::WHITE);
    t.set_fontStyle(FontStyles::Bold);
    t.set_outlineWidth(0.28);
    t.set_outlineColor(Color32 { r: 0, g: 0, b: 0, a: 255 });
    stream::hide(go);
    go
}

// ---- the log
fn describe(p: PlayerControl) -> String {
    guard(|| match Trapper::infoType() {
        0 => RoleInfo::GetRolesString(p, false, false, true).to_string(),
        1 => tr(if Helpers::isNeutral(p) || p.Data().Role().IsImpostor() { "uts.trapperextras.evil" } else { "uts.trapperextras.good" }),
        _ => p.Data().PlayerName().to_string(),
    }).unwrap_or_else(|_| "?".into())
}
// TOR has just written its log into the meeting's chat, in shuffled order, and now throws the triggered traps away
patch_tor! { CAPTURE = Trap::M_clearRevealedTraps, ();
    prefix {
        if !LOG.bool() || !(living_me(Trapper::trapper()) || Helpers::shouldShowGhostInfo()) { return Run; }
        for t in Trap::traps().to_vec().iter().filter(|t| !t.is_null() && t.revealed()) {
            let caught = t.trappedPlayer();
            if caught.is_null() { continue; }
            let mut text = format!("{} {}:", tr("uts.trapperextras.log_trap"), t.instanceId());
            for p in caught.to_vec().into_iter().filter_map(now::player) { text += "\n  "; text += &describe(p); }
            S.entries.borrow_mut().push(text);
        }
        Run
    }
}
fn clear() { S.entries.borrow_mut().clear(); S.posted.set(0); close(); }
patch_tor! { RESET = RPCProcedure::M_resetVariables, (); postfix { clear(); } }
patch! { JOIN = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { clear(); } }

fn close() { if S.open.replace(false) { if let Some(c) = now::hud().and_then(|h| h.Chat().live()) { c.ForceClosed(); } } }
fn open() {
    let Some(chat) = now::hud().and_then(|h| h.Chat().live()) else { return };
    S.open.set(true);
    chat.SetVisible(true);
    if !chat.IsOpenOrOpening() { chat.Toggle(); }
    let Some(me) = now::me() else { return };
    let new: Vec<String> = S.entries.borrow().iter().skip(S.posted.get()).cloned().collect();
    if S.posted.get() == 0 { chat.AddChat(me, Helpers::cs(Trapper::color(), tr("uts.trapperextras.log_title").as_str()), true); }
    if S.posted.get() == 0 && new.is_empty() { chat.AddChat(me, tr("uts.trapperextras.log_empty").as_str(), true); }
    for text in new { chat.AddChat(me, text.as_str(), true); S.posted.set(S.posted.get() + 1); }
}
fn clicked() { if S.open.get() { close(); } else if let Err(e) = guard(open) { S.open.set(false); error!("[TrapperExtras] trap log view failed: {e}"); } }
// the living do not talk during a round: this chat is for reading
patch! { SEND = ChatController::M_SendChat, (this: ChatController); prefix { if S.open.get() { Skip } else { Run } } }
every_frame! { WATCH @4; {
    if S.open.get() && (now::meeting() || !now::hud().and_then(|h| h.Chat().live()).is_some_and(|c| c.IsOpenOrOpening())) { S.open.set(false); }
} }
fn shown() -> bool { living_me(Trapper::trapper()) && LOG.bool() }
patch! { HUD = HudManager::M_Start, (this: HudManager);
    postfix @LOW {
        let b = RoleButton { click: clicked, shown, usable: || true, meeting_ends: close, icon: Trapper::getButtonSprite(), at: Grid::upperRowRight(), key: KEY_L, text: &tr("uts.trapperextras.button") }.add(this);
        b.set_Timer(0.0);
    }
}
