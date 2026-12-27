//! The minimap as a picture. MapBehaviour puts a player at `HerePoint.localPosition = world / MapScale` (x mirrored on dlekS), so the
//! corners of the background, taken into that space, give its rectangle in the world. Unknown's Atlas rebuilds the same prefab.
use crate::record::map_name;
use ff_base::prelude::*;

pub struct MapImage { pub tex: Held<Texture2D>, key: RefCell<String>, pub world: Cell<Rect>, pub mirrored: Cell<bool> }
pub static MAP: MainCell<MapImage> = MainCell::new(MapImage { tex: Held::new(Texture2D::NULL), key: RefCell::new(String::new()), world: Cell::new(Rect::new(0.0, 0.0, 0.0, 0.0)), mirrored: Cell::new(false) });

pub fn describe() -> String { MAP.tex.get().live().map_or("missing".into(), |t| format!("{}x{}", t.width(), t.height())) }

/// Called at the end of a round, while the ship still stands.
pub fn capture() -> bool {
    let ship = ShipStatus::Instance();
    if !ship.alive() || !ship.MapPrefab().alive() { return false; }
    // Under an inactive parent the copy does not wake up.
    let holder = GameObject::named("UTSReplayMapProbe");
    holder.SetActive(false);
    let done = guard(|| paint(ship, instantiate(ship.MapPrefab(), holder.transform())));
    UObject::Destroy(holder);
    done.unwrap_or_else(|e| { warning!("[RoundReplay] map capture failed: {e}"); false })
}
fn paint(ship: ShipStatus, map: MapBehaviour) -> bool {
    let all = map.all_in_children::<SpriteRenderer>(true);
    let find = |name: &str| all.iter().find(|r| r.sprite().alive() && r.enabled() && r.name().is(name));
    let (Some(floor), Some(here)) = (find("Atlas_MinimapFloor").or_else(|| find("Background")), map.HerePoint().live()) else {
        warning!("[RoundReplay] minimap without Background/HerePoint.");
        return false;
    };
    let (space, sprite, scale) = (here.transform().parent(), floor.sprite(), ship.MapScale());
    let b = sprite.bounds();
    let sign = if ship.transform().localScale().x < 0.0 { -1.0 } else { 1.0 };
    let corner = |v: Vector3| { let p = space.InverseTransformPoint(floor.transform().TransformPoint(v)); v2(p.x * scale * sign, p.y * scale) };
    let (p, q) = (corner(b.center - b.extents), corner(b.center + b.extents));
    MAP.mirrored.set(sign < 0.0);
    MAP.world.set(Rect::new(p.x.min(q.x), p.y.min(q.y), (p.x - q.x).abs(), (p.y - q.y).abs()));

    let (src, cut) = (sprite.texture(), sprite.textureRect());
    let (sw, sh) = (src.width() as f32, src.height() as f32);
    let w = (cut.width as i32).clamp(64, 1600);
    let h = ((cut.height * w as f32 / cut.width.max(1.0)) as i32).clamp(64, 1600);
    // The ship is loaded anew every round, so the picture is known by name and size: the same one is kept.
    let key = format!("{}|{}|{sw}x{sh}|{}|{}|{}|{}|{w}x{h}", map_name(), src.name(), cut.x, cut.y, cut.width, cut.height);
    if key == *MAP.key.borrow() && MAP.tex.get().alive() { return true; }
    MAP.key.borrow_mut().clear();

    let rt = RenderTexture::GetTemporary_Int32_Int32_Int32_RenderTextureFormat(w, h, 0, RenderTextureFormat::ARGB32);
    let before = RenderTexture::active();
    let copy = guard(|| {
        Graphics::Blit_Texture_RenderTexture_Vector2_Vector2(src, rt, v2(cut.width / sw, cut.height / sh), v2(cut.x / sw, cut.y / sh));
        RenderTexture::set_active(rt);
        if let Some(old) = MAP.tex.take().live() { UObject::Destroy(old); }
        let t = Texture2D::new_Int32_Int32_TextureFormat_Boolean(w, h, TextureFormat::RGBA32, false);
        MAP.tex.set(t);
        t.ReadPixels(Rect::new(0.0, 0.0, w as f32, h as f32), 0, 0);
    });
    RenderTexture::set_active(before);
    RenderTexture::ReleaseTemporary(rt);
    if let Err(e) = copy { panic!("{e}"); }

    // The maps of the game are masks that their shader colours (red: rooms, green: outline). A plain sprite shader: finished picture.
    let tex = MAP.tex.get();
    let shader = floor.sharedMaterial().live().and_then(|m| m.shader().live()).map_or("?".into(), |s| s.name().to_string());
    if !shader.starts_with("Sprites/Default") { if let Some(px) = pixels(tex, (w * h * 4) as usize) { tint(px); } }
    tex.Apply_Boolean_Boolean(false, true);
    // Unity frees every texture that no scene uses while the lobby loads.
    tex.set_hideFlags(HideFlags(tex.hideFlags().0 | HideFlags::DontUnloadUnusedAsset.0));
    *MAP.key.borrow_mut() = key;
    true
}
/// The memory of a readable texture.
pub fn pixels(t: Texture2D, bytes: usize) -> Option<&'static mut [u8]> {
    if !t.isReadable() || t.GetRawImageDataSize() != bytes as u64 { return None; }
    let p = t.GetWritableImageData(0) as *mut u8;
    if p.is_null() { None } else { Some(unsafe { std::slice::from_raw_parts_mut(p, bytes) }) }
}
fn tint(px: &mut [u8]) {
    let of = |low: f32, more: f32| std::array::from_fn::<u8, 256, _>(|g| ((low + more * (g as f32 / 255.0)) * 255.0) as u8);
    let (r, g, b) = (of(0.16, 0.84), of(0.32, 0.68), of(0.78, 0.22));
    for p in px.chunks_exact_mut(4) { let v = p[1] as usize; (p[0], p[1], p[2]) = (r[v], g[v], b[v]); }
}

#[cfg(test)]
mod tests {
    #[test]
    fn room_colours() {
        let mut px = [200, 0, 9, 7, 200, 255, 9, 255];
        super::tint(&mut px);
        assert_eq!(px, [40, 81, 198, 7, 255, 255, 255, 255]);
    }
}
