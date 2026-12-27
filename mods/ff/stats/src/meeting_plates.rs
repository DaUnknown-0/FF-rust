//! Two small marks on the plates of a meeting: who died since the last one (below the name), and the player's own notes
//! "?", "SUS" and "SAFE" by right click (above it). Under the title stands how many died, and how to make notes. Only this
//! player sees them.
use ff_base::prelude::*;

il2::cfg! {
    DEATHS: bool = ("FreshDeaths", "Enabled", true, "In meetings, mark players who died since the last meeting with 'NEW' and the reported body with 'BODY'. Local only.");
    NOTES: bool = ("MeetingNotes", "Enabled", true, "Right-click a player's plate in a meeting to note '?', 'SUS' or 'SAFE'. The note stays for the round. Only you see it.");
}
const NOTE: [(&str, Color); 3] = [("?", Color::rgb(1.0, 0.85, 0.25)), ("SUS", Color::rgb(1.0, 0.30, 0.27)), ("SAFE", Color::rgb(0.35, 0.92, 0.45))];
const HINT: &str = "Right-click a player: <color=#FFD940>?</color> / <color=#FF4D45>SUS</color> / <color=#59EB73>SAFE</color> (only you see it)";
const NOBODY: u8 = 255;

/// What the marks on screen were drawn from: the plates, the two switches, the changes and the language.
type Drawn = (usize, usize, bool, bool, u32, i32);
struct State {
    /// Who was alive after the last meeting. None: this is the first one.
    alive: RefCell<Option<Vec<u8>>>,
    fresh: RefCell<Vec<u8>>, body: Cell<u8>, first: Cell<bool>, in_meeting: Cell<bool>,
    /// Player and index in `NOTE`.
    notes: RefCell<Vec<(u8, usize)>>,
    changes: Cell<u32>, drawn: Cell<Option<Drawn>>,
}
static S: MainCell<State> = MainCell::new(State {
    alive: RefCell::new(None), fresh: RefCell::new(Vec::new()), body: Cell::new(NOBODY), first: Cell::new(true), in_meeting: Cell::new(false),
    notes: RefCell::new(Vec::new()), changes: Cell::new(0), drawn: Cell::new(None),
});

pub fn clear() {
    S.alive.take();
    S.fresh.borrow_mut().clear();
    S.notes.borrow_mut().clear();
    (S.body.set(NOBODY), S.first.set(true), S.in_meeting.set(false));
    changed();
}
pub fn round_starts() { clear(); S.alive.replace(Some(alive_now())); }
fn changed() { S.changes.set(S.changes.get().wrapping_add(1)) }
fn alive_now() -> Vec<u8> { now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.IsDead() && !d.Disconnected())).map(|p| p.PlayerId()).collect() }

patch! { MEETING = PlayerControl::M_StartMeeting, (this: PlayerControl, target: NetworkedPlayerInfo); prefix {
    let body = target.live().map_or(NOBODY, |t| t.PlayerId());
    let before = S.alive.borrow();
    let mut fresh: Vec<u8> = now::players().into_iter().filter(|p| now::dead(*p)).map(|p| p.PlayerId()).filter(|id| before.as_ref().is_none_or(|a| a.contains(id))).collect();
    if body != NOBODY && !fresh.contains(&body) { fresh.push(body); }
    info!("[FreshDeaths] meeting: {} new death(s), body {}", fresh.len(), if body == NOBODY { "none".into() } else { body.to_string() });
    (S.body.set(body), S.first.set(before.is_none()), S.in_meeting.set(true));
    S.fresh.replace(fresh);
    changed();
    Run
} }

every_frame! { PLATES @4; {
    let hud = MeetingHud::Instance();
    if !hud.alive() {
        if !S.in_meeting.get() || now::exile() { return; }
        S.in_meeting.set(false);
        S.drawn.set(None);
        let alive = alive_now();
        info!("[FreshDeaths] after the meeting: {} alive", alive.len());
        S.alive.replace(Some(alive));
        return;
    }
    stay();
    let (deaths, notes, plates) = (DEATHS.get(), NOTES.get(), hud.playerStates());
    if notes && Input::GetMouseButtonDown(1) { click(hud); }
    let want = (hud.0 as usize, plates.0 as usize, deaths, notes, S.changes.get(), loc::epoch());
    if S.drawn.replace(Some(want)) != Some(want) { draw(hud, deaths, notes); }
} }

/// No note, "?", SUS, SAFE, no note: the next one for the plate under the mouse. Not for oneself.
fn click(hud: MeetingHud) {
    let Some(camera) = Camera::main().live().filter(|_| !chat_open()) else { return };
    let at = camera.ScreenToWorldPoint(Input::mousePosition());
    let hit = |a: &PlayerVoteArea| a.alive() && a.gameObject().activeInHierarchy() && a.Background().live().is_some_and(|b| { let b = b.bounds(); (at.x - b.center.x).abs() <= b.extents.x && (at.y - b.center.y).abs() <= b.extents.y });
    let Some(id) = hud.playerStates().iter().find(hit).map(|a| a.TargetPlayerId()).filter(|id| now::me().is_none_or(|m| m.PlayerId() != *id)) else { return };
    let mut notes = S.notes.borrow_mut();
    match notes.iter().position(|n| n.0 == id) {
        None => notes.push((id, 0)),
        Some(i) if notes[i].1 + 1 < NOTE.len() => notes[i].1 += 1,
        Some(i) => { notes.remove(i); }
    }
    changed();
}
pub fn chat_open() -> bool { now::hud().and_then(|h| h.Chat().live()).is_some_and(|c| c.IsOpenOrOpening()) }

fn draw(hud: MeetingHud, deaths: bool, notes: bool) {
    let (fresh, body, noted) = (S.fresh.borrow(), S.body.get(), S.notes.borrow());
    for a in hud.playerStates().iter().filter(|a| a.alive()) {
        let id = a.TargetPlayerId();
        let death = if !deaths { None } else if id == body { Some(("uts.freshdeaths.body", Color::rgb(1.0, 0.33, 0.3))) } else if fresh.contains(&id) { Some(("uts.freshdeaths.new", Color::rgb(1.0, 0.62, 0.2))) } else { None };
        mark(a, "UTSFreshDeath", -0.21, death.map(|(key, c)| (tr(key), c)));
        let note = noted.iter().find(|n| notes && n.0 == id).map(|n| NOTE[n.1]);
        mark(a, "UTSMeetingNote", 0.21, note.map(|(text, c)| (text.into(), c)));
    }
    // There is room for one line: the hint, until the first note, goes behind the number of the dead.
    let hint = notes && noted.is_empty();
    let line = deaths.then(|| {
        let key = if S.first.get() { "uts.freshdeaths.first" } else { "uts.freshdeaths.since" };
        let text = if fresh.is_empty() { tr(&format!("{key}_none")) } else { trf(key, &[&format!("<color=#FF9E33>{}</color>", fresh.len())]) };
        if hint { format!("{text}   |   {HINT}") } else { text }
    });
    below_title(hud, "UTSFreshDeathLine", 1.4, 0.95, line);
    below_title(hud, "UTSMeetingNoteHint", 1.35, 0.9, (hint && !deaths).then(|| HINT.into()));
}
/// The text of a copy, made when it is needed the first time.
fn put(parent: Transform, name: &str, text: Option<&str>, make: impl FnOnce() -> Option<TextMeshPro>) -> Option<TextMeshPro> {
    let old = parent.Find(name).live().and_then(|t| t.get::<TextMeshPro>().live());
    let t = old.or_else(|| { text?; let t = make()?; t.set_name(name); Some(t) })?;
    t.gameObject().SetActive(text.is_some());
    t.set_text(text?);
    Some(t)
}
fn mark(a: PlayerVoteArea, name: &str, y: f32, what: Option<(String, Color)>) {
    let t = put(a.transform(), name, what.as_ref().map(|w| w.0.as_str()), || {
        let t = instantiate(a.NameText().live()?, a.transform());
        t.transform().set_localPosition(v3(1.3, y, -1.6));
        t.transform().set_localScale(Vector3::ONE);
        t.set_alignment(TextAlignmentOptions::Right);
        t.set_enableAutoSizing(false);
        t.set_fontSize(1.6);
        t.set_fontStyle(FontStyles::Bold);
        t.set_enableWordWrapping(false);
        t.set_outlineWidth(0.25);
        t.set_outlineColor(Color32 { r: 0, g: 0, b: 0, a: 255 });
        if let Some(r) = t.get::<RectTransform>().live() { r.set_sizeDelta(v2(1.2, 0.4)); r.set_pivot(v2(1.0, 0.5)); }
        Some(t)
    });
    if let (Some(t), Some((_, color))) = (t, what) { t.set_color(color); }
}
fn below_title(hud: MeetingHud, name: &str, size: f32, opacity: f32, text: Option<String>) {
    let Some(title) = hud.TitleText().live() else { return };
    put(title.transform().parent(), name, text.as_deref(), || {
        let t = instantiate(title, title.transform().parent());
        // would write the title into the copy
        if let Some(x) = t.get::<TextTranslatorTMP>().live() { UObject::DestroyImmediate(x); }
        t.transform().set_localPosition(title.transform().localPosition() + v3(0.0, -0.36, 0.0));
        t.set_enableAutoSizing(false);
        t.set_fontSize(size);
        t.set_fontStyle(FontStyles::Normal);
        t.set_color(Color::new(0.86, 0.89, 0.93, opacity));
        if let Some(r) = t.get::<RectTransform>().live() { r.set_sizeDelta(v2(8.0, 0.4)); }
        t.set_enableWordWrapping(false); // a second line would cover the upper plates
        Some(t)
    });
}
