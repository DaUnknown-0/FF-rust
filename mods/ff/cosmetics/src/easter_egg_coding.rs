//! When the author of the mod dies in the first round of a game (killed before the end of the first meeting, or voted out in it), his
//! name becomes an animated "Coding..." for the rest of the game: over his ghost, which gets a laptop, and in the meeting.
//! Voted out, the exile screen adds a line below the usual one. On his own screen a small terminal types a commit after the kill.
//!
//! Every client knows him by the hash of his account id, nothing is sent. The progress only follows the clock of the round: tasks or
//! the time since his death would tell the others something about the game.
use crate::costume_package::picture;
use ff_base::prelude::*;
use std::rc::Rc;

const GREEN: Color = Color::rgb(0.29, 0.87, 0.5);
const GLYPHS: [&str; 7] = ["</>", "{ }", ";", "#", "()", "=>", "//"];
static FRAMES: [&[u8]; 8] = [asset!("egg/egg_laptop_1.png"), asset!("egg/egg_laptop_2.png"), asset!("egg/egg_laptop_3.png"), asset!("egg/egg_laptop_4.png"),
    asset!("egg/egg_laptop_5.png"), asset!("egg/egg_laptop_6.png"), asset!("egg/egg_laptop_7.png"), asset!("egg/egg_laptop_8.png")];

struct Round {
    ship: Gc<ShipStatus>, start: f32,
    /// PlayerId of the author. Players may still be arriving, so it is asked again every two seconds.
    author: Cell<Option<u8>>, next_look: Cell<f32>,
    meeting: Cell<bool>, meetings: Cell<u32>,
    /// Since when, None: he lives, or died later
    coding: Cell<Option<f32>>,
    voted_out: Cell<bool>, gag_shown: Cell<bool>,
    /// Our line on the exile screen that shows him right now
    exile: RefCell<Option<String>>,
    /// Over the ghost and on the plate, with the tenth of a second they belong to
    texts: RefCell<(i32, Gc<Str>, Gc<Str>)>,
    laptop: RefCell<Option<Laptop>>, gag: RefCell<Option<Gag>>,
}
static S: MainCell<RefCell<Option<Rc<Round>>>> = MainCell::new(RefCell::new(None));
fn round() -> Option<Rc<Round>> { S.borrow().clone() }
fn begin(ship: Option<ShipStatus>) {
    let new = ship.map(|ship| Rc::new(Round {
        ship: Gc::new(ship), start: engine::time(), author: Cell::new(None), next_look: Cell::new(0.0), meeting: Cell::new(false), meetings: Cell::new(0), coding: Cell::new(None), voted_out: Cell::new(false),
        gag_shown: Cell::new(false), exile: RefCell::new(None), texts: RefCell::new((-1, Gc::default(), Gc::default())), laptop: RefCell::new(None), gag: RefCell::new(None),
    }));
    S.replace(new); // the old one takes its laptop and its terminal with it
}
patch! { JOIN = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { begin(None); } }

// After all Updates: The Other Roles writes the names in there.
late_frame! { TICK @8; {
    let ship = ShipStatus::Instance().live();
    let old = round();
    if old.as_ref().map(|r| *r.ship) != ship { begin(ship); }
    let Some(r) = round() else { return };
    let now = engine::time();
    if r.author.get().is_none() && now >= r.next_look.get() {
        r.next_look.set(now + 2.0);
        r.author.set(now::players().into_iter().find(|p| people::is_author(*p)).map(|p| p.PlayerId()));
    }
    let Some(me) = r.author.get().and_then(now::player) else { return };
    let Some(dead) = now::data(me).map(|d| d.IsDead()) else { return };
    // first the death, then the count: who dies on the exile screen still died in round one
    if r.coding.get().is_none() && dead && r.meetings.get() == 0 {
        r.coding.set(Some(now));
        rlog!("[EasterEgg] the author died in round one: Coding...");
    }
    let meeting = now::meeting_or_exile();
    if r.meeting.replace(meeting) && !meeting { r.meetings.set(r.meetings.get() + 1); r.exile.take(); }
    let Some(since) = r.coding.get() else { return };
    stay();
    write_names(&r, me, dead, now);
    laptop(&r, me, dead && !meeting, now);
    gag(&r, me == PlayerControl::LocalPlayer(), since, meeting, now);
    exile_cursor(&r, now);
} }

// ---------------------------------------------------------------------------------------------- texts

/// None to three dots. The missing ones stay as invisible characters, so that the text keeps its width.
fn dots(time: f32) -> &'static str { [r"<alpha=#00>...<alpha=#FF>", ".<alpha=#00>..<alpha=#FF>", "..<alpha=#00>.<alpha=#FF>", "..."][(time * 2.5) as usize % 4] }
fn cursor(time: f32) -> &'static str { if (time * 2.0) as usize % 2 == 0 { "_" } else { "<alpha=#00>_<alpha=#FF>" } }
/// What the author is "pushing": the next version of this mod.
fn next_version() -> String { let v = ff_base::VERSION.0; format!("v{}.{}.{}", v[0], v[1], v[2] + 1) }
/// `p` 0..1. `short`: for the plate in the meeting, which is narrow.
fn progress_line(p: f32, time: f32, short: bool) -> String {
    let (dots, percent) = (dots(time), (p * 100.0).floor().clamp(0.0, 100.0) as i32);
    if p < 0.22 { format!("Coding{dots}") }
    else if p < 0.62 {
        if short { return format!("Compiling {percent}%"); }
        let fill = ((p - 0.22) / 0.40 * 6.0).round_ties_even().clamp(0.0, 6.0) as usize;
        format!("Compiling <mspace=0.5em>[{}{}]</mspace> {percent}%", "=".repeat(fill), "-".repeat(6 - fill))
    }
    else if p < 0.92 { if short { format!("Fixing bugs{dots}") } else { format!("Fixing bugs{dots} {} left", ((0.92 - p) * 40.0).ceil().max(1.0) as i32) } }
    else if p < 0.999 { format!("Pushing {}{dots}", next_version()) }
    else { format!("Released {}!", next_version()) }
}
fn write_names(r: &Round, me: PlayerControl, dead: bool, now: f32) {
    let mut t = r.texts.borrow_mut();
    let tenth = (now * 10.0) as i32; // everything in the texts changes on these beats
    if t.0 != tenth {
        // ten minutes to the release
        let p = ((now - r.start) / 600.0).clamp(0.0, 1.0);
        *t = (tenth, Gc::new(Str::new(&format!("<color=#4ADE80>{}</color>", progress_line(p, now, false)))),
            Gc::new(Str::new(&format!("<color=#4ADE80>> </color><color=#4ADE80>{}</color><color=#4ADE80>{}</color>", progress_line(p, now, true), cursor(now)))));
    }
    let write = |l: TextMeshPro, s: Str| if l.text().units() != s.units() { l.set_text(s); };
    if dead { if let Some(l) = me.cosmetics().live().and_then(|c| c.nameText().live()) { write(l, *t.1); } }
    let Some(m) = MeetingHud::Instance().live() else { return };
    let Some(l) = m.playerStates().iter().find(|a| a.alive() && a.TargetPlayerId() == me.PlayerId()).and_then(|a| a.NameText().live()) else { return };
    // one line that shrinks to the plate: broken into two it lay over the line of the role
    if !l.enableAutoSizing() {
        l.set_fontSizeMax(l.fontSize());
        l.set_fontSizeMin(l.fontSize() * 0.35);
        l.set_enableAutoSizing(true);
        l.set_enableWordWrapping(false);
    }
    write(l, *t.2);
}

// ---------------------------------------------------------------------------------------------- the exile screen

patch! { EXILE = ExileController::M_BeginForGameplay, (this: ExileController, exiled: NetworkedPlayerInfo, tie: bool);
    prefix {
        let Some(r) = round() else { return Run };
        r.exile.take();
        if r.meetings.get() != 0 || !exiled.live().is_some_and(|e| people::is_author(e.Object())) { return Run; }
        *r.exile.borrow_mut() = Some(format!("{} continues to code the mod.", exiled.PlayerName()));
        r.voted_out.set(true);
        if r.coding.get().is_none() { r.coding.set(Some(engine::time())); }
        TICK.wake();
        info!("[EasterEgg] the author was voted out in round one.");
        Run
    }
    // below the line of the game and the one of The Other Roles, which tell something about the game
    postfix @LAST {
        let Some(line) = round().and_then(|r| r.exile.borrow().clone()) else { return };
        let old = this.completeString().to_string();
        this.set_completeString(if old.is_empty() { line } else { format!("{old}\n{line}") }.as_str());
        if let Some(t) = this.Text().live() { t.set_color(GREEN); }
    }
}
/// Behind the line, once all of it is typed.
fn exile_cursor(r: &Round, now: f32) {
    if r.exile.borrow().is_none() { return; }
    let Some(e) = ExileController::Instance().live().filter(|e| e.Text().alive() && !e.completeString().is_empty()) else { return };
    let (full, shown, end) = (e.completeString(), e.Text().text(), cursor(now));
    if shown.units().strip_prefix(full.units()).is_some_and(|rest| !rest.iter().copied().eq(end.encode_utf16())) { e.Text().set_text(format!("{full}{end}").as_str()); }
}

// ---------------------------------------------------------------------------------------------- the laptop at the ghost

struct Rising { text: Gc<TextMeshPro>, born: f32, aside: f32 }
struct Laptop { object: Gc<GameObject>, screen: Gc<SpriteRenderer>, frame: Cell<usize>, next: Cell<f32>, glyphs: RefCell<Vec<Rising>> }
impl Drop for Laptop { fn drop(&mut self) { if self.object.alive() { UObject::Destroy(*self.object); } for g in self.glyphs.take() { g.remove(); } } }
impl Rising { fn remove(&self) { if self.text.alive() { UObject::Destroy(self.text.gameObject()); } } }
/// Not the game's own generator: that one belongs to the round.
fn random(from: f32, to: f32) -> f32 { use std::hash::{BuildHasher, Hasher}; from + (to - from) * ((std::hash::RandomState::new().build_hasher().finish() >> 40) as f32 / (1u32 << 24) as f32) }
fn screen(i: usize) -> Sprite {
    static MADE: MainCell<[Held<Sprite>; 8]> = MainCell::new([const { Held::new(Sprite::NULL) }; 8]);
    if !MADE[i].get().alive() { MADE[i].set(picture(FRAMES[i], v2(0.5, 0.5), |w| w / 0.5)); }
    MADE[i].get()
}
fn laptop(r: &Round, me: PlayerControl, wanted: bool, now: f32) {
    let mut l = r.laptop.borrow_mut();
    let Some(cosmetics) = me.cosmetics().live().filter(|_| wanted) else { l.take(); return };
    if !l.as_ref().is_some_and(|l| l.object.alive()) {
        let go = GameObject::named("UTS_EggLaptop");
        go.set_layer(me.gameObject().layer());
        go.transform().SetParent_Transform_Boolean(me.transform(), false);
        let screen = go.add::<SpriteRenderer>();
        screen.set_color(Color::WHITE.alpha(0.85));
        *l = Some(Laptop { object: Gc::new(go), screen: Gc::new(screen), frame: Cell::new(usize::MAX), next: Cell::new(0.0), glyphs: RefCell::new(Vec::new()) });
    }
    let Some(l) = &*l else { return };
    let visible = me.Visible();
    if engine::active_self(*l.object) != visible { l.object.SetActive(visible); }
    let flip = cosmetics.currentBodySprite().some().and_then(|b| b.BodySprite().live()).is_some_and(|b| b.flipX());
    let side = if flip { -0.30 } else { 0.30 };
    l.object.transform().set_localPosition(v3(side, -0.18 + (now * 2.2).sin() * 0.025, -0.02));
    if l.screen.flipX() != flip { l.screen.set_flipX(flip); }
    let frame = (now * 8.0) as usize % FRAMES.len();
    if l.frame.replace(frame) != frame { l.screen.set_sprite(screen(frame)); }

    // characters that rise from it
    let mut glyphs = l.glyphs.borrow_mut();
    if visible && now >= l.next.get() && glyphs.len() < 4 { if let Some(name) = cosmetics.nameText().live() {
        l.next.set(now + random(0.45, 0.9));
        let t = instantiate(name, me.transform());
        t.gameObject().set_name("UTS_EggGlyph");
        t.set_text(GLYPHS[random(0.0, GLYPHS.len() as f32) as usize % GLYPHS.len()]);
        t.set_color(GREEN);
        t.transform().set_localScale(Vector3::ONE * 0.55);
        glyphs.push(Rising { text: Gc::new(t), born: now, aside: random(-0.12, 0.12) });
    } }
    glyphs.retain(|g| {
        let age = now - g.born;
        if !g.text.alive() || age > 1.3 { g.remove(); return false; }
        if engine::active_self(g.text.gameObject()) != visible { g.text.gameObject().SetActive(visible); }
        g.text.transform().set_localPosition(v3(side + g.aside, -0.05 + age * 0.42, -0.03));
        g.text.set_alpha((1.3 - age).clamp(0.0, 1.0) * 0.9);
        true
    });
}

// ---------------------------------------------------------------------------------------------- the terminal on his own screen

struct Gag { root: Gc<GameObject>, text: Gc<TextMeshProUGUI>, fade: Gc<CanvasGroup>, start: f32, lines: [String; 4] }
impl Drop for Gag { fn drop(&mut self) { if self.root.alive() { UObject::Destroy(*self.root); } } }
fn gag(r: &Round, mine: bool, since: f32, meeting: bool, now: f32) {
    let mut g = r.gag.borrow_mut();
    if let Some(shown) = g.as_ref().filter(|g| g.root.alive()) {
        let t = now - shown.start;
        if meeting || t > 5.2 { g.take(); return; }
        ui::set_text(*shown.text, &typed(&shown.lines, (t * 70.0) as usize, cursor(now)));
        let alpha = if t > 4.7 { ((5.2 - t) / 0.5).clamp(0.0, 1.0) } else { 1.0 };
        if shown.fade.alpha() != alpha { shown.fade.set_alpha(alpha); }
        return;
    }
    // 3.6 s: after the kill animation
    if r.gag_shown.get() || r.voted_out.get() || meeting || !mine || now - since < 3.6 { return; }
    r.gag_shown.set(true);
    let hash = random(0x1000000 as f32, 0xFFFFFFF as f32) as u32;
    let root = ui::canvas("UTS_EggTerminal", 480, false);
    let fade = root.add::<CanvasGroup>();
    fade.set_blocksRaycasts(false);
    let panel = ui::panel(root, v2(820.0, 210.0), v2(0.5, 0.0), v2(0.5, 0.0), v2(0.0, 150.0));
    let text = ui::text(panel, "", 24.0, GREEN, v2(30.0, -26.0), v2(760.0, 170.0));
    text.set_enableWordWrapping(false);
    *g = Some(Gag { root: Gc::new(root), text: Gc::new(text), fade: Gc::new(fade), start: now, lines: [
        "$ git commit -am \"died in round 1\"".into(), format!("[main {hash:07x}] 1 file changed, 1 death(+), 0 tasks(-)"), "$ git push".into(), "Everything up-to-date. Back to coding.".into(),
    ] });
    info!("[EasterEgg] git gag shown");
}
/// The first `n` characters, a line break counts as one. Tags only go around whole parts of a line, so none is ever half typed.
fn typed(lines: &[String], n: usize, cursor: &str) -> String {
    let (mut s, mut left) = (String::from("<mspace=0.56em>"), n);
    for (i, line) in lines.iter().enumerate() {
        if left == 0 { break; }
        let part: String = line.chars().take(left).collect::<String>().replace('<', "&lt;");
        if i > 0 { s.push('\n'); }
        s += &if line.starts_with('$') { part } else { format!("<color=#C8D0DA>{part}</color>") };
        let length = line.chars().count();
        if left < length { break; }
        left = left.saturating_sub(length + 1);
    }
    s + cursor + "</mspace>"
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The texts of EasterEggCoding.cs
    #[test]
    fn progress() {
        let long = |p| progress_line(p, 1.3, false); // three dots
        assert_eq!((long(0.0), long(0.2199)), ("Coding...".into(), "Coding...".into()));
        assert_eq!(long(0.22), "Compiling <mspace=0.5em>[------]</mspace> 22%");
        assert_eq!(long(0.47), "Compiling <mspace=0.5em>[====--]</mspace> 47%");
        assert_eq!(long(0.6199), "Compiling <mspace=0.5em>[======]</mspace> 61%");
        assert_eq!((long(0.62), long(0.9199)), ("Fixing bugs... 12 left".into(), "Fixing bugs... 1 left".into()));
        assert_eq!((long(0.95), long(1.0)), (format!("Pushing {}...", next_version()), format!("Released {}!", next_version())));
        assert_eq!((progress_line(0.47, 1.3, true), progress_line(0.7, 0.0, true)), ("Compiling 47%".into(), "Fixing bugs<alpha=#00>...<alpha=#FF>".into()));
        assert_eq!([0.0, 0.41, 0.81, 1.21, 1.61].map(dots).map(|d| d.starts_with('<') as usize + 10 * d.find('<').unwrap_or(3)), [1, 10, 20, 30, 1]);
        assert_eq!([0.0, 0.49, 0.5, 1.0].map(|t| cursor(t) == "_"), [true, true, false, true]);
    }
    #[test]
    fn terminal() {
        let lines = ["$ ab".to_string(), "c<d".to_string(), "$ e".to_string()];
        let t = |n| typed(&lines, n, "_").trim_start_matches("<mspace=0.56em>").trim_end_matches("</mspace>").to_string();
        assert_eq!([t(0), t(2), t(4), t(5)], ["_", "$ _", "$ ab_", "$ ab_"]);
        assert_eq!([t(6), t(8), t(9)], ["$ ab\n<color=#C8D0DA>c</color>_", "$ ab\n<color=#C8D0DA>c&lt;d</color>_", "$ ab\n<color=#C8D0DA>c&lt;d</color>_"]);
        assert_eq!(t(99), "$ ab\n<color=#C8D0DA>c&lt;d</color>\n$ e_");
    }
    #[test]
    fn chance() { assert!((0..1000).all(|_| (0.45..=0.9).contains(&random(0.45, 0.9)))); }
}
