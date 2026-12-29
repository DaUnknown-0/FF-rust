//! The presets of the settings: "Random Preset Fungle" is missing in the list, and Submerged and The Fungle are the wrong way round
//! when the random map chooses its preset. The vanilla settings of a preset live under one key ("GameOptions").
use crate::{config, paced_option_sync, settings_change_marks as marks, settings_search_ui as search};
use ff_base::prelude::*;
use tor::{CustomOption, CustomOptionHolder, GameStartManagerPatch_GameStartManagerBeginGame as TorBegin, TheOtherRoles};

const FUNGLE: &str = "Random Preset Fungle";
on_load! { loc::on_language(complete); }
fn complete() {
    let o = CustomOptionHolder::presetSelection();
    if o.is_null() { return; }
    let mut values = o.selections().to_vec();
    if values.len() != 7 { return; }
    let mut names: Vec<String> = CustomOptionHolder::presets().to_vec().iter().map(Str::to_string).collect();
    if names.len() == 7 { names.push(FUNGLE.into()); CustomOptionHolder::set_presets(&tor::Array_Str::of(&names.iter().map(String::as_str).collect::<Vec<_>>())); }
    values.push(Managed::text(FUNGLE));
    o.set_selections(&if il2::own::active() { tor::Array_Managed::made(values) } else { config::objects(&values.iter().collect::<Vec<_>>()) });
}
/// The number of the map plus two, as The Other Roles counts, to the place in the list.
fn preset_of_map(n: i32) -> i32 { match n { 6 => 7, 7 => 6, n => n } }

/// Its start prefix is running, which chooses the random map.
static CHOOSING: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
/// A start that waits for the options asks a second time. It has to get the same map.
static SEED: MainCell<Cell<Option<i32>>> = MainCell::new(Cell::new(None));
patch_tor! { pub MAP = TorBegin::M_Prefix, (screen: GameStartManager) -> (goes_on: bool); when { crate::ready() } state (random: Option<Managed>);
    prefix {
        let old = TheOtherRoles::rnd();
        let seed = SEED.get().filter(|_| paced_option_sync::start_waits()).unwrap_or_else(|| thunk!("call|System.Random|Next|" => i32, &old => &Managed));
        SEED.set(Some(seed));
        TheOtherRoles::set_rnd(&thunk!("new|System.Random|int" => Managed, seed => i32));
        random = Some(old);
        CHOOSING.set(true);
        Run
    }
    finalizer |e| {
        CHOOSING.set(false);
        if let Some(r) = &random { TheOtherRoles::set_rnd(r); }
        if e.is_some() || !goes_on { paced_option_sync::start_refused(); }
        false
    }
}
patch_tor! { pub SELECTION = CustomOption::M_updateSelection, (this: CustomOption, selection: i32, notify: bool); when { crate::ready() }
    prefix {
        if CHOOSING.get() && this.id() == 0 {
            selection = preset_of_map(selection);
            if CustomOption::preset() == selection { return Skip; }
        }
        Run
    }
    // It may throw in its last line (menu closed), then no postfix runs.
    finalizer |e| { marks::touch(); search::raise(search::Redraw::Values); false }
}

/// The Other Roles starts with the key "VanillaOptions" of preset 0, whatever preset is chosen, and uses "GameOptions" after the first
/// change of the preset. Old values move over.
pub fn bind_vanilla() {
    let bind = |section: &str| {
        let [now, old] = ["GameOptions", "VanillaOptions"].map(|k| config::bind(section, k, &Managed::text(""), "string"));
        let kept = config::text(&old);
        if config::text(&now).is_empty() && !kept.is_empty() { config::set_text(&now, &kept); }
        now
    };
    let chosen = config::section();
    if chosen != "Preset0" { bind("Preset0"); }
    CustomOption::set_vanillaSettings(&bind(&chosen));
}

#[cfg(test)]
mod tests {
    #[test]
    fn maps() { assert_eq!([2, 5, 6, 7].map(super::preset_of_map), [2, 5, 7, 6]); }
}
