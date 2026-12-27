//! Own pets in the pet tab. A pet of the game is a whole prefab (renderers, shadow, animation, physics), so each of ours borrows the
//! one of a pet of the game, its "carrier": loading, following, petting and the network stay with the game, only the picture is
//! ours. Everybody with the mod gets every pet registered, or nobody would see it on its owner; only the wardrobe is locked.
//!
//! Where they come from: the list online, asked at the start, in every lobby (once a minute at most) and after "/loadpets" of the
//! author; and other mods through the AppDomain key "UTSPets.External": object[] of object[] { key, name, byte[] png, layout as
//! json, carrier or null, string[] locks or null }. A changed sheet shows at once.
//!
//! A sheet needs up to 11 MB. It is only loaded while somebody near wears the pet, and the wardrobe gets a small picture of its own.
use crate::costume_locks::my_id;
use crate::costume_package::{free, Is};
use crate::figures::{player_color, Layer, Look};
use crate::pet_list::{self, Found, Layout, Pet, Sheet};
use crate::png::{self, Pixels};
use crate::ByPointer;
use ff_base::prelude::*;
use il2::obj::Is as _;
use kit::Json;
use std::rc::Rc;

const NO_PET: &str = "pet_EmptyPet";
const PREFIX: &str = "pet_uts_";
/// Plain pets with one renderer. The first one there is carries pets without a wish.
const CARRIERS: [&str; 6] = ["pet_UFO", "pet_Robot", "pet_Alien", "pet_Crewmate", "pet_Ellie", "pet_Bedcrab"];

/// A sheet on the graphics card. The sprites are cut when they are shown for the first time.
struct Pictures { layout: Layout, texture: Gc<Texture2D>, height: usize, cut: RefCell<Vec<((usize, i32), Gc<Sprite>)>> }
impl Pictures {
    fn new(layout: Layout, i: &Pixels) -> Pictures { Pictures { layout, texture: Gc::new(texture(i)), height: i.height, cut: RefCell::new(Vec::new()) } }
    /// `scale`: of the parent, in thousandths
    fn sprite(&self, cell: usize, scale: i32) -> Sprite {
        let known = self.cut.borrow().iter().find(|c| c.0 == (cell, scale)).map(|c| *c.1);
        known.unwrap_or_else(|| {
            let ((x, y), (w, h)) = (self.layout.corner(cell, self.height), self.layout.size());
            let s = sprite(*self.texture, Rect::new(x as f32, y as f32, w as f32, h as f32), self.layout.world(scale as f32 / 1000.0));
            self.cut.borrow_mut().push(((cell, scale), Gc::new(s)));
            s
        })
    }
    /// Sprites of sizes that nobody has any more
    fn trim(&self, used: &[i32]) { self.cut.borrow_mut().retain(|((_, scale), s)| { let keep = used.contains(scale); if !keep { UObject::Destroy(**s); } keep }); }
}
impl Drop for Pictures { fn drop(&mut self) { self.trim(&[]); if self.texture.alive() { UObject::Destroy(*self.texture); } } }
fn texture(i: &Pixels) -> Texture2D {
    let t = Texture2D::new_Int32_Int32_TextureFormat_Boolean(i.width as i32, i.height as i32, TextureFormat::RGBA32, false);
    t.LoadRawTextureData_IntPtr_Int32(i.rgba.as_ptr() as usize, i.rgba.len() as i32);
    t.set_filterMode(FilterMode::Bilinear);
    t.set_wrapMode(TextureWrapMode::Clamp);
    t.Apply_Boolean_Boolean(false, true);
    keep(t);
    t
}
fn sprite(t: Texture2D, part: Rect, (pivot, per_unit): (Vector2, f32)) -> Sprite {
    let s = Sprite::Create_Texture2D_Rect_Vector2_Single_UInt32_SpriteMeshType(t, part, pivot, per_unit, 0, SpriteMeshType::FullRect);
    keep(s);
    s
}

/// A registered pet
struct Live {
    id: String,
    pet: RefCell<Rc<Pet>>,
    data: Gc<PetData>,
    /// The old ones stay until those of a changed sheet are there.
    pictures: RefCell<Option<Rc<Pictures>>>, chip: Held<Sprite>,
    state: [Cell<Is>; 2],
    /// Counts the sheets it has had
    version: Cell<u32>,
    /// Places in the wardrobe that wait for the chip
    waiting: RefCell<Vec<Gc<SpriteRenderer>>>,
    worn: Cell<f32>,
}
const SHEET: usize = 0;
/// The small picture for the wardrobe
const CHIP: usize = 1;
impl Live {
    /// Loads one of the two, once. The file is read and unpacked on another thread.
    fn ask(self: &Rc<Self>, part: usize) {
        if self.state[part].get() != Is::Out { return; }
        self.state[part].set(Is::Coming);
        let (live, pet, version) = (self.clone(), self.pet.borrow().clone(), self.version.get());
        let (source, layout) = (pet.sheet.source(), pet.layout.clone());
        task::spawn(async move {
            let read = kit::work(move || -> Result<Pixels, String> {
                let i = png::decode(&source.read()?)?;
                layout.fits(&i)?;
                if part == SHEET { return Ok(i); }
                let ((x, y), (w, h)) = (layout.corner(layout.first(), i.height), layout.size());
                Ok(i.part(x, y, w, h))
            });
            let read = read.await.and_then(|r| r);
            if version != live.version.get() { return; }
            live.state[part].set(if read.is_ok() { Is::There } else { Is::Broken });
            match read {
                Ok(i) if part == SHEET => { live.pictures.replace(Some(Rc::new(Pictures::new(pet.layout.clone(), &i)))); }
                Ok(i) => live.set_chip(sprite(texture(&i), Rect::new(0.0, 0.0, i.width as f32, i.height as f32), pet.layout.chip())),
                Err(e) => warning!("[UTSPets] '{}': {e}", pet.name),
            }
        });
    }
    fn set_chip(&self, s: Sprite) {
        for r in self.waiting.take() { if r.alive() { r.set_sprite(s); } }
        let old = self.chip.replace(s);
        if !old.alive() { return; }
        for r in find_loaded::<SpriteRenderer>().iter() { if r.alive() && r.sprite().same(old) { r.set_sprite(s); } }
        for r in find_loaded::<Image>().iter() { if r.alive() && r.sprite().same(old) { r.set_sprite(s); } }
        free(old);
    }
    /// A newer entry with the same key
    fn change(self: &Rc<Self>, p: Pet) {
        self.data.set_name(&p.name);
        let old = self.pet.replace(Rc::new(p));
        let new = self.pet.borrow().clone();
        if old.sheet == new.sheet && old.layout == new.layout { return; }
        self.version.set(self.version.get() + 1);
        for (part, s) in self.state.iter().enumerate() { if s.replace(Is::Out) != Is::Out { self.ask(part); } }
        info!("[UTSPets] '{}' updated live", new.name);
    }
}

struct State {
    live: RefCell<Vec<Rc<Live>>>,
    /// The PetData of `live` at the same places: what is asked for every pet in every frame
    data: RefCell<Vec<usize>>,
    /// Wait for the wardrobe of the game
    waiting: RefCell<Vec<Pet>>,
    /// Holders of a figure that are about to get one of our pets
    wanted: RefCell<ByPointer<Rc<Live>>>,
    worn: RefCell<ByPointer<Rc<Worn>>>,
    failed: Cell<bool>, busy: Cell<bool>, asked: Cell<f32>, next_look: Cell<f32>, handed: RefCell<Managed>,
    /// My account id, my friend code and their hashes
    me: RefCell<([String; 2], [String; 2])>,
}
static S: MainCell<State> = MainCell::new(State {
    live: RefCell::new(Vec::new()), data: RefCell::new(Vec::new()), waiting: RefCell::new(Vec::new()), wanted: RefCell::new(ByPointer::with_hasher(crate::Pointers)), worn: RefCell::new(ByPointer::with_hasher(crate::Pointers)),
    failed: Cell::new(false), busy: Cell::new(false), asked: Cell::new(-60.0), next_look: Cell::new(0.0), handed: RefCell::new(Managed::NULL), me: RefCell::new(([String::new(), String::new()], [String::new(), String::new()])),
});
fn of(data: CosmeticData) -> Option<Rc<Live>> { let i = S.data.borrow().iter().position(|d| *d == data.0 as usize)?; Some(S.live.borrow()[i].clone()) }
fn by_id(id: Str) -> Option<Rc<Live>> { S.live.borrow().iter().find(|l| id.is(&l.id)).cloned() }

// ---------------------------------------------------------------------------------------------- where they come from

/// Last list on the disk, then the one online.
pub fn start() {
    task::spawn(async {
        take(kit::work(pet_list::from_disk).await.and_then(|r| r), "cached list");
        refresh(true, "start");
    });
}
fn take(found: Found, what: &str) {
    match found {
        Ok((pets, errors)) => {
            for e in errors { warning!("[UTSPets] pet skipped: {e}"); }
            info!("[UTSPets] {what}: {} pet(s)", pets.len());
            for p in pets { queue(p); }
        }
        Err(e) => warning!("[UTSPets] {what} failed: {e}"),
    }
}
fn queue(p: Pet) { let mut w = S.waiting.borrow_mut(); w.retain(|o| o.key != p.key); w.push(p); }
/// Without `at_once` at most once a minute.
fn refresh(at_once: bool, why: &str) {
    let now = engine::real_time();
    if S.busy.get() || !at_once && now - S.asked.get() < 60.0 { return; }
    S.asked.set(now);
    S.busy.set(true);
    let what = format!("online list ({why})");
    task::spawn(async move {
        let found = kit::work(pet_list::from_net).await.and_then(|r| r);
        S.busy.set(false);
        take(found, &what);
    });
}
patch! { JOIN = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { refresh(false, "lobby joined"); } }

/// Pets of other mods. Only a new array is read.
fn look_for_handed() {
    let list = host::data("UTSPets.External");
    if list.is_null() || list.same(&S.handed.borrow()) { return; }
    *S.handed.borrow_mut() = list.clone();
    if !list.is("System.Object[]") { return; }
    for i in 0..pet_list::length(&list) {
        match guard(|| handed(&item(&list, i))).and_then(|r| r) {
            Ok(p) => { info!("[UTSPets] pet '{}' handed over by another mod", p.name); queue(p); }
            Err(e) => warning!("[UTSPets] external pet skipped: {e}"),
        }
    }
}
fn item(list: &Managed, i: usize) -> Managed { thunk!("call|System.Array|GetValue|int" => Managed, list => &Managed, i as i32 => i32) }
fn handed(e: &Managed) -> Result<Pet, String> {
    let n = if e.is("System.Object[]") { pet_list::length(e) } else { 0 };
    if n < 4 { return Err("bad entry".into()); }
    let (at, text) = (|i: usize| if i < n { item(e, i) } else { Managed::NULL }, |m: Managed| m.as_text().unwrap_or_default());
    let png = at(2);
    if !png.is("System.Byte[]") || !(1..=pet_list::MAX_FILE as usize).contains(&pet_list::length(&png)) { return Err("bad entry".into()); }
    let locks = at(5);
    let locks = if locks.is("System.String[]") { thunk!("call|TorRust.Box|Joined" => Str, &locks => &Managed).to_string() } else { String::new() };
    Pet::new(&text(at(0)), &text(at(1)), at(4).as_text().as_deref(), Sheet::Handed(png), &Json::parse(&text(at(3)))?, locks.split('|').map(String::from))
}

/// Puts what waits into the catalogue of the game, as soon as it has one.
fn register() {
    if S.waiting.borrow().is_empty() { return; }
    let Some(m) = HatManager::InstanceRaw().live().filter(|m| !m.allPets().is_empty()) else { return };
    let mut all = m.allPets().slice().to_vec();
    let mut new = false;
    for p in S.waiting.take() {
        let id = format!("{PREFIX}{}", p.key);
        let known = S.live.borrow().iter().find(|l| l.id == id).cloned();
        if let Some(l) = known { l.change(p); continue; }
        let Some(from) = carrier(&all, p.carrier.as_deref()) else { warning!("[UTSPets] no pet of the game found to carry '{}'", p.name); continue };
        let d = instantiate_free(from);
        d.set_name(&p.name);
        d.set_ProductId(&id);
        d.set_displayOrder(-100 + S.live.borrow().len() as i32); // first in the tab
        d.set_Free(true);
        keep(d);
        all.retain(|o| !(o.alive() && o.ProductId().is(&id)));
        all.push(d);
        new = true;
        info!("[UTSPets] registered '{}' as {id} (carrier {}, {})", p.name, from.ProductId(), if p.locks.is_empty() { "everyone".into() } else { format!("{} lock(s)", p.locks.len()) });
        S.data.borrow_mut().push(d.0 as usize);
        S.live.borrow_mut().push(Rc::new(Live {
            id, pet: RefCell::new(Rc::new(p)), data: Gc::new(d), pictures: RefCell::new(None), chip: Held::new(Sprite::NULL), state: [Cell::new(Is::Out), Cell::new(Is::Out)],
            version: Cell::new(0), waiting: RefCell::new(Vec::new()), worn: Cell::new(0.0),
        }));
    }
    if new { m.set_allPets(Arr::refs(&all)); }
}
fn carrier(all: &[PetData], wish: Option<&str>) -> Option<PetData> {
    let good: Vec<PetData> = all.iter().copied().filter(|p| p.alive() && { let id = p.ProductId().to_string(); !id.is_empty() && id != NO_PET && !id.starts_with(PREFIX) } && !p.PetPrefabRef().is_null()).collect();
    wish.into_iter().chain(CARRIERS).find_map(|id| good.iter().find(|p| p.ProductId().is(id))).or(good.first()).copied()
}
/// Product ids of the registered pets
pub fn live_ids() -> Vec<String> { register(); S.live.borrow().iter().map(|l| l.id.clone()).collect() }

/// Once a second
pub fn second() {
    let now = engine::real_time();
    if now >= S.next_look.get() { S.next_look.set(now + 3.0); look_for_handed(); }
    register();
    S.worn.borrow_mut().retain(|_, w| w.pet.alive());
    for l in S.live.borrow().iter() {
        let Some(p) = l.pictures.borrow().clone() else { continue };
        let sizes: Vec<i32> = S.worn.borrow().values().filter(|w| Rc::ptr_eq(&w.live, l)).map(|w| w.scale.get()).collect();
        if !sizes.is_empty() { l.worn.set(now); p.trim(&sizes); }
        else if now - l.worn.get() > 60.0 { l.pictures.take(); l.state[SHEET].set(Is::Out); }
    }
}

// ---------------------------------------------------------------------------------------------- the wardrobe

fn may_wear(id: Str) -> bool {
    let Some(l) = by_id(id) else { return true };
    let p = l.pet.borrow().clone();
    if p.locks.is_empty() { return true; }
    let code = now::my_data().map_or(Str::NULL, |d| d.FriendCode());
    let me = [my_id(), if code.is_empty() { EOSManager::InstanceRaw().live().map_or(Str::NULL, |e| e.FriendCode()) } else { code }.to_string()];
    let mut known = S.me.borrow_mut();
    if known.0 != me { known.1 = [0, 1].map(|i| if me[i].is_empty() { String::new() } else { kit::hex(&kit::sha256(me[i].as_bytes())) }); known.0 = me; }
    known.1.iter().any(|h| p.locks.contains(h))
}
patch! { LOOKUP = HatManager::M_GetPetById, (this: HatManager, id: Str) -> (found: PetData); prefix { register(); Run } }
patch! { UNLOCKED = HatManager::M_GetUnlockedPets, (this: HatManager) -> (list: Arr<PetData>);
    prefix { register(); Run }
    postfix {
        if list.is_null() { return; }
        let kept: Vec<_> = list.iter().filter(|p| p.alive() && may_wear(p.ProductId())).collect();
        if kept.len() != list.len() { list = Arr::refs(&kept); }
    }
}
patch! { EQUIP = PetsTab::M_ClickEquip, (this: PetsTab); prefix { if may_wear(this.GetCurrentProdID()) { Run } else { Skip } } }
patch! { SEND = PlayerControl::M_RpcSetPet, (this: PlayerControl, id: Str); prefix {
    if this == PlayerControl::LocalPlayer() && !may_wear(id) { id = Str::new(NO_PET); info!("[UTSPets] locked pet: announcing no pet instead"); }
    Run
} }
patch! { OPEN = PetsTab::M_OnEnable, (this: PetsTab); prefix { register(); Run } postfix {
    let Some(saved) = DataManager::Player().some().and_then(|p| p.Customization().some()).filter(|s| !may_wear(s.Pet())) else { return };
    saved.set_Pet(NO_PET);
    if let Some(p) = now::me().filter(|p| now::data(*p).is_some_and(|d| by_id(d.DefaultOutfit().PetId()).is_some())) { p.RpcSetPet(NO_PET); }
    info!("[UTSPets] saved pet reset (locked)");
} }
patch! { PREVIEW = CosmeticData::M_SetPreview, (this: CosmeticData, to: SpriteRenderer, color: i32); prefix {
    for l in S.live.borrow().iter() { l.waiting.borrow_mut().retain(|w| !w.get().same(to)); }
    let Some(l) = of(this).filter(|_| to.alive()) else { return Run };
    to.set_sprite(l.chip.get());
    if let Some(m) = material() { to.set_sharedMaterial(m); }
    if !l.chip.get().alive() { l.waiting.borrow_mut().push(Gc::new(to)); l.ask(CHIP); }
    Skip
} }
patch! { ICON = CosmeticData::M_CoLoadIcon, (this: CosmeticData, done: Delegate) -> (wait: Obj); prefix {
    let Some(l) = of(this) else { return Run };
    l.ask(CHIP);
    let done = Held::new(done);
    wait = wait_until(move || {
        if l.state[CHIP].get() == Is::Coming && !l.chip.get().alive() { return false; }
        call(done.take(), &[l.chip.get().obj(), Obj::NULL]);
        true
    });
    Skip
} }
patch! { TITLE = CosmeticData::M_GetItemName, (this: CosmeticData) -> (name: Str); postfix { if let Some(l) = of(this) { name = Str::new(&l.pet.borrow().name); } } }

// ---------------------------------------------------------------------------------------------- the pet in the game

fn material() -> Option<Material> { HatManager::InstanceRaw().live()?.DefaultShader().live() }
// The copy of the prefab only knows the data of the carrier. So it is remembered which pet a figure is about to get.
fn want(on: CosmeticsLayer, l: Option<Rc<Live>>) {
    let mut w = S.wanted.borrow_mut();
    match l { Some(l) => { l.ask(SHEET); w.insert(on.0 as usize, l); } None => { w.remove(&(on.0 as usize)); } }
}
patch! { WANT = CosmeticsLayer::M_SetPetIdle_PetData_Int32_Action, (this: CosmeticsLayer, pet: PetData, color: i32, done: Delegate); prefix { want(this, of(pet.up())); Run } }
patch! { WANT_ID = CosmeticsLayer::M_SetPetIdle, (this: CosmeticsLayer, id: Str, color: i32, done: Delegate); prefix { register(); want(this, by_id(id)); Run } }
patch! { COPY = CosmeticsLayer::M_InstantiatePetCopy, (this: CosmeticsLayer, from: PetBehaviour, color: i32); postfix {
    let l = S.wanted.borrow().get(&(this.0 as usize)).cloned();
    let (Some(l), Some(pet)) = (l, this.currentPet().live()) else { return };
    pet.set_data(*l.data);
    draw(pet, &l);
} }

/// One of our pets in the scene
struct Worn {
    pet: Gc<PetBehaviour>, live: Rc<Live>,
    picture: Gc<SpriteRenderer>,
    /// Further pictures of the carrier
    others: Vec<Gc<SpriteRenderer>>,
    accent: RefCell<Option<Layer>>,
    /// Size of the picture in the pet, in thousandths: what the carrier's own scale makes of it is taken back.
    scale: Cell<i32>, frames: Cell<u32>, moving: Cell<bool>,
    petted: Cell<Option<f32>>,
    /// Pictures, cell and scale of the sprites
    shown: Cell<(usize, usize, i32)>, sprite: Held<Sprite>, mask: Held<Sprite>,
}
fn worn(pet: PetBehaviour, l: &Rc<Live>) -> Option<Rc<Worn>> {
    let known = S.worn.borrow().get(&(pet.0 as usize)).cloned();
    if let Some(w) = known.filter(|w| Rc::ptr_eq(&w.live, l)) { return w.picture.alive().then_some(w); }
    let all = pet.renderers();
    let picture = all.slice().first()?.live()?;
    let w = Rc::new(Worn {
        pet: Gc::new(pet), live: l.clone(), picture: Gc::new(picture), others: all.iter().skip(1).filter(|r| r.alive()).map(Gc::new).collect(), accent: RefCell::new(None),
        scale: Cell::new(1000), frames: Cell::new(0), moving: Cell::new(false), petted: Cell::new(None), shown: Cell::new((0, 0, 0)), sprite: Held::new(Sprite::NULL), mask: Held::new(Sprite::NULL),
    });
    S.worn.borrow_mut().insert(pet.0 as usize, w.clone());
    Some(w)
}
fn scale(pet: PetBehaviour, picture: SpriteRenderer) -> i32 {
    let around = pet.transform().parent().live().map_or(1.0, |p| p.lossyScale().y);
    ((picture.transform().lossyScale().y / around.abs().max(1e-4)).abs() * 1000.0).round_ties_even() as i32
}
patch! { FRAME = PetBehaviour::M_LateUpdate, (this: PetBehaviour); postfix {
    let data = this.data().0 as usize;
    let Some(i) = S.data.borrow().iter().position(|d| *d == data) else { return };
    if S.failed.get() { return; }
    let l = S.live.borrow()[i].clone();
    if let Err(e) = guard(|| draw(this, &l)) { S.failed.set(true); warning!("[UTSPets] animation disabled after an error: {e}"); }
} }
/// The game animates the carrier on the same renderer in every frame, so ours goes over it in every frame. What hardly ever changes
/// is asked every eighth frame, how the pet moves and what the mask copies from it every fourth.
fn draw(pet: PetBehaviour, l: &Rc<Live>) {
    let Some(w) = worn(pet, l) else { return };
    let r = *w.picture;
    // often at first: whoever makes the figure sets its size after the pet is there
    let n = w.frames.get();
    w.frames.set(n.wrapping_add(1));
    let (fourth, eighth) = (n < 8 || n & 3 == 0, n < 8 || n & 7 == 0);
    if eighth {
        w.scale.set(scale(pet, r));
        if let Some(m) = material() { if !r.sharedMaterial().same(m) { r.set_sharedMaterial(m); } }
        for o in &w.others { if o.alive() && o.enabled() { o.set_enabled(false); } }
    }
    let pictures = l.pictures.borrow().clone();
    let mut turned = false;
    if let Some(p) = &pictures {
        let now = engine::real_time();
        let since = if pet.beingPet() { Some(w.petted.get().unwrap_or(now)) } else { None };
        w.petted.set(since);
        if fourth { w.moving.set(pet.rigidbody().live().is_some_and(|b| b.velocity().sqr_magnitude() > 0.004)); }
        let new = (Rc::as_ptr(p) as usize, p.layout.frame(now, w.moving.get(), since.map(|s| now - s)), w.scale.get());
        if w.shown.replace(new) != new {
            turned = true;
            w.sprite.set(p.sprite(new.1, new.2));
            if p.layout.accent > 0 { w.mask.set(p.sprite(new.1 + p.layout.accent, new.2)); }
        }
        if p.layout.flip { let f = !pet.FlipX(); if r.flipX() != f { r.set_flipX(f); turned = true; } }
    } else {
        w.sprite.take();
        w.shown.set((0, 0, 0));
        l.ask(SHEET);
    }
    r.set_sprite(w.sprite.get());
    if !fourth && !turned { return; }
    let accent = pictures.is_some_and(|p| p.layout.accent > 0) && r.enabled();
    let mut a = w.accent.borrow_mut();
    if !accent { if let Some(a) = &*a { a.hide(); } return; }
    let a = a.get_or_insert_with(|| {
        const NAME: &str = "uts_pet_accent";
        // a copy of a pet comes with one
        let go = r.transform().Find(NAME).live().map(|t| t.gameObject()).unwrap_or_else(|| {
            let go = GameObject::named(NAME);
            go.set_layer(r.gameObject().layer());
            go.transform().SetParent_Transform_Boolean(r.transform(), false);
            go.transform().set_localPosition(v3(0.0, 0.0, -0.0002));
            go
        });
        let a = Layer::new(go);
        if let Some(m) = material() { a.renderer.set_sharedMaterial(m); }
        a
    });
    // the same order as the pet: one more, and the mask lay over crates that the pet stood behind
    a.show(w.mask.get(), Look { flip: r.flipX(), color: owner_color(pet).alpha(r.color().a), mask: r.maskInteraction(), layer: r.sortingLayerID(), order: r.sortingOrder() });
}
/// What the owner looks like right now (morphed, camouflaged); in the wardrobe my own colour.
fn owner_color(pet: PetBehaviour) -> Color {
    let owner = pet.TargetPlayer().live().and_then(|p| Some((p, now::data(p)?)));
    player_color(match owner {
        Some((p, data)) => guard(|| p.CurrentOutfit()).ok().filter(|o| !o.is_null()).unwrap_or_else(|| data.DefaultOutfit()).ColorId(),
        None => DataManager::Player().some().map_or(-1, |p| p.Customization().Color() as i32),
    })
}

// ---------------------------------------------------------------------------------------------- "/loadpets"

const COMMAND: &str = "/loadpets";
/// Module of the mod's channel. One byte follows, 0: load the list again. Only from the author.
const MODULE: u8 = 232;
on_load! { rpc::register(MODULE, |data, sender| if data.ReadByte() == 0 && people::is_author(sender) { refresh(true, "reload request"); }); }
patch! { CHAT = ChatController::M_SendChat, (this: ChatController); prefix @FIRST {
    let Some(field) = this.freeChatField().live().filter(|f| f.Text().to_string().trim().eq_ignore_ascii_case(COMMAND)) else { return Run };
    field.Clear();
    if let Some(q) = this.quickChatMenu().live() { q.Clear(); }
    let me = PlayerControl::LocalPlayer();
    let say = |text: &str| this.AddChat(me, text, true);
    if !people::is_author(me) { say("Forgotten Fixes: this command is only for the mod author."); return Skip; }
    refresh(true, COMMAND);
    let sent = rpc::can_send() && guard(|| rpc::send(MODULE, |w| w.Write_Byte(0))).is_ok();
    say(if sent { "Forgotten Fixes: pet list is being reloaded for everyone in the lobby." } else { "Forgotten Fixes: pet list is being reloaded." });
    Skip
} }
