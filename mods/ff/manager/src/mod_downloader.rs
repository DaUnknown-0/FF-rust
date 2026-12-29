//! Fetches catalogued mods, one job at a time, with a queue of its own next to the updaters: a background check must not block a
//! download the player asked for. Addresses, file names and paths come from the catalog only. An exact job takes that version or
//! fails, never something similar.
use crate::mod_catalog::{self, CatalogEntry, LocalModState};
use crate::plugin_download::{self, Fault, Job};
use crate::release_feed::{self, Release};
use crate::{rust_switch, rust_update};
use ff_base::prelude::*;
use ff_base::version::Version;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum JobState { Pending, Working, Done, Failed }
/// The host's exact version (mod sync), the newest stable, or the newest release of either channel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Want { Exact(Version), Latest, LatestPrerelease }
pub struct SyncJob {
    pub entry: &'static CatalogEntry, pub want: Want, pub state: Cell<JobState>, pub progress: Cell<f32>,
    /// What it fetches. Known from the start for `Exact`, otherwise once the list of releases is there.
    pub version: Cell<Option<Version>>,
    /// Key of the text why it failed
    pub error: Cell<Option<&'static str>>,
    /// Done without a download: that version is already on the disk.
    pub no_change: Cell<bool>,
}
struct State { jobs: RefCell<Vec<Rc<SyncJob>>>, running: Cell<bool>, fetched: RefCell<Vec<u8>> }
static S: MainCell<State> = MainCell::new(State { jobs: RefCell::new(Vec::new()), running: Cell::new(false), fetched: RefCell::new(Vec::new()) });

pub fn jobs() -> std::cell::Ref<'static, Vec<Rc<SyncJob>>> { S.jobs.borrow() }
pub fn is_running() -> bool { S.running.get() }
pub fn any_succeeded() -> bool { jobs().iter().any(|j| j.state.get() == JobState::Done) }
/// The newest job of a mod.
pub fn job_of(id: u8) -> Option<Rc<SyncJob>> { jobs().iter().rev().find(|j| j.entry.id == id).cloned() }
/// Queues a download. A mod that is already waiting or loading is not queued twice, its job comes back instead.
pub fn enqueue(entry: &'static CatalogEntry, want: Want) -> Rc<SyncJob> {
    if let Some(j) = jobs().iter().find(|j| j.entry.id == entry.id && matches!(j.state.get(), JobState::Pending | JobState::Working)) { return j.clone(); }
    let version = if let Want::Exact(v) = want { Some(v) } else { None };
    let job = Rc::new(SyncJob { entry, want, state: Cell::new(JobState::Pending), progress: Cell::new(0.0), version: Cell::new(version), error: Cell::new(None), no_change: Cell::new(false) });
    S.jobs.borrow_mut().push(job.clone());
    if !S.running.replace(true) { task::spawn(pump()); }
    job
}
pub fn latest(prerelease: bool) -> Want { if prerelease { Want::LatestPrerelease } else { Want::Latest } }

/// Mods that were fetched in this session and run after the next start (UTSModSync.MarkFetched).
pub fn fetched(id: u8) -> bool { S.fetched.borrow().contains(&id) }
pub fn any_fetched() -> bool { !S.fetched.borrow().is_empty() }
provide! { mods_fetched = any_fetched; }

async fn pump() {
    loop {
        let next = jobs().iter().find(|j| j.state.get() == JobState::Pending).cloned();
        let Some(job) = next else { break };
        job.state.set(JobState::Working);
        match run(&job).await {
            Ok(()) => { job.progress.set(1.0); job.state.set(JobState::Done); }
            Err(key) => { job.error.set(Some(key)); job.state.set(JobState::Failed); warning!("[ModSync] {}: job failed ({key}).", job.entry.name); }
        }
    }
    S.running.set(false);
    // before the player restarts, so the main menu can offer the way back into this lobby
    if any_succeeded() { ports::remember_lobby(); }
}
async fn run(job: &SyncJob) -> Result<(), &'static str> {
    const NO_MATCH: &str = "uts.modsync.error_no_matching_release";
    let e = job.entry;
    let agent = format!("UsefulTORStuff/{}", ff_base::VERSION);
    // Submerged: never any other version, "latest" simply means the pinned one.
    let want = match (job.want, e.pinned) { (Want::Exact(v), _) => { if !e.allows(Some(v)) { return Err(NO_MATCH); } job.want } (_, Some(p)) => { job.version.set(Some(p)); Want::Exact(p) } (w, None) => w };
    // It runs in Rust: out of its own repository, into the package. The mod sync only offers what is of the same kind as here.
    // One that is not installed comes in Rust too while the switch looks after the others.
    let new = mod_catalog::state_of(e).0 == LocalModState::Missing;
    let rust = rust_switch::runs_here(e, new);
    // An exact version of our own mods is one known tag, nothing to look up. Submerged has a tag scheme of its own.
    let releases = match want {
        Want::Exact(v) if !e.external => vec![Release::of_tag(&tag_of(v))],
        _ => {
            let agent = agent.clone();
            let list = kit::work(move || if rust { rust_update::load(e, &agent) } else if e.external { release_feed::load_api(e.owner, e.repo, e.asset, &agent) } else { release_feed::load(e.owner, e.repo, e.asset, &agent) }).await.and_then(|r| r);
            list.map_err(|err| { warning!("[ModSync] {}: no release list ({err}).", e.name); "uts.modsync.error_network" })?
        }
    };
    if releases.is_empty() { return Err("uts.modsync.error_releases"); }
    let found = match want {
        Want::Exact(v) => releases.iter().find(|r| r.file.is_some() && r.version.is_some_and(|x| release_feed::compare(x, v).is_eq())),
        w => release_feed::target(&releases, release_feed::stable(&releases, rust, w != Want::Latest)),
    };
    let Some((release, version)) = found.and_then(|r| Some((r, r.version?))) else { return Err(NO_MATCH) };
    let target = e.write_path();
    if !matches!(want, Want::Exact(_)) {
        job.version.set(Some(version));
        // nothing to do when that version is already installed (running or switched off) or ready for the next start
        let (state, local) = mod_catalog::state_of(e);
        if state != LocalModState::Missing && plugin_download::prepared_version(&target, local).is_some_and(|l| release_feed::compare(l, version).is_eq()) { job.no_change.set(true); return Ok(()); }
    }
    let (r, by) = (release.clone(), agent.clone());
    let load = Job { owner: e.owner.into(), repo: e.repo.into(), tag: release.tag.clone(), asset: e.asset.into(), size: release.file.unwrap_or(0), target: target.clone(), agent };
    let done = if rust { plugin_download::run(move |p| rust_update::install(e, &r, &by, p), |p| job.progress.set(p)).await } else { load.run(|p| job.progress.set(p)).await };
    done.map_err(|(fault, why)| {
        error!("[ModSync] {} {}: {fault:?}, {why}", e.name, release.tag);
        match fault { Fault::NotFound => "uts.modsync.error_no_asset", Fault::Write => "uts.modsync.error_write", Fault::Download => "uts.modsync.error_download" }
    })?;
    if rust && new { rust_switch::add(e.guid); }
    let version = job.version.get().unwrap_or(version);
    plugin_download::remember(&target, version);
    { let mut f = S.fetched.borrow_mut(); if !f.contains(&e.id) { f.push(e.id); } }
    info!("[ModSync] installed {} v{version} -> {} (restart required).", e.name, target.display());
    Ok(())
}
/// Our tags: three parts, the fourth only on test builds.
fn tag_of(v: Version) -> String { let n = v.0.map(|n| n.max(0)); if n[3] > 0 { format!("v{}.{}.{}.{}", n[0], n[1], n[2], n[3]) } else { format!("v{}.{}.{}", n[0], n[1], n[2]) } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tags() { for (v, t) in [("1.9.0.0", "v1.9.0"), ("1.9", "v1.9.0"), ("1.9.0.4", "v1.9.0.4")] { assert_eq!(tag_of(Version::parse(v).unwrap()), t); } }
}
