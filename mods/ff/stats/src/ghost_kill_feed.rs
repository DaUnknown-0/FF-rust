//! Who died how in this round, for the dead: the last eight deaths on a card on the right.
use crate::{card, hex, plain, Held};
use ff_base::prelude::*;
use tor::{DeadPlayer, DeadPlayer_CustomDeathReason as Reason};

static ON: Opt = Opt::new();
pub fn create_options() {
    ON.on_off(1396, Kind::General, "Kill Feed For Ghosts", false, With::HEADER);
    ON.title("uts.killfeed.option_name");
}
const LINES: usize = 8;

/// `deaths`: everybody in The Other Roles' list of the dead with the line, written when he died. The newest is the last.
struct State { deaths: RefCell<Vec<(u8, String)>>, root: Held<GameObject>, text: Held<TextMeshProUGUI> }
static S: MainCell<State> = MainCell::new(State { deaths: RefCell::new(Vec::new()), root: Held::new(GameObject::NULL), text: Held::new(TextMeshProUGUI::NULL) });

/// Four times a second.
pub fn tick() {
    if !now::in_round() { S.deaths.borrow_mut().clear(); return show(false); }
    let on = ON.bool();
    if on { collect(); }
    show(on && now::i_am_dead() && !now::meeting_or_exile() && !S.deaths.borrow().is_empty());
}
fn collect() {
    let dead: Vec<(u8, DeadPlayer)> = tor::GameHistory::deadPlayers().to_vec().into_iter().filter_map(|d| Some((d.player().live()?.PlayerId(), d))).collect();
    // whoever is revived leaves the list, and his next death is a new one
    S.deaths.borrow_mut().retain(|s| dead.iter().any(|d| d.0 == s.0));
    for (id, d) in dead {
        if S.deaths.borrow().iter().any(|s| s.0 == id) { continue; }
        let line = describe(&d, tor::TORMapOptions::ghostsSeeRoles());
        S.deaths.borrow_mut().push((id, line));
    }
}
fn show(on: bool) {
    let root = S.root.get();
    if !on { if engine::active_self(root) { root.SetActive(false); } return; }
    let root = root.live().unwrap_or_else(|| {
        let root = ui::canvas("UTSGhostKillFeed", 8000, false);
        S.root.set(root);
        S.text.set(card::new(root, ui::TOP_RIGHT, v2(-24.0, -230.0), 0.86, ui::RED, &tr("uts.killfeed.title"), 18.0).1);
        root
    });
    if !engine::active_self(root) { root.SetActive(true); }
    let text = S.deaths.borrow().iter().rev().take(LINES).map(|d| d.1.as_str()).collect::<Vec<_>>().join("\n");
    ui::set_text(S.text.get(), &text);
}

/// The coloured name of a player, with `roles` also his role.
pub fn who(p: PlayerControl, roles: bool) -> String {
    if now::data(p).is_none() { return "?".into(); }
    let mut s = format!("<color=#{}>{}</color>", hex(now::color(p)), plain(&people::name(p)));
    if roles {
        let role = guard(|| tor::RoleInfo::getRoleInfoForPlayer(p, false).to_vec().into_iter().find(|i| !i.is_null() && !i.isModifier()).map(|i| (i.color(), i.name().to_string())));
        if let Ok(Some((color, name))) = role { s += &format!(" <size=85%><color=#{}>({name})</color></size>", hex(color)); }
    }
    s
}
/// One death as a coloured sentence.
pub fn describe(d: &DeadPlayer, roles: bool) -> String {
    let (victim, killer) = (d.player(), d.killerIfExisting().live());
    let own = killer.is_some_and(|k| k.PlayerId() == victim.PlayerId());
    let (v, k) = (who(victim, roles), killer.map_or("?".into(), |k| who(k, roles)));
    let say = |key: &str| trf(&format!("uts.killfeed.{key}"), &[&v, &k]);
    let cause = cause_of(d);
    if !cause.is_empty() { return format!("{} <size=85%><color=#B98CFF>({})</color></size>", trf("uts.killfeed.died", &[&v, &"?"]), plain(&cause)); }
    // by himself, by somebody, nobody known
    let of = |by_himself: &'static str, by_other: &'static str| if own { by_himself } else if killer.is_some() { by_other } else { "died" };
    say(match d.deathReason() {
        Reason::Exile => "exile",
        Reason::Disconnect => "disconnect",
        Reason::LoverSuicide => "lover",
        Reason::LawyerSuicide => "lawyer",
        Reason::Shift => "shift",
        Reason::Guess => of("guess_self", "guess"),
        Reason::Bomb => of("bomb_self", "bomb"),
        Reason::Arson => of("arson", "arson"),
        Reason::WitchExile => of("witch", "witch"),
        _ => of("misfire", "kill"),
    })
}
/// A death that The Other Roles writes down as a suicide although something else killed (a deadly candy): the mod it belongs
/// to names the cause. "" for all others.
pub fn cause_of(d: &DeadPlayer) -> String {
    let (Some(p), Some(k)) = (d.player().live(), d.killerIfExisting().live()) else { return String::new() };
    if p.PlayerId() != k.PlayerId() { return String::new(); }
    let f = host::data("Unknowns.DeathCause");
    if !f.is("System.Func{byte,string}") { return String::new(); }
    guard(|| { let s = thunk!("call|System.Func{byte,string}|Invoke" => Str, &f => &Managed, p.PlayerId() => u8); if s.is_null() { String::new() } else { s.to_string() } }).unwrap_or_default()
}
