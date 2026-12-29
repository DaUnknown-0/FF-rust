//! Unknown's Cold Case: the Christmas cookies. The box itself (effects, the bag, the menu) is `season::treats`; here is what only the
//! cookies have: names, pictures, switches, the winter effects and the boots of St. Nicholas.
mod winter;

use cc_base::ports::{self, BootGift};
use cc_base::prelude::*;
use season::canvas::Canvas;
use season::treats::{self, Active, Files, Flavor, Fx, Sweet, Treats};
use season::Season;

il2::cfg! {
    ENABLED: bool = ("@cookies|Christmas Cookies", "Enabled", false, "Cookies on the map (host setting, sent to everyone).");
    COUNT: i32 = ("@cookies|Christmas Cookies", "Cookies Per Meeting", 6, "How many cookies the host scatters at the start and after every meeting (1-20).");
    MEETINGS: i32 = ("@cookies|Christmas Cookies", "Round Effects Last Meetings", 1, "Whole-round effects end with this meeting after eating (1-3).");
    RANGE: i32 = ("@cookies|Christmas Cookies", "Pickup Range", 1, "0 short, 1 normal, 2 long.");
    POISON: bool = ("@cookies|Christmas Cookies", "Deadly Cookie", true, "One Burnt Cookie per spawn: whoever eats it dies.");
    BAG: bool = ("@cookies|Christmas Cookies", "Cookie Bag", true, "Players carry up to two cookies and eat them later.");
    TRICK: bool = ("@cookies|Christmas Cookies", "Trick Cookie", true, "Impostors lay one Trick Cookie between two meetings: it always hinders.");
    SHOCK: bool = ("@cookies|Christmas Cookies", "Sugar Shock", true, "The third cookie between two meetings brings a Sugar Crash on top.");
    KINDS_OFF: String = ("@cookies|Christmas Cookies", "Disabled Cookies", "", "Cookie kinds that do not show up, comma separated.");
    EFFECTS_OFF: String = ("@cookies|Christmas Cookies", "Disabled Effects", "", "Effects that are not in the pot, comma separated.");
}
static FILES: Files = Files { enabled: &ENABLED, count: &COUNT, meetings: &MEETINGS, range: &RANGE, poison: &POISON, bag: &BAG, trick: &TRICK, shock: &SHOCK, kinds_off: &KINDS_OFF, effects_off: &EFFECTS_OFF };

const NAMES: [&str; 13] = ["Cinnamon Star", "Vanilla Crescent", "Gingerbread Man", "Speculoos", "Linzer Eye", "Gingerbread Heart", "Fir Tree Cookie", "Coconut Macaroon", "Domino Cube", "Nut Corner", "Checkerboard Cookie", "Candy Cane", "Burnt Cookie"];
/// What the eaten message calls a boot of St. Nicholas, and its two pictures (C# WinterBoots).
const BOOT: u8 = 252;
const BOOT_GIFT: u8 = 200;
const BOOT_ROD: u8 = 201;

pub struct Cookies;
pub static BOX: Treats = Treats::new(&Cookies);

impl Flavor for Cookies {
    fn season(&self) -> &'static Season { &SEASON }
    fn sweet(&self) -> Sweet { Sweet::Cookie }
    fn module(&self) -> &'static season::net::Module { cc_base::module() }
    fn base(&self) -> u8 { 40 }
    fn files(&self) -> &'static Files { &FILES }
    fn kind_names(&self) -> &'static [&'static str; 13] { &NAMES }
    fn color(&self) -> Color { Color::new(0.93, 0.62, 0.27, 1.0) }
    fn tag(&self) -> &'static str { "[ColdCase/Cookies]" }
    // the boots of St. Nicholas give their effects even without cookies
    fn running(&self, on: bool) -> bool { on || ports::boots_wanted() }
    fn eaten(&self, player: u8, _deadly: bool) { cc_base::titles::cookie_eaten(player) }
    fn art(&self) -> &'static str { "cookies.cookie_" }
    fn draw(&self, kind: u8, c: &mut Canvas) { draw(kind, c) }
    fn draw_trick(&self, c: &mut Canvas) { draw_devil(c) }
    fn word(&self, _de: bool) -> &'static str { "Cookie" }
    fn bag_word(&self, de: bool) -> &'static str { if de { "der Dose" } else { "the tin" } }
    fn bag_texts(&self, de: bool) -> (&'static str, &'static str) {
        if de { ("Plätzchendose", "Klick auf ein Plätzchen, um es zu essen.") } else { ("Cookie Tin", "Click a cookie to eat it.") }
    }
    fn slow(&self, player: u8) -> f32 { winter::slow(player) }
    fn avalanche_slow(&self, player: u8) -> bool { winter::avalanche_slow(&BOX, player) }
    fn on_started(&self, t: &'static Treats, p: PlayerControl, a: &Active) { winter::on_start(t, p, *a) }
    // the Naughty List has no time of its own: the Krampus comes
    fn host_side(&self, t: &'static Treats, eater: PlayerControl, fx: Fx) {
        if fx != Fx::NaughtyList { return; }
        let came = ports::krampus_hunts(eater);
        t.info(format!("Naughty List: {}.", if came { format!("the Krampus comes for {}", common::people::name(eater)) } else { "the Krampus is busy, nothing happens".into() }));
    }
    fn on_end(&self, _t: &'static Treats, _p: PlayerControl, a: &Active) { winter::on_end(a) }
    fn tick(&self, t: &'static Treats, meeting: bool, dt: f32) { winter::tick(t, meeting, dt) }
    fn reset(&self, _t: &'static Treats) { winter::clear() }
    fn blocks(&self, t: &'static Treats, eater: PlayerControl, _fx: Fx) -> bool { t.has(eater.PlayerId(), Fx::HotChocolate) }
    fn is_boot(&self, idx: u8) -> bool { idx == BOOT }
    fn boot_eaten(&self, _t: &'static Treats, player: u8, _fx: Fx) { ports::boot_opened(player) }
    fn boot_title(&self, kind: u8) -> &'static str {
        if kind == BOOT_ROD { say("Nikolausstiefel: die Rute", "St. Nicholas Boot: the rod") } else { say("Nikolausstiefel: ein Geschenk", "St. Nicholas Boot: a gift") }
    }
    fn boot_picture(&self, kind: u8) -> Option<Sprite> { Some(ports::boot_picture(kind == BOOT_ROD)).filter(|s| s.alive()) }
}

/// The drawn pictures, for as long as the package is not there (C# CookieFx.Draw).
fn draw(kind: u8, c: &mut Canvas) {
    let poison = kind == 12;
    let h = (kind as f32 * 0.071) % 1.0;
    let dough = if poison { Color::new(0.13, 0.11, 0.11, 1.0) } else { hsv(0.06 + 0.05 * h, 0.55, 0.85 - 0.2 * h) };
    let chip = if poison { Color::new(0.3, 0.26, 0.26, 1.0) } else { Color::new(0.36, 0.2, 0.1, 1.0) };
    c.disc(32.0, 32.0, 22.0, dough);
    c.ellipse(25.0, 39.0, 6.0, 4.0, Color::new(1.0, 1.0, 1.0, 0.25));
    for i in 0..6 {
        let a = i as f32 * 1.05 + kind as f32 * 0.7;
        let r = if i % 2 == 0 { 12.0 } else { 6.0 };
        c.disc(32.0 + a.cos() * r, 32.0 + a.sin() * r, 2.6, chip);
    }
}
fn hsv(h: f32, s: f32, v: f32) -> Color {
    let f = |n: f32| { let k = (n + h * 6.0) % 6.0; v - v * s * k.min(4.0 - k).clamp(0.0, 1.0) };
    Color::new(f(5.0), f(3.0), f(1.0), 1.0)
}
/// The picture of the TRICK button: a gingerbread devil.
fn draw_devil(c: &mut Canvas) {
    let col = |r: f32, g: f32, b: f32| Color::new(r, g, b, 1.0);
    let horn = col(0.18, 0.03, 0.08);
    c.tri(30.0, 92.0, 40.0, 124.0, 56.0, 100.0, horn);
    c.tri(98.0, 92.0, 88.0, 124.0, 72.0, 100.0, horn);
    c.disc(64.0, 62.0, 44.0, col(0.5, 0.22, 0.12));
    c.ellipse(46.0, 80.0, 13.0, 8.0, Color::new(1.0, 1.0, 1.0, 0.18));
    c.disc(48.0, 70.0, 7.0, col(0.95, 0.2, 0.2));
    c.disc(80.0, 70.0, 7.0, col(0.95, 0.2, 0.2));
    for i in 0..6 {
        let x = 40.0 + i as f32 * 8.0;
        c.line(x, 44.0 + (i % 2) as f32 * 6.0, x + 8.0, 44.0 + ((i + 1) % 2) as f32 * 6.0, 4.0, col(0.98, 0.95, 0.9));
    }
}

fn cookies_on() -> bool { BOX.on() }
fn set_cookies(on: bool) { BOX.set_enabled(on) }
fn cookies_running() -> bool { BOX.running() }
fn poisoned(player: u8) -> bool { BOX.poisoned(player) }
/// The boot is eaten like a cookie that lies nowhere.
fn boot_gift(p: PlayerControl, gift: BootGift) {
    let (fx, kind) = match gift {
        BootGift::CinnamonStick => (Fx::CinnamonStick, BOOT_GIFT),
        BootGift::PeekAPop => (Fx::PeekAPop, BOOT_GIFT),
        BootGift::Rod => (Fx::ExtraChore, BOOT_ROD),
    };
    BOX.host_hand(p, BOOT, fx, kind);
}
fn may_throw(p: PlayerControl) -> bool { winter::may_throw(p) }
fn use_ball(player: u8) -> bool { winter::use_ball(player) }
fn ball_hit(p: PlayerControl) { winter::ball_hit(p) }
cc_base::provide! {
    cookies_on = cookies_on; set_cookies = set_cookies; cookies_running = cookies_running; poisoned = poisoned; boot_gift = boot_gift;
    may_throw = may_throw; use_ball = use_ball; ball_hit = ball_hit;
}

pub fn start() {
    winter::open();
    treats::open(&BOX);
}
