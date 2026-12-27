//! A .NET lambda handed to the game and the bridge in front of it keep each other alive across the two garbage collectors, and with them
//! everything the lambda holds: one whole HUD per round. The bridges are written down where the game takes them. In the next lobby those
//! whose lambda holds nothing but destroyed objects let go of it. The bridge itself stays, it is a few bytes.
use ff_base::prelude::*;
use il2::api;
use tor::CustomButton;

/// Weak handles of the game's collector.
struct S { listeners: RefCell<Vec<u32>>, coroutines: RefCell<Vec<u32>>, class: [Cell<usize>; 2] }
static S: MainCell<S> = MainCell::new(S { listeners: RefCell::new(Vec::new()), coroutines: RefCell::new(Vec::new()), class: [const { Cell::new(0) }; 2] });
const MOST: usize = 4000;

fn is_bridge(o: Obj, kind: usize, name: &str) -> bool {
    if o.is_null() { return false; }
    let class = o.class() as usize;
    if S.class[kind].get() == 0 && o.class_name() == name { S.class[kind].set(class); }
    S.class[kind].get() == class
}
fn note(list: &RefCell<Vec<u32>>, o: Obj) {
    let mut list = list.borrow_mut();
    if list.len() >= MOST { for h in list.drain(..MOST / 4) { unsafe { api::gchandle_free(h) } } }
    list.push(unsafe { api::gchandle_new_weakref(o.0, 0) });
}
fn note_target(call: Delegate) {
    if call.is_null() { return; }
    static AT: MainCell<Cell<usize>> = MainCell::new(Cell::new(0));
    if AT.get() == 0 { AT.set(il2::meta::field_offset(call.obj().class(), "m_target\0")); }
    let target = Obj(unsafe { *(call.0.cast::<u8>().add(AT.get()) as *const il2::api::Ptr) });
    if is_bridge(target, 0, "Il2CppToMonoDelegateReference") { note(&S.listeners, target); }
}
patch! { LISTENER = UnityEvent::M_AddListener, (this: UnityEvent, call: Delegate); prefix { note_target(call); Run } }
patch! { LERP = Effects::M_Lerp, (duration: f32, action: Delegate) -> (steps: Obj); prefix { note_target(action); Run } }
patch! { COROUTINE = MonoBehaviour::M_StartCoroutine_IEnumerator, (this: MonoBehaviour, steps: Obj) -> (r: Coroutine); prefix {
    if is_bridge(steps, 1, "Il2CppManagedEnumerator") { note(&S.coroutines, steps); }
    Run
} }

/// The object of the game behind a .NET wrapper.
fn behind(wrapper: &Managed) -> UObject {
    let kind = thunk!("call|object|GetType" => Managed, wrapper => &Managed);
    let pointer = thunk!("call|System.Type|GetProperty|string" => Managed, &kind => &Managed, Str::new("Pointer") => Str);
    let at = thunk!("call|System.Reflection.PropertyInfo|GetValue|object" => Managed, &pointer => &Managed, wrapper => &Managed);
    UObject(at.show().parse::<i64>().unwrap_or(0) as _)
}
/// These go with the round, whatever holds one of them is over.
fn of_the_round(o: UObject) -> bool { let o = o.obj(); o.is::<HudManager>() || o.is::<MeetingHud>() || o.is::<IntroCutscene>() || o.is::<ExileController>() || o.is::<ShipStatus>() }

/// Any kind of member, of the object itself.
const OWN: i32 = 4 | 16 | 32;
fn fields(of: &Managed) -> Vec<Managed> {
    let kind = thunk!("call|object|GetType" => Managed, of => &Managed);
    let all = thunk!("call|System.Type|GetFields|System.Reflection.BindingFlags" => Managed, &kind => &Managed, OWN => i32);
    (0..thunk!("get|System.Array|Length" => i32, &all => &Managed)).map(|i| thunk!("call|System.Array|GetValue|int" => Managed, &all => &Managed, i => i32)).collect()
}
fn value(field: &Managed, of: &Managed) -> Managed { thunk!("call|System.Reflection.FieldInfo|GetValue|object" => Managed, field => &Managed, of => &Managed) }

/// (alive, belongs to the round) of the game objects a lambda holds.
fn over(held: impl Iterator<Item = (bool, bool)>) -> bool {
    let mut round = false;
    for (alive, of_round) in held { if alive { return false; } round |= of_round; }
    round
}
fn dead(target: &Managed) -> bool {
    if target.is_null() { return false; }
    // Its references were cut when it was dropped from TOR's list
    if target.is("TheOtherRoles.Objects.CustomButton") { let b = CustomButton(target.clone()); return b.actionButton().is_null() && b.hudManager().is_null(); }
    let state = |v: &Managed| { let o = behind(v); (o.alive(), of_the_round(o)) };
    if target.is("UnityEngine.Object") { return over([state(target)].into_iter()); }
    over(fields(target).iter().map(|f| value(f, target)).filter(|v| v.is("UnityEngine.Object")).map(|v| state(&v)))
}
fn ran_to_end(steps: &Managed) -> bool {
    let kind = thunk!("call|object|GetType" => Managed, steps => &Managed);
    let state = thunk!("call|System.Type|GetField|string,System.Reflection.BindingFlags" => Managed, &kind => &Managed, Str::new("<>1__state") => Str, OWN => i32);
    !state.is_null() && value(&state, steps).as_int().is_some_and(|n| n < 0)
}

/// `cut`: None = nothing to look after any more, Some(true) = let go of it now.
fn sweep(list: &RefCell<Vec<u32>>, cut: impl Fn(Obj) -> Option<bool>) -> (usize, usize) {
    let (mut gone, mut kept) = (0, Vec::new());
    for h in list.take() {
        let o = Obj(unsafe { api::gchandle_get_target(h) });
        let state = if o.is_null() { None } else { guard(|| cut(o)).unwrap_or(Some(false)) };
        gone += (state == Some(true)) as usize;
        if state == Some(false) { kept.push(h); } else { unsafe { api::gchandle_free(h) } }
    }
    let n = kept.len();
    kept.append(&mut list.borrow_mut());
    list.replace(kept);
    (gone, n)
}
/// The HUD of the last round is gone by now.
pub fn release() {
    let (cut, kept) = sweep(&S.listeners, |bridge| {
        let lambda = thunk!("get|Il2CppInterop.Runtime.DelegateSupport+Il2CppToMonoDelegateReference|ReferencedDelegate" => Managed, bridge => Obj);
        if lambda.is_null() { return None; }
        let over = dead(&thunk!("get|System.Delegate|Target" => Managed, &lambda => &Managed));
        if over { thunk!("set|Il2CppInterop.Runtime.DelegateSupport+Il2CppToMonoDelegateReference|ReferencedDelegate" => (), bridge => Obj, &Managed::NULL => &Managed); }
        Some(over)
    });
    let (stopped, _) = sweep(&S.coroutines, |bridge| {
        let steps = thunk!("get|BepInEx.Unity.IL2CPP.Utils.Collections.Il2CppManagedEnumerator|enumerator" => Managed, bridge => Obj);
        if steps.is_null() { return None; }
        let over = ran_to_end(&steps) || dead(&steps);
        if over {
            let none = thunk!("call|System.Array|GetEnumerator" => Managed, &thunk!("sget|System.Type|EmptyTypes" => Managed) => &Managed);
            thunk!("set|BepInEx.Unity.IL2CPP.Utils.Collections.Il2CppManagedEnumerator|enumerator" => (), bridge => Obj, &none => &Managed);
        }
        Some(over)
    });
    if cut + stopped > 0 { info!("[TorPerfFixes] released {cut} delegate bridge(s) and {stopped} coroutine(s) of destroyed objects ({kept} bridges still in use)."); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_lambdas_of_a_dead_round() {
        assert!(!over([].into_iter()), "holds nothing of the game");
        assert!(over([(false, true), (false, false)].into_iter()));
        assert!(!over([(false, false)].into_iter()), "destroyed, but nothing of a round");
        assert!(!over([(false, true), (true, false)].into_iter()), "still in use");
    }
}
