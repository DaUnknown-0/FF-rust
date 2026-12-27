//! Rules of other mods about who may attack whom: a list of Func{PlayerControl, PlayerControl, bool?} in the AppDomain that the
//! mods fill themselves. The first rule with an answer decides: true = the attack is allowed, false = it is not.
use ff_base::prelude::*;

pub fn evaluate(source: PlayerControl, target: PlayerControl) -> Option<bool> {
    const LIST: &str = "System.Collections.Generic.List{System.Object}";
    const RULE: &str = "System.Func{PlayerControl,PlayerControl,bool?}";
    let list = host::data("UTS.AttackRules");
    if !list.is(LIST) { return None; }
    let n = thunk!("get|System.Collections.Generic.List{System.Object}|Count" => i32, &list => &Managed);
    (0..n).map(|i| thunk!("call|System.Collections.Generic.List{System.Object}|get_Item" => Managed, &list => &Managed, i => i32)).filter(|r| r.is(RULE)).find_map(|rule| {
        // a rule that fails forbids the attack
        guard(|| thunk!("call|System.Func{PlayerControl,PlayerControl,bool?}|Invoke" => Option<i32>, &rule => &Managed, source => PlayerControl, target => PlayerControl)).map_or(Some(false), |v| v.map(|v| v != 0))
    })
}
