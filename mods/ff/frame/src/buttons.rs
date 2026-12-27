//! `CustomButton.HudUpdate`: the round buttons of all roles of all mods, some 115 of them, of which a player sees two or three.
//! A button that was not shown the last time costs a look at its gate (gates.rs). Most gates are the whole answer. Behind the
//! others the question is asked in every fourth frame, and at once after a change of roles, a death or a meeting; every 64th
//! frame a hidden button is updated in full.
use super::gates::{Check, Roles};
use super::*;
use il2::host::Managed;
use il2::api::MethodInfo;
use il2::meta::{ClassRef, Method};
use il2::obj::Obj;
use tor::CustomButton;

il2::fields! {
    /// What changes on a button while it is shown.
    struct Row of "TheOtherRoles.Objects.CustomButton" {
        timer: f32 = "Timer", max: f32 = "MaxTimer", deputy: f32 = "DeputyTimer", duration: f32 = "EffectDuration", has_effect: i32 = "HasEffect", active: i32 = "isEffectActive",
        cuffed: i32 = "isHandcuffed", show_text: i32 = "showButtonText", mirror: i32 = "mirror", hotkey: i32 = "hotkey", sprite: Sprite = "Sprite", at: Vector3 = "PositionOffset",
    }
}
il2::statics! { struct Few { buttons: i32 = "TheOtherRoles.Objects.CustomButton.buttons#", cuffed: i32 = "TheOtherRoles.TheOtherRoles+Deputy.handcuffedPlayers#" } }

struct Slot {
    button: CustomButton, action: Gc<ActionButton>, object: Gc<GameObject>, face: Gc<SpriteRenderer>, material: Gc<Material>, label: Gc<TextMeshPro>, count: Gc<TextMeshPro>,
    has: Managed, check: Check,
    /// The last full update ended at "not shown"
    hidden: bool,
    /// What SetCoolDown was called with last
    cool: (f32, f32),
    /// The last answer of CouldUse
    usable: bool,
    /// The picture that was set last
    sprite: usize,
    /// OnClick stands on "you are handcuffed"
    cuffs: bool,
}
/// What decides nearly every time, close together in memory: not shown, and the button of a role that is not mine.
#[derive(Clone, Copy)]
struct Quick { hidden: bool, role: u16 }
#[derive(Default)]
struct State { slots: Vec<Slot>, quick: Vec<Quick>, roles: Roles, hud: usize, turn: u32, witch: Option<usize>, arsonist: Option<usize>, seen: Vec<u32>, news: u32 }
static S: MainCell<RefCell<Option<State>>> = MainCell::new(RefCell::new(None));
static UPDATE: Count = Count::new();

/// What is the same for all buttons in one frame.
struct Frame { me: PlayerControl, hud: HudManager, dt: f32, shown: bool, base: Option<Vector3>, mirrored: Cell<Option<f32>>, runs: bool, draft: bool, cuffed: bool, keys: bool }

pub fn frame() {
    let mut s = S.borrow_mut().take().unwrap_or_default();
    let r = guard(std::panic::AssertUnwindSafe(|| all(&mut s)));
    *S.borrow_mut() = Some(s);
    if let Err(e) = r { std::panic::resume_unwind(Box::new(e)); }
}
fn hide_all(me: PlayerControl) -> bool { now::data(me).is_none() || now::meeting_or_exile() }

fn all(s: &mut State) {
    let Some(hud) = now::hud() else { return };
    let me = PlayerControl::LocalPlayer();
    if !me.alive() { return; }
    s.turn = s.turn.wrapping_add(1);
    let few = Few::read();
    if few.buttons as usize != s.slots.len() || s.hud != hud.0 as usize || s.turn % 64 == 0 { sync(s); s.hud = hud.0 as usize; }
    s.roles.read();
    let (me_raw, mut hide) = (me.0 as usize as u32, hide_all(me));
    // What the questions depend on: the roles, and whether I live. After a change they are all asked, for four frames
    let dead = now::dead(me);
    let mark = [me_raw, hide as u32 | (dead as u32) << 1];
    if s.seen.len() != s.roles.now.len() + 2 || s.seen[..2] != mark || s.seen[2..] != s.roles.now[..] {
        s.seen.clear();
        s.seen.extend(mark);
        s.seen.extend_from_slice(&s.roles.now);
        s.news = 4;
    }
    let news = s.news > 0;
    s.news = s.news.saturating_sub(1);
    let mut f: Option<Frame> = None;
    for i in 0..s.slots.len() {
        let (turn, q) = (s.turn as usize + i, s.quick[i]);
        if q.hidden && turn % 64 != 0 && (hide || s.roles.now.get(q.role as usize).is_some_and(|r| *r != me_raw)) { continue; }
        let check = &s.slots[i].check;
        let mut shows = check.whole.then(|| check.open(&s.roles.now, me_raw, dead));
        if s.slots[i].hidden && turn % 64 != 0 {
            if hide || shows == Some(false) { continue; }
            if shows.is_none() {
                if (!news && turn % 4 != 0) || !check.open(&s.roles.now, me_raw, dead) { continue; }
                // An error is thrown again by the full update, where it is caught and logged
                shows = guard(|| has(&s.slots[i])).ok();
                if shows == Some(false) { continue; }
            }
        }
        if !s.slots[i].action.alive() { continue; }
        let f = f.get_or_insert_with(|| look(me, hud, few.cuffed));
        let (witch, arsonist) = (s.witch == Some(i), s.arsonist == Some(i));
        let slow = turn % if s.slots[i].hidden { 64 } else { 16 } == 0;
        if slow { recheck(s, i); }
        let slot = &mut s.slots[i];
        guarded(&UPDATE, "CustomButton.Update", std::panic::AssertUnwindSafe(|| update(slot, f, hide, shows, turn, slow, witch, arsonist)));
        s.quick[i].hidden = s.slots[i].hidden;
        hide = hide_all(me); // a click may have opened a meeting
    }
}
fn has(s: &Slot) -> bool { il2::thunk!("run|TheOtherRoles.Objects.CustomButton|HasButton" => bool, &s.button => &CustomButton) }
fn could_use(s: &Slot) -> bool { il2::thunk!("run|TheOtherRoles.Objects.CustomButton|CouldUse" => bool, &s.button => &CustomButton) }
fn effect_ends(s: &Slot) { il2::thunk!("run|TheOtherRoles.Objects.CustomButton|OnEffectEnds" => (), &s.button => &CustomButton) }

/// Makes the slots match the list: new buttons after every HUD, buttons without an object go.
fn sync(s: &mut State) {
    let list = CustomButton::buttons();
    let mut old = std::mem::take(&mut s.slots).into_iter();
    for b in list.to_vec() {
        // Nearly always the same one in the same place
        let kept = old.next().filter(|o| o.button.same(&b));
        if b.is_null() { continue; }
        if let Some(k) = kept { if k.action.alive() { s.slots.push(k); } else { list.remove(&b); } continue; }
        let action = b.actionButton();
        if !action.alive() { list.remove(&b); continue; }
        let has = b.HasButton();
        s.slots.push(Slot {
            action: action.into(), object: b.actionButtonGameObject().into(), face: b.actionButtonRenderer().into(), material: b.actionButtonMat().into(), label: b.actionButtonLabelText().into(), count: action.cooldownTimerText().into(),
            check: s.roles.check(&has), has, button: b, hidden: false, cool: (f32::NAN, 0.0), usable: false, sprite: 0, cuffs: false,
        });
    }
    s.quick = s.slots.iter().map(|o| Quick { hidden: o.hidden, role: o.check.first() }).collect();
    let find = |b: CustomButton| s.slots.iter().position(|o| o.button.same(&b));
    s.witch = find(il2::thunk!("sget|TheOtherRoles.HudManagerStartPatch|witchSpellButton" => CustomButton));
    s.arsonist = find(il2::thunk!("sget|TheOtherRoles.HudManagerStartPatch|arsonistButton" => CustomButton));
}
/// Another mod may have put a different question into HasButton.
fn recheck(s: &mut State, i: usize) {
    let has = s.slots[i].button.HasButton();
    if has.same(&s.slots[i].has) { return; }
    s.slots[i].check = s.roles.check(&has);
    s.slots[i].has = has;
    s.quick[i].role = s.slots[i].check.first();
}
fn look(me: PlayerControl, hud: HudManager, cuffed: i32) -> Frame {
    let (use_button, pet) = (hud.UseButton(), hud.PetButton());
    Frame {
        me, hud, dt: engine::delta_time(),
        shown: use_button.isActiveAndEnabled() || pet.isActiveAndEnabled(),
        base: if use_button.alive() { Some(engine::local_position(use_button.transform().obj())) } else { None },
        mirrored: Cell::new(None),
        runs: !me.inVent() && me.moveable(),
        draft: tor::RoleDraft::isRunning(),
        cuffed: cuffed > 0 && il2::thunk!("sget|TheOtherRoles.TheOtherRoles+Deputy|handcuffedPlayers" => tor::List_u8).contains(&me.PlayerId()),
        keys: Input::anyKeyDown(),
    }
}
impl Frame {
    /// The left edge of the screen, where mirrored buttons stand.
    fn left(&self) -> f32 {
        static AREA: ClassRef = ClassRef::new("Assembly-CSharp.dll\0", "\0", "CameraSafeArea\0");
        static SAFE: Method = Method::named(&AREA, "GetSafeOrthographicSize\0", 1);
        if let Some(x) = self.mirrored.get() { return x; }
        let camera = Camera::main();
        let size = unsafe { let m = SAFE.get(); core::mem::transmute::<_, unsafe extern "C-unwind" fn(Camera, *const MethodInfo) -> f32>((*m).ptr)(camera, m) };
        let x = 0.05 - size * camera.aspect() * 1.7;
        self.mirrored.set(Some(x));
        x
    }
}

fn set_active(s: &Slot, on: bool) { write::active(*s.object, on); write::enabled(*s.face, on); }
il2::icall! { fn get_float(m: Obj, id: i32) -> f32 = "UnityEngine.Material::GetFloatImpl" }
il2::icall! { fn set_float(m: Obj, id: i32, v: f32) = "UnityEngine.Material::SetFloatImpl" }
il2::icall! { fn get_sprite(r: Obj) -> Obj = "UnityEngine.SpriteRenderer::get_sprite" }
static DESAT: MainCell<Cell<i32>> = MainCell::new(Cell::new(0));

/// CustomButton.Update. `shows`: the answer of HasButton, when it is known already.
#[allow(clippy::too_many_arguments)]
fn update(s: &mut Slot, f: &Frame, hide: bool, shows: Option<bool>, turn: usize, slow: bool, witch: bool, arsonist: bool) {
    if hide || !shows.unwrap_or_else(|| has(s)) { s.hidden = true; return set_active(s, false); }
    let appears = std::mem::replace(&mut s.hidden, false);
    let b = s.button.clone();
    let mut r = Row::of(&b.0);
    // An effect that ends now may only end on the player it was started with
    if (witch || arsonist) && r.has_effect != 0 && r.active != 0 && lost_target(witch) {
        if witch { tor::Witch::set_spellCastingTarget(PlayerControl::NULL); } else { tor::Arsonist::set_douseTarget(PlayerControl::NULL); }
        b.set_Timer(0.0);
        b.set_isEffectActive(false);
        r = Row::of(&b.0);
    }
    let ticks = |r: &Row| (r.has_effect != 0 && r.active != 0) || f.runs;
    if r.deputy >= 0.0 && ticks(&r) { r.deputy -= f.dt; b.set_DeputyTimer(r.deputy); }
    if r.deputy <= 0.0 && r.has_effect != 0 && r.active != 0 { end(s); r = Row::of(&b.0); }
    if r.cuffed != 0 { return set_active(s, false); }
    set_active(s, f.shown);

    // Nobody else writes these: what we set last is only compared with the game now and then.
    let look = appears || slow || turn % 4 == 0;
    let sprite = r.sprite.0 as usize;
    if (std::mem::replace(&mut s.sprite, sprite) != sprite || look) && get_sprite(s.face.obj()).0 != r.sprite.0 { s.face.set_sprite(r.sprite); }
    let text = r.show_text != 0;
    if text && (appears || slow) {
        let want = b.buttonText();
        if !want.is_empty() && (s.label.m_IsTextBackingStringDirty() || s.label.m_text().units() != want.units()) { s.action.OverrideText(want); }
    }
    if look && s.label.enabled() != text { s.label.set_enabled(text); }
    if let Some(base) = f.base {
        let base = if r.mirror != 0 { v3(f.left(), base.y, base.z) } else { base };
        write::local(s.action.transform(), base + r.at);
    }
    // The question goes to .NET: every second frame is enough for the colour, a click asks for itself.
    let usable = if look || f.keys || turn % 2 == 0 { could_use(s) } else { s.usable };
    if std::mem::replace(&mut s.usable, usable) != usable || look {
        let color = if usable { Palette::EnabledColor() } else { Palette::DisabledClear() };
        write::color(*s.face, color);
        write::text_color(*s.label, color);
        if DESAT.get() == 0 { DESAT.set(Shader::PropertyToID("_Desat")); }
        let gray = if usable { 0.0 } else { 1.0 };
        if get_float(s.material.obj(), DESAT.get()) != gray { set_float(s.material.obj(), DESAT.get(), gray); }
    }

    // CouldUse may have ended or started something
    r = Row::of(&b.0);
    if r.timer >= 0.0 && !f.draft && ticks(&r) { r.timer -= f.dt; b.set_Timer(r.timer); }
    if r.timer <= 0.0 && r.has_effect != 0 && r.active != 0 { end(s); r = Row::of(&b.0); }
    let cool = (r.timer, if r.has_effect != 0 && r.active != 0 { r.duration } else { r.max });
    if cool != s.cool || slow { s.action.SetCoolDown(cool.0, cool.1); s.cool = cool; }

    if f.keys && r.hotkey != i32::MIN && Input::GetKeyDown(KeyCode(r.hotkey)) { b.onClickEvent(); }
    if f.cuffed != s.cuffs || slow {
        s.cuffs = f.cuffed;
        if f.cuffed { b.set_OnClick(&CUFFED.with()); } else { let first = b.InitialOnClick(); if !first.same(&b.OnClick()) { b.set_OnClick(&first); } }
    }
    let _ = (f.me, f.hud);
}
/// An effect is over: the numbers turn white, then the role does its part.
fn end(s: &Slot) {
    s.button.set_isEffectActive(false);
    s.count.set_color(Palette::EnabledColor());
    effect_ends(s);
}
fn lost_target(witch: bool) -> bool {
    let (a, b) = if witch { (tor::Witch::spellCastingTarget(), tor::Witch::currentTarget()) } else { (tor::Arsonist::douseTarget(), tor::Arsonist::currentTarget()) };
    a.live() != b.live()
}
/// What a click does while the Deputy's handcuffs are on: they are noticed.
struct Cuffed(MainCell<RefCell<Option<Managed>>>);
static CUFFED: Cuffed = Cuffed(MainCell::new(RefCell::new(None)));
extern "C" fn cuffs_noticed(_: usize) { static C: Count = Count::new(); C.run("handcuffs", (), || tor::TheOtherRoles_Deputy::setHandcuffedKnows(true, 255)) }
impl Cuffed { fn with(&self) -> Managed { self.0.borrow_mut().get_or_insert_with(|| host::action(cuffs_noticed, 0)).clone() } }
