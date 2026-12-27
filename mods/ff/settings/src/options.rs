//! All options, of The Other Roles and of every mod. The list lives in .NET: this is a copy of what does not change, made again
//! when an option was added or the language changed. The chosen values come with one call for the whole list.
use ff_base::prelude::*;
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use tor::CustomOption;

#[repr(C)]
#[derive(Clone, Copy)]
struct Fixed { id: i32, kind: Kind, default: i32, header: u32, inverted: u32 }
static FIXED: Rows<Fixed> = Rows::new("rows|TheOtherRoles.CustomOption|options|id,type,defaultSelection,isHeader,invertedParent");
#[repr(C)]
#[derive(Clone, Copy)]
struct Chosen { id: i32, selection: i32 }
static CHOSEN: Rows<Chosen> = Rows::new("rows|TheOtherRoles.CustomOption|options|id,selection");
il2::statics! { struct Count { n: i32 = "TheOtherRoles.CustomOption.options#" } }

/// One option. `opt` is null for a hole in the list (then `kind` is -1).
pub struct One { pub opt: CustomOption, pub id: i32, pub kind: Kind, pub default: i32, pub header: bool, pub inverted: bool, pub parent: Option<usize>, pub children: Vec<usize>, name: OnceCell<String>, clean: OnceCell<String>, heading: OnceCell<String>, values: OnceCell<Rc<Values>>, size: OnceCell<usize>, reacts: OnceCell<bool> }
/// The values an option can have, as the settings list shows them. Options with the same values share one.
#[derive(PartialEq, Eq, Hash)]
pub struct Values {
    pub list: Vec<String>,
    /// Off and On
    pub switch: bool,
    /// A chance: all values are percentages.
    pub rate: bool,
}
pub struct All { pub list: Vec<One>, by_id: HashMap<i32, usize>, epoch: i32, at: f32, pool: RefCell<HashSet<Rc<Values>>> }

static ALL: MainCell<RefCell<Option<Rc<All>>>> = MainCell::new(RefCell::new(None));
/// The list. Names and values are read when they are asked for the first time.
pub fn all() -> Rc<All> { newer_than(f32::NEG_INFINITY) }
/// The same with names not older than this many seconds: other mods translate their options on their own, at any time.
pub fn fresh(seconds: f32) -> Rc<All> { newer_than(engine::real_time() - seconds) }
fn newer_than(t: f32) -> Rc<All> {
    let (n, epoch) = (Count::read().n as usize, loc::epoch());
    if let Some(a) = &*ALL.borrow() { if a.list.len() == n && a.epoch == epoch && a.at >= t { return a.clone(); } }
    let a = Rc::new(All::load(epoch));
    *ALL.borrow_mut() = Some(a.clone());
    a
}
/// The list and the chosen index of each option.
pub fn chosen() -> (Rc<All>, Vec<i32>) { let mut a = all(); let s = a.chosen().unwrap_or_else(|| { *ALL.borrow_mut() = None; a = all(); a.chosen().unwrap_or_else(|| a.list.iter().map(One::selection).collect()) }); (a, s) }

impl All {
    fn load(epoch: i32) -> All {
        let mut fixed = Vec::new();
        FIXED.each(|r| fixed.push(*r));
        let mut list: Vec<One> = CustomOption::options().to_vec().into_iter().zip(fixed).map(|(opt, f)| One {
            id: f.id, kind: if opt.is_null() { Kind(-1) } else { f.kind }, default: f.default, header: f.header != 0, inverted: f.inverted != 0, opt,
            parent: None, children: Vec::new(), name: OnceCell::new(), clean: OnceCell::new(), heading: OnceCell::new(), values: OnceCell::new(), size: OnceCell::new(), reacts: OnceCell::new(),
        }).collect();
        let mut by_id = HashMap::with_capacity(list.len());
        for (i, o) in list.iter().enumerate() { if !o.opt.is_null() { by_id.entry(o.id).or_insert(i); } }
        for i in 0..list.len() {
            if list[i].opt.is_null() { continue; }
            let Some(p) = list[i].opt.parent().some().and_then(|p| by_id.get(&p.id()).copied()).filter(|p| *p != i) else { continue };
            list[i].parent = Some(p);
            list[p].children.push(i);
        }
        All { list, by_id, epoch, at: engine::real_time(), pool: RefCell::default() }
    }
    /// None when the list is no longer the one this copy was made of.
    fn chosen(&self) -> Option<Vec<i32>> {
        let mut v = Vec::with_capacity(self.list.len());
        let mut same = true;
        CHOSEN.each(|r| { same &= self.list.get(v.len()).is_some_and(|o| o.id == r.id); v.push(r.selection); });
        (same && v.len() == self.list.len()).then_some(v)
    }
    pub fn find(&self, id: i32) -> Option<usize> { self.by_id.get(&id).copied() }
    pub fn get(&self, id: i32) -> Option<&One> { self.find(id).map(|i| &self.list[i]) }
    /// Every option that is really there.
    pub fn iter(&self) -> impl Iterator<Item = (usize, &One)> { self.list.iter().enumerate().filter(|(_, o)| !o.opt.is_null()) }
    pub fn values(&self, i: usize) -> &Values {
        self.list[i].values.get_or_init(|| {
            let v = Rc::new(self.list[i].read_values());
            let mut pool = self.pool.borrow_mut();
            if let Some(known) = pool.get(&v) { return known.clone(); }
            pool.insert(v.clone());
            v
        })
    }
    /// As in the menu of The Other Roles: a child hides while its parent is off, an inverted one while it is on.
    pub fn visible(&self, i: usize, chosen: &[i32]) -> bool {
        let mut o = &self.list[i];
        for _ in 0..16 { let Some(p) = o.parent else { break }; if (chosen[p] == 0) != o.inverted { return false; } o = &self.list[p]; }
        true
    }
    /// The option at the top of the chain of parents.
    pub fn root(&self, mut i: usize) -> usize { for _ in 0..16 { match self.list[i].parent { Some(p) => i = p, None => break } } i }
    pub fn value(&self, i: usize, chosen: i32) -> &str { self.values(i).list.get(chosen as usize).map_or("", |s| s) }
}
impl One {
    pub fn selection(&self) -> i32 { if self.opt.is_null() { 0 } else { self.opt.selection() } }
    /// With its colour, and "- " in front of a child.
    pub fn name(&self) -> &str { self.name.get_or_init(|| self.opt.name().to_string()) }
    pub fn heading(&self) -> &str { self.heading.get_or_init(|| self.opt.heading().to_string()) }
    /// In one line, without colours and "- ".
    pub fn clean(&self) -> &str { self.clean.get_or_init(|| clean(self.name())) }
    /// How many values it has.
    pub fn size(&self) -> usize { *self.size.get_or_init(|| self.opt.selections().len()) }
    /// Its mod wants to be told of every message about it (onChange).
    pub fn reacts(&self) -> bool { *self.reacts.get_or_init(|| !self.opt.onChange().is_null()) }
    /// "Preset", which stands for all the others.
    pub fn is_preset(&self) -> bool { self.id == 0 }
    fn read_values(&self) -> Values {
        let all = self.opt.selections();
        let joined = thunk!("call|TorRust.Box|Joined" => Str, &all.0 => &Managed);
        if !joined.is_null() {
            let list: Vec<String> = joined.to_string().split('|').map(str::to_string).collect();
            let switch = is_switch(&list);
            return Values { rate: is_rate(&list), list: if switch { vec![switch_text(false), switch_text(true)] } else { list }, switch };
        }
        // two decimals: the steps of The Other Roles add up to 1.6000003
        Values { list: all.to_vec().iter().map(|v| v.as_float().map_or_else(|| v.show(), number)).collect(), switch: false, rate: false }
    }
}
/// f.ToString("0.##") with a point
pub fn number(v: f32) -> String { let t = format!("{:.2}", v); let t = t.trim_end_matches('0').trim_end_matches('.'); if t == "-0" { "0".into() } else { t.into() } }
/// Two values and the second one is On, in English or in the word the tables have for it. The first one is not asked: Unknown's
/// Collection puts its own translation of "Off" next to an English "On".
fn is_switch(list: &[String]) -> bool { list.len() == 2 && (list[1] == "On" || list[1] == switch_text(true)) }
fn is_rate(list: &[String]) -> bool { list.len() > 1 && list.iter().all(|v| percent(v).is_some()) }
pub fn percent(value: &str) -> Option<i32> { value.strip_suffix('%')?.trim().parse().ok() }
/// Off or On in the player's language.
pub fn switch_text(on: bool) -> String {
    let words = tr_or("tor.optionvalue.toggleOffOn").unwrap_or_default();
    match words.split_once('|').filter(|w| !w.1.contains('|')) { Some((a, b)) => if on { b } else { a }, None => if on { "On" } else { "Off" } }.to_string()
}
pub fn clean(name: &str) -> String { let n = strip_tags(name); n.strip_prefix("- ").unwrap_or(&n).replace('\n', " ").trim().to_string() }
pub fn strip_tags(s: &str) -> String { let mut inside = false; s.chars().filter(|c| match c { '<' => { inside = true; false } '>' => { inside = false; false } _ => !inside }).collect() }

/// `selections[i].ToString()`, as The Other Roles itself writes a value.
pub fn raw_value(o: &CustomOption, i: i32) -> Option<String> {
    let v = o.selections().to_vec().into_iter().nth(usize::try_from(i).ok()?)?;
    if v.is_null() { return None; }
    Some(thunk!("call|System.Object|ToString" => Str, &v => &Managed).to_string())
}

/// Sets many options at once, with a single write of the config file. Nothing is changed when that fails. The rows of an open menu
/// follow, `onChange` runs. Nothing is sent.
pub fn apply(rows: &[(CustomOption, i32)]) {
    use crate::config;
    struct Step<'a> { o: &'a CustomOption, to: i32, entry: Managed, old: (i32, Managed, i32) }
    let section = config::section();
    let steps: Vec<Step> = rows.iter().map(|(o, to)| {
        let old = o.entry();
        let entry = if config::in_section(&old, &section) { old.clone() } else { config::bind(&section, &o.id().to_string(), &Managed::int(o.defaultSelection()), "int") };
        Step { o, to: *to, old: (o.selection(), old, config::int(&entry)), entry }
    }).collect();
    let done = config::saved_once(|| for s in &steps { s.o.set_entry(&s.entry); s.o.set_selection(s.to); config::set_int(&s.entry, s.to); });
    if let Err(e) = done {
        for s in &steps { s.o.set_entry(&s.old.1); s.o.set_selection(s.old.0); let _ = guard(|| config::set_int(&s.entry, s.old.2)); }
        panic!("{e}");
    }
    for (o, to) in rows {
        let after = guard(|| {
            let f = o.onChange();
            if !f.is_null() { thunk!("call|System.Action|Invoke" => (), &f => &Managed); }
            let Some(row) = o.optionBehaviour().live().map(|b| b.obj().cast::<StringOption>()).filter(|b| b.alive()) else { return };
            row.set_Value(*to);
            row.set_oldValue(*to);
            if let Some(t) = row.ValueText().live() { t.set_text(raw_value(o, *to).unwrap_or_default()); }
        });
        if let Err(e) = after { warning!("[Clipboard] {e}"); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers() { for (v, t) in [(1.600_000_3, "1.6"), (20.0, "20"), (0.0, "0"), (2.25, "2.25"), (-0.001, "0"), (100.0, "100")] { assert_eq!(number(v), t); } }
    #[test]
    fn names() {
        assert_eq!(clean("- <color=#FF0000FF>Max Amount\nOf Roles</color> "), "Max Amount Of Roles");
        assert_eq!(strip_tags("a<b>c</b>"), "ac");
    }
    #[test]
    fn rates() {
        let l = |s: &str| s.split('|').map(String::from).collect::<Vec<_>>();
        assert!(is_rate(&l("0%|10%|100%")) && !is_rate(&l("0%")) && !is_rate(&l("0%|Off")) && !is_rate(&l("1|2")));
        assert_eq!((percent("30%"), percent("%"), percent("30")), (Some(30), None, None));
    }
}
