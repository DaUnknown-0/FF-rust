//! Work of The Other Roles that does not have to happen in every frame, and the old HUD that its buttons keep in memory.
use ff_base::prelude::*;
use tor::{Array_TextMeshPro, HudManagerUpdate, MeetingHudPatch_ShowHost as ShowHost, TheOtherRolesPlugin};

// -------------------------------------------------------------------------------------------------- the list of F1

/// TOR builds the whole text again in every frame. Four times a second is enough, and at once for another page.
const EVERY: f32 = 0.25;
#[derive(Clone, Copy, Default)]
struct Drawn { page: i32, at: f32, first: usize }
impl Drawn {
    /// `first`: which list is open, it is made anew each time.
    fn due(&mut self, first: usize, page: i32, now: f32) -> bool {
        if self.first == first && self.page == page && now - self.at < EVERY { return false; }
        *self = Drawn { page, at: now, first };
        true
    }
}
struct S { drawn: Cell<Drawn>, real: RefCell<Option<Array_TextMeshPro>>, none: RefCell<Option<Array_TextMeshPro>> }
static S: MainCell<S> = MainCell::new(S { drawn: Cell::new(Drawn { page: 0, at: 0.0, first: 0 }), real: RefCell::new(None), none: RefCell::new(None) });
/// TOR looks at the first text and leaves when there is none: that is the cheapest way to keep it from drawing.
fn no_texts(like: &Array_TextMeshPro) -> Array_TextMeshPro {
    if il2::own::active() { return Array_TextMeshPro::made(like.to_vec().iter().map(|_| TextMeshPro::NULL)); }
    let a = thunk!("call|System.Array|Clone" => Array_TextMeshPro, &like.0 => &Managed);
    thunk!("call|System.Array|Clear|System.Array,int,int" => (), &a.0 => &Managed, 0 => i32, a.len() as i32 => i32);
    a
}
fn hold_back() {
    let real = HudManagerUpdate::settingsTMPs();
    let Some(first) = real.to_vec().first().copied().filter(|t| t.alive()) else { return };
    let mut drawn = S.drawn.get();
    let due = drawn.due(first.0 as usize, TheOtherRolesPlugin::optionsPage() * 64 + ports::overlay_sub_page(), engine::time());
    S.drawn.set(drawn);
    if due { return; }
    HudManagerUpdate::set_settingsTMPs(S.none.borrow_mut().get_or_insert_with(|| no_texts(&real)));
    S.real.replace(Some(real));
}
patch! { LIST = HudManager::M_Update, (this: HudManager);
    prefix @FIRST { if ports::overlay_open() { hold_back(); } Run }
    postfix @LAST { if let Some(real) = S.real.take() { HudManagerUpdate::set_settingsTMPs(&real); } }
}

// -------------------------------------------------------------------------------------------------- the name of the host

/// TOR writes "host: name" in every frame of a meeting. It stays the same as long as the host does.
static HOST: MainCell<Cell<u8>> = MainCell::new(Cell::new(u8::MAX));
pub fn forget_host() { HOST.set(u8::MAX); }
patch_tor! { pub SHOW_HOST = ShowHost::M_Postfix, (meeting: MeetingHud); when { crate::ready() } prefix {
    if !now::client().is_some_and(|c| c.NetworkMode() == NetworkModes::OnlineGame) { return Skip; }
    let Some(host) = GameData::Instance().live().and_then(|g| g.GetHost().live()) else { return Run };
    if HOST.get() == host.PlayerId() && ShowHost::Text().alive() { return Skip; }
    HOST.set(host.PlayerId());
    Run
} }

// -------------------------------------------------------------------------------------------------- listeners of the old HUD

/// A listener holds the .NET side, that holds the HUD, and the HUD holds the listener: no collector can see the whole ring.
pub fn release_listeners() {
    let mut n = 0;
    for root in [now::hud().map(|h| h.gameObject()), MeetingHud::Instance().live().map(|m| m.gameObject())].into_iter().flatten() {
        for b in root.all_in_children::<PassiveButton>(true).iter().filter(|b| b.alive()) {
            for e in [b.OnClick().obj(), b.OnMouseOver().obj(), b.OnMouseOut().obj()] { if !e.is_null() { UnityEventBase(e.0).RemoveAllListeners(); } }
            n += 1;
        }
    }
    if n > 0 { info!("[TorPerfFixes] released the runtime listeners of {n} HUD button(s) at the end of the game."); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn list_is_drawn_four_times_a_second() {
        let mut d = Drawn::default();
        assert!(d.due(1, 64, 10.0));
        assert!(!d.due(1, 64, 10.2));
        assert!(d.due(1, 65, 10.21), "another page at once");
        assert!(!d.due(1, 65, 10.4));
        assert!(d.due(1, 65, 10.46));
        assert!(d.due(2, 65, 10.47), "closed and opened again");
    }
}
