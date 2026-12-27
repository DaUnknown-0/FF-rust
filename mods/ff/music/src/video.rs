//! What the trailer and the intro film share: the files they load, and Unity's video player.
use ff_base::prelude::*;
use kit::http::{Progress, Request};
use kit::Json;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;

/// A file that a manifest names.
#[derive(Clone, Debug, PartialEq)]
pub struct Remote { pub name: String, pub url: String, pub size: u64, pub sha: String }
impl Remote {
    /// Only plain names, and only from the author's repositories.
    pub fn read(f: &Json) -> Result<Remote, String> {
        let r = Remote { name: f["name"].str().into(), url: f["url"].str().into(), size: f["size"].int().max(0) as u64, sha: f["sha256"].str().to_lowercase() };
        let plain = Path::new(&r.name).file_name().is_some_and(|n| *n == *r.name) && !r.name.contains(':');
        if !plain || r.size == 0 || r.sha.len() != 64 || !allowed(&r.url) { return Err(format!("manifest entry {} refused", r.name)); }
        Ok(r)
    }
    pub fn has_size(&self, path: &Path) -> bool { std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() == self.size) }
    pub fn has_hash(&self, path: &Path) -> bool { hash_of(path).is_ok_and(|h| h == self.sha) }
    /// However long it takes: only a connection that delivers nothing any more ends it.
    pub fn load(&self, dir: &Path, progress: &Progress) -> Result<(), String> { download::to_file(&self.url, &dir.join(&self.name), self.size, &self.sha, &crate::agent(), Some(progress)).map_err(|e| format!("{}: {e}", self.name)) }
}
pub fn allowed(url: &str) -> bool { ["https://raw.githubusercontent.com/DaUnknown-0/", "https://github.com/DaUnknown-0/"].iter().any(|p| url.starts_with(p)) }
/// A manifest. A dead connection must not hold the film back, so it gets only so many seconds in all.
pub fn manifest(url: &str, seconds: u32) -> Result<String, String> {
    let (to, from) = std::sync::mpsc::channel();
    let address = url.to_string();
    std::thread::spawn(move || {
        let r = Request { url: &address, agent: &crate::agent(), silence: seconds, limit: 1 << 20, ..Default::default() }.send();
        let _ = to.send(r.and_then(|r| if r.ok() { Ok(r.text()) } else { Err(format!("HTTP {}", r.status)) }));
    });
    from.recv_timeout(std::time::Duration::from_secs(seconds as u64)).unwrap_or_else(|_| Err(format!("no answer in {seconds} s")))
}
fn hash_of(path: &Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let (mut hash, mut part) = (kit::Hash::new(), vec![0; 1 << 18]);
    loop { let n = file.read(&mut part)?; if n == 0 { return Ok(kit::hex(&hash.done())); } hash.add(&part[..n]); }
}
/// The files in a folder, none when it is not there.
pub fn files(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(d) = std::fs::read_dir(dir) else { return Vec::new() };
    d.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_file())).map(|e| (e.file_name().to_string_lossy().into_owned(), e.path())).collect()
}
pub fn bytes<'a>(files: impl Iterator<Item = &'a PathBuf>) -> u64 { files.filter_map(|f| std::fs::metadata(f).ok()).map(|m| m.len()).sum() }
pub fn part_done(p: &Progress) -> f32 { let t = p.total.load(Relaxed); if t == 0 { 0.0 } else { (p.done.load(Relaxed) as f32 / t as f32).min(1.0) } }

/// The volume of the game's sound effects.
pub fn volume() -> f32 { guard(|| DataManager::Settings().Audio().SfxVolume()).map_or(1.0, |v| v.clamp(0.0, 1.0)) }
/// A player with a texture of its own: one that gets ready must not draw into the picture of another.
pub fn player(host: GameObject) -> (VideoPlayer, RenderTexture) {
    let p = host.add::<VideoPlayer>();
    p.set_playOnAwake(false);
    p.set_isLooping(false);
    p.set_source(VideoSource::Url);
    p.set_renderMode(VideoRenderMode::RenderTexture);
    let t = RenderTexture::new_Int32_Int32_Int32_RenderTextureFormat(1920, 1080, 0, RenderTextureFormat::ARGB32);
    t.Create();
    p.set_targetTexture(t);
    p.set_aspectRatio(VideoAspectRatio::FitInside);
    p.set_audioOutputMode(VideoAudioOutputMode::Direct);
    p.set_skipOnDrop(true);
    (p, t)
}
/// Opens a file with one of its audio tracks. As a plain path: this Unity takes %20 in file addresses literally.
pub fn open(p: VideoPlayer, file: &Path, tracks: u16, track: u16) {
    p.set_url(std::path::absolute(file).unwrap_or(file.into()).to_string_lossy().as_ref());
    let sound = guard(|| {
        if VideoPlayer::controlledAudioTrackMaxCount() < tracks { panic!("this system cannot play {tracks} audio tracks"); }
        p.SetControlledAudioTrackCount(tracks);
        for i in 0..tracks { p.EnableAudioTrack(i, i == track); }
        p.SetDirectAudioVolume(track, volume());
    });
    if let Err(e) = sound { warning!("[Film] audio: {e}"); }
    p.Prepare();
}
/// `isPrepared` alone comes too early: size and length are known a little later.
pub fn ready(p: VideoPlayer) -> bool { p.isPrepared() && p.width() > 0 && p.height() > 0 && p.length() > 0.0 }
pub fn free(t: RenderTexture) { if t.alive() { t.Release(); UObject::Destroy(t); } }

#[cfg(test)]
mod tests {
    use super::*;
    fn entry(name: &str, url: &str) -> Result<Remote, String> { Remote::read(&Json::parse(&format!(r#"{{"name":"{name}","url":"{url}","size":5,"sha256":"{}"}}"#, "AB".repeat(32))).unwrap()) }
    #[test]
    fn only_own_files() {
        let ok = "https://github.com/DaUnknown-0/UTS-Music/releases/download/x/c1.mp4";
        assert_eq!(entry("c1.mp4", ok).unwrap().sha, "ab".repeat(32));
        for name in ["", "..", "../c1.mp4", "a/b.mp4", "C:/x.mp4", "c:x.mp4", r"a\\b.mp4"] { assert!(entry(name, ok).is_err(), "{name}"); }
        for url in ["http://github.com/DaUnknown-0/x", "https://github.com/DaUnknown-01/x", "https://example.com/https://github.com/DaUnknown-0/"] { assert!(entry("c1.mp4", url).is_err(), "{url}"); }
    }
    #[test]
    fn hashes_a_file() {
        let f = std::env::temp_dir().join(format!("ff_music_hash_{}", std::process::id()));
        std::fs::write(&f, b"abc").unwrap();
        assert_eq!(hash_of(&f).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        std::fs::remove_file(f).unwrap();
    }
}
