//! Who in the lobby runs this mod, and the same build of it. Every client says its version (module 253) when it comes in and when
//! somebody joins; features that every client has to carry out themselves ask `everyone_has_mod`. The host gets the state of all
//! mods as text in the corner of the lobby.
use crate::{lobby_text, wire};
use ff_base::prelude::*;
use ff_base::version::Version;
use ff_base::VERSION;
use ff_manager::mod_check::{self, ModCheckFix};
use ff_manager::mod_catalog;
use host::{set_data, Thunk};
use std::sync::LazyLock;

const MODULE: u8 = 253;
type Guid = [u8; 16];
/// Our version as the C# mod says it: "1.9.0" has no fourth number, that is older than "1.9.0.0" in a comparison.
pub const MINE: Version = Version([VERSION.0[0], VERSION.0[1], VERSION.0[2], if VERSION.0[3] > 0 { VERSION.0[3] } else { -1 }]);
/// Tells builds of the same version apart. The C# mod sends the id of its DLL here. This one is the same for every Rust build of a version.
static BUILD: LazyLock<Guid> = LazyLock::new(|| { let mut g = [0; 16]; g.copy_from_slice(&kit::sha256(format!("{} native {MINE}", ff_base::NAME).as_bytes())[..16]); g });

#[derive(Clone, Copy)]
struct Peer { client: i32, version: Version, build: Guid }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Verdict { Missing, Older, Newer, Modified, Same }
impl Peer { fn verdict(&self) -> Verdict { match MINE.cmp(&self.version) { std::cmp::Ordering::Greater => Verdict::Older, std::cmp::Ordering::Less => Verdict::Newer, _ if self.build != *BUILD => Verdict::Modified, _ => Verdict::Same } } }

struct State {
    peers: RefCell<Vec<Peer>>, changes: Cell<u32>, published: Cell<u32>,
    sent: Cell<bool>, again: crate::Again,
    /// The answer of `everyone_has_mod`, and until when it stands
    asked: Cell<(f32, bool)>,
    next: Cell<f32>, next_guest_names: Cell<f32>,
    /// All had the mod in the last lobby frame. Stays for the round.
    snitch_fix: Cell<bool>,
    red: RefCell<Vec<i32>>, gate_told: Cell<bool>, snitch_told: Cell<bool>,
}
static S: MainCell<State> = MainCell::new(State {
    peers: RefCell::new(Vec::new()), changes: Cell::new(1), published: Cell::new(0), sent: Cell::new(false), again: crate::Again::new(), asked: Cell::new((f32::MIN, false)), next: Cell::new(0.0),
    next_guest_names: Cell::new(0.0), snitch_fix: Cell::new(false), red: RefCell::new(Vec::new()), gate_told: Cell::new(false), snitch_told: Cell::new(false),
});

// ---------------------------------------------------------------------------------------------- messages

/// major, minor, build, own client id, fourth number (255: none), build id
fn write(v: Version, client: i32, build: &Guid) -> Vec<u8> {
    let mut b = vec![v.0[0] as u8, v.0[1] as u8, v.0[2] as u8];
    wire::packed(&mut b, client);
    b.push(if v.0[3] < 0 { 0xFF } else { v.0[3].min(254) as u8 });
    b.extend(build);
    b
}
/// Also returns the client id that the message names. Very old builds end after it.
fn read(p: &mut payload::Payload) -> payload::Res<(Version, i32, Guid)> {
    let three = [p.byte()?, p.byte()?, p.byte()?].map(i32::from);
    let client = p.packed()? as i32;
    let (mut fourth, mut build) = (-1, [0; 16]);
    if p.remaining() >= 17 {
        fourth = match p.byte()? { 0xFF => -1, n => n as i32 };
        for b in &mut build { *b = p.byte()?; }
    }
    Ok((Version([three[0], three[1], three[2], fourth]), client, build))
}
fn share() {
    let Some(c) = now::client().filter(|_| rpc::can_send()) else { return };
    let message = bytes(&write(MINE, c.ClientId(), &BUILD));
    // builds from before the channel only know the old call id
    rpc::send_dual(MODULE, MODULE, |w| w.Write_Array(message));
    keep(Peer { client: c.ClientId(), version: MINE, build: *BUILD });
}
// Filed under the client that really sent it: nobody can speak for others.
fn receive(r: MessageReader, sender: PlayerControl) {
    let Ok((version, claimed, build)) = payload::Payload::peek(r).and_then(|mut p| read(&mut p)) else { return };
    if !sender.alive() { return; }
    let client = sender.OwnerId();
    if claimed != client { warning!("[Handshake] player {} (client {client}) sent a version for client {claimed} - filed under the sender.", sender.PlayerId()); }
    keep(Peer { client, version, build });
}
fn keep(p: Peer) {
    let mut l = S.peers.borrow_mut();
    match l.iter_mut().find(|x| x.client == p.client) { Some(x) => *x = p, None => l.push(p) }
    drop(l);
    changed();
}
fn changed() { S.changes.set(S.changes.get().wrapping_add(1)); S.asked.set((f32::MIN, false)); S.next.set(0.0); S.next_guest_names.set(0.0); }
on_load! { rpc::register(MODULE, receive); rpc::register_legacy(MODULE, receive); }

// ---------------------------------------------------------------------------------------------- questions

/// This mod in the same version, and Rust like here.
pub fn same_build(client: i32) -> bool { S.peers.borrow().iter().any(|p| p.client == client && p.verdict() == Verdict::Same) }
pub fn version_of(client: i32) -> Option<Version> { S.peers.borrow().iter().find(|p| p.client == client).map(|p| p.version) }
/// For the log: what this client has said about itself.
pub fn said(client: i32) -> String { S.peers.borrow().iter().find(|p| p.client == client).map_or("has not said any version".into(), |p| format!("says {} ({:?})", p.version, p.verdict())) }
pub fn client_has_mod(client: i32) -> bool { S.peers.borrow().iter().any(|p| p.client == client) }
/// For the class `UsefulVersionHandshake` of the loader: the clients that have said a version, and a number that changes with the list.
pub fn known_clients() -> Vec<i32> { S.peers.borrow().iter().map(|p| p.client).collect() }
pub fn changes() -> u32 { S.changes.get() }
fn host_has_mod() -> bool { now::client().is_some_and(|c| client_has_mod(c.HostId())) }

/// Everybody connected who has a character and a name.
fn verdicts(mut each: impl FnMut(NetworkedPlayerInfo, Verdict, Option<Peer>)) {
    let Some(c) = now::client() else { return };
    for c in c.allClients().iter().filter(|c| !c.is_null()) {
        let Some(d) = now::data(c.Character()) else { continue };
        let peer = S.peers.borrow().iter().find(|p| p.client == c.Id()).copied();
        each(d, peer.map_or(Verdict::Missing, |p| p.verdict()), peer);
    }
}
/// Asked by rules in every frame. Found out again when a version arrives, somebody joins, and otherwise every quarter of a second.
pub fn everyone_has_mod() -> bool {
    let t = engine::unscaled_time();
    if t >= S.asked.get().0 {
        let mut all = true;
        let r = guard(std::panic::AssertUnwindSafe(|| verdicts(|_, v, _| all &= v == Verdict::Same)));
        S.asked.set((t + REFRESH, all && r.is_ok()));
    }
    S.asked.get().1
}
/// One line for everybody without this build, "" when all are fine.
pub fn mismatch_message() -> String {
    let mut text = String::new();
    verdicts(|d, v, p| {
        let name = d.PlayerName().to_string();
        let version = p.map(|p| p.version.to_string()).unwrap_or_default();
        text += &match v {
            Verdict::Same => return,
            Verdict::Missing => trf("uts.versionhandshake.missing_mod", &[&name]),
            Verdict::Older => trf("uts.versionhandshake.older_mod", &[&name, &version]),
            Verdict::Newer => trf("uts.versionhandshake.newer_mod", &[&name, &version]),
            Verdict::Modified => trf("uts.versionhandshake.modified_mod", &[&name, &version, &p.map(|p| show_guid(&p.build)).unwrap_or_default()]),
        };
    });
    text
}
/// Guid.ToString(): the first three groups are numbers with their lowest byte first.
fn show_guid(g: &Guid) -> String {
    let order = [3, 2, 1, 0, 5, 4, 7, 6, 8, 9, 10, 11, 12, 13, 14, 15];
    let h = kit::hex(&order.map(|i| g[i]));
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}
provide! { everyone_has_mod = everyone_has_mod; mismatch_message = mismatch_message; client_has_mod = client_has_mod; host_has_mod = host_has_mod; }

// ---------------------------------------------------------------------------------------------- the lobby

patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix {
    S.peers.borrow_mut().clear();
    changed();
    S.sent.set(false);
    S.again.arm();
    S.red.borrow_mut().clear();
    gate::reset_on_join();
    S.gate_told.set(false);
    S.snitch_told.set(false);
} }
patch! { ARRIVED = AmongUsClient::M_OnPlayerJoined, (this: AmongUsClient, who: ClientData); postfix { S.again.arm(); share(); } }
patch! { LOBBY = GameStartManager::M_Start, (this: GameStartManager); postfix { S.sent.set(false); S.again.arm(); } }

const REFRESH: f32 = 0.25;
every_frame! { TICK @4; {
    let Some(screen) = now::lobby_screen() else { return lobby_text::show(false) };
    if !S.red.borrow().is_empty() { stay(); } // The Other Roles paints the names in every frame
    let Some(c) = now::client() else { return };
    if !S.sent.get() && now::me().is_some() { S.sent.set(true); share(); }
    // Whoever was still on the end screen when we spoke, or cleared his list after it, hears it again.
    if S.again.due() { if c.allClients().iter().any(|x| !x.is_null() && x.Id() != c.ClientId() && !client_has_mod(x.Id()) && x.Character().alive()) { S.again.used(); share(); } else { S.again.stop(); } }
    if gate::evaluate(client_has_mod(c.HostId())) { ports::queue_full_sync(); }
    S.gate_told.set(false);

    let t = engine::unscaled_time();
    if t >= S.next.get() {
        S.next.set(t + REFRESH);
        publish();
        let everyone = everyone_has_mod();
        S.snitch_fix.set(everyone);
        find_red(c, t);
        lobby_text::set(&messages(everyone));
    }
    paint_red(c);
    lobby_text::show(screen.startState() != GameStartManager_StartingStates::Countdown);
} }

/// Our column for the combined check of all mods: "TORMods.Handshake.<guid>.status", client id -> verdict, 0x1F, version.
fn publish() {
    if S.published.replace(S.changes.get()) == S.changes.get() { return; }
    let d = thunk!("new|System.Collections.Generic.Dictionary{int,string}|" => Managed);
    for p in S.peers.borrow().iter() {
        let code = match p.verdict() { Verdict::Older => "old", Verdict::Newer => "new", Verdict::Modified => "mod", _ => "ok" };
        thunk!("call|System.Collections.Generic.Dictionary{int,string}|set_Item" => (), &d => &Managed, p.client => i32, Str::new(&format!("{code}\u{1f}{}", p.version)) => Str);
    }
    set_data(&format!("TORMods.Handshake.{GUID}.name"), &Managed::text("Useful"));
    set_data(&format!("TORMods.Handshake.{GUID}.status"), &d);
    let all = registry();
    if !all.split(',').any(|g| g == GUID) { set_data(REGISTRY, &Managed::text(&if all.is_empty() { GUID.into() } else { format!("{all},{GUID}") })); }
}
const REGISTRY: &str = "TORMods.Handshake.Registry";
fn registry() -> String { host::data(REGISTRY).as_text().unwrap_or_default() }

/// Whose name above the head turns red. The host goes by his mod check, a guest by the columns: every mod that has one must say "ok".
fn find_red(c: AmongUsClient, t: f32) {
    let clients = c.allClients();
    let ids = clients.iter().filter(|x| !x.is_null()).map(|x| x.Id());
    let red: Vec<i32> = if now::am_host() { ids.filter(|id| mod_check::has_issues(*id)).collect() } else {
        if t < S.next_guest_names.get() { return; }
        S.next_guest_names.set(t + 1.0);
        static ALL: Thunk = Thunk::new("all|System.Collections.Generic.Dictionary{int,string}");
        let columns: Vec<Vec<i32>> = registry().split(',').filter(|g| !g.is_empty()).map(|g| {
            let d = host::data(&format!("TORMods.Handshake.{g}.status"));
            if !d.is("System.Collections.Generic.Dictionary{int,string}") { return Vec::new(); }
            let rows = tor::copy_all::<[usize; 2]>(ALL.get(), d.raw());
            ALL.check();
            rows.into_iter().filter(|r| { let s = Str(r[1] as _); !s.is_null() && s.units().split(|u| *u == 0x1F).next().is_some_and(|code| code.iter().copied().eq("ok".encode_utf16())) }).map(|r| r[0] as i32).collect()
        }).collect();
        ids.filter(|id| columns.iter().any(|ok| !ok.contains(id))).collect()
    };
    let old = S.red.replace(red);
    if !old.is_empty() { name_tags(c, |id| old.contains(&id) && !S.red.borrow().contains(&id), |n| n.set_color(Color::WHITE)); }
}
fn name_tags(c: AmongUsClient, of: impl Fn(i32) -> bool, each: impl Fn(TextMeshPro)) {
    for x in c.allClients().iter().filter(|x| !x.is_null() && of(x.Id())) { if let Some(n) = x.Character().live().and_then(|p| p.cosmetics().live()).and_then(|c| c.nameText().live()) { each(n); } }
}
fn paint_red(c: AmongUsClient) {
    if S.red.borrow().is_empty() { return; }
    let red = Palette::ImpostorRed();
    name_tags(c, |id| S.red.borrow().contains(&id), |n| if n.color() != red { n.set_color(red) });
}

fn messages(everyone: bool) -> String {
    let (mut l, am_host) = (Vec::new(), now::am_host());
    if !gate::active() { l.push(tr("uts.gate.host_missing_mod")); }
    if am_host {
        l.extend(crate::same_build::blocked());
        if !everyone {
            const SHERIFF_PARITY_WIN: i32 = 1200;
            if on(SHERIFF_PARITY_WIN) { l.push(tr("uts.versionhandshake.sheriff_parity_warning")); }
            let off = without_effect();
            if !off.is_empty() { l.push(trf("uts.versionhandshake.inactive_features", &[&off.join(", ")])); }
        }
        l.push(combined());
        if !everyone && snitch_can_spawn() {
            // without the client side fix only TOR - Host Tools can repair the Snitch
            let key = if mod_catalog::is_loaded("com.trackerteam.hostfix") { "uts.versionhandshake.snitch_fallback_warning" } else { "uts.versionhandshake.snitch_no_fallback_warning" };
            l.push(trf(key, &[&""]));
        }
    }
    l.join("\n")
}
fn on(id: i32) -> bool { ff_base::opt::by_id(id).is_some_and(|o| o.bool()) }
fn snitch_can_spawn() -> bool { let o = tor::CustomOptionHolder::snitchSpawnRate(); !o.is_null() && o.getSelection() > 0 }
pub(crate) fn plain(s: &str) -> String { static TAG: LazyLock<kit::Regex> = LazyLock::new(|| kit::Regex::new("<[^>]*>").unwrap()); TAG.replace_all(s, "").trim().into() }

/// Names of the options that are on but need the mod on every client.
fn without_effect() -> Vec<String> {
    let (qty, is) = (|id: i32| ff_base::opt::by_id(id).is_some_and(|o| o.qty() > 1), |id: i32| on(id));
    let list = [
        (1376, qty(1376)),  // Jester quantity
        (1294, is(1294)),      // Lover revenger
        (1217, is(1217)),      // Bomber can cancel the bomb
        (1350, qty(1350)),  // Mini quantity
        (1351, qty(1351)),  // Armored quantity
        (1322, is(1322)),      // Spy and Shifter
        (1260, is(1260)),      // Time Master unguessable
        (1303, ff_base::opt::by_id(1303).is_some_and(|o| o.qty() != 3)),  // Trickster boxes
        (1300, is(1300)),      // Trickster avatar mixup
        (1270, is(1270)),      // Trapped players limp
        (1271, is(1271)),      // Trapper self limp
        (1380, is(1380) && ports::newcomer_shield().blocks_guesses),
        (1383, is(1383) && ports::early_death_shield().blocks_guesses),
        (1202, is(1202)),      // Vulture counts guesses
    ];
    let mut names: Vec<String> = Vec::new();
    for (id, _) in list.into_iter().filter(|x| x.1) {
        let Some(o) = ff_base::opt::by_id(id) else { continue };
        let n = plain(&o.opt().name().to_string());
        if !n.is_empty() && !names.contains(&n) { names.push(n); }
    }
    names
}
/// Everybody whose mods differ from the host's, with what helps.
fn combined() -> String {
    let c = mod_check::current();
    if c.players.is_empty() { return tr("uts.versionhandshake.modcheck_all_ok"); }
    let red = Color32::from(Palette::ImpostorRed());
    let mut s = trf("uts.modcheck.summary", &[&c.players.len(), &c.checked]);
    for p in c.players.iter() {
        // a name must not bring tags of its own
        s += &format!("<color=#{:02X}{:02X}{:02X}{:02X}>{}</color>  {}", red.r, red.g, red.b, red.a, crate::no_tags(&p.name), p.issues.join(" <color=#888888FF>|</color> "));
        // a download cannot turn C# into Rust or back, the line about the start says what to do then
        let hint = match p.fix { ModCheckFix::Sync | ModCheckFix::SyncOff if !same_build(p.client) => "", ModCheckFix::Sync => "uts.modcheck.hint_sync", ModCheckFix::SyncOff => "uts.modcheck.hint_sync_off", ModCheckFix::Manual => "uts.modcheck.hint_manual", ModCheckFix::None => "" };
        if !hint.is_empty() { s += "  "; s += &tr(hint); }
        s.push('\n');
    }
    s + "</size>"
}

// ---------------------------------------------------------------------------------------------- the round begins

patch! { INTRO_OVER = IntroCutscene::M_OnDestroy, (this: IntroCutscene); postfix {
    if S.snitch_fix.get() && snitch_can_spawn() { tell(&S.snitch_told, "uts.versionhandshake.snitch_fix_active_chat"); }
    if !gate::active() { tell(&S.gate_told, "uts.gate.chat_disabled"); }
} }
fn tell(told: &Cell<bool>, key: &str) { if !told.get() && crate::say(&tr(key)) { told.set(true); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bytes_on_the_wire() {
        let g: Guid = core::array::from_fn(|i| i as u8);
        let b = write(Version([1, 9, 0, -1]), 300, &g);
        assert_eq!(b[..6], [1, 9, 0, 0xAC, 2, 0xFF]);
        assert_eq!((b.len(), &b[6..]), (22, &g[..]));
        let read = |b: &[u8]| super::read(&mut payload::Payload::new(b));
        assert_eq!(read(&b), Ok((Version([1, 9, 0, -1]), 300, g)));
        assert_eq!(read(&write(Version([1, 8, 1, 300]), 7, &g)).unwrap().0, Version([1, 8, 1, 254]));
        assert_eq!(read(&[1, 2, 3, 5]), Ok((Version([1, 2, 3, -1]), 5, [0; 16])));
        assert!(read(&[1, 2]).is_err());
        assert_eq!(show_guid(&g), "03020100-0504-0706-0809-0a0b0c0d0e0f");
    }
    #[test]
    fn verdict() {
        let of = |v, build| Peer { client: 1, version: v, build }.verdict();
        let [a, b, c, d] = MINE.0;
        assert_eq!(of(MINE, *BUILD), Verdict::Same);
        assert_eq!(of(MINE, [0; 16]), Verdict::Modified);
        assert_eq!(of(Version([a, b, c, d + 1]), *BUILD), Verdict::Newer);
        assert_eq!(of(Version([a, b - 1, 99, -1]), *BUILD), Verdict::Older);
    }
}
