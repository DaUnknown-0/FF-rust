//! A "Music" button in TOR's "Mod Options..." popup, so that nobody has to join a lobby to pick the menu music. The popup hides
//! while the panel is open. TOR rebuilds it between scenes, so the button is added whenever it opens.
use crate::draft_music_ui as panel;
use ff_base::prelude::*;
use tor::ClientOptionsPatch;

const NAME: &str = "UTSMusicNavButton";
const IDLE: Color = Color::rgb(110.0 / 255.0, 40.0 / 255.0, 90.0 / 255.0);
const HOVER: Color = Color::rgb(150.0 / 255.0, 60.0 / 255.0, 125.0 / 255.0);

patch! { OPTIONS = OptionsMenuBehaviour::M_Start, (this: OptionsMenuBehaviour);
    postfix @LAST {
        let Some(list) = this.CensorChatButton().live().and_then(|b| b.transform().parent().live()) else { return };
        for i in 0..list.childCount() {
            let Some(b) = list.GetChild(i).get::<ToggleButtonBehaviour>().live() else { continue };
            if !b.Text().live().is_some_and(|t| t.text().to_string().contains("Mod Options")) { continue; }
            if let Some(p) = b.get::<PassiveButton>().live() { UnityEvent(p.OnClick().0).AddListener(unity_action(|| if let Some(pop) = ClientOptionsPatch::popUp().live() { add_button(pop) })); }
            break;
        }
    }
}
fn add_button(pop: GameObject) {
    let toggles = pop.all_in_children::<ToggleButtonBehaviour>(true);
    if toggles.iter().any(|t| t.name().is(NAME)) { return; }
    let Some(prefab) = ClientOptionsPatch::buttonPrefab().live().or_else(|| toggles.iter().next()) else { return };
    let b = instantiate(prefab, pop.transform());
    b.set_name(NAME);
    b.gameObject().SetActive(true);
    let t = b.Text();
    t.set_text(tr("uts.music.options_button").as_str());
    t.set_fontSizeMin(1.8);
    t.set_fontSizeMax(1.8);
    t.transform().set_localScale(Vector3::ONE);
    b.set_onState(false);
    b.Background().set_color(IDLE);
    // TOR's two columns end at y -1.9 and the frame at about -2.8: a flat bar fits in between.
    b.transform().set_localPosition(v3(0.0, -2.48, -0.5));
    let size = v2(2.4, 0.4);
    if let Some(c) = b.get::<BoxCollider2D>().live() { c.set_size(size); }
    for r in b.all_in_children::<SpriteRenderer>(false).iter() { r.set_size(size); }

    let p = b.get::<PassiveButton>();
    p.set_OnClick(Button_ButtonClickedEvent::new());
    p.set_OnMouseOver(UnityEvent::new());
    p.set_OnMouseOut(UnityEvent::new());
    UnityEvent(p.OnClick().0).AddListener(unity_action(open));
    let tint = |event: UnityEvent, color: Color| { let back = Gc::new(b.Background()); event.AddListener(unity_action(move || back.get().set_color(color))); };
    tint(p.OnMouseOver(), HOVER);
    tint(p.OnMouseOut(), IDLE);
}
fn open() {
    let pop = ClientOptionsPatch::popUp();
    let back = Gc::new(pop);
    panel::open_from_options(move || if let Some(p) = back.get().live() { p.SetActive(true); });
    if pop.alive() { pop.SetActive(false); }
}
