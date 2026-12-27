//! The small bug button under the map button, in the lobby and during a round.
use crate::{module, panel};
use ff_base::prelude::*;

struct State { button: Held<GameObject>, hud: Held<HudManager>, map: Held<GameObject> }
static S: MainCell<State> = MainCell::new(State { button: Held::new(GameObject::NULL), hud: Held::new(HudManager::NULL), map: Held::new(GameObject::NULL) });

pub fn tick() {
    let Some(hud) = now::hud().filter(|_| module::SHOW_BUTTON.get()) else { return hide() };
    if !S.hud.get().same(hud) || !S.button.get().alive() {
        // Once per HUD: when it cannot be built it stays away
        if S.hud.get().same(hud) && S.button.get().is_null() { return; }
        S.hud.set(hud);
        S.button.set(GameObject::NULL);
        if let Err(e) = guard(|| build(hud)) {
            warning!("[Feedback] bug button failed: {e}");
            if S.button.get().alive() { UObject::Destroy(S.button.get()); }
            S.button.set(GameObject::NULL);
        }
        if !S.button.get().alive() { return; }
    }
    let up = |g: GameObject| g.alive() && g.activeInHierarchy();
    // A ghost has no gear before he has opened the map once, the lobby has only the gear
    let show = !panel::is_open() && now::me().is_some() && !now::meeting_or_exile() && (up(hud.SettingsButton()) || up(S.map.get()));
    set(show);
}
fn set(on: bool) { let b = S.button.get(); if b.alive() && b.activeSelf() != on { b.SetActive(on); } }
pub fn hide() { set(false) }

fn build(hud: HudManager) {
    let source = hud.MapButton().gameObject();
    S.map.set(source);
    let was_on = source.activeSelf();
    let button = instantiate(source, source.transform().parent());
    S.button.set(button);
    button.set_name("UTSFeedbackButton");
    button.SetActive(false);
    if let Some(b) = button.get::<PassiveButton>().live() {
        b.set_OnClick(Button_ButtonClickedEvent::new());
        UnityEvent(b.OnClick().0).AddListener(unity_action(|| if !panel::is_open() && panel::can_open() { panel::open(); }));
    }
    // The plate stays, every other picture (the map and its look under the mouse) becomes the bug
    let (texture, mut tile, mut parts) = (glyph(), 0.7, String::new());
    for r in button.all_in_children::<SpriteRenderer>(true).iter() {
        let (go, old) = (r.gameObject(), r.sprite().live());
        let name = go.name().to_string();
        parts += &format!(" {name}:{}", old.map_or("-".into(), |s| s.name().to_string()));
        let n = name.to_lowercase();
        if n.contains("inputdisplay") { go.SetActive(false); continue; } // the hint for controllers
        let size = old.map(|s| { let e = s.bounds().extents; (e.x * 2.0, e.y * 2.0) });
        if n.contains("background") { if let Some((_, h)) = size { tile = h * r.transform().lossyScale().y; } continue; }
        let size = size.map_or(0.5, |(w, h)| w.max(h));
        r.set_sprite(sized(texture, size));
    }
    // Right under the map button
    if let (Some(a), Some(b)) = (button.get::<AspectPosition>().live(), source.get::<AspectPosition>().live()) {
        a.set_DistanceFromEdge(b.DistanceFromEdge() + v3(0.0, tile + 0.08, 0.0));
        a.AdjustPosition();
    }
    info!("[Feedback] bug button built (map button was {}, tile {tile:.2},{parts})", if was_on { "on" } else { "off" });
}

const N: i32 = 160;
fn glyph() -> Texture2D {
    static T: MainCell<Held<Texture2D>> = MainCell::new(Held::new(Texture2D::NULL));
    if let Some(t) = T.get().live() { return t; }
    let t = Texture2D::new_Int32_Int32_TextureFormat_Boolean(N, N, TextureFormat::RGBA32, false);
    t.set_wrapMode(TextureWrapMode::Clamp);
    t.set_filterMode(FilterMode::Bilinear);
    t.LoadRawTextureData(bytes(&pixels()));
    t.Apply_Boolean_Boolean(false, true);
    t.set_hideFlags(HideFlags::DontUnloadUnusedAsset);
    T.set(t);
    t
}
/// The picture at a size in the world.
fn sized(t: Texture2D, size: f32) -> Sprite {
    static S: ui::Kept = ui::Kept::new();
    S.or((size * 1000.0).round_ties_even() as i32, || Sprite::Create_Texture2D_Rect_Vector2_Single_UInt32_SpriteMeshType_Vector4(t, Rect::new(0.0, 0.0, N as f32, N as f32), v2(0.5, 0.5), N as f32 / size.max(0.05), 0, SpriteMeshType::FullRect, Vector4::ZERO))
}
/// A bug on a light plate, in the greys of the game's corner buttons. Rows from the bottom up.
fn pixels() -> Vec<u8> {
    const INK: Color = Color::rgb(0.17, 0.17, 0.19);
    const SMALL: f32 = 0.7;
    let (n, mid) = (N as f32, N as f32 * 0.5);
    let mut out = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N { for x in 0..N {
        let (tx, ty) = (x as f32 + 0.5 - mid, y as f32 + 0.5 - mid);
        let plate = Color::rgb(0.76, 0.77, 0.80).lerp(Color::rgb(0.86, 0.87, 0.89), (ty + n * 0.47) / (n * 0.94));
        let (bx, by) = (tx / SMALL, mid + ty / SMALL);
        let d = bug(bx, by) * SMALL;
        let edge = (0.5 - (d - 4.5)).clamp(0.0, 1.0);
        let mut c = plate;
        if edge > 0.0 {
            let (fill, seam) = ((0.5 - d).clamp(0.0, 1.0), (1.6 - seam(bx, by) * SMALL).clamp(0.0, 1.0));
            c = c.lerp(INK.lerp(Color::rgb(0.47, 0.48, 0.50), fill * (1.0 - seam)), edge);
        }
        let alpha = (0.5 - round_rect(tx, ty, n * 0.47, n * 0.06)).clamp(0.0, 1.0);
        out.extend([c.r, c.g, c.b, alpha].map(|v| (v.clamp(0.0, 1.0) * 255.0).round_ties_even() as u8));
    } }
    out
}
/// Distance to the bug: oval body, round head, six bent legs, two feelers. x from the middle.
fn bug(x: f32, y: f32) -> f32 {
    let n = N as f32;
    let x = x.abs(); // both sides are the same
    let body = (((x / 34.0).powi(2) + ((y - n * 0.42) / 44.0).powi(2)).sqrt() - 1.0) * 34.0;
    let head = x.hypot(y - n * 0.74) - 19.0;
    [(30.0, 0.56, 56.0, 0.66, 5.0), (56.0, 0.66, 62.0, 0.78, 5.0), (32.0, 0.42, 64.0, 0.42, 5.0), (30.0, 0.28, 54.0, 0.18, 5.0), (54.0, 0.18, 58.0, 0.07, 5.0), (8.0, 0.84, 22.0, 0.95, 4.0)]
        .iter().fold(body.min(head), |d, (ax, ay, bx, by, r)| d.min(stroke(x, y, *ax, n * ay, *bx, n * by) - r))
}
fn stroke(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (vx, vy, wx, wy) = (bx - ax, by - ay, px - ax, py - ay);
    let t = ((wx * vx + wy * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
    (wx - vx * t).hypot(wy - vy * t)
}
/// The dark lines between head and body and down the middle of the shell.
fn seam(x: f32, y: f32) -> f32 {
    let n = N as f32;
    let middle = if y < n * 0.62 && y > n * 0.12 { x.abs() } else { 99.0 };
    middle.min(if x.abs() < 26.0 { (y - n * 0.63).abs() } else { 99.0 })
}
fn round_rect(x: f32, y: f32, half: f32, r: f32) -> f32 { let (x, y) = (x.abs() - half + r, y.abs() - half + r); x.max(0.0).hypot(y.max(0.0)) + x.max(y).min(0.0) - r }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picture() {
        let p = pixels();
        let at = |x: i32, y: i32| { let i = ((y * N + x) * 4) as usize; [p[i], p[i + 1], p[i + 2], p[i + 3]] };
        assert_eq!((p.len(), at(0, 0)[3], at(80, 40)[3]), ((N * N * 4) as usize, 0, 255));
        assert_eq!(at(65, 70), [120, 122, 128, 255]); // the shell
        assert_eq!(at(80, 70), [43, 43, 48, 255]); // its seam
        assert!((0..N).all(|y| (0..N / 2).all(|x| at(x, y) == at(N - 1 - x, y))));
    }
}
