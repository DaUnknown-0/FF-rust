//! TOR's own updater: only releases it can install, never stuck as busy, and the file is checked before the old one goes.
use crate::{dotnet, hats::agent};
use ff_base::{download::trusted_asset_url, version::Version};
use ff_base::prelude::*;
use std::path::{Path, PathBuf};
use tor::{GithubAsset, GithubRelease, List_GithubRelease, ModUpdater};

const FILE: &str = "TheOtherRoles.dll";
/// System.Version.TryParse of the tag without its "v".
fn version(r: &GithubRelease) -> Option<Version> { let t = r.Tag(); if t.is_null() { return None; } Version::parse(&t.to_string().replace('v', "")) }
fn asset(r: &GithubRelease) -> Option<GithubAsset> {
    r.Assets().to_vec().into_iter().find(|a| !a.is_null() && a.Name().is(FILE) && trusted_asset_url(ModUpdater::RepositoryOwner, ModUpdater::RepositoryName, &a.DownloadUrl().to_string()))
}
fn suitable(r: &GithubRelease) -> Option<(Version, GithubAsset)> { if r.is_null() || r.Draft() { None } else { Some((version(r)?, asset(r)?)) } }
fn get(url: String, silence: u32) -> impl FnOnce() -> Option<Vec<u8>> + Send { move || kit::http::Request { url: &url, agent: &agent(), silence, ..Default::default() }.send().ok().filter(|r| r.ok()).map(|r| r.body) }

patch_tor! { CHECK = ModUpdater::M_CoCheckForUpdate, (this: ModUpdater) -> (coroutine: Managed); when { !il2::own::active() } prefix {
    coroutine = dotnet::nothing();
    this.set__busy(true);
    if this.Releases().is_null() { this.set_Releases(&List_GithubRelease::new()); } // TOR's menu reads it unchecked
    let updater = this.clone();
    task::spawn(async move {
        let url = format!("https://api.github.com/repos/{}/{}/releases", ModUpdater::RepositoryOwner, ModUpdater::RepositoryName);
        if let Ok(Some(body)) = kit::work(get(url, 20)).await {
            if let Err(e) = guard(|| show(&updater, &String::from_utf8_lossy(&body))) { warning!("[TorFixes/TOR-037] Download abgebrochen: {e}"); }
        }
        updater.set__busy(false);
    });
    Skip
} }
fn show(updater: &ModUpdater, json: &str) {
    let all = List_GithubRelease(dotnet::from_json(json, "System.Collections.Generic.List{TheOtherRoles.Modules.GithubRelease}"));
    let mut fit: Vec<_> = all.to_vec().into_iter().filter_map(|r| Some((suitable(&r)?.0, r))).collect();
    fit.sort_by(|a, b| b.0.cmp(&a.0));
    let list = List_GithubRelease::new();
    for (_, r) in &fit { list.add(r); }
    updater.set_Releases(&list);
}

/// The DLL TOR runs from, or the usual place when that is not in the plugin folder.
fn target() -> PathBuf {
    let (loaded, plugins) = (PathBuf::from(dotnet::tor_dll()), host::path(host::Dir::Plugins));
    let lower = |p: &Path| p.to_string_lossy().to_lowercase().replace('/', "\\");
    if lower(&loaded).starts_with(&format!("{}\\", lower(&plugins).trim_end_matches('\\'))) { loaded } else { plugins.join(FILE) }
}
async fn install(release: &GithubRelease) -> Result<(), String> {
    let (version, asset) = suitable(release).ok_or("release does not fit")?;
    let (url, size) = (asset.DownloadUrl().to_string(), asset.Size());
    let bytes = kit::work(get(url, 300)).await?.ok_or("no answer")?;
    if size > 0 && bytes.len() != size as usize { return Err(format!("{} bytes instead of {size}", bytes.len())); }
    let to = target().to_string_lossy().into_owned();
    let error = kit::work(move || ports::install_plugin(&to, &bytes, "TheOtherRoles", &version.to_string())).await?;
    if error.is_empty() { Ok(()) } else { Err(error) }
}
patch_tor! { DOWNLOAD = ModUpdater::M_CoDownloadRelease, (this: ModUpdater, release: GithubRelease) -> (coroutine: Managed); when { !il2::own::active() } prefix {
    coroutine = dotnet::nothing();
    this.set__busy(true);
    let popup = TwitchManager::InstanceRaw().live().and_then(|t| t.TwitchPopup().live()).map(|p| {
        let p = instantiate_free(p);
        p.Show("");
        p.TextAreaTMP().set_text(&tr("uts.torupdate.loading"));
        let button = p.transform().GetChild(2).gameObject();
        button.SetActive(false);
        (Gc::new(p), Gc::new(button))
    });
    let (updater, release) = (this.clone(), release.clone());
    task::spawn(async move {
        let done = install(&release).await;
        updater.set__busy(false);
        if let Err(e) = &done { warning!("[TorFixes/TOR-038] Download abgebrochen: {e}"); }
        let Some((popup, button)) = popup else { return };
        if let Some(p) = popup.get().live() { p.TextAreaTMP().set_text(&tr(if done.is_ok() { "uts.torupdate.done" } else { "uts.torupdate.failed" })); }
        if let Some(b) = button.get().live() { b.SetActive(true); }
    });
    Skip
} }
