//! One quiet line in the main menu and the lobby with what is still being downloaded: "Downloading: Halloween 160 of 415 MB". The mods
//! write their progress into one table in the AppDomain (name -> done, total). In the lobby the host also sees who is not done yet:
//! a guest tells him alone, module 225, [0][percent], 100 = done.
use crate::mod_sync_ui;
use ff_base::prelude::*;
use host::Thunk;

const MODULE: u8 = 225;
const READ_EVERY: f32 = 0.5;
const SEND_EVERY: f32 = 5.0;
const SEND_STEP: i32 = 5;
const MAX_NAMES: usize = 4;
const MB: f64 = 1_048_576.0;

struct Item { name: String, done: i64, total: i64 }
struct Line { root: Gc<GameObject>, plate: Gc<RectTransform>, label: Gc<TextMeshProUGUI>, shown: String, lobby: bool, x: f32 }
struct State {
    table: std::cell::OnceCell<Managed>, next: Cell<f32>, next_send: Cell<f32>,
    /// The percentage said last (-1 none), and to which host in which game
    told: Cell<i32>, told_to: Cell<(i32, i32)>,
    /// On the host: who is still loading, client and percent
    others: RefCell<Vec<(i32, u8)>>, line: RefCell<Option<Line>>,
}
static S: MainCell<State> = MainCell::new(State { table: std::cell::OnceCell::new(), next: Cell::new(0.0), next_send: Cell::new(0.0), told: Cell::new(-1), told_to: Cell::new((-1, 0)), others: RefCell::new(Vec::new()), line: RefCell::new(None) });

every_frame! { TICK @16; {
    let now = engine::real_time();
    if now < S.next.get() { return; }
    S.next.set(now + READ_EVERY);
    if let Err(e) = guard(|| tick(now)) { S.next.set(now + 10.0); warning!("[DownloadLine] {e}"); }
} }
icall! { fn scene_name(scene: i32) -> Str = "UnityEngine.SceneManagement.Scene::GetNameInternal" }
fn tick(now: f32) {
    let (running, lobby) = (running(), now::in_lobby_screen());
    if lobby { tell(&running, now); }
    let mut lines = Vec::new();
    if !running.is_empty() && (lobby || scene_name(SceneManager::GetActiveScene().m_Handle).is("MainMenu")) { lines.push(trf("uts.downloads.line", &[&running.iter().map(describe).collect::<Vec<_>>().join(", ")])); }
    if lobby && !S.others.borrow().is_empty() { lines.extend(others()); }
    if lines.is_empty() || (lobby && ports::overlay_open()) { if let Some(l) = &*S.line.borrow() { if engine::active_self(l.root.get()) { l.root.SetActive(false); } } }
    else { show(lines.join("\n"), lobby); }
}

macro_rules! table { () => { "System.Collections.Concurrent.ConcurrentDictionary{string,System.Int64[]}" }; }
macro_rules! copy { () => { "System.Collections.Generic.Dictionary{string,System.Int64[]}" }; }
/// Sorted by name, the order must not jump.
fn running() -> Vec<Item> {
    let table = S.table.get_or_init(|| {
        const KEY: &str = "TORMods.Downloads";
        let d = host::data(KEY);
        if d.is(table!()) { return d; }
        let d = thunk!(concat!("new|", table!(), "|") => Managed);
        host::set_data(KEY, &d);
        d
    });
    if thunk!(concat!("get|", table!(), "|IsEmpty") => bool, table => &Managed) { return Vec::new(); }
    static ENTRIES: Thunk = Thunk::new(concat!("all|", copy!()));
    static NUMBERS: Thunk = Thunk::new("all|System.Int64[]");
    let copy = thunk!(concat!("new|", copy!(), "|System.Collections.Generic.IEnumerable{System.Collections.Generic.KeyValuePair{string,System.Int64[]}}") => Managed, table => &Managed);
    let entries = tor::copy_all::<[usize; 2]>(ENTRIES.get(), copy.raw());
    ENTRIES.check();
    let mut l: Vec<Item> = entries.into_iter().filter_map(|[name, numbers]| {
        let (name, numbers) = (Str(name as _), Managed::from_raw(numbers));
        if numbers.is_null() { return None; }
        let n = tor::copy_all::<i64>(NUMBERS.get(), numbers.raw());
        NUMBERS.check();
        Some(Item { name: short(&name.to_string()).into(), done: (*n.first()?).max(0), total: (*n.get(1)?).max(0) })
    }).collect();
    l.sort_by(|a, b| a.name.cmp(&b.name));
    l
}
fn short(name: &str) -> &str { ["Unknown's ", "TOR - "].into_iter().fold(name, |s, p| if s.get(..p.len()).is_some_and(|h| h.eq_ignore_ascii_case(p)) { &s[p.len()..] } else { s }) }
fn describe(i: &Item) -> String {
    if i.total <= 0 { return i.name.clone(); }
    trf("uts.downloads.item", &[&i.name, &mb(i.done.min(i.total), i.total), &mb(i.total, i.total)])
}
/// Small downloads with one decimal.
fn mb(bytes: i64, total: i64) -> String { let n = bytes as f64 / MB; if (total as f64) < 10.0 * MB { format!("{:.1}", (n * 10.0).round() / 10.0) } else { n.round().to_string() } }
/// 100 only when nothing runs any more.
fn percent(running: &[Item]) -> i32 {
    if running.is_empty() { return 100; }
    let (done, total) = running.iter().fold((0, 0), |s, i| (s.0 + i.done.min(i.total), s.1 + i.total));
    if total <= 0 { 0 } else { (done * 100 / total).min(99) as i32 }
}

fn tell(running: &[Item], now: f32) {
    let Some(c) = now::client().filter(|_| rpc::can_send() && !now::am_host() && !now::free_play()) else { return };
    if S.told_to.replace((c.HostId(), c.GameId())) != (c.HostId(), c.GameId()) { S.told.set(-1); }
    let (percent, told) = (percent(running), S.told.get());
    // nothing to say when it never began or "done" was said already, and not again for every bit of progress
    if if percent == 100 { told < 0 || told == 100 } else { told >= 0 && (percent - told).abs() < SEND_STEP } { return; }
    if now < S.next_send.get() { return; }
    S.next_send.set(now + SEND_EVERY);
    S.told.set(percent);
    rpc::send_to(c.HostId(), MODULE, |w| { w.Write_Byte(0); w.Write_Byte(percent as u8) });
}
fn receive(r: MessageReader, sender: PlayerControl) {
    if r.ReadByte() != 0 { return; }
    let (percent, client) = (r.ReadByte(), net::client_id(sender));
    if !now::am_host() || client < 0 { return; }
    let mut l = S.others.borrow_mut();
    l.retain(|x| x.0 != client);
    if percent < 100 { l.push((client, percent)); }
}
on_load! { rpc::register(MODULE, receive); }
fn others() -> Option<String> {
    let c = now::client().filter(|_| now::am_host());
    let Some(c) = c else { S.others.borrow_mut().clear(); return None };
    let clients = c.allClients();
    S.others.borrow_mut().retain(|x| clients.iter().any(|c| !c.is_null() && c.Id() == x.0));
    let names: Vec<String> = clients.iter().filter(|c| !c.is_null()).filter_map(|c| {
        let percent = S.others.borrow().iter().find(|x| x.0 == c.Id())?.1;
        let name = now::data(c.Character()).map_or(c.PlayerName(), |d| d.PlayerName());
        Some(trf("uts.downloads.player", &[&if name.is_null() { "?".into() } else { crate::no_tags(&name.to_string()) }, &percent]))
    }).collect();
    if names.is_empty() { return None; }
    let mut list = names[..names.len().min(MAX_NAMES)].join(", ");
    if names.len() > MAX_NAMES { list += " "; list += &trf("uts.settingsfeed.more", &[&(names.len() - MAX_NAMES)]); }
    Some(trf("uts.downloads.others", &[&list]))
}

fn show(text: String, lobby: bool) {
    let mut l = S.line.take().filter(|l| l.root.alive()).unwrap_or_else(build);
    let x = if lobby { mod_sync_ui::lobby_slot(1).x } else { 0.0 }; // the tile of the mod sync comes and goes
    if l.shown != text || l.lobby != lobby || l.x != x {
        ui::set_text(l.label.get(), &text);
        (l.shown, l.lobby, l.x) = (text, lobby, x);
        let (side, width) = if lobby { (0.0, 440.0) } else { (1.0, 1100.0) };
        let need = l.label.GetPreferredValues_String_Single_Single(&l.shown, width, 0.0);
        ui::place(l.plate.gameObject(), [v2(side, 0.0); 3], if lobby { v2(x, 14.0) } else { v2(-24.0, 4.0) }, v2(need.x.min(width) + 22.0, need.y.clamp(24.0, if lobby { 100.0 } else { 24.0 }) + 8.0));
    }
    if !engine::active_self(l.root.get()) { l.root.SetActive(true); }
    *S.line.borrow_mut() = Some(l);
}
fn build() -> Line {
    let root = ui::canvas("UTSDownloadLine", 40, false); // below every panel
    // the plate is dark: the green of the main menu swallows plain text
    let plate = ui::rounded(root, Color::new(0.0, 0.0, 0.0, 0.62), 12);
    let label = ui::label(plate, "", 20.0, Color::WHITE, ui::FILL, Vector2::ZERO, v2(-20.0, -8.0), TextAlignmentOptions::Left);
    label.set_overflowMode(TextOverflowModes::Ellipsis);
    Line { root: Gc::new(root), plate: Gc::new(plate.get()), label: Gc::new(label), shown: String::new(), lobby: false, x: -1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers() {
        let i = |done, total| Item { name: String::new(), done, total };
        assert_eq!((percent(&[]), percent(&[i(5, 0)]), percent(&[i(50, 100), i(400, 300)]), percent(&[i(9, 9)])), (100, 0, 87, 99));
        assert_eq!((mb(1_572_864, 5 << 20), mb(160 << 20, 415 << 20), mb((2 << 20) + (1 << 19), 20 << 20)), ("1.5".into(), "160".into(), "3".into()));
        assert_eq!((short("Unknown's Halloween"), short("tor - Host Tools"), short("Nightfall")), ("Halloween", "Host Tools", "Nightfall"));
    }
}
