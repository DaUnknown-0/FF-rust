//! The Other Roles makes all its hats at the first question for any hat, which freezes the game for seconds. Here they are made one
//! after another once the login is through: spread over six seconds, at most 4 ms per frame. A hat the game asks for before its
//! turn is made at once, and an open hat tab fills up. The packages always stand in the same order in the wardrobe.
use ff_base::prelude::*;
use std::collections::{HashMap, HashSet};
use std::time::Instant;
use tor::{CustomHat, CustomHatManager, HatManagerPatches};

struct Waiting { id: String, hat: CustomHat, retry: f32 }
/// `made` counts the batches that came into the catalogue, `shown` is its value when the hat tab was built.
struct State { waiting: RefCell<Vec<Waiting>>, order: RefCell<Option<HashMap<String, i32>>>, packages: RefCell<Option<HashMap<String, String>>>, busy: Cell<bool>, started: Cell<bool>, made: Cell<u32>, shown: Cell<u32>, built: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { waiting: RefCell::new(Vec::new()), order: RefCell::new(None), packages: RefCell::new(None), busy: Cell::new(false), started: Cell::new(false), made: Cell::new(0), shown: Cell::new(0), built: Cell::new(0.0) });
const SPREAD: f32 = 6.0;

pub fn loading() -> bool { CustomHatManager::UnregisteredHats().len() > 0 }
patch_tor! { ALL_AT_ONCE = HatManagerPatches::M_GetHatByIdPrefix, (manager: HatManager); prefix { Skip } }

/// Takes over what stands in the list of The Other Roles. Every fetch of its list appends all hats unchecked, so names that are
/// there twice or already made are thrown out. Returns how many hats still wait.
fn take_over() -> usize {
    let list = CustomHatManager::UnregisteredHats();
    if list.len() == S.waiting.borrow().len() { return list.len(); }
    let made: HashSet<String> = CustomHatManager::ViewDataCache().to_vec().into_iter().map(|(n, _)| n.to_string()).collect();
    let retry: HashMap<String, f32> = S.waiting.take().into_iter().map(|w| (w.id, w.retry)).collect();
    let (mut seen, mut waiting, mut dropped) = (HashSet::new(), Vec::new(), 0);
    for hat in list.to_vec() {
        let name = if hat.is_null() { String::new() } else { hat.Name().to_string() };
        if name.is_empty() || made.contains(&name) || !seen.insert(name.clone()) { list.remove(&hat); dropped += 1; continue; }
        let id = id_of(&name);
        waiting.push(Waiting { retry: retry.get(&id).copied().unwrap_or(0.0), id, hat });
    }
    if dropped > 0 { info!("[StartupHats] {dropped} duplicate hat(s) dropped before registration"); }
    let mut order = S.order.borrow_mut();
    let order = order.get_or_insert_default();
    for w in &waiting { let n = order.len() as i32; order.entry(w.id.clone()).or_insert(n); }
    let n = waiting.len();
    *S.waiting.borrow_mut() = waiting;
    n
}
/// As in CreateHatBehaviour
fn id_of(name: &str) -> String { format!("hat_{}", name.replace(' ', "_")) }
/// Makes waiting hat `i`. When its files are not there yet it waits for another second.
fn make(i: usize) -> Option<HatData> {
    let hat = S.waiting.borrow()[i].hat.clone();
    S.busy.set(true);
    let made = guard(|| CustomHatManager::CreateHatBehaviour(&hat, false));
    S.busy.set(false);
    let Some(data) = made.ok().filter(|d| d.alive()) else { S.waiting.borrow_mut()[i].retry = engine::real_time() + 1.0; return None };
    CustomHatManager::UnregisteredHats().remove(&hat);
    S.waiting.borrow_mut().remove(i);
    Some(data)
}
fn publish(m: HatManager, new: &[HatData]) {
    if new.is_empty() { return; }
    m.set_allHats(Arr::refs(&[m.allHats().slice(), new].concat()));
    S.made.set(S.made.get() + 1);
}
patch! { ASKED = HatManager::M_GetHatById, (this: HatManager, id: Str) -> (found: HatData); prefix @FIRST {
    if S.busy.get() || !id.units().starts_with(&[b'h' as u16, b'a' as u16, b't' as u16, b'_' as u16]) || take_over() == 0 { return Run; }
    let i = S.waiting.borrow().iter().position(|w| id.is(&w.id));
    if let Some(data) = i.and_then(make) { publish(this, &[data]); }
    Run
} }
patch! { MENU = MainMenuManager::M_Start, (this: MainMenuManager); postfix { if !S.started.replace(true) { task::spawn(run()); } } }

async fn run() {
    let late = engine::real_time() + 20.0;
    task::until(move || engine::real_time() >= late || EOSManager::InstanceRaw().live().is_some_and(|e| e.HasFinishedLoginFlow())).await;
    let (mut next, mut spacing, mut total, mut worst) = (0.0, 0.0, 0, 0.0f64);
    loop {
        if spacing > 0.0 { task::next_frame().await } else { task::wait(0.25).await }
        let Some(m) = HatManager::InstanceRaw().live() else { continue };
        let left = guard(take_over).unwrap_or(0);
        if left == 0 {
            if spacing > 0.0 { info!("[StartupHats] loaded {total} hats incrementally; largest batch {worst:.1} ms"); }
            spacing = 0.0;
            continue;
        }
        let now = engine::real_time();
        if spacing == 0.0 { spacing = SPREAD / left as f32; next = now; }
        if now < next { continue; }
        next = now + spacing; // no burst after a frame that took long
        let (start, mut i, mut new) = (Instant::now(), 0, Vec::new());
        for _ in 0..(engine::unscaled_delta_time() / spacing).ceil().max(1.0) as usize {
            while S.waiting.borrow().get(i).is_some_and(|w| now < w.retry) { i += 1; }
            if i >= S.waiting.borrow().len() { break; }
            new.extend(make(i));
            if start.elapsed().as_secs_f64() >= 0.004 { break; }
        }
        total += new.len();
        if let Err(e) = guard(|| publish(m, &new)) { warning!("[StartupHats] batch failed: {e}"); }
        worst = worst.max(start.elapsed().as_secs_f64() * 1e3);
    }
}

// ---------------------------------------------------------------------------------------------- the hat tab

/// The package of a hat of The Other Roles, "" for the hats of the game.
pub fn package_of(hat: HatData) -> String {
    let cache = CustomHatManager::ExtensionCache();
    let mut p = S.packages.borrow_mut();
    if p.as_ref().map_or(0, |p| p.len()) != cache.len() { *p = Some(cache.to_vec().into_iter().map(|(n, e)| (n.to_string(), if e.is_null() { String::new() } else { e.Package().to_string() })).collect()); }
    p.as_ref().and_then(|p| p.get(&hat.name().to_string()).cloned()).unwrap_or_default()
}
/// The main picture of a hat of The Other Roles, None for others.
pub fn preview_of(hat: HatData) -> Option<Sprite> { CustomHatManager::ViewDataCache().get(&hat.name())?.live()?.MainImage().live() }
/// The packages of The Other Roles first, ours at the end.
fn rank(package: &str) -> i32 { match package { "Unknown's Collection" => 1, "Unknown's Collective" => 3, p if p.starts_with("Unknown's ") => 2, _ => 0 } }
/// `hats`: package of each hat and its place in the original order. Whole packages are sorted by rank, then by the first place of
/// any of their hats; inside of a package the hats stay as they are.
fn sorted(hats: &[(String, i32)]) -> Vec<usize> {
    let mut first: HashMap<&str, i32> = HashMap::new();
    for (p, at) in hats { let f = first.entry(p).or_insert(*at); *f = (*f).min(*at); }
    let mut v: Vec<usize> = (0..hats.len()).collect();
    v.sort_by_key(|i| { let p = hats[*i].0.as_str(); (rank(p), first[p]) });
    v
}
patch! { ORDER = HatManager::M_GetUnlockedHats, (this: HatManager) -> (list: Arr<HatData>); postfix @LAST {
    if list.len() < 2 { return; }
    let place = |i: usize, h: HatData| S.order.borrow().as_ref().and_then(|o| o.get(&h.ProductId().to_string()).copied()).unwrap_or(i as i32 + 100_000);
    let hats: Vec<_> = list.iter().enumerate().map(|(i, h)| if h.alive() { (package_of(h), place(i, h)) } else { (String::new(), i as i32 + 100_000) }).collect();
    list = Arr::refs(&sorted(&hats).into_iter().map(|i| list.get(i)).collect::<Vec<_>>());
} }
patch! { BUILT = HatsTab::M_OnEnable, (this: HatsTab); postfix @FIRST { S.shown.set(S.made.get()); S.built.set(engine::real_time()); } }
// New hats: the open tab is built again, every two seconds while more are coming. OnEnable, so that variants and search follow.
patch! { REFRESH = HatsTab::M_Update, (this: HatsTab); postfix {
    if S.shown.get() == S.made.get() || !this.alive() || !this.isActiveAndEnabled() || loading() && engine::real_time() - S.built.get() < 2.0 { return; }
    info!("[StartupHats] hats tab rebuilt: {} batch(es) of hats arrived while it was open", S.made.get() - S.shown.get());
    S.shown.set(S.made.get());
    this.OnEnable();
} }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn package_order() {
        let h = |p: &str, at: i32| (p.to_string(), at);
        let hats = [h("Unknown's Collective", 0), h("B", 7), h("", 100_003), h("Unknown's Halloween", 1), h("A", 5), h("B", 4), h("Unknown's Collection", 9), h("A", 6)];
        assert_eq!(sorted(&hats), [1, 5, 4, 7, 2, 6, 3, 0]);
        assert_eq!(id_of("Feeling Cute Blue Cat"), "hat_Feeling_Cute_Blue_Cat");
    }
}
