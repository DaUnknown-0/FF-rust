//! What a guest has to do to run the same mods as the host. Compared against the host's inventory, everything about a mod itself comes
//! from the catalog.
use crate::mod_inventory;
use ff_base::prelude::*;
use ff_base::version::{show_test_versions, Version};
use ff_manager::mod_catalog::{self, CatalogEntry, LocalModState};
use ff_manager::{mod_downloader, release_feed, rust_switch};
use std::cmp::Ordering;
use std::rc::Rc;

/// `HostMissing`: we have it, the host does not. Only shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action { None, Install, Upgrade, Downgrade, Enable, HostMissing }
#[derive(Clone, Copy)]
pub struct Row { pub entry: &'static CatalogEntry, pub action: Action, pub local: Option<Version>, /** None when the host does not run it */ pub host: Option<Version>, /** A step back, or a test version for somebody who does not want to see those */ pub confirm: bool }
impl Row {
    pub fn fetched(&self) -> bool { mod_downloader::fetched(self.entry.id) }
    pub fn downloadable(&self) -> bool { matches!(self.action, Action::Install | Action::Upgrade | Action::Downgrade) && !self.fetched() }
}

static CACHE: MainCell<RefCell<Option<(f32, Rc<Vec<Row>>)>>> = MainCell::new(RefCell::new(None));
/// The line in the chat has been written for this lobby.
pub static NOTICE: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
pub fn invalidate() { *CACHE.borrow_mut() = None; }
pub fn reset() { invalidate(); NOTICE.set(false); }

/// One row per mod that belongs to the lobby. Empty for the host and while the host's inventory is not here. Looked at once a second.
pub fn rows() -> Rc<Vec<Row>> {
    let now = engine::real_time();
    if let Some((at, r)) = &*CACHE.borrow() { if now - at < 1.0 { return r.clone(); } }
    let r = Rc::new(build());
    *CACHE.borrow_mut() = Some((now, r.clone()));
    r
}
fn build() -> Vec<Row> {
    let Some(host) = mod_inventory::of_host().filter(|_| !now::am_host()) else { return Vec::new() };
    mod_catalog::inventory().rows.iter().filter(|r| !r.entry.not_shared()).map(|r| {
        let theirs = host.get(r.entry.id).filter(|h| h.state == LocalModState::Active as u8).and_then(|h| h.version);
        // Every version comes from the releases of the same kind: whether a mod runs in Rust is changed in the Mod Manager, for all at once.
        let kind = host.in_rust(r.entry.id) == rust_switch::runs_here(r.entry, r.state == LocalModState::Missing);
        let fits = |v| kind && r.entry.allows(Some(v)) && r.entry.requires.is_none_or(mod_catalog::is_loaded);
        let action = decide(r.state, r.version, theirs, mod_downloader::fetched(r.entry.id) || theirs.is_some_and(fits));
        let mut row = Row { entry: r.entry, action, local: r.version, host: theirs, confirm: false };
        row.confirm = action == Action::Downgrade || (row.downloadable() && theirs.is_some_and(|v| v.is_test()) && !show_test_versions());
        row
    }).collect()
}
/// `fits`: the host's version may be fetched here, or was.
fn decide(state: LocalModState, local: Option<Version>, host: Option<Version>, fits: bool) -> Action {
    let action = match (host, state) {
        (None, LocalModState::Active) => Action::HostMissing,
        (None, _) => Action::None,
        (_, LocalModState::Missing) => Action::Install,
        (_, LocalModState::Disabled) => return Action::Enable,
        (Some(h), LocalModState::Active) => match local.map_or(Ordering::Greater, |l| release_feed::compare(h, l)) { Ordering::Greater => Action::Upgrade, Ordering::Less => Action::Downgrade, Ordering::Equal => Action::None },
    };
    if action != Action::HostMissing && !fits { Action::None } else { action }
}
/// What one click may fetch at once.
pub fn bulk() -> Vec<Row> { rows().iter().filter(|r| r.downloadable() && !r.confirm && !r.entry.board_gated).copied().collect() }
pub fn actionable() -> usize { rows().iter().filter(|r| r.downloadable() || r.action == Action::Enable).count() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decisions() {
        let v = |s| Version::parse(s);
        use LocalModState::*;
        assert_eq!(decide(Active, v("1.9.0"), None, false), Action::HostMissing);
        assert_eq!(decide(Missing, None, None, false), Action::None);
        assert_eq!((decide(Missing, None, v("1.9.0"), true), decide(Missing, None, v("1.9.0"), false)), (Action::Install, Action::None));
        assert_eq!(decide(Disabled, v("1.8.0"), v("1.9.0"), false), Action::Enable);
        assert_eq!((decide(Active, v("1.9.0"), v("1.9.0.0"), true), decide(Active, v("1.9.0"), v("1.9.0.1"), true), decide(Active, v("1.9.0"), v("1.8.9"), true)), (Action::None, Action::Upgrade, Action::Downgrade));
    }
}
