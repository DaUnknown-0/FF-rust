//! What the host cannot see: a click on an ability button and the use of admin, cameras, door log or vitals. Every client tells it to
//! the host only (module 235). Tasks and the starter of a sabotage reach the host through the game itself.
use crate::host::{self, next_byte, note, room_name, who};
use crate::record::{What, REC};
use ff_base::prelude::*;

const MODULE: u8 = 235;
const ABILITY: u8 = 0;
const DEVICE: u8 = 1;
const DEVICES: [&str; 5] = ["", "uts.replay.dev.admin", "uts.replay.dev.cams", "uts.replay.dev.doorlog", "uts.replay.dev.vitals"];

struct State {
    /// The device this client uses, 0 none
    device: Cell<u8>,
    /// Host: who uses a device since when, the number of its event
    open: RefCell<Vec<(u8, usize, f32)>>,
    heard: RefCell<Vec<(u16, f32)>>,
    /// Host: who asked for which sabotage, and when
    saboteurs: RefCell<Vec<(SystemTypes, u8, f32)>>,
}
static S: MainCell<State> = MainCell::new(State { device: Cell::new(0), open: RefCell::new(Vec::new()), heard: RefCell::new(Vec::new()), saboteurs: RefCell::new(Vec::new()) });
pub fn begin() {
    S.device.set(0);
    S.open.borrow_mut().clear();
    S.heard.borrow_mut().clear();
    S.saboteurs.borrow_mut().clear();
}
fn writing() -> bool { REC.on.get() && host::on_host() }

// ---- this client ----
/// One of the local player's ability buttons was used.
pub fn ability(label: String) {
    let Some(me) = now::me() else { return };
    let target = outlined(me);
    if now::am_host() { host_ability(me, &label, target); } else { send(|w| { w.Write_Byte(ABILITY); w.Write_String(&label); w.Write_Byte(target); }); }
}
fn send(body: impl FnOnce(MessageWriter)) { if let (true, Some(c)) = (rpc::can_send(), now::client()) { rpc::send_to(c.HostId(), MODULE, body); } }
/// The roles mark the target of their button with an outline: the nearest outlined player is the one that was meant. Not the
/// target of the kill button, which glows as well.
fn outlined(me: PlayerControl) -> u8 {
    let kill = now::hud().and_then(|h| h.KillButton().live()).map_or(PlayerControl::NULL, |k| k.currentTarget());
    let from = me.transform().position().xy();
    let mut best = (4.0, 255);
    for p in now::players() {
        if p.same(me) || (kill.alive() && p.same(kill)) || !now::data(p).is_some_and(|d| !d.IsDead()) { continue; }
        let glows = p.cosmetics().live().map(|c| c.currentBodySprite()).filter(|b| !b.is_null()).and_then(|b| b.BodySprite().live()).and_then(|b| b.material().live()).is_some_and(|m| m.GetFloat("_Outline") >= 0.5);
        let d = p.transform().position().xy().distance(from);
        if glows && d < best.0 { best = (d, p.PlayerId()); }
    }
    best.1
}
/// Four times a second in a round.
pub fn device_tick() {
    let now = if REC.meeting.get() { 0 } else { device() };
    let before = S.device.replace(now);
    if now == before { return; }
    if before != 0 { edge(before, false); }
    if now != 0 { edge(now, true); }
}
fn device() -> u8 {
    if !now::my_data().is_some_and(|d| !d.IsDead()) { return 0; }
    if let Some(m) = Minigame::Instance().live() {
        let o = m.obj();
        if o.is::<VitalsMinigame>() { return 4; }
        if o.is::<SecurityLogGame>() { return 3; }
        if o.is::<SurveillanceMinigame>() || o.is::<PlanetSurveillanceMinigame>() || o.is::<FungleSurveillanceMinigame>() { return 2; }
    }
    let admin = MapBehaviour::Instance().live().filter(|m| m.IsOpen()).and_then(|m| m.countOverlay().live()).is_some_and(|c| c.isActiveAndEnabled());
    if admin { 1 } else { 0 }
}
fn edge(kind: u8, open: bool) {
    let Some(me) = now::me() else { return };
    if now::am_host() { host_device(me, kind, open); } else { send(|w| { w.Write_Byte(DEVICE); w.Write_Byte(kind); w.Write(open); }); }
}

// ---- the host ----
#[derive(Debug, PartialEq)]
enum Report { Ability(String, u8), Device(u8, bool) }
impl Report {
    fn read(p: &mut payload::Payload) -> payload::Res<Report> {
        match p.byte()? {
            ABILITY => Ok(Report::Ability(p.string(4096)?, p.byte()?)),
            DEVICE => { let r = Report::Device(p.byte()?, p.byte()? != 0); match r { Report::Device(1..=4, _) => Ok(r), _ => Err("no such device") } }
            _ => Err("no such report"),
        }
    }
    /// Reports of one kind are counted once a second.
    fn kind(&self) -> u8 { match self { Report::Ability(..) => 0, Report::Device(k, open) => 1 + k * 2 + *open as u8 } }
}
il2::on_load! { rpc::register(MODULE, receive); }
fn receive(r: MessageReader, sender: PlayerControl) {
    if !now::am_host() || !writing() || !sender.alive() { return; }
    let Ok(report) = payload::Payload::peek(r).and_then(|mut p| Report::read(&mut p)) else { return };
    let (key, t) = ((sender.PlayerId() as u16) << 8 | report.kind() as u16, engine::real_time());
    {
        let mut l = S.heard.borrow_mut();
        if l.iter().any(|h| h.0 == key && t - h.1 < 1.0) { return; }
        l.retain(|h| h.0 != key);
        l.push((key, t));
    }
    match report { Report::Ability(label, target) => host_ability(sender, &label, target), Report::Device(kind, open) => host_device(sender, kind, open) }
}
fn clean(label: &str) -> String { label.replace(['<', '>'], "").trim().chars().take(32).collect() }
fn host_ability(p: PlayerControl, label: &str, target: u8) {
    let label = clean(label);
    if !writing() || label.is_empty() { return; }
    let (id, t) = (p.PlayerId(), REC.clock.get());
    // It says more than the line that only knows the module.
    { let mut l = REC.events.borrow_mut(); let from = l.len().saturating_sub(8); if let Some(i) = (from..l.len()).rev().find(|i| l[*i].generic && l[*i].actor == id && t - l[*i].t < 2.0) { l.remove(i); shift(i); } }
    let target = now::player(target).map_or(255, |p| p.PlayerId());
    let text = if target != 255 { trf("uts.replay.ev.button_target", &[&who(id, true), &label, &who(target, false)]) } else { trf("uts.replay.ev.button_used", &[&who(id, true), &label]) };
    note(What::Ability, id, p.transform().position().xy(), text, target);
}
/// Event `i` is gone, the ones behind it moved up.
fn shift(i: usize) { for o in S.open.borrow_mut().iter_mut() { if o.1 > i { o.1 -= 1; } } }
fn host_device(p: PlayerControl, kind: u8, open: bool) {
    if !writing() { return; }
    let (id, t, name) = (p.PlayerId(), REC.clock.get(), tr(DEVICES[kind as usize]));
    let before = { let mut l = S.open.borrow_mut(); l.iter().position(|o| o.0 == id).map(|i| l.remove(i)) };
    if open {
        note(What::Device, id, p.transform().position().xy(), trf("uts.replay.ev.device_open", &[&who(id, true), &name]), 255);
        S.open.borrow_mut().push((id, REC.events.borrow().len() - 1, t));
    } else if let Some((_, event, from)) = before {
        let text = trf("uts.replay.ev.device_used", &[&who(id, true), &name, &((t - from).round_ties_even() as i32).max(1)]);
        if let Some(e) = REC.events.borrow_mut().get_mut(event) { e.text = text; }
    }
}

patch! { TASK = PlayerControl::M_CompleteTask, (this: PlayerControl, idx: u32); postfix {
    if !writing() || REC.meeting.get() || !this.alive() { return; }
    let task = this.myTasks().iter().find(|t| t.alive() && t.Id() == idx);
    let names = task.and_then(|t| guard(|| (TranslationController::Instance().GetString_TaskTypes(t.TaskType()).to_string(), room_name(t.StartAt()))).ok());
    let (task, room) = names.unwrap_or_else(|| ("?".into(), "-".into()));
    note(What::Task, this.PlayerId(), this.transform().position().xy(), trf("uts.replay.ev.task", &[&who(this.PlayerId(), true), &task, &room]), 255);
} }

// ---- who started a sabotage ----
fn wants(p: PlayerControl, system: SystemTypes, what: u8) {
    if !writing() || system != SystemTypes::Sabotage || !p.alive() { return; }
    let mut l = S.saboteurs.borrow_mut();
    l.retain(|s| s.0 .0 != what);
    l.push((SystemTypes(what), p.PlayerId(), REC.clock.get()));
}
// His own sabotage the host applies directly.
patch! { ASKED = ShipStatus::M_UpdateSystem_SystemTypes_PlayerControl_MessageReader, (this: ShipStatus, system: SystemTypes, p: PlayerControl, r: MessageReader); prefix {
    if REC.on.get() && system == SystemTypes::Sabotage { if let Some(what) = next_byte(r) { wants(p, system, what); } }
    Run
} }
patch! { OWN = ShipStatus::M_RpcUpdateSystem, (this: ShipStatus, system: SystemTypes, what: u8); prefix { if now::am_host() { wants(PlayerControl::LocalPlayer(), system, what); } Run } }
pub fn saboteur(s: SystemTypes) -> u8 { find_saboteur(&S.saboteurs.borrow(), s, REC.clock.get()) }
fn find_saboteur(l: &[(SystemTypes, u8, f32)], s: SystemTypes, t: f32) -> u8 {
    let recent = || l.iter().filter(|x| t - x.2 < 3.0);
    recent().find(|x| x.0 == s).or_else(|| recent().find(|x| host::sabotage_key(x.0) == host::sabotage_key(s))).map_or(255, |x| x.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn read(b: &[u8]) -> payload::Res<Report> { Report::read(&mut payload::Payload::new(b)) }
    #[test]
    fn bytes_as_in_c_sharp() {
        assert_eq!(read(&[0, 4, b'T', b'R', b'A', b'P', 7]), Ok(Report::Ability("TRAP".into(), 7)));
        assert_eq!((read(&[1, 4, 1]), read(&[1, 1, 0])), (Ok(Report::Device(4, true)), Ok(Report::Device(1, false))));
        assert!(read(&[1, 5, 1]).is_err() && read(&[1, 0, 1]).is_err() && read(&[2]).is_err() && read(&[0, 9, b'x']).is_err() && read(&[]).is_err());
        let mut kinds: Vec<u8> = (1..=4).flat_map(|k| [Report::Device(k, false).kind(), Report::Device(k, true).kind()]).collect();
        kinds.push(Report::Ability(String::new(), 0).kind());
        kinds.sort();
        kinds.dedup();
        assert_eq!(kinds.len(), 9);
    }
    #[test]
    fn labels() { assert_eq!((clean(" <b>TRAP</b>\n"), clean(&"ä".repeat(40)).chars().count()), ("bTRAP/b".into(), 32)); }
    #[test]
    fn saboteurs() {
        let l = [(SystemTypes::Laboratory, 4, 10.0), (SystemTypes::Comms, 5, 12.0), (SystemTypes::Electrical, 6, 1.0)];
        assert_eq!([SystemTypes::Laboratory, SystemTypes::HeliSabotage, SystemTypes::Comms, SystemTypes::Electrical].map(|s| find_saboteur(&l, s, 12.5)), [4, 4, 5, 255]);
    }
}
