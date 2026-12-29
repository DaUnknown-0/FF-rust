//! Pictures the extras paint themselves or cut from a package, beyond what `cc_base::art` does.
use cc_base::prelude::*;

/// Painted once and kept under this name.
pub(crate) fn made(key: &str, paint: impl FnOnce() -> Sprite) -> Sprite { SEASON.made(key, || Some(paint())) }
/// A picture of a package, block compressed like the textures of the game: for the big ones. Null while the package is not here.
pub(crate) fn packed(file: &str, ppu: f32, pivot: Vector2) -> Sprite {
    SEASON.made(&format!("{file}#packed{ppu:.1}"), || {
        let data = SEASON.read(file)?;
        let t = Texture2D::new_Int32_Int32_TextureFormat_Boolean(2, 2, TextureFormat::ARGB32, false);
        if !ImageConversion::LoadImage_Texture2D_Array_Boolean(t, bytes(&data), false) { UObject::Destroy(t); return None; }
        season::art::fit(t, TextureWrapMode::Clamp);
        let whole = season::art::whole(t);
        let t = game::blocks::pack(t, true);
        keep(t);
        Some(season::art::cut(t, whole, pivot, ppu))
    })
}
/// A child with a sprite, on the layer of its parent.
pub(crate) fn child(parent: Transform, name: &str, sprite: Sprite, at: Vector3) -> SpriteRenderer {
    let go = GameObject::named(name);
    go.set_layer(parent.gameObject().layer());
    go.transform().SetParent_Transform_Boolean(parent, false);
    go.transform().set_localPosition(at);
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(sprite);
    r
}
/// A sprite of its own in the world.
pub(crate) fn free(name: &str, layer: i32, sprite: Sprite) -> SpriteRenderer {
    let go = GameObject::named(name);
    go.set_layer(layer);
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(sprite);
    r
}
pub(crate) fn destroy(go: impl std::borrow::Borrow<Gc<GameObject>>) { if let Some(go) = go.borrow().get().live() { UObject::Destroy(go); } }
/// An object that outlives the scenes, hidden from the engine's clean up.
pub(crate) fn lasting(name: &str, layer: i32) -> GameObject {
    let go = GameObject::named(name);
    go.set_layer(layer);
    UObject::DontDestroyOnLoad(go);
    go.set_hideFlags(HideFlags(HideFlags::HideAndDontSave.0 | go.hideFlags().0));
    go
}
