//! The lobby options, ids and texts as in ChancePlugin.Load (C# 1.5.0).
use crate::prelude::*;
use tor::CustomOptionHolder;

pub const YELLOW: Color = Color::rgb(1.0, 0.92156863, 0.015686275);
macro_rules! opts { ($($n:ident)*) => { $(pub static $n: Opt = Opt::new();)* } }
opts!(CHANCE QUANTITY SPEED_MIN SPEED_MAX COOLDOWN_MIN COOLDOWN_MAX TASKS_MIN TASKS_MAX KILL_DEATH REPORT VISION_MIN VISION_MAX VENT VOTE_MIN VOTE_MAX DISTANCE_MIN DISTANCE_MAX SABO_MIN SABO_MAX);
opts!(ACTIVATION_MODE ACTIVATION_UNIT ACTIVATION_MEETINGS ACTIVATION_SECONDS CHAOS CHAOS_POOL CHAOS_SCOPE CHAOS_MODIFIERS CHAOS_MODIFIER_SCOPE);
opts!(SPEED_ON COOLDOWN_ON TASKS_ON KILL_SUCCESS_ON REPORT_ON VISION_ON VENT_ON VOTE_ON DISTANCE_ON SABO_ON);
opts!(EVENTS EVENT_CHANCE TWISTS TWIST_CHANCE CRATES CRATE_DELAY);

/// The "is on" switches of all effects, for the note that the role does nothing.
pub fn effects() -> [&'static Opt; 10] { [&SPEED_ON, &COOLDOWN_ON, &KILL_SUCCESS_ON, &REPORT_ON, &VISION_ON, &VENT_ON, &VOTE_ON, &DISTANCE_ON, &SABO_ON, &TASKS_ON] }

/// Sets the other one of a pair, so that min never stands above max.
macro_rules! pair { ($min:ident, $max:ident) => {{ fn low() { order(&$min, &$max, true) } fn high() { order(&$min, &$max, false) } (low as fn(), high as fn()) }} }
static SYNCING: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
fn order(min: &Opt, max: &Opt, min_changed: bool) {
    if !min.created() || !max.created() || SYNCING.replace(true) { return; }
    let r = guard(std::panic::AssertUnwindSafe(|| {
        // both of a pair have the same values, so the index that holds the other value is the other's own index
        if min.num() > max.num() { let (to, from) = if min_changed { (max, min) } else { (min, max) }; to.opt().updateSelection(from.opt().selection(), true); }
    }));
    SYNCING.set(false);
    if let Err(e) = r { error!("[Chance] option range: {e}"); }
}
pub fn create() {
    let kind = Kind::Modifier;
    let rates = CustomOptionHolder::rates();
    let quantities = CustomOptionHolder::ratesModifier();
    let title = |s: &str| CustomOptionHolder::cs(YELLOW, s).to_string();
    CHANCE.choice_list(1110, kind, &title("Chance"), &rates, With { header: true, ..With::NONE });
    QUANTITY.choice_list(1111, kind, &title("Chance Quantity"), &quantities, under(&CHANCE));

    let number = |o: &Opt, id: i32, name: &str, [default, min, max, step]: [f32; 4], change: Option<fn()>| o.number(id, kind, name, default, min, max, step, With { parent: Some(CHANCE.opt()), on_change: change, ..With::NONE });
    let (low, high) = pair!(SPEED_MIN, SPEED_MAX);
    number(&SPEED_MIN, 1112, "Min Speed", [0.5, 0.25, 3.0, 0.25], Some(low));
    number(&SPEED_MAX, 1113, "Max Speed", [2.5, 0.25, 3.0, 0.25], Some(high));
    let (low, high) = pair!(COOLDOWN_MIN, COOLDOWN_MAX);
    number(&COOLDOWN_MIN, 1114, "Min Kill Cooldown (Impostor roles)", [5.0, 2.5, 60.0, 2.5], Some(low));
    number(&COOLDOWN_MAX, 1115, "Max Kill Cooldown (Impostor roles)", [60.0, 2.5, 60.0, 2.5], Some(high));
    let (low, high) = pair!(TASKS_MIN, TASKS_MAX);
    number(&TASKS_MIN, 1116, "Min Tasks", [1.0, 1.0, 10.0, 1.0], Some(low));
    number(&TASKS_MAX, 1117, "Max Tasks", [10.0, 1.0, 10.0, 1.0], Some(high));
    number(&KILL_DEATH, 1118, "Kill Success Chance %", [30.0, 0.0, 100.0, 5.0], None);
    number(&REPORT, 1126, "Auto-Report Chance % (per second)", [10.0, 0.0, 100.0, 5.0], None);
    let (low, high) = pair!(VISION_MIN, VISION_MAX);
    number(&VISION_MIN, 1119, "Min Vision", [0.25, 0.25, 5.0, 0.25], Some(low));
    number(&VISION_MAX, 1120, "Max Vision", [5.0, 0.25, 5.0, 0.25], Some(high));
    number(&VENT, 1129, "Vent Access Chance %", [0.0, 0.0, 100.0, 5.0], None);
    let (low, high) = pair!(VOTE_MIN, VOTE_MAX);
    number(&VOTE_MIN, 1130, "Min Vote Multiplier", [1.0, 0.0, 3.0, 1.0], Some(low));
    number(&VOTE_MAX, 1131, "Max Vote Multiplier", [1.0, 0.0, 3.0, 1.0], Some(high));
    let (low, high) = pair!(DISTANCE_MIN, DISTANCE_MAX);
    number(&DISTANCE_MIN, 1132, "Min Kill Distance", [1.0, 0.5, 2.5, 0.25], Some(low));
    number(&DISTANCE_MAX, 1133, "Max Kill Distance", [1.75, 0.5, 2.5, 0.25], Some(high));
    let (low, high) = pair!(SABO_MIN, SABO_MAX);
    number(&SABO_MIN, 1134, "Min Sabotage Cooldown (Impostor)", [5.0, 0.0, 60.0, 5.0], Some(low));
    number(&SABO_MAX, 1135, "Max Sabotage Cooldown (Impostor)", [30.0, 0.0, 60.0, 5.0], Some(high));

    ACTIVATION_MODE.choice_from(1121, kind, "Activation Delay Mode", &["Immediate", "Delayed"], 1, under(&CHANCE));
    for o in [&TASKS_MIN, &TASKS_MAX] { o.opt().set_parent(ACTIVATION_MODE.opt()); o.opt().set_invertedParent(true); }
    ACTIVATION_UNIT.choice(1122, kind, "Activation Delay Unit", &["Meetings", "Seconds"], under(&ACTIVATION_MODE));
    ACTIVATION_MEETINGS.number(1123, kind, "Activate After Meetings", 1.0, 0.0, 10.0, 1.0, With { parent: Some(ACTIVATION_UNIT.opt()), inverted: true, ..With::NONE });
    ACTIVATION_SECONDS.number(1124, kind, "Activate After Seconds", 30.0, 0.0, 600.0, 5.0, under(&ACTIVATION_UNIT));

    CHAOS.choice(1125, kind, "Chaos Mode (reroll roles each meeting)", &["Off", "On"], With::HEADER);
    CHAOS_POOL.choice(1127, kind, "Chaos: Role Pool", &["All enabled roles", "Only roles already in play"], under(&CHAOS));
    CHAOS_SCOPE.choice(1128, kind, "Chaos: Affected Players", &["All players", "Only Chance players"], under(&CHAOS));
    CHAOS_MODIFIERS.choice(1146, kind, "Chaos: Reroll Modifiers Too", &["Off", "On"], under(&CHAOS));
    CHAOS_MODIFIER_SCOPE.choice(1147, kind, "Chaos: Modifier Reroll Affects", &["All players", "Only Chance players"], under(&CHAOS_MODIFIERS));

    let switch = |o: &Opt, id: i32, name: &str, moved: &[&Opt]| { o.on_off(id, kind, name, false, under(&CHANCE)); for m in moved { m.opt().set_parent(o.opt()); } };
    switch(&SPEED_ON, 1136, "Enable Speed Randomization", &[&SPEED_MIN, &SPEED_MAX]);
    switch(&COOLDOWN_ON, 1137, "Enable Kill Cooldown Randomization", &[&COOLDOWN_MIN, &COOLDOWN_MAX]);
    switch(&KILL_SUCCESS_ON, 1139, "Enable Kill Success Chance", &[&KILL_DEATH]);
    switch(&REPORT_ON, 1140, "Enable Auto-Report", &[&REPORT]);
    switch(&VISION_ON, 1141, "Enable Vision Randomization", &[&VISION_MIN, &VISION_MAX]);
    switch(&VENT_ON, 1142, "Enable Vent Access", &[&VENT]);
    switch(&VOTE_ON, 1143, "Enable Vote Multiplier", &[&VOTE_MIN, &VOTE_MAX]);
    switch(&DISTANCE_ON, 1144, "Enable Kill Distance", &[&DISTANCE_MIN, &DISTANCE_MAX]);
    switch(&SABO_ON, 1145, "Enable Sabotage Cooldown", &[&SABO_MIN, &SABO_MAX]);
    TASKS_ON.on_off(1138, kind, "Enable Task Reduction", false, With { parent: Some(ACTIVATION_MODE.opt()), inverted: true, ..With::NONE });

    EVENTS.choice(1150, kind, &title("Chaos Events"), &["Off", "On"], With::HEADER);
    EVENT_CHANCE.number(1151, kind, "Chaos Event Chance %", 60.0, 10.0, 100.0, 10.0, under(&EVENTS));
    TWISTS.choice(1152, kind, &title("Meeting Twists"), &["Off", "On"], With::HEADER);
    TWIST_CHANCE.number(1153, kind, "Meeting Twist Chance %", 50.0, 10.0, 100.0, 10.0, under(&TWISTS));
    CRATES.choice(1154, kind, &title("Chance Crates"), &["Off", "On"], With::HEADER);
    CRATE_DELAY.number(1155, kind, "Chance Crate Delay", 20.0, 10.0, 60.0, 5.0, under(&CRATES));
}
fn under(o: &'static Opt) -> With<'static> { With { parent: Some(o.opt()), ..With::NONE } }
