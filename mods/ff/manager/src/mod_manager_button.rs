//! The button in the main menu that opens the Mod Manager, always there, with a red badge for the number of mods with an update.
use crate::{mod_manager_core, mod_manager_ui};
use ff_base::prelude::*;

il2::cfg! {
    BUTTON_X: f32 = ("ModManager", "ButtonPositionX", 0.8, "X position of the Mod Manager button (anchor point 0-1)");
    BUTTON_Y: f32 = ("ModManager", "ButtonPositionY", 0.21, "Y position of the Mod Manager button (anchor point 0-1)");
}
struct State { button: Held<GameObject>, badge: (Held<GameObject>, Held<RectTransform>, Held<TextMeshProUGUI>), count: Cell<usize>, next: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { button: Held::new(GameObject::NULL), badge: (Held::new(GameObject::NULL), Held::new(RectTransform::NULL), Held::new(TextMeshProUGUI::NULL)), count: Cell::new(0), next: Cell::new(0.0) });
provide! { mod_manager_button = || (S.button.get(), BUTTON_X.get(), BUTTON_Y.get()); }

/// With each main menu, before TOR changes the quit button this is a copy of.
pub fn show() {
    if S.button.get().alive() { UObject::Destroy(S.button.get()); }
    let Some(template) = GameObject::Find("ExitGameButton").live() else { warning!("ExitGameButton template not found, Mod Manager button not created."); return };
    let b = instantiate_free(template);
    S.button.set(b);
    b.get::<AspectPosition>().set_anchorPoint(v2(BUTTON_X.get(), BUTTON_Y.get()));
    let text = b.get_in_children::<TMP_Text>(false);
    let label = tr("uts.modmanagerbutton.label");
    task::spawn_while(move || text.alive(), task::lerp(0.1, move |_| text.SetText_String_Boolean(label.as_str(), true)));
    let press = b.get::<PassiveButton>();
    press.set_OnClick(Button_ButtonClickedEvent::new());
    UnityEvent(press.OnClick().0).AddListener(unity_action(mod_manager_ui::show));
    let paint = move |c: Color| unity_action(move || if text.alive() { text.set_color(c) });
    press.OnMouseOut().AddListener(paint(Color::WHITE));
    press.OnMouseOver().AddListener(paint(Color::rgb(0.5, 0.5, 0.5)));
    if text.alive() { text.set_color(Color::WHITE); }
}

// The badge is a screen-space canvas placed over the button, which lives in the menu's world.
every_frame! { BADGE @4; {
    let b = S.button.get();
    if b.is_null() { return; }
    let badge = S.badge.0.get().live().map(|o| (o, S.badge.1.get(), S.badge.2.get()));
    let show = b.alive() && b.activeInHierarchy() && !mod_manager_ui::is_open() && {
        let now = engine::real_time();
        if now >= S.next.get() {
            S.next.set(now + 1.0);
            let n = mod_manager_core::all_mods().iter().filter(|m| m.running && m.has_update()).count();
            if S.count.replace(n) != n { if let Some(b) = badge { ui::set_text(b.2, &n.to_string()); } }
        }
        S.count.get() > 0
    };
    if !show { if let Some(o) = badge { if engine::active_self(o.0) { o.0.SetActive(false); } } if !b.alive() { S.button.set(GameObject::NULL); } return; }
    let (root, rect, _) = badge.unwrap_or_else(build);
    if !engine::active_self(root) { root.SetActive(true); }
    let (cam, col) = (Camera(engine::main_camera().0), b.get::<Collider2D>());
    if !cam.alive() || !col.alive() { return; }
    let at = cam.WorldToScreenPoint({ let b = col.bounds(); b.center + b.extents });
    rect.set_anchoredPosition(v2(at.x, at.y) / ui::scale(root));
} }
fn build() -> (GameObject, RectTransform, TextMeshProUGUI) {
    let root = ui::canvas("UTSModManagerBadge", 8900, false);
    let img = ui::image(root, "Badge", ui::circle(), ui::RED);
    img.set_raycastTarget(false);
    let rect = ui::place(img.gameObject(), [Vector2::ZERO, Vector2::ZERO, v2(0.5, 0.5)], Vector2::ZERO, v2(44.0, 44.0));
    let t = ui::label(img.gameObject(), &S.count.get().to_string(), 26.0, Color::WHITE, ui::FILL, Vector2::ZERO, Vector2::ZERO, TextAlignmentOptions::Center);
    t.set_fontStyle(FontStyles::Bold);
    S.badge.0.set(root);
    S.badge.1.set(rect);
    S.badge.2.set(t);
    (root, rect, t)
}
