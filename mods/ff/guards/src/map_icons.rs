//! The open map: the vent to clean keeps its size, and player icons nobody is entitled to any more go away.
use crate::leak_fixes::forget_here_points;
use ff_base::prelude::*;
use tor::{CustomOptionHolder, MapBehaviourPatch, Snitch, Trap, Trapper};

/// `target`: the icon that is drawn smaller, and its own size. It is kept while the task cannot be read for a moment: measured again
/// then, the smaller size would become its own. `asked`: task and step whose vent is known, looking for it searches the whole scene.
struct State { target: RefCell<Option<(Gc<GameObject>, Vector3)>>, asked: RefCell<Option<(Gc<PlayerTask>, i32, Gc<Str>)>> }
static S: MainCell<State> = MainCell::new(State { target: RefCell::new(None), asked: RefCell::new(None) });
const SMALLER: f32 = 0.6;

fn full_size_again() { if let Some((icon, size)) = S.target.take() { if icon.alive() { icon.transform().set_localScale(size); } } }
fn name_of_icon(task: PlayerTask) -> Option<Str> {
    let step = task.TaskStep();
    if let Some((t, s, key)) = &*S.asked.borrow() { if t.get().same(task) && *s == step { return Some(key.get()); } }
    let vent = task.FindConsoles().iter().next()?.ConsoleId();
    let key = Str::new(&format!("vent {vent} icon"));
    *S.asked.borrow_mut() = Some((Gc::new(task), step, Gc::new(key)));
    Some(key)
}
/// TOR multiplies the size by 0.6 in every tick while a vent has to be cleaned, and never undoes it.
fn vent_to_clean() {
    let Some(me) = now::me() else { return };
    if me.myTasks().is_null() { return; }
    let Some(task) = me.myTasks().iter().find(|t| t.alive() && t.TaskType() == TaskTypes::VentCleaning).filter(|t| !t.IsComplete()) else {
        if S.target.borrow().is_some() { full_size_again(); }
        return;
    };
    let Some(key) = name_of_icon(task) else { return };
    let icon = MapBehaviourPatch::mapIcons().get(&key).filter(|i| i.alive()).unwrap_or_else(|| GameObject::Find(key));
    if !icon.alive() { return; }
    let same = S.target.borrow().as_ref().filter(|(i, _)| i.get().same(icon)).map(|t| t.1);
    match same {
        Some(size) => icon.transform().set_localScale(size * SMALLER),
        None => { // TOR has just made it smaller for the first time
            full_size_again();
            *S.target.borrow_mut() = Some((Gc::new(icon), icon.transform().localScale() * (1.0 / SMALLER)));
        }
    }
}

/// TOR draws players for the Trapper, the living Snitch and the dead. The mode of the Snitch does not count, another part of this mod
/// changes it while TOR draws.
fn may_see_players() -> bool {
    let (Some(me), Some(data)) = (now::me(), now::my_data()) else { return false };
    if me.same(Trapper::trapper()) { return true; }
    let dead = data.IsDead();
    if me.same(Snitch::snitch()) && !dead { return true; }
    dead && (!data.Role().IsImpostor() || CustomOptionHolder::deadImpsBlockSabotage().getBool())
}

/// TOR makes the icon of a trapped player before it looks whether he is still there, and expects a trap for everybody in the list.
fn drop_gone_from_trap() {
    let list = Trapper::playersOnMap();
    if list.len() == 0 { return; }
    let traps = Trap::trapPlayerIdMap();
    for (i, id) in list.to_vec().into_iter().enumerate().rev() {
        let (gone, no_trap) = (now::player(id).is_none(), !traps.has(&id));
        if !gone && !no_trap { continue; }
        list.remove_at(i);
        info!("[TorCrashGuards] dropped stale Trapper.playersOnMap entry for player {id} (disconnected={gone}, missing trap record={no_trap}).");
    }
}

patch! { MAP = MapBehaviour::M_FixedUpdate, (this: MapBehaviour);
    prefix { drop_gone_from_trap(); Run }
    postfix @LAST {
        vent_to_clean();
        if MapBehaviourPatch::herePoints().len() == 0 || may_see_players() { return; }
        let n = forget_here_points();
        if n > 0 { info!("[TorLeakFixes/HerePoints] removed {n} stale map icon(s) - no branch owns them any more, they would have stayed frozen at their last position."); }
    }
}
