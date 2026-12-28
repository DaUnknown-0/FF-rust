//! Tells a shielded player at the start of the round what the shield is and how long it lasts, once per shield and round.
use crate::shield::Ids;
use crate::{early_death_shield, newcomer_shield};
use ff_base::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Newcomer, EarlyDeath }
#[derive(Clone, Copy, PartialEq)]
enum Step { No, At(f32), Shown }
type Steps = Cell<[Step; 2]>;
static STEPS: MainCell<Steps> = MainCell::new(Cell::new([Step::No; 2]));
fn set(k: Kind, s: Step) { let mut l = STEPS.get(); l[k as usize] = s; STEPS.set(l); }
pub fn reset() { STEPS.set([Step::No; 2]); BUSY.set(0.0); }

/// Lists that arrive in the lobby are only a preview.
pub fn arrived(kind: Kind, ids: Ids) {
    if STEPS.get()[kind as usize] == Step::No && now::me().is_some_and(|me| ids.has(me.PlayerId())) && now::ship() && !now::lobby() { set(kind, Step::At(engine::real_time() + 1.5)); }
}
/// The game has one place for such a message: a second one would stand on top of the first.
const SECONDS: f32 = 9.0;
static BUSY: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
every_frame! { SHOW @8; {
    let steps = STEPS.get();
    if !steps.iter().any(|s| matches!(s, Step::At(_))) { return; }
    let t = engine::real_time();
    // both lists come at the start of the round, one shortly after the other: wait for both
    if t < BUSY.get() || steps.iter().any(|s| matches!(s, Step::At(at) if t < *at)) { return; }
    let due: Vec<Kind> = [Kind::Newcomer, Kind::EarlyDeath].into_iter().filter(|k| matches!(steps[*k as usize], Step::At(_))).collect();
    for k in &due { set(*k, Step::No); }
    let Some(me) = now::me().filter(|p| now::data(*p).is_some_and(|d| !d.IsDead())) else { return };
    if !now::ship() || now::lobby() { return; }
    let id = me.PlayerId();
    let mut told: Vec<(String, u8, bool)> = Vec::new();
    for kind in due {
        let (has, survives, meetings, key) = match kind {
            Kind::Newcomer => (newcomer_shield::LIST.has(id), newcomer_shield::survives_meeting(), 1, "uts.shieldnotice.newcomer"),
            Kind::EarlyDeath => (early_death_shield::LIST.has(id), early_death_shield::survives_meeting(), early_death_shield::meetings_for(id), "uts.shieldnotice.earlydeath"),
        };
        if !has { continue; }
        set(kind, Step::Shown);
        let until = trf(if survives { "uts.shieldnotice.until_over" } else { "uts.shieldnotice.until_begins" }, &[&meetings]);
        told.push((trf(key, &[&until]), meetings, survives));
        info!("[ShieldNotice] {kind:?} shield explained to the local player.");
    }
    if told.is_empty() { return; }
    BUSY.set(t + SECONDS);
    tor::CustomMessage::new(one_text(&told), SECONDS);
} }
/// Every text is a reason and, in the last line, how long the shield lasts. Two shields: both reasons, then the end of the longer one.
fn one_text(told: &[(String, u8, bool)]) -> String {
    let Some(longest) = told.iter().max_by_key(|(_, meetings, survives)| (*meetings, *survives)) else { return String::new() };
    let mut lines: Vec<&str> = told.iter().map(|(t, ..)| t.rsplit_once('\n').map_or(t.as_str(), |(reason, _)| reason)).collect();
    if let Some((_, end)) = longest.0.rsplit_once('\n') { lines.push(end); }
    lines.join("\n")
}

il2::on_test! {
    // shield_notice <1|2|3>: the message for the newcomer, the early death or both
    "shield_notice" => |a| {
        let which: u8 = a.first().and_then(|n| n.parse().ok()).unwrap_or(3);
        let text = |key: &str, meetings: u8| (trf(key, &[&trf("uts.shieldnotice.until_over", &[&meetings])]), meetings, true);
        let told: Vec<_> = [text("uts.shieldnotice.newcomer", 1), text("uts.shieldnotice.earlydeath", 3)].into_iter().enumerate().filter(|(i, _)| which & (1 << i) != 0).map(|x| x.1).collect();
        let t = one_text(&told);
        tor::CustomMessage::new(&t, SECONDS);
        t
    };
}

#[cfg(test)]
mod tests {
    use super::one_text;
    #[test]
    fn two_shields_one_message() {
        let t = |s: &str, meetings, survives| (s.to_string(), meetings, survives);
        assert_eq!(one_text(&[t("new\nuntil 1", 1, false)]), "new\nuntil 1");
        assert_eq!(one_text(&[t("new\nuntil 1 begins", 1, false), t("early\nuntil 1 is over", 1, true)]), "new\nearly\nuntil 1 is over");
        assert_eq!(one_text(&[t("new\nuntil 1 is over", 1, true), t("early\nuntil 3 begins", 3, false)]), "new\nearly\nuntil 3 begins");
    }
}
