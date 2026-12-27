//! Button icons and sounds of the mod. `asset!("name.png")` is a file from `mods/ff_res`.
//! ```ignore
//! static ICON: Icon = Icon::new(asset!("uts_mixup.png"), 115.0);
//! static HIT: Cue = Cue::new("uts_mixup", asset!("uts_mixup.ogg"));
//! ICON.get()                 // Sprite, made at the first use
//! HIT.play(0.8);             // everybody may hear it
//! HIT.play_private(0.8);     // only this player hears it: silent for a stream
//! ```
use super::stream;
use game::*;
use il2::prelude::*;
use il2::task;
use kit::sound::Pcm;

#[macro_export]
macro_rules! asset { ($name:expr) => { include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ff_res/", $name)) as &'static [u8] }; }

pub struct Icon { png: &'static [u8], ppu: f32, sprite: MainCell<RefCell<Option<Gc<Sprite>>>> }
impl Icon {
    pub const fn new(png: &'static [u8], pixels_per_unit: f32) -> Self { Self { png, ppu: pixels_per_unit, sprite: MainCell::new(RefCell::new(None)) } }
    pub fn get(&self) -> Sprite {
        if let Some(s) = &*self.sprite.borrow() { if s.get().alive() { return s.get(); } }
        let s = sprite(self.png, self.ppu);
        *self.sprite.borrow_mut() = Some(Gc::new(s));
        s
    }
}

pub struct Cue { name: &'static str, ogg: &'static [u8], clip: MainCell<RefCell<Option<Gc<AudioClip>>>>, busy: MainCell<Cell<bool>> }
impl Cue {
    pub const fn new(name: &'static str, ogg: &'static [u8]) -> Self { Self { name, ogg, clip: MainCell::new(RefCell::new(None)), busy: MainCell::new(Cell::new(false)) } }
    fn ready(&self) -> Option<AudioClip> { self.clip.borrow().as_ref().and_then(|c| c.get().live()) }
    /// Decodes in the background, so that the first use costs nothing. Call it when a round begins.
    pub fn warm(&'static self) {
        if self.busy.get() || self.ready().is_some() { return; }
        self.busy.set(true);
        task::spawn(async move {
            let pcm = kit::work(|| kit::sound::ogg(self.ogg)).await.and_then(|r| r);
            self.busy.set(false);
            match pcm { Ok(p) => { if self.ready().is_none() { self.keep(p); } } Err(e) => warning!("[UTSAssets] {}: {e}", self.name) }
        });
    }
    fn keep(&self, p: Pcm) { *self.clip.borrow_mut() = Some(Gc::new(clip(self.name, &p))); }
    /// The clip, decoded right here when it is not ready yet. Null when the file is damaged.
    pub fn get(&self) -> AudioClip {
        if let Some(c) = self.ready() { return c; }
        match kit::sound::ogg(self.ogg) { Ok(p) => self.keep(p), Err(e) => { warning!("[UTSAssets] {}: {e}", self.name); return AudioClip::NULL; } }
        self.ready().unwrap_or(AudioClip::NULL)
    }
    pub fn play(&self, volume: f32) { play(self.get(), volume) }
    pub fn play_private(&self, volume: f32) { if !stream::mute_sound() { self.play(volume) } }
}
/// A sound effect through the game's sound manager.
pub fn play(clip: AudioClip, volume: f32) {
    let m = SoundManager::instance();
    if clip.alive() && m.alive() { m.PlaySound(clip, false, volume, AudioMixerGroup::NULL); }
}
/// Fills a clip piece by piece through one small array: a whole track in one array would be a single block of 20 to 35 MB
/// on the game's heap, and those were never given back.
pub fn clip(name: &str, p: &Pcm) -> AudioClip {
    let ch = p.channels.max(1) as usize;
    let c = AudioClip::Create(name, (p.samples.len() / ch) as i32, ch as i32, p.rate as i32, false);
    keep(c);
    let per = 16384 / ch * ch;
    let mut chunk: Option<Arr<f32>> = None;
    for (i, part) in p.samples.chunks(per).enumerate() {
        let a = match chunk { Some(a) if a.len() == part.len() => { a.fill(part); a } _ => floats(part) };
        chunk = Some(a);
        c.SetData(a, (i * per / ch) as i32);
    }
    c
}
