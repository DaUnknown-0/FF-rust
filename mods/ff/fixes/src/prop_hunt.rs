//! Prop Hunt: the prop nearest to me, and the preview of the prop on the button.
use crate::swallowed;
use ff_base::prelude::*;
use tor::{HudManagerStartPatch, List_Str, PropHunt};

patch_tor! { DIES = PropHunt::M_MakePropImpostorPatch, (player: PlayerControl); finalizer |e| { swallowed("A4", "the Prop Hunt part of a death (a hunter without a SpriteRenderer)", e) } }

static WORDS: MainCell<RefCell<Vec<String>>> = MainCell::new(RefCell::new(Vec::new()));
/// TOR's list, read from its resources once (`verbose`: from Props.txt in the game folder, every time).
fn read_words(verbose: bool) {
    let listed = || thunk!("sget|TheOtherRoles.CustomGameModes.PropHunt|whitelistedObjects" => List_Str);
    if verbose || listed().len() == 0 { thunk!("call|TheOtherRoles.CustomGameModes.PropHunt|updateWhitelistedObjects" => (), verbose => bool); }
    *WORDS.borrow_mut() = listed().to_vec().iter().map(|w| w.to_string()).collect();
}
const DEFAULT_LAYERS: i32 = -5;
/// Asked every frame. TOR throws and logs an exception whenever nothing is near.
fn closest(origin: GameObject, radius: f32, verbose: bool) -> GameObject {
    if verbose || WORDS.borrow().is_empty() { read_words(verbose); }
    let at = origin.transform().position().xy();
    let mut best = (9999.0, GameObject::NULL);
    for c in Physics2D::OverlapCircleAll(at, radius, DEFAULT_LAYERS).iter() {
        let body = c.gameObject();
        let name = body.name().to_string();
        if verbose { info!("Nearby Object: {name}"); }
        let distance = at.distance(c.transform().position().xy());
        if distance < best.0 && (WORDS.borrow().iter().any(|w| name.contains(w.as_str())) || body.get::<Console>().alive()) { best = (distance, body); }
    }
    best.1
}
patch_tor! { CLOSEST = PropHunt::M_FindClosestDisguiseObject, (origin: GameObject, radius: f32, verbose: bool) -> (found: GameObject); prefix @LAST { found = closest(origin, radius, verbose); Skip } }

// TOR multiplies the scale by itself every frame until the preview has jumped to nothing or to the whole screen
late_frame! { PREVIEW; when { PropHunt::isPropHuntGM() } {
    let (Some(sprite), Some(holder)) = (HudManagerStartPatch::propSpriteRenderer().live().and_then(|r| r.sprite().live()), HudManagerStartPatch::propSpriteHolder().live()) else { return };
    let size = (sprite.bounds().extents * 2.0).magnitude();
    if size > 0.0 { holder.transform().set_localScale(Vector3::ONE * (1.0 / size)); }
} }
