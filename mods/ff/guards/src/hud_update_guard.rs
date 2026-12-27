//! `HudManager.Update` throwing: one report instead of an error in every frame. Also takes away the empty HUD that TOR's and the
//! game's getters build when somebody asks for one where there is none.
use ff_base::prelude::*;

icall! { fn scene_name(scene: i32) -> Str = "UnityEngine.SceneManagement.Scene::GetNameInternal" }

struct S { times: Cell<u32>, next: Cell<f32>, scene: Cell<i32>, in_scene: Cell<u32>, logged: Cell<u32>, retired: Cell<i32> }
static S: MainCell<S> = MainCell::new(S { times: Cell::new(0), next: Cell::new(0.0), scene: Cell::new(0), in_scene: Cell::new(0), logged: Cell::new(0), retired: Cell::new(0) });

patch_tor! { pub UPDATE = "HudManager|Update", (this: HudManager); when { crate::ready() } finalizer |e| {
    let Some(e) = e else { return false };
    let _ = guard(|| if phantom(this) { retire(this, e) } else { report(this, e) });
    true
} }
// One full report per round, the next one may break differently.
patch! { ROUND = ShipStatus::M_Start, (this: ShipStatus); postfix { S.times.set(0); } }

fn parts(h: HudManager) -> [(&'static str, UObject); 11] {
    [("UseButton", h.UseButton().up()), ("PetButton", h.PetButton().up()), ("KillButton", h.KillButton().up()), ("ReportButton", h.ReportButton().up()),
        ("SabotageButton", h.SabotageButton().up()), ("ImpostorVentButton", h.ImpostorVentButton().up()), ("AbilityButton", h.AbilityButton().up()),
        ("Chat", h.Chat().up()), ("TaskPanel", h.TaskPanel().up()), ("MapButton", h.MapButton().up()), ("FullScreen", h.FullScreen().up())]
}
/// A real HUD can never look like this: its parts are filled before any of its code runs, and a destroyed part leaves a reference.
fn phantom(h: HudManager) -> bool {
    if !h.alive() || now::lobby() || now::ship() { return false; }
    let t = h.transform();
    t.childCount() == 0 && !t.parent().alive() && parts(h).iter().all(|p| p.1.is_null())
}
/// The first one of a scene is destroyed. If another one follows, somebody asks again and again and would get a new one every time:
/// that one stays, switched off.
fn retire(h: HudManager, e: &str) {
    let scene = SceneManager::GetActiveScene().m_Handle;
    if S.scene.replace(scene) != scene { S.in_scene.set(0); }
    S.in_scene.set(S.in_scene.get() + 1);
    let keep = S.in_scene.get() > 1;
    if keep {
        h.set_enabled(false);
        // ModManager takes its camera from the HUD if there is one, and only looks while it has none
        if let Some(m) = ModManager::InstanceRaw().live() { if !m.localCamera().alive() { m.set_localCamera(Camera::main()); } }
    } else { UObject::Destroy(h.gameObject()); }
    S.logged.set(S.logged.get() + 1);
    if S.logged.get() > 8 { return; }
    let (frame, name) = (engine::frame_count(), scene_name(scene));
    let what = if keep { format!("an empty HudManager is back {} frame(s) later in scene '{name}': switched off and left there", frame - S.retired.get()) } else { format!("removed an empty HudManager in scene '{name}'") };
    S.retired.set(frame);
    if S.logged.get() > 1 { return warning!("[HudUpdateGuard] {what}."); }
    warning!("[HudUpdateGuard] {what}. No lobby or round is running, so a mod has read HudManager.Instance (or FastDestroyableSingleton<HudManager>.Instance) out here: \
that getter builds a blank HUD instead of answering null. The mod to fix must ask HudManager.InstanceExists or read HudManager._instance. It was built before this frame, so the trace \
shows only where the blank HUD broke: {e}");
}
fn report(h: HudManager, e: &str) {
    S.times.set(S.times.get() + 1);
    let t = engine::real_time();
    if S.times.get() == 1 {
        warning!("[HudUpdateGuard] HudManager.Update threw, contained from now on. Null parts: {} | {}", describe(h), e.lines().next().unwrap_or("").chars().take(200).collect::<String>());
        // Also a postfix of some mod can have thrown, and all later ones did not run: the trace names it
        warning!("[HudUpdateGuard] full exception: {e}");
    } else if t >= S.next.get() {
        S.next.set(t + 30.0);
        warning!("[HudUpdateGuard] still throwing: {} time(s) so far. Null parts now: {}", S.times.get(), describe(h));
    }
}
fn describe(h: HudManager) -> String {
    if !h.alive() { return "HudManager itself".into(); }
    let mut gone: Vec<String> = parts(h).iter().filter(|p| !p.1.alive()).map(|p| p.0.to_string()).collect();
    match now::me() {
        None => gone.push("LocalPlayer".into()),
        Some(me) => {
            match me.Data().live() { None => gone.push("LocalPlayer.Data".into()), Some(d) => if !d.Role().alive() { gone.push("LocalPlayer.Data.Role".into()); } }
            let tasks = me.myTasks();
            if tasks.is_null() { gone.push("myTasks".into()); } else {
                let dead = tasks.iter().filter(|t| !t.alive()).count();
                if dead > 0 { gone.push(format!("myTasks({dead} of {} destroyed)", tasks.iter().count())); }
            }
        }
    }
    let phase = match now::client() {
        None => "menu",
        Some(c) if c.GameState() != InnerNetClient_GameStates::Started => c.GameState().name().unwrap_or("?"),
        _ if ports::draft_running() => "role draft",
        _ if now::intro() => "intro",
        _ if now::meeting() => "meeting",
        _ => "round",
    };
    format!("{} (phase {phase})", if gone.is_empty() { "none of the checked".into() } else { gone.join(" ") })
}
