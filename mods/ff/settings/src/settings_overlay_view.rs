//! The settings list of F1 and of the lobby in a readable form: roles in their own colours, values in a column, roles at 0% in one line, and
//! a page that is too long in parts (6a, 6b). It takes the place of the text that The Other Roles would build.
use crate::options::{self, All, One};
use crate::settings_restore_ui::CHANGED;
use crate::{owners, settings_change_marks as marks};
use ff_base::prelude::*;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;
use tor::{CustomGamemodes, GameOptionsDataPatch, TORMapOptions, TheOtherRolesPlugin as Tor};

il2::cfg! {
    ENABLED: bool = ("SettingsOverlay", "Enabled", true, "Re-render the F1 settings overlay and the lobby settings list: roles and modifiers in their own colour, values in a column, roles at 0% collapsed into one line. Off restores The Other Roles' original text.");
    TAGS: bool = ("SettingsOverlay", "ShowModTags", true, "Mark roles that come from a sibling mod with a short tag ([UC], [FF], [Chance]).");
    SHADES: bool = ("SettingsOverlay", "ImpostorShades", true, "Give impostor roles alternating shades of red. They all share one colour in code, so without this the whole impostor page is a single tone. Display only.");
    ALIGN: bool = ("SettingsOverlay", "AlignValues", true, "Right-align the values in their own column. Turn this off if the values overlap the names on your resolution or font.");
    ZERO: String = ("SettingsOverlay", "ZeroChanceRoles", "collapse", "What to do with roles at 0%: 'collapse' lists them in one dimmed line, 'list' keeps one line each (dimmed), 'hide' drops them entirely.");
    SPLIT: bool = ("SettingsOverlay", "SplitPages", true, "Split an F1 overlay page that no longer fits into its four columns into parts (6a, 6b, ...). TAB shows the next part first, a page number jumps to the first part. A role is never split from its own options. The lobby list is never split.");
    COLUMNS: i32 = ("SettingsOverlay", "SplitColumns", 4, "How many overlay columns one part may use before the page is split. 4 is the full overlay (TOR has exactly four); lower values split earlier, for small screens or for testing.") in "1;4";
}

const NUMBER: Color = Color::rgb(0.86, 0.89, 0.92);
const ON: Color = Color::rgb(0.43, 0.85, 0.54);
const DIM: Color = Color::rgb(0.53, 0.55, 0.58);
/// The Other Roles' own
const SECTION: Color = Color::rgb(0.8, 0.8, 0.0);
const NEUTRAL_INK: Color = Color::rgb(0.85, 0.87, 0.90);
const REDS: [Color; 2] = [Color::rgb(1.0, 0.28, 0.26), Color::rgb(0.76, 0.16, 0.18)];
const LONGEST_OFF: usize = 42;
/// Where the column of the values starts at the latest, in letters.
const WIDEST_NAME: usize = 26;

// options with a meaning of their own
const CREW: (i32, i32) = (300, 301);
const NEUTRAL: (i32, i32) = (302, 303);
const IMPOSTOR: (i32, i32) = (304, 305);
const MODIFIER: (i32, i32) = (306, 307);
const FILL: i32 = 308;
const DEPUTY: i32 = 103;
const SIDEKICK: i32 = 224;
const PROSECUTOR: i32 = 358;
const LOVERS: i32 = 1040;
const EVIL_LOVER: i32 = 1041;

/// `split`: the page that was drawn last and its number of parts. `before`: page and open list at the start of the game's key handling.
struct State { sub: Cell<i32>, drawn: Cell<f32>, split: Cell<(i32, i32)>, before: Cell<(i32, bool)>, last: RefCell<Option<Last>> }
static S: MainCell<State> = MainCell::new(State { sub: Cell::new(0), drawn: Cell::new(f32::NEG_INFINITY), split: Cell::new((-1, 1)), before: Cell::new((0, false)), last: RefCell::new(None) });
/// The Other Roles asks for the text all the time, it rarely changes.
struct Last { key: Key, text: Gc<Str>, parts: i32 }
struct Key { all: Rc<All>, chosen: Vec<i32>, rest: [i32; 8] }
provide! { overlay_open = overlay_open; overlay_sub_page = || S.sub.get(); }
pub fn overlay_open() -> bool { engine::real_time() - S.drawn.get() < 0.6 }
pub fn game_mode() -> CustomGamemodes { TORMapOptions::gameMode() }
/// " [UC]"
pub fn mod_tag(id: i32) -> String { if TAGS.get() { owners::tag(id) } else { String::new() } }

patch_tor! { pub BUILD = GameOptionsDataPatch::M_buildAllOptions, (vanilla: Str, wide: bool) -> (text: Str); when { crate::ready() } prefix {
    let page = Tor::optionsPage();
    if wide { S.drawn.set(engine::real_time()); S.split.set((page, 1)); }
    let mode = game_mode();
    // page 0 are the settings of the game
    if !ENABLED.get() || !matches!(mode, CustomGamemodes::Classic | CustomGamemodes::Guesser) || !(1..=6).contains(&page) { return Run; }
    let (s, parts) = page_text(page, mode, wide);
    if wide { S.split.set((page, parts)); }
    thunk!("sset|TheOtherRoles.GameOptionsDataPatch|maxPage" => (), 7 => i32);
    text = s;
    Skip
} }
fn page_text(page: i32, mode: CustomGamemodes, wide: bool) -> (Str, i32) {
    options::fresh(2.0);
    let (all, chosen) = options::chosen();
    let any = marks::any_changed();
    let players = PlayerControl::AllPlayerControls().len() as i32;
    let rest = [page, mode.0, wide as i32, S.sub.get(), impostors(), players, any as i32, marks::serial() as i32];
    if let Some(l) = &*S.last.borrow() { if Rc::ptr_eq(&l.key.all, &all) && l.key.rest == rest && l.key.chosen == chosen { return (l.text.get(), l.parts); } }
    let (mut text, parts) = View { all: &all, chosen: &chosen, impostors: rest[4], players }.page(page, mode, wide);
    if any { text.push_str("\n\n"); text.push_str(&cs(CHANGED, &tr("uts.changemarks.legend"))); }
    let text = Str::new(&text);
    *S.last.borrow_mut() = Some(Last { key: Key { all, chosen, rest }, text: Gc::new(text), parts });
    (text, parts)
}
/// -1: unknown
fn impostors() -> i32 { guard(|| { let o = GameOptionsManager::Instance().currentGameOptions(); if o.is_null() { -1 } else { o.NumImpostors() } }).unwrap_or(-1) }

// TAB shows the next part of a page before the next page, the number of a page its first part.
patch! { KEYS = KeyboardJoystick::M_Update, (this: KeyboardJoystick);
    prefix @FIRST { let open = overlay_open(); S.before.set((if open || S.sub.get() != 0 { Tor::optionsPage() } else { 0 }, open)); Run }
    postfix @LAST {
        let ((page, open), sub) = (S.before.get(), S.sub.get());
        if sub == 0 && !open { return; }
        if Tor::optionsPage() != page {
            let (split, parts) = S.split.get();
            if open && split == page && sub + 1 < parts && Input::GetKeyDown(KeyCode::Tab) { Tor::set_optionsPage(page); S.sub.set(sub + 1); } else { S.sub.set(0); }
        } else if sub != 0 && (0..9).contains(&page) && (Input::GetKeyDown(KeyCode(KeyCode::Alpha1.0 + page)) || Input::GetKeyDown(KeyCode(KeyCode::Keypad1.0 + page))) { S.sub.set(0); }
    }
}
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { snapshot_colors(); owners::resolve(); } }

// ---------------------------------------------------------------------------------------------- the lines of a page

/// `len`: letters up to the value. No value: no column.
struct Line { indent: usize, name: String, value: Option<String>, len: usize }
type Block = Vec<Line>;
fn line(indent: usize, name: &str, color: Color, suffix: &str, value: Option<(String, Color)>, suffix_len: usize) -> Line {
    Line { indent, name: cs(color, name) + suffix, value: value.map(|(v, c)| cs(c, &v)), len: indent * 2 + letters(name) + suffix_len }
}
fn letters(s: &str) -> usize { s.chars().count() }
struct View<'a> { all: &'a All, chosen: &'a [i32], impostors: i32, players: i32 }
/// Some options of the list, for the children that stand below them.
struct Pool { list: Vec<usize>, has: Vec<bool> }

impl View<'_> {
    fn page(&self, page: i32, mode: CustomGamemodes, wide: bool) -> (String, i32) {
        let (title, color, mut blocks) = match page {
            1 => ("tor.tab.torSettings", SECTION, self.general(mode)),
            2 => ("tor.page.roleModifierRates", SECTION, self.rates()),
            3 => ("tor.tab.impostorRoles", faction(Kind::Impostor), self.roles(Kind::Impostor)),
            4 => ("tor.tab.neutralRoles", faction(Kind::Neutral), self.roles(Kind::Neutral)),
            5 => ("tor.tab.crewmateRoles", faction(Kind::Crewmate), self.roles(Kind::Crewmate)),
            _ => ("tor.tab.modifiers", faction(Kind::Modifier), self.roles(Kind::Modifier)),
        };
        let (mut parts, mut part) = (1, 0);
        if wide && SPLIT.get() {
            let sizes: Vec<usize> = blocks.iter().map(Vec::len).collect();
            let ranges = split(&sizes, COLUMNS.get().clamp(1, 4) as usize);
            parts = ranges.len();
            if parts > 1 {
                if S.sub.get() >= parts as i32 { S.sub.set(parts as i32 - 1); }
                part = S.sub.get().max(0) as usize;
                blocks = blocks.drain(ranges[part].clone()).collect();
            }
        }
        let title = heading(title);
        let tag = if parts > 1 { format!("{}{}", page + 1, (b'a' + part.min(25) as u8) as char) } else { (page + 1).to_string() };
        let headline = if parts > 1 { format!("{title} ({}/{parts})", part + 1) } else { title };
        let of = format!("  {tag}/7");
        blocks.insert(0, vec![line(0, &headline, color, &cs(DIM, &of), None, of.len())]);
        let footer = if part + 1 < parts { trf("uts.overlay.footer_part", &[&format!("{}/{parts}", part + 2), &format!("{tag}/7")]) } else { trf("tor.hud.pageNavHint", &[&tag, &7]) };
        blocks.push(vec![line(0, &footer, DIM, "", None, 0)]);
        (emit(&blocks, wide && ALIGN.get()), parts as i32)
    }
    fn pool(&self, take: impl Fn(&One) -> bool) -> Pool {
        let mut p = Pool { list: Vec::new(), has: vec![false; self.all.list.len()] };
        for (i, o) in self.all.iter() { if take(o) { p.list.push(i); p.has[i] = true; } }
        // The Other Roles puts the options of the Guesser mode last
        p.list.sort_by_key(|i| self.all.list[*i].kind == Kind::Guesser);
        p
    }
    fn general(&self, mode: CustomGamemodes) -> Vec<Block> {
        let guesser = mode == CustomGamemodes::Guesser;
        let pool = self.pool(|o| o.id != FILL && (o.kind == Kind::General || (guesser && o.kind == Kind::Guesser)) && !(guesser && (310..=318).contains(&o.id)));
        let mut blocks = Vec::new();
        for &i in &pool.list {
            let o = &self.all.list[i];
            // the upper limits stand in the line of the lower ones
            if o.parent.is_some() || [CREW, NEUTRAL, IMPOSTOR, MODIFIER].iter().any(|r| r.1 == o.id) { continue; }
            let range = match o.id {
                id if id == CREW.0 => Some(("Crewmate Roles", self.crew())),
                id if id == NEUTRAL.0 => Some(("Neutral Roles", self.range(NEUTRAL, -1))),
                id if id == IMPOSTOR.0 => Some(("Impostor Roles", self.range(IMPOSTOR, self.impostors))),
                id if id == MODIFIER.0 => Some(("Modifiers", self.range(MODIFIER, -1))),
                _ => None,
            };
            if let Some((name, value)) = range { blocks.push(vec![line(0, name, SECTION, "", Some((value, NUMBER)), 0)]); continue; }
            let c = color_of(o, NEUTRAL_INK);
            let mut b = vec![line(0, o.clean(), c, &dim_tag(o), Some(self.shown(i)), 0)];
            self.children(&mut b, i, &pool, softer(c), o.clean(), 1);
            blocks.push(b);
        }
        blocks
    }
    fn rates(&self) -> Vec<Block> {
        let mut blocks = Vec::new();
        for (kind, title, count) in [(Kind::Impostor, "IMPOSTOR", self.range(IMPOSTOR, self.impostors)), (Kind::Neutral, "NEUTRAL", self.range(NEUTRAL, -1)), (Kind::Crewmate, "CREWMATE", self.crew()), (Kind::Modifier, "MODIFIER", self.range(MODIFIER, -1))] {
            let (active, off) = self.sorted(kind);
            if active.is_empty() && off.is_empty() { continue; }
            let mut b = vec![line(0, title, SECTION, "", Some((count, DIM)), 0)];
            let mut shade = 0;
            for i in active {
                let o = &self.all.list[i];
                let c = role_color(o, &mut shade);
                let extra = self.extra(i);
                let suffix = dim_tag(o) + &if extra.is_empty() { String::new() } else { cs(DIM, &extra) };
                b.push(line(1, o.clean(), c, &suffix, Some(self.shown(i)), letters(&mod_tag(o.id)) + extra.len()));
                // roles that come with this one but have a chance of their own
                for &s in &o.children {
                    let sub = &self.all.list[s];
                    if [DEPUTY, SIDEKICK, PROSECUTOR].contains(&sub.id) && self.all.visible(s, self.chosen) { b.push(line(2, sub.clean(), softer(c), "", Some(self.shown(s)), 0)); }
                }
            }
            self.off(&mut b, &off, 1);
            blocks.push(b);
        }
        blocks
    }
    fn roles(&self, kind: Kind) -> Vec<Block> {
        let pool = self.pool(|o| o.kind == kind);
        let (active, off) = self.sorted(kind);
        let mut shade = 0;
        let mut blocks: Vec<Block> = active.into_iter().map(|i| {
            let o = &self.all.list[i];
            let c = role_color(o, &mut shade);
            let mut b = vec![line(0, o.clean(), c, &dim_tag(o), Some(self.shown(i)), letters(&mod_tag(o.id)))];
            self.children(&mut b, i, &pool, softer(c), o.clean(), 1);
            b
        }).collect();
        let mut tail = Vec::new();
        self.off(&mut tail, &off, 0);
        if !tail.is_empty() { blocks.push(tail); }
        blocks
    }
    fn children(&self, b: &mut Block, of: usize, pool: &Pool, color: Color, role: &str, indent: usize) {
        let mut list: Vec<usize> = self.all.list[of].children.iter().copied().filter(|c| pool.has[*c]).collect();
        list.sort_by_key(|i| self.all.list[*i].kind == Kind::Guesser);
        for i in list {
            if !self.all.visible(i, self.chosen) { continue; }
            b.push(line(indent, without_role(self.all.list[i].clean(), role), color, "", Some(self.shown(i)), 0));
            self.children(b, i, pool, color, role, indent + 1);
        }
    }
    /// The roles of a kind: the highest chance first, what has no chance before that. And those at 0%.
    fn sorted(&self, kind: Kind) -> (Vec<usize>, Vec<usize>) {
        let rate = |i: usize| if self.all.values(i).rate { options::percent(self.value(i)).unwrap_or(-1) } else { i32::MAX };
        let (off, mut on): (Vec<_>, Vec<_>) = self.all.iter().filter(|(_, o)| o.kind == kind && o.parent.is_none()).map(|(i, _)| i).partition(|i| rate(*i) == 0);
        on.sort_by_key(|i| std::cmp::Reverse(rate(*i)));
        (on, off)
    }
    fn off(&self, b: &mut Block, off: &[usize], indent: usize) {
        if off.is_empty() { return; }
        let role = |i: &usize| &self.all.list[*i];
        match ZERO.get().as_str() {
            "hide" => {}
            "list" => b.extend(off.iter().map(|i| line(indent, role(i).clean(), DIM, &dim_tag(role(i)), Some((self.value(*i).to_string(), DIM)), letters(&mod_tag(role(i).id))))),
            _ => {
                let names: Vec<String> = off.iter().map(|i| role(i).clean().to_string() + &mod_tag(role(i).id)).collect();
                b.extend(wrap(&(options::switch_text(false) + ": "), &names).iter().map(|t| line(indent, t, DIM, "", None, 0)));
            }
        }
    }
    fn value(&self, i: usize) -> &str { self.all.value(i, self.chosen[i]) }
    fn shown(&self, i: usize) -> (String, Color) {
        let v = self.value(i);
        if marks::changed(self.all.list[i].id, self.chosen[i]) { return (format!("{v}*"), CHANGED); }
        let on = if self.all.values(i).switch { self.chosen[i] == 1 } else { v != "Off" && v != "0%" };
        (v.to_string(), if !on { DIM } else if self.all.values(i).switch { ON } else { NUMBER })
    }
    fn of(&self, id: i32) -> i32 { self.all.find(id).map_or(0, |i| self.chosen[i]) }
    /// Behind the name of a modifier: how many of it there are.
    fn extra(&self, i: usize) -> String {
        let o = &self.all.list[i];
        if o.kind != Kind::Modifier || self.chosen[i] == 0 { return String::new(); }
        if o.id == LOVERS { return format!(" (1 Evil: {}%)", self.of(EVIL_LOVER) * 10); }
        let known = QUANTITY.borrow();
        let mut q = o.children.iter().filter(|c| { let c = &self.all.list[**c]; known.contains(&c.id) || c.name().contains("Quantity") });
        match (q.next(), q.next()) { (Some(c), None) => format!(" ({})", self.chosen[*c] + 1), _ => String::new() }
    }
    fn range(&self, (min, max): (i32, i32), cap: i32) -> String { let max = self.of(max); range(self.of(min), if cap >= 0 { max.min(cap) } else { max }) }
    fn crew(&self) -> String {
        if self.of(FILL) == 0 { return range(self.of(CREW.0), self.of(CREW.1)); }
        let crew = self.players - self.impostors.max(0);
        let most = self.of(NEUTRAL.1);
        format!("Fill: {}", range((crew - most).max(0), (crew - self.of(NEUTRAL.0).min(most)).max(0)))
    }
}
fn range(min: i32, max: i32) -> String { if min >= max { max.to_string() } else { format!("{min} - {max}") } }
fn dim_tag(o: &One) -> String { let t = mod_tag(o.id); if t.is_empty() { t } else { cs(DIM, &t) } }
/// The titles of the pages are written "Page 3: Rates" in the tables.
fn heading(key: &str) -> String {
    let t = tr(key);
    let t = if key.starts_with("tor.page.") { t.split_once([':', '：']).map_or(t.as_str(), |x| x.1) } else { &t };
    t.trim().to_uppercase()
}
/// "Sheriff Cooldown" below "Sheriff" is "Cooldown".
fn without_role<'a>(name: &'a str, role: &str) -> &'a str {
    if role.is_empty() { return name; }
    match name.strip_prefix(role).and_then(|r| r.strip_prefix(' ')).map(str::trim) { Some(r) if !r.is_empty() => r, _ => name }
}
/// The names one after another in lines of a readable length. The text does not wrap by itself.
fn wrap(label: &str, names: &[String]) -> Vec<String> {
    let (mut lines, mut now, mut empty) = (Vec::new(), label.to_string(), true);
    for (n, name) in names.iter().enumerate() {
        let comma = if n + 1 < names.len() { "," } else { "" };
        if !empty && letters(&now) + 1 + letters(name) + comma.len() > LONGEST_OFF { lines.push(std::mem::replace(&mut now, "     ".into())); empty = true; }
        if !empty { now.push(' '); }
        now += name;
        now += comma;
        empty = false;
    }
    lines.push(now);
    lines
}

// ---------------------------------------------------------------------------------------------- columns

/// How The Other Roles spreads the blocks over its columns, for blocks of these numbers of lines: the column of each, and how many.
fn columns(sizes: impl Iterator<Item = usize>) -> (Vec<usize>, usize) {
    let (mut col, mut lines) = (0, 0);
    let of = sizes.map(|s| {
        let n = s.saturating_sub(1);
        if n + lines < 43 { lines += n + 2; } else { col += 1; lines = n + 4; }
        col
    }).collect();
    (of, col + 1)
}
/// With the title above and the hint below.
fn fits(sizes: &[usize], most: usize) -> bool { columns([1].iter().chain(sizes).chain(&[1]).copied()).1 <= most }
/// The parts of a page. No block is torn apart. As few parts as possible, then about the same length.
fn split(sizes: &[usize], most: usize) -> Vec<Range<usize>> {
    let n = sizes.len();
    let whole = || std::iter::once(0..n).collect::<Vec<_>>();
    if n == 0 || fits(sizes, most) { return whole(); }
    let (mut few, mut from) = (Vec::new(), 0);
    for i in 0..n { if i > from && !fits(&sizes[from..=i], most) { few.push(from..i); from = i; } }
    few.push(from..n);
    let k = few.len();
    if k == 1 { return few; }
    let total: usize = sizes.iter().map(|s| s + 1).sum();
    let (mut even, mut from, mut done) = (Vec::new(), 0, 0);
    for (i, s) in sizes.iter().enumerate() {
        let size = s + 1;
        let target = total * (even.len() + 1) / k;
        if i > from && even.len() < k - 1 && done + size > target && (done + size - target) as i32 > target as i32 - done as i32 { even.push(from..i); from = i; }
        done += size;
    }
    even.push(from..n);
    if even.len() == k && even.iter().all(|r| fits(&sizes[r.clone()], most)) { even } else { few }
}
fn emit(blocks: &[Block], align: bool) -> String {
    let (of, n) = columns(blocks.iter().map(Vec::len));
    // four columns are too narrow for a column of values
    let align = align && n < 4;
    let mut width = vec![0; n];
    for (b, c) in blocks.iter().zip(&of) { for l in b { if l.value.is_some() { width[*c] = l.len.max(width[*c]); } } }
    let mut s = String::with_capacity(8192);
    for (b, c) in blocks.iter().zip(&of) {
        let width = width[*c].min(WIDEST_NAME);
        for l in b {
            for _ in 0..l.indent { s.push_str("  "); }
            s.push_str(&l.name);
            if let Some(v) = &l.value {
                if align && l.len <= width { s.push_str(&format!("<pos={}em>", options::number(width as f32 * 0.55 + 0.8))); } else { s.push_str(&cs(DIM, ":")); s.push(' '); }
                s.push_str(v);
            }
            s.push('\n');
        }
        // the empty line is where The Other Roles may start a new column
        s.push('\n');
    }
    s
}

// ---------------------------------------------------------------------------------------------- colours

/// The colours that the names had before they were translated, and which options are a "... Quantity" in English.
static COLORS: MainCell<RefCell<Option<HashMap<i32, Color>>>> = MainCell::new(RefCell::new(None));
static QUANTITY: MainCell<RefCell<Vec<i32>>> = MainCell::new(RefCell::new(Vec::new()));
pub fn snapshot_colors() {
    let all = options::fresh(0.0);
    let mut colors = COLORS.borrow_mut();
    let colors = colors.get_or_insert_default();
    let mut quantity: HashSet<i32> = QUANTITY.take().into_iter().collect();
    for (_, o) in all.iter() {
        let name = o.name();
        if name.contains("Quantity") { quantity.insert(o.id); }
        if let Some(c) = tag_color(name) { colors.entry(o.id).or_insert(c); }
    }
    *QUANTITY.borrow_mut() = quantity.into_iter().collect();
}
fn color_of(o: &One, other: Color) -> Color {
    let known = tag_color(o.name()).or_else(|| COLORS.borrow().as_ref().and_then(|c| c.get(&o.id).copied()));
    if let Some(c) = known { return c; }
    // other mods can name the colours of their options here
    let shared = host::data("UTS.OptionColors");
    if !shared.is("System.Collections.Generic.Dictionary{string,string}") { return other; }
    let look = |key: &str| {
        let key = Str::new(key);
        if !thunk!("call|System.Collections.Generic.Dictionary{string,string}|ContainsKey" => bool, &shared => &Managed, key => Str) { return None; }
        parse_hex(&thunk!("call|System.Collections.Generic.Dictionary{string,string}|get_Item" => Str, &shared => &Managed, key => Str).to_string())
    };
    look(&format!("id:{}", o.id)).or_else(|| look(o.clean())).unwrap_or(other)
}
/// All roles of the impostors share one red: two shades in turn keep them apart.
fn role_color(o: &One, shade: &mut usize) -> Color {
    let (c, red) = (color_of(o, faction(o.kind)), Palette::ImpostorRed());
    let near = |a: f32, b: f32| (a - b).abs() < 0.02;
    if !(SHADES.get() && near(c.r, red.r) && near(c.g, red.g) && near(c.b, red.b)) { return c; }
    *shade += 1;
    REDS[(*shade - 1) % REDS.len()]
}
fn faction(k: Kind) -> Color {
    match k { Kind::Impostor => Palette::ImpostorRed(), Kind::Neutral => Color::rgb(0.70, 0.72, 0.76), Kind::Crewmate => Color::rgb(0.55, 0.78, 1.00), Kind::Modifier => Color::rgb(0.78, 0.72, 0.95), _ => NEUTRAL_INK }
}
fn softer(c: Color) -> Color { c.lerp(Color::rgb(0.55, 0.57, 0.60), 0.45) }
fn cs(c: Color, text: &str) -> String {
    let b = |v: f32| (v * 255.0).round_ties_even().clamp(0.0, 255.0) as u8;
    format!("<color=#{:02X}{:02X}{:02X}{:02X}>{text}</color>", b(c.r), b(c.g), b(c.b), b(c.a))
}
/// The first colour in a name.
fn tag_color(name: &str) -> Option<Color> {
    const TAG: &[u8] = b"<color=#";
    let at = name.as_bytes().windows(TAG.len()).position(|w| w.eq_ignore_ascii_case(TAG))? + TAG.len();
    parse_hex(name[at..].split_once('>')?.0)
}
fn parse_hex(hex: &str) -> Option<Color> {
    let h = hex.trim_start_matches('#');
    if !matches!(h.len(), 6 | 8) || !h.is_ascii() { return None; }
    let b = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok().map(|v| v as f32 / 255.0);
    Some(Color::rgb(b(0)?, b(2)?, b(4)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spread() {
        assert_eq!(columns([1, 30, 20, 1].into_iter()), (vec![0, 0, 1, 1], 2));
        // 0 + 2, 40 + 2 = 42 still fits, the next block does not
        assert_eq!(columns([1, 41, 1].into_iter()), (vec![0, 0, 1], 2));
    }
    #[test]
    fn parts() {
        assert_eq!(split(&[], 4), [0..0]);
        assert_eq!(split(&[10, 10], 1), [0..2]);
        for (sizes, most) in [(vec![12; 20], 4), (vec![5; 40], 1), (vec![60, 3, 3, 60], 1), (vec![7, 30, 2, 2, 41, 9, 9, 20, 1, 1, 33], 2)] {
            let parts = split(&sizes, most);
            assert!(parts.len() > 1 && parts[0].start == 0 && parts.last().unwrap().end == sizes.len());
            assert!(parts.windows(2).all(|w| w[0].end == w[1].start) && parts.iter().all(|p| p.len() == 1 || fits(&sizes[p.clone()], most)), "{sizes:?} {parts:?}");
        }
        // two halves instead of a full page and a rest
        let p = split(&[12; 20], 4);
        assert!(p.iter().all(|r| r.len().abs_diff(20 / p.len()) <= 1), "{p:?}");
    }
    #[test]
    fn colors() {
        assert_eq!(cs(Color::rgb(1.0, 0.5, 0.0), "x"), "<color=#FF8000FF>x</color>");
        assert_eq!(tag_color("- <COLOR=#ff0000FF>Max</color>"), Some(Color::RED));
        for bad in ["Max", "<color=#ff>x", "<color=#ff0000", "<color=#gg0000>x"] { assert!(tag_color(bad).is_none(), "{bad}"); }
    }
    #[test]
    fn names() {
        assert_eq!((without_role("Sheriff Cooldown", "Sheriff"), without_role("Sheriffs", "Sheriff"), without_role("Sheriff", "Sheriff"), without_role("A b", "")), ("Cooldown", "Sheriffs", "Sheriff", "A b"));
        let l: Vec<String> = ["Trickster", "Cleaner", "Warlock", "Bounty Hunter", "Witch"].map(String::from).to_vec();
        assert_eq!(wrap("Off: ", &l), ["Off: Trickster, Cleaner, Warlock,", "     Bounty Hunter, Witch"]);
        assert_eq!((range(3, 2), range(1, 4)), ("2".to_string(), "1 - 4".to_string()));
    }
}
