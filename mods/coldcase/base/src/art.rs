//! The drawn pictures of the winter extras ("extras.snowball.png" in the packages), with a painted one as long as they are not here (`WinterArt`).
//! ```ignore
//! static BALL: Drawn = Drawn::new("snowball.png", 0.3, (0.5, 0.5), paint_ball);      // paint_ball: fn() -> Sprite, with season::sdf
//! r.set_sprite(BALL.get());
//! ```
use crate::prelude::*;

pub fn ready() -> bool { crate::STORE.all_ready("extras_") }
pub struct Drawn { file: &'static str, width: f32, pivot: (f32, f32), paint: fn() -> Sprite, painted: MainCell<Held<Sprite>> }
impl Drawn {
    pub const fn new(file: &'static str, width: f32, pivot: (f32, f32), paint: fn() -> Sprite) -> Drawn { Drawn { file, width, pivot, paint, painted: MainCell::new(Held::new(Sprite::NULL)) } }
    /// Once the package is here the drawn one; what was built before keeps the painted one.
    pub fn get(&self) -> Sprite {
        let s = drawn(self.file, self.width, v2(self.pivot.0, self.pivot.1));
        if s.alive() { return s; }
        if let Some(s) = self.painted.get().live() { return s; }
        let s = (self.paint)();
        self.painted.set(s);
        s
    }
}
/// `width` units wide, null while it is not here. Small in memory: its pixels cannot be read, and it is packed like the textures of the game.
pub fn drawn(file: &str, width: f32, pivot: Vector2) -> Sprite {
    let name = format!("extras.{file}");
    SEASON.made(&format!("{name}|{width:.3}|{:.3},{:.3}", pivot.x, pivot.y), || {
        let data = SEASON.read(&name)?;
        let t = Texture2D::new_Int32_Int32_TextureFormat_Boolean(2, 2, TextureFormat::ARGB32, true);
        if !ImageConversion::LoadImage_Texture2D_Array_Boolean(t, bytes(&data), false) { UObject::Destroy(t); return None; }
        season::art::fit(t, TextureWrapMode::Clamp);
        let whole = season::art::whole(t);
        let t = game::blocks::pack(t, true);
        keep(t);
        Some(season::art::cut(t, whole, pivot, whole.width / width.max(0.01)))
    })
}
/// The pixels of a picture, rows from the bottom, with width and height: for `season::sdf::Paint::blit`.
pub fn pixels(file: &str) -> Option<(Vec<Color32>, usize, usize)> {
    let t = season::art::decode(&SEASON.read(&format!("extras.{file}"))?)?;
    let l = t.GetPixels32().iter().collect();
    let size = (t.width() as usize, t.height() as usize);
    UObject::Destroy(t);
    Some((l, size.0, size.1))
}
