//! The host can watch the round through the eyes of a player: a copy of the real map far away from everything, figures on it, their
//! light as in the game, drawn by an own camera into the window. Maps of the game are loaded again; a map that a mod has built at
//! runtime is copied at the end of the round, while it still stands.
use crate::host::{HOST, LIGHT};
use crate::map_image::pixels;
use crate::pack::Frame;
use crate::record::{bit, Track, What, Worn, REC};
use crate::view::{between, look_at, MAP_AT, MAP_SIZE};
use crate::{boxed, edged, show, Last};
use ff_base::prelude::*;
use il2::api::{MethodInfo, Ptr};
use il2::meta::{field_offset, ClassRef, Method};
use std::rc::Rc;

/// Where the copy stands
const FAR: Vector2 = v2(800.0, 800.0);
// The light of the game, measured against screenshots: it ends at CalculateLightRadius, falls evenly from its source to that edge, and
// dark floor keeps 23 % of its brightness.
const DARK: f32 = 0.77;
const EDGE: f32 = 0.15;
const INTO_WALL: f32 = 0.2;
const RAYS: usize = 360;
const MASK_W: usize = 240;
const MASK_H: usize = (MASK_W as f32 * MAP_SIZE.y / MAP_SIZE.x + 0.5) as usize;
/// Layer of the players
const PLAYERS: i32 = 8;

#[derive(Clone, Copy, PartialEq)]
enum Phase { Closed, Loading, Ready, Failed }
struct Door { walls: Vec<Gc<Collider2D>>, pictures: Vec<Gc<SpriteRenderer>> }
/// The copy of a ship once its scripts are gone: its doors in the order of the recording, and the way from the round to the copy.
#[derive(Clone)]
struct Stripped { doors: Rc<Vec<Door>>, shift: Vector2 }
/// The copy of a map that cannot be loaded again. It lives until the next round starts. `bundle` keeps the materials of the Skeld.
struct Live { holder: Gc<GameObject>, ship: Gc<GameObject>, bundle: Option<Asset>, done: Option<Stripped> }
struct Stage { holder: Gc<GameObject>, figures: Gc<GameObject>, map: Stripped, doors: Last<usize>, open: RefCell<Vec<bool>> }
struct Body { from: f32, until: f32, at: Vector2, id: u8, object: Held<GameObject> }
/// The part of the window
struct Pane {
    area: Gc<GameObject>, names: Gc<GameObject>, cam: Gc<Camera>, picture: Gc<RenderTexture>, dark: Gc<Texture2D>,
    figures: RefCell<Vec<Option<Figure>>>, bodies: Vec<Body>, painted: Last<(Vector2, f32, f32, bool, bool)>,
    /// Distance and direction (in rays) of every point of the dark, for one zoom
    polar: RefCell<(f32, Vec<(f32, f32)>)>,
}
struct State {
    /// What was switched off on the ship: way from its root as child numbers, name, only the picture
    off: RefCell<Vec<(Vec<u16>, String, bool)>>,
    live: RefCell<Option<Live>>, needs_live: Cell<bool>,
    phase: Cell<Phase>, asset: RefCell<Option<Asset>>, screen: RefCell<Option<Rc<Pane>>>, stage: RefCell<Option<Rc<Stage>>>,
    real: Cell<bool>, zoom: Cell<f32>, scale: Cell<f32>, clips: [Held<AnimationClip>; 2], bean: Held<PoolablePlayer>,
}
static S: MainCell<State> = MainCell::new(State {
    off: RefCell::new(Vec::new()), live: RefCell::new(None), needs_live: Cell::new(false), phase: Cell::new(Phase::Closed), asset: RefCell::new(None), screen: RefCell::new(None), stage: RefCell::new(None),
    real: Cell::new(true), zoom: Cell::new(1.0), scale: Cell::new(-1.0), clips: [const { Held::new(AnimationClip::NULL) }; 2], bean: Held::new(PoolablePlayer::NULL),
});

// ---------------------------------------------------------------------------------------------- at the end of the round
/// Decorations of a season and variants of a map are switched by scripts, and the copy has none.
pub fn keep_ship_state() {
    S.off.borrow_mut().clear();
    let Some(ship) = ShipStatus::Instance().live() else { return };
    let mut l = Vec::new();
    if let Err(e) = guard(|| collect_off(ship.transform(), &mut Vec::new(), &mut l)) { warning!("[RoundReplay] ship state failed: {e}"); }
    S.off.replace(l);
}
fn collect_off(t: Transform, way: &mut Vec<u16>, l: &mut Vec<(Vec<u16>, String, bool)>) {
    for c in 0..t.childCount() {
        let child = t.GetChild(c);
        way.push(c as u16);
        if !engine::active_self(child.gameObject()) { l.push((way.clone(), child.name().to_string(), false)); }
        else {
            if child.get::<SpriteRenderer>().live().is_some_and(|r| !r.enabled()) { l.push((way.clone(), child.name().to_string(), true)); }
            collect_off(child, way, l);
        }
        way.pop();
    }
}
fn switch_off(root: Transform) {
    for (way, name, picture) in S.off.borrow().iter() {
        let end = way.iter().try_fold(root, |t, c| if (*c as i32) < t.childCount() { Some(t.GetChild(*c as i32)) } else { None });
        let Some(t) = end.filter(|t| t.name().is(name)) else { continue };
        if !*picture { t.gameObject().SetActive(false); } else if let Some(r) = t.get::<SpriteRenderer>().live() { r.set_enabled(false); }
    }
}
/// The key under which the game loads the map of the round.
fn prefab() -> Option<Str> {
    let (i, l) = (HOST.map.get(), now::client()?.ShipPrefabs());
    if i < 0 || i as usize >= l.len() || l.get(i as usize).is_null() { return None; }
    let key = l.get(i as usize).RuntimeKey();
    if key.is_null() { None } else { Some(Str(key.0)) }
}
fn loadable() -> bool { maps::atlas().is_none() && guard(prefab).ok().flatten().is_some() }
pub fn possible() -> bool { S.live.borrow().is_some() || (!S.needs_live.get() && loadable()) }

pub fn keep_live_ship() {
    release_live();
    S.needs_live.set(!loadable());
    let Some(ship) = ShipStatus::Instance().live().filter(|_| S.needs_live.get()) else { return };
    let holder = GameObject::named("UTSReplayLiveShip");
    holder.SetActive(false);
    UObject::DontDestroyOnLoad(holder);
    match guard(|| instantiate(ship.gameObject(), holder.transform())) {
        Ok(copy) => {
            let bundle = guard(|| prefab().map(Asset::load)).unwrap_or_else(|e| { warning!("[RoundReplay] bundle of the ship: {e}"); None });
            info!("[RoundReplay] live ship copied for the perspective view ({}), bundle kept: {}.", REC.map.borrow(), bundle.is_some());
            S.live.replace(Some(Live { holder: holder.into(), ship: copy.into(), bundle, done: None }));
        }
        Err(e) => { warning!("[RoundReplay] live ship copy failed: {e}"); UObject::Destroy(holder); }
    }
}
pub fn release_live() {
    let Some(l) = S.live.take() else { return };
    if l.holder.alive() { UObject::Destroy(*l.holder); }
    if let Some(b) = l.bundle { b.release(); }
}
// The copy weighs over 100 MB and can only be watched in the lobby.
patch! { NEXT_SHIP = ShipStatus::M_Start, (this: ShipStatus); postfix { if S.live.borrow().is_some() { release_live(); info!("[RoundReplay] previous round's ship copy released (new round started)."); } } }

static C_REFERENCE: ClassRef = ClassRef::new("Unity.Addressables.dll\0", "UnityEngine.AddressableAssets\0", "AssetReferenceGameObject\0");
static M_NEW: Method = Method::named(&C_REFERENCE, ".ctor\0", 1);
static M_LOAD: Method = Method::of_parent(&C_REFERENCE, "LoadAssetAsync\0", 0);
static M_RELEASE: Method = Method::named(&C_REFERENCE, "ReleaseAsset\0", 0);
/// A prefab of the game, loaded through a reference of our own: the one of the game can hold only one load at a time.
struct Asset(Gc<AssetReference>);
impl Asset {
    fn load(key: Str) -> Asset {
        /// AsyncOperationHandle: comes back through memory of the caller
        #[repr(C)]
        struct Handle([usize; 6]);
        unsafe {
            let o = Gc::new(AssetReference(il2::api::object_new(C_REFERENCE.get())));
            let new: unsafe extern "C-unwind" fn(Ptr, Str, *const MethodInfo) = core::mem::transmute((*M_NEW.get()).ptr);
            new(o.0, key, M_NEW.get());
            let load: unsafe extern "C-unwind" fn(Ptr, *const MethodInfo) -> Handle = core::mem::transmute((*M_LOAD.get()).ptr);
            load(o.0, M_LOAD.get());
            Asset(o)
        }
    }
    fn release(self) {
        let _ = guard(|| unsafe { let f: unsafe extern "C-unwind" fn(Ptr, *const MethodInfo) = core::mem::transmute((*M_RELEASE.get()).ptr); f(self.0 .0, M_RELEASE.get()) });
    }
}

// ---------------------------------------------------------------------------------------------- the window opens
pub fn open(panel: GameObject) {
    let area = boxed(panel, MAP_AT, MAP_SIZE, Color::BLACK).gameObject();
    let raw = |name: &str, texture: Texture| {
        let go = ui::child(area, name);
        ui::stretch(go);
        let i = go.add::<RawImage>();
        i.set_texture(texture);
        i.set_raycastTarget(false);
        i
    };
    let picture = RenderTexture::new_Int32_Int32_Int32(MAP_SIZE.x as i32, MAP_SIZE.y as i32, 16);
    raw("World", picture.up());
    let dark = Texture2D::new_Int32_Int32_TextureFormat_Boolean(MASK_W as i32, MASK_H as i32, TextureFormat::Alpha8, false);
    dark.set_wrapMode(TextureWrapMode::Clamp);
    dark.set_filterMode(FilterMode::Bilinear);
    dark.set_hideFlags(HideFlags::DontUnloadUnusedAsset);
    raw("Darkness", dark.up()).set_color(Color::BLACK);
    let names = ui::child(area, "Names");
    ui::stretch(names);
    area.SetActive(false);

    let go = GameObject::named("UTSReplayWorldCam");
    UObject::DontDestroyOnLoad(go);
    let cam = go.add::<Camera>();
    cam.set_orthographic(true);
    cam.set_clearFlags(CameraClearFlags::SolidColor);
    cam.set_backgroundColor(Color::BLACK);
    cam.set_cullingMask(!(1 << 5));
    cam.set_nearClipPlane(0.1);
    cam.set_farClipPlane(200.0);
    cam.set_targetTexture(picture);
    cam.set_depth(-50.0);
    cam.set_enabled(false);
    let screen = Pane {
        area: area.into(), names: names.into(), cam: cam.into(), picture: picture.into(), dark: dark.into(),
        figures: RefCell::new(Vec::new()), bodies: bodies(), painted: Last::new(), polar: RefCell::new((0.0, Vec::new())),
    };
    S.screen.replace(Some(Rc::new(screen)));
    if let Err(e) = guard(load) { S.phase.set(Phase::Failed); warning!("[RoundReplay] map load failed: {e}"); }
}
fn load() {
    let live = S.live.borrow().as_ref().map(|l| (*l.holder, *l.ship, l.done.clone()));
    if let Some((holder, ship, done)) = live {
        holder.transform().set_position(FAR.xy0());
        let map = done.unwrap_or_else(|| strip(ship));
        if let Some(l) = S.live.borrow_mut().as_mut() { l.done = Some(map.clone()); }
        return stand(holder, map);
    }
    let Some(key) = prefab() else { S.phase.set(Phase::Failed); return };
    info!("[RoundReplay] loading map {} for the perspective view.", HOST.map.get());
    S.asset.replace(Some(Asset::load(key)));
    S.phase.set(Phase::Loading);
}
/// Every frame while the window is open.
pub fn tick() {
    if S.phase.get() != Phase::Loading { return; }
    let Some(a) = S.asset.borrow().as_ref().map(|a| *a.0) else { return };
    if !a.IsDone() { return; }
    let holder = GameObject::named("UTSReplayWorld");
    let done = guard(|| {
        let prefab: GameObject = a.Asset().obj().cast();
        if !prefab.alive() { panic!("nothing was loaded"); }
        holder.SetActive(false);
        holder.transform().set_position(FAR.xy0());
        let ship = instantiate(prefab, holder.transform());
        switch_off(ship.transform());
        stand(holder, strip(ship));
    });
    if let Err(e) = done { warning!("[RoundReplay] map build failed: {e}"); UObject::Destroy(holder); S.phase.set(Phase::Failed); }
}
/// Takes every script off the copy: nothing of it may reach into the game.
fn strip(ship: GameObject) -> Stripped {
    let shift = ship.transform().position().xy() - HOST.ship_at.get();
    let door = |d: OpenableDoor| if d.alive() {
        Door { walls: d.all_in_children(true).iter().map(Gc::new).collect(), pictures: d.all_in_children(true).iter().map(Gc::new).collect() }
    } else { Door { walls: Vec::new(), pictures: Vec::new() } };
    let doors = ship.get::<ShipStatus>().live().map_or(Vec::new(), |s| s.AllDoors().iter().map(door).collect());
    // A script that another one needs goes in the next pass.
    for _ in 0..3 {
        let all = ship.all_in_children::<MonoBehaviour>(true);
        if all.is_empty() { break; }
        for b in all.iter().filter(|b| b.alive()) { let _ = guard(|| UObject::DestroyImmediate(b)); }
    }
    for a in ship.all_in_children::<AudioSource>(true).iter().filter(|a| a.alive()) { a.set_enabled(false); }
    Stripped { doors: Rc::new(doors), shift }
}
fn stand(holder: GameObject, map: Stripped) {
    holder.SetActive(true);
    let open = RefCell::new(vec![true; map.doors.len()]);
    info!("[RoundReplay] map {} ready: {} door(s).", HOST.map.get(), map.doors.len());
    S.stage.replace(Some(Rc::new(Stage { holder: holder.into(), figures: GameObject::named("UTSReplayFigures").into(), map, doors: Last::new(), open })));
    S.phase.set(Phase::Ready);
}
pub fn close() {
    S.phase.set(Phase::Closed);
    if let Some(s) = S.stage.take() {
        if s.figures.alive() { UObject::Destroy(*s.figures); }
        // The copy of a live map cannot be made again.
        let kept = S.live.borrow().as_ref().is_some_and(|l| l.holder.same(*s.holder));
        if s.holder.alive() { if kept { s.holder.SetActive(false); } else { UObject::Destroy(*s.holder); } }
    }
    if let Some(s) = S.screen.take() {
        if s.cam.alive() { UObject::Destroy(s.cam.gameObject()); }
        if s.picture.alive() { s.picture.Release(); UObject::Destroy(*s.picture); }
        if s.dark.alive() { UObject::Destroy(*s.dark); }
    }
    if let Some(a) = S.asset.take() { a.release(); }
}

// ---------------------------------------------------------------------------------------------- every frame
pub fn toggle() { S.real.set(!S.real.get()) }
pub fn zoom(by: f32) { S.zoom.set((S.zoom.get() * by).clamp(0.4, 3.0)) }
pub fn label() -> &'static str { match S.phase.get() { Phase::Loading => "uts.replay.view_loading", Phase::Failed => "uts.replay.view_failed", _ if S.real.get() => "uts.replay.view_world", _ => "uts.replay.view_map" } }

/// Shows what track `of` sees. False: not possible, the minimap stays.
pub fn animate(of: Option<usize>, frames: &[Vec<Frame>], i: usize, part: f32, t: f32) -> bool {
    let Some(screen) = S.screen.borrow().clone() else { return false };
    let stage = S.stage.borrow().clone();
    let on = of.is_some() && S.real.get() && S.phase.get() == Phase::Ready;
    show(*screen.area, on);
    if screen.cam.alive() && screen.cam.enabled() != on { screen.cam.set_enabled(on); }
    if let Some(s) = &stage { show(*s.figures, on); }
    let (Some(of), Some(stage), true) = (of, stage, on) else { return false };

    let l = &frames[of];
    let i = i.min(l.len() - 1);
    let f = l[i];
    let dead = !f.here();
    // A dead player looks from the place where he was last alive, and sees everybody.
    let eye = if dead { l[..i].iter().rev().find(|f| f.here()).map_or(HOST.ship_at.get(), |f| f.p) } else { between(l, i, part) } + stage.map.shift;
    let height = (f.r.max(2.6) * 1.12 * S.zoom.get()).clamp(1.2, 12.0);
    if stage.doors.changed(i) && doors(&stage, i) { screen.painted.forget(); }
    screen.cam.set_orthographicSize(height);
    screen.cam.transform().set_position(v3(eye.x, eye.y, -50.0));

    let mut figures = screen.figures.take();
    figures.resize_with(frames.len(), || None);
    let on_screen = |p: Vector2| MAP_SIZE / 2.0 + (p - eye) * (MAP_SIZE.y / 2.0 / height);
    for (k, l) in frames.iter().enumerate() {
        let g = l[i];
        let visible = g.here() && !g.vent && (k == of || dead || f.sees & bit(k) != 0);
        if !visible { if let Some(f) = &figures[k] { f.hide(); } continue; }
        if figures[k].is_none() { figures[k] = guard(|| Figure::new(&stage, &screen, k)).unwrap_or_else(|e| { rlog!("[RoundReplay] figure: {e}"); None }); }
        if let Some(f) = &mut figures[k] { f.draw(&stage, k, i, between(l, i, part) + stage.map.shift, k == of, on_screen, 15.5 * 3.0 / height.max(0.5) * (MAP_SIZE.y / 596.0)); }
    }
    screen.figures.replace(figures);
    for b in &screen.bodies {
        let at = b.at + stage.map.shift;
        let lies = b.from <= t && t < b.until && now::can_see(eye, if dead { 99.0 } else { f.r }, at);
        if !lies { show(b.object.get(), false); continue; }
        if !b.object.get().alive() { match guard(|| body(&stage, b.id)) { Ok(o) => b.object.set(o), Err(e) => rlog!("[RoundReplay] body: {e}") } }
        if let Some(o) = b.object.get().live() { o.transform().set_position(v3(at.x, at.y, at.y / 1000.0)); show(o, true); }
    }
    if screen.painted.changed((eye, f.r, height, dead, f.vent)) { darken(&screen, eye + LIGHT, f.r, height, dead, f.vent); }
    true
}
/// Closed doors are walls and reddish. Says whether one moved.
fn doors(s: &Stage, sample: usize) -> bool {
    let mut now = vec![true; s.map.doors.len()];
    for (_, d, open) in HOST.doors.borrow().iter().take_while(|d| d.0 <= sample) { if let Some(n) = now.get_mut(*d) { *n = *open; } }
    let before = s.open.replace(now.clone());
    let first = before == now;
    for (d, open) in s.map.doors.iter().zip(&now) {
        for w in d.walls.iter().filter(|w| w.alive() && !w.isTrigger()) { if w.enabled() == *open { w.set_enabled(!open); } }
        for p in d.pictures.iter().filter(|p| p.alive()) { p.set_color(if *open { Color::WHITE } else { Color::rgb(1.0, 0.55, 0.55) }); }
    }
    !first
}

// ---- figures ----
struct Figure { bean: Gc<PoolablePlayer>, name: Gc<TextMeshProUGUI>, name_dy: f32, look: Last<Option<usize>>, worn: Option<(Worn, String)>, last: Vector2, anim: Gc<SpriteAnim>, runs: Option<bool>, pet: Option<Pet> }
struct Pet { pet: Gc<PetBehaviour>, at: Vector2, runs: bool, left: bool, placed: bool }

/// The costume the others saw: that of the owner of the colour (his own, or the target of a Morphling), or the bare look
/// (Camouflager and the like). The pet goes with it.
fn costume(all: &[Track], k: usize) -> impl Fn(Option<usize>) -> (Worn, String) + '_ {
    move |look| {
        let me = &all[k];
        let Some(l) = look.map(|n| &me.looks[n].1).filter(|l| l.color >= 0) else { return (me.worn.clone(), me.name.clone()) };
        let owner = if l.color == me.worn.color { Some(me) } else if l.name.is_empty() { None } else { all.iter().find(|t| t.worn.color == l.color) };
        match owner {
            Some(o) => (o.worn.clone(), if l.name.is_empty() { o.name.clone() } else { l.name.clone() }),
            None => (Worn { color: l.color, hat: l.hat.clone(), visor: l.visor.clone(), ..Default::default() }, l.name.clone()),
        }
    }
}
/// The figure of the intro and the end screen
fn bean() -> Option<PoolablePlayer> {
    if let Some(b) = S.bean.get().live() { return Some(b); }
    let intro = now::hud().and_then(|h| h.IntroPrefab().live()).and_then(|i| i.PlayerPrefab().live());
    let b = intro.or_else(|| find_loaded::<PoolablePlayer>().iter().find(|p| p.alive() && p.gameObject().scene().m_Handle == 0))?;
    S.bean.set(b);
    Some(b)
}
fn to_layer(o: GameObject) { for t in o.all_in_children::<Transform>(true).iter() { t.gameObject().set_layer(PLAYERS); } }
fn body_of(b: PoolablePlayer) -> Option<SpriteRenderer> { let s = b.cosmetics().live()?.currentBodySprite(); if s.is_null() { None } else { s.BodySprite().live() } }
fn fade(r: SpriteRenderer, alpha: f32) { let c = r.color(); if c.a != alpha { r.set_color(c.alpha(alpha)); } }
fn play(a: SpriteAnim, clip: AnimationClip) { if a.alive() && clip.alive() { a.Play(clip, 1.0); } }

impl Figure {
    fn new(stage: &Stage, screen: &Pane, k: usize) -> Option<Figure> {
        let o = instantiate(bean()?, stage.figures.transform());
        o.gameObject().set_name("Fig");
        to_layer(o.gameObject());
        let name = edged(ui::label(*screen.names, "", 20.0, Color::WHITE, [Vector2::ZERO, Vector2::ZERO, v2(0.5, 0.0)], Vector2::ZERO, v2(260.0, 60.0), TextAlignmentOptions::Bottom), 0.3);
        // The name stands 0.36 over a plain player, whose tag was measured at 0.56. A tall hat lifts it.
        let dy = REC.tracks.borrow()[k].name_dy;
        Some(Figure { bean: o.into(), name: name.into(), name_dy: if dy.is_nan() { 0.36 } else { 0.36 + dy - 0.56 }, look: Last::new(), worn: None, last: v2(f32::NAN, f32::NAN), anim: Gc::default(), runs: None, pet: None })
    }
    fn hide(&self) {
        show(self.name.gameObject(), false);
        if self.bean.alive() { show(self.bean.gameObject(), false); }
        if let Some(p) = &self.pet { if p.pet.alive() { show(p.pet.gameObject(), false); } }
    }
    #[allow(clippy::too_many_arguments)]
    fn draw(&mut self, stage: &Stage, k: usize, sample: usize, at: Vector2, own: bool, on_screen: impl Fn(Vector2) -> Vector2, font: f32) {
        show(self.bean.gameObject(), true);
        let look = look_at(&REC.tracks.borrow()[k].looks, sample);
        if self.look.changed(look) {
            let new = costume(&REC.tracks.borrow(), k)(look);
            if self.worn.as_ref() != Some(&new) { if let Err(e) = guard(|| self.dress(&new)) { warning!("[RoundReplay] figure outfit failed: {e}"); } self.worn = Some(new); }
        }
        let hidden = look.is_some_and(|n| REC.tracks.borrow()[k].looks[n].1.hidden);
        let alpha = if !hidden { 1.0 } else if own { 0.4 } else { 0.0 };
        let step = if self.last.x.is_nan() { Vector2::ZERO } else { at - self.last };
        self.last = at;
        if step.x.abs() > 0.01 { self.bean.SetFlipX(step.x < 0.0); }
        let _ = guard(|| self.walk(step.sqr_magnitude() > 1e-6));
        self.bean.transform().set_position(v3(at.x, at.y, at.y / 1000.0 - 1.0));
        if let Some(b) = body_of(*self.bean) { fade(b, alpha); }
        let _ = guard(|| self.walk_pet(stage, at, step.x, alpha));
        self.name.rectTransform().set_anchoredPosition(on_screen(v2(at.x, at.y + self.name_dy)));
        self.name.set_fontSize(font);
        show(self.name.gameObject(), true);
    }
    fn dress(&mut self, (w, name): &(Worn, String)) {
        let o = NetworkedPlayerInfo_PlayerOutfit::new();
        o.set_ColorId(w.color.max(0));
        o.set_HatId(w.hat.as_str());
        o.set_SkinId(w.skin.as_str());
        o.set_VisorId(w.visor.as_str());
        o.set_PetId(if w.pet.is_empty() { "pet_EmptyPet" } else { &w.pet });
        o.set_PlayerName(name.as_str());
        // The old pet has left the figure, so it goes here. The game loads the new one a little later.
        if let Some(p) = self.pet.take().and_then(|p| p.pet.live()) { UObject::Destroy(p.gameObject()); }
        self.bean.UpdateFromPlayerOutfit(o, PlayerMaterial_MaskType::None, false, true, Delegate::NULL, false);
        to_layer(self.bean.gameObject());
        self.fit();
        self.runs = None;
        let mut text = name.clone();
        if w.color >= 0 && DataManager::Settings().Accessibility().ColorBlindMode() { text += &color_line(&Palette::GetColorName(w.color).to_string()); }
        ui::set_text(*self.name, &text);
    }
    /// The figure is drawn larger than a player: its size comes from the body that was measured in the round. Its own texts are
    /// replaced, the game draws names over the dark.
    fn fit(&self) {
        let t = self.bean.transform();
        if S.scale.get() < 0.0 {
            t.set_localScale(v3(1.0, 1.0, 1.0));
            let h = body_of(*self.bean).map_or(0.0, |b| b.bounds().extents.y * 2.0);
            S.scale.set(if h > 0.05 { HOST.body.get() / h } else { 0.38 });
        }
        t.set_localScale(v3(S.scale.get(), S.scale.get(), 1.0));
        if let Some(c) = self.bean.cosmetics().live() { for t in [c.nameText(), c.colorBlindText()] { if t.alive() { t.gameObject().SetActive(false); } } }
    }
    /// The clips of the game on body and skin.
    fn walk(&mut self, moves: bool) {
        if self.runs == Some(moves) { return; }
        let [stand, run] = &S.clips;
        if !stand.get().alive() || !run.get().alive() {
            let group = PlayerControl::LocalPlayer().MyPhysics().Animations().group();
            for (c, field) in [(stand, "IdleAnim\0"), (run, "RunAnim\0")] { c.set(il2::obj::read(group.0, field_offset(group.class(), field), "PlayerAnimationGroup")); }
            if !stand.get().alive() || !run.get().alive() { return; }
        }
        if !self.anim.alive() {
            let Some(b) = body_of(*self.bean) else { return };
            let go = b.gameObject();
            self.anim.set(go.get::<SpriteAnim>().live().unwrap_or_else(|| { if !go.get::<Animator>().alive() { go.add::<Animator>(); } go.add() }));
        }
        play(*self.anim, if moves { run.get() } else { stand.get() });
        if let Some((s, v)) = self.bean.cosmetics().live().and_then(|c| c.skin().live()).and_then(|s| Some((s, s.skin().live()?))) { play(s.animator(), if moves { v.RunAnim() } else { v.IdleAnim() }); }
        self.runs = Some(moves);
    }
    /// The pet leaves the figure (it would turn and grow with it) and walks behind it as in the game.
    fn walk_pet(&mut self, stage: &Stage, at: Vector2, dx: f32, alpha: f32) {
        if self.pet.as_ref().is_none_or(|p| !p.pet.alive()) {
            let Some(pet) = self.bean.cosmetics().live().and_then(|c| c.currentPet().live()) else { return };
            pet.transform().SetParent_Transform_Boolean(stage.figures.transform(), true);
            to_layer(pet.gameObject());
            // The copied ship has walls.
            if let Some(r) = pet.rigidbody().live() { r.set_simulated(false); }
            if let Some(c) = pet.collider().live() { c.set_enabled(false); }
            self.pet = Some(Pet { pet: pet.into(), at, runs: true, left: false, placed: false });
        }
        let Some(p) = &mut self.pet else { return };
        if !engine::active_self(p.pet.gameObject()) { p.pet.gameObject().SetActive(true); p.placed = false; }
        if dx.abs() > 0.01 { p.left = dx < 0.0; }
        let to = v2(at.x + if p.left { 0.42 } else { -0.42 }, at.y);
        if !p.placed || to.distance(p.at) > 2.5 { p.at = to; p.placed = true; } else { p.at = p.at.lerp(to, 1.0 - (-9.0 * engine::delta_time()).exp()); }
        let moves = (to - p.at).sqr_magnitude() > 0.004;
        p.pet.transform().set_position(v3(p.at.x, p.at.y, p.at.y / 1000.0 - 1.0));
        if moves { p.pet.set_FlipX(to.x < p.at.x); }
        if moves != p.runs { play(p.pet.animator(), if moves { p.pet.walkClip() } else { p.pet.idleClip() }); p.runs = moves; }
        for r in p.pet.renderers().iter().chain(p.pet.shadows().iter()).filter(|r| r.alive()) { fade(r, alpha); }
    }
}
/// "GREEN" as the game writes it under a name: "Green"
fn color_line(name: &str) -> String {
    let mut c = name.chars();
    c.next().map_or(String::new(), |first| format!("\n<size=72%>{}{}</size>", first.to_uppercase(), c.as_str().to_lowercase()))
}

// ---- bodies: from the death until the next meeting, a Cleaner or a Vulture ----
fn bodies() -> Vec<Body> {
    let (l, gone) = (REC.events.borrow(), HOST.gone.borrow());
    l.iter().enumerate().filter(|(_, e)| e.body && e.kind == What::Death && !e.pos.x.is_nan()).map(|(i, e)| {
        let meeting = l[i..].iter().find(|m| m.kind == What::Meeting).map(|m| m.t);
        let cleaned = gone.iter().find(|g| g.1 == e.target && g.0 >= e.t).map(|g| g.0);
        Body { from: e.t, until: meeting.unwrap_or(f32::MAX).min(cleaned.unwrap_or(f32::MAX)), at: e.pos, id: e.target, object: Held::default() }
    }).collect()
}
fn body(stage: &Stage, id: u8) -> GameObject {
    let holder = GameObject::named("BodyHolder");
    holder.SetActive(false);
    let b = instantiate(GameManager::Instance().DeadBodyPrefab(), holder.transform());
    let color = REC.tracks.borrow().iter().find(|t| t.id == id).map_or(0, |t| t.worn.color.max(0));
    for r in b.bodyRenderers().iter().filter(|r| r.alive()) { PlayerMaterial::SetColors(color, r); }
    let go = b.gameObject();
    for m in go.all_in_children::<MonoBehaviour>(true).iter().filter(|m| m.alive()) { UObject::DestroyImmediate(m); }
    go.transform().SetParent_Transform_Boolean(stage.figures.transform(), true);
    UObject::Destroy(holder);
    to_layer(go);
    go
}

// ---- the light ----
/// Distance and direction of every point of the dark from the source of the light, which sits a little below the middle.
fn polar(unit: f32) -> Vec<(f32, f32)> {
    (0..MASK_W * MASK_H).map(|n| {
        let (x, y) = (((n % MASK_W) as f32 + 0.5 - MASK_W as f32 / 2.0) * unit - LIGHT.x, ((n / MASK_W) as f32 + 0.5 - MASK_H as f32 / 2.0) * unit - LIGHT.y);
        (x.hypot(y), (y.atan2(x) / std::f32::consts::TAU + 1.0) % 1.0 * RAYS as f32)
    }).collect()
}
/// How dark a point is, 0 to 255. `ends`: how far the light gets in every direction.
fn darkness((d, ray): (f32, f32), ends: &[f32; RAYS], radius: f32) -> u8 {
    let k = ray as usize % RAYS;
    let end = ends[k] + (ends[(k + 1) % RAYS] - ends[k]) * ray.fract();
    let lit = ((end - d) / EDGE).clamp(0.0, 1.0);
    let falls = (d / radius).clamp(0.0, 1.0);
    (DARK * (1.0 + (falls - 1.0) * lit) * 255.0) as u8
}
fn darken(s: &Pane, source: Vector2, radius: f32, height: f32, dead: bool, vent: bool) {
    let Some(px) = pixels(*s.dark, MASK_W * MASK_H) else { return };
    if dead { px.fill(0); } else {
        let mask = Constants::ShadowMask();
        let ends: [f32; RAYS] = std::array::from_fn(|k| {
            if vent { return 0.0; }
            let (y, x) = (k as f32 * std::f32::consts::TAU / RAYS as f32).sin_cos();
            let hit = Physics2D::Raycast_Vector2_Vector2_Single_Int32(source, v2(x, y), radius, mask);
            if hit.m_Collider != 0 { radius.min(hit.m_Distance + INTO_WALL) } else { radius }
        });
        let unit = height / (MASK_H as f32 / 2.0);
        let mut p = s.polar.borrow_mut();
        if p.0 != unit { *p = (unit, polar(unit)); }
        for (px, at) in px.iter_mut().zip(&p.1) { *px = darkness(*at, &ends, radius.max(0.05)); }
    }
    s.dark.Apply_Boolean_Boolean(false, false);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::Look;
    use crate::pack::Pack;
    fn track(id: u8, color: i32, looks: Vec<Look>) -> Track {
        Track { id, name: format!("P{id}"), color: Color::WHITE, pack: Pack::new(0), looks: looks.into_iter().enumerate().map(|(i, l)| (i * 10, l)).collect(), print: Default::default(), worn: Worn { color, hat: format!("hat{id}"), skin: "s".into(), visor: "v".into(), pet: format!("pet{id}") }, name_dy: f32::NAN }
    }
    fn look(color: i32, name: &str) -> Look { Look { color, name: name.into(), hat: "h".into(), ..Default::default() } }
    #[test]
    fn costumes() {
        // his own look, morphed into player 2, camouflaged, a colour nobody has
        let all = [track(1, 5, vec![look(5, "P1"), look(6, "P2"), look(6, ""), look(9, "X"), look(-1, "")]), track(2, 6, vec![])];
        let of = costume(&all, 0);
        assert_eq!(of(None), (all[0].worn.clone(), "P1".into()));
        assert_eq!(of(Some(0)), (all[0].worn.clone(), "P1".into()));
        assert_eq!(of(Some(1)), (all[1].worn.clone(), "P2".into()));
        assert_eq!(of(Some(2)), (Worn { color: 6, hat: "h".into(), ..Default::default() }, "".into()));
        assert_eq!(of(Some(3)), (Worn { color: 9, hat: "h".into(), ..Default::default() }, "X".into()));
        assert_eq!(of(Some(4)), (all[0].worn.clone(), "P1".into()));
    }
    #[test]
    fn light() {
        let mut ends = [4.0; RAYS];
        ends[90] = 1.0; // a wall above
        let dark = (DARK * 255.0) as u8;
        assert_eq!([(0.0, 0.0), (2.0, 0.0), (9.0, 0.0), (2.0, 90.0), (0.5, 90.0)].map(|p| darkness(p, &ends, 4.0)), [0, (DARK * 0.5 * 255.0) as u8, dark, dark, (DARK * 0.125 * 255.0) as u8]);
        let p = polar(0.05);
        assert_eq!(p.len(), MASK_W * MASK_H);
        // right of the source: ray 0 or 359, above it: ray 90
        let (right, up) = (p[(MASK_H / 2 - 2) * MASK_W + MASK_W - 1], p[(MASK_H - 1) * MASK_W + MASK_W / 2]);
        assert!((right.1 < 2.0 || right.1 > 358.0) && (up.1 - 90.0).abs() < 2.0 && (right.0 - 5.98).abs() < 0.1, "{right:?} {up:?}");
    }
    #[test]
    fn colour_names() { assert_eq!((color_line("GREEN"), color_line("")), ("\n<size=72%>Green</size>".into(), String::new())); }
}
