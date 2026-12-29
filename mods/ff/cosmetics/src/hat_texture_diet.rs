//! The Other Roles keeps about 1000 hat pictures uncompressed, with a second copy in main memory: 600 MB. Here they are compressed
//! to DXT5 (a quarter) and the copy is dropped. The result goes to BepInEx/cache/uts-hats, so that later starts neither decode nor
//! compress. A cache file counts as long as size and write time of its png fit, and it is the same as that of the C# version.
//! Difference: nearly all hats are 300x375, and Direct3D takes blocks only when both sides are multiples of 4. In C# Unity unpacks them again and
//! holds them twice (1.2 GB on the graphics card instead of 0.2). `game::blocks` adds a row, the sprite is cut with the size of the png.
use ff_base::prelude::*;
use game::blocks;
use std::{fs, os::windows::fs::MetadataExt, path::Path, path::PathBuf, time::Instant};

il2::cfg! {
    ENABLED: bool = ("HatTextureDiet", "Enabled", true, "Shrink TOR's hat textures in memory (DXT5 + no CPU copy). Client-local, no effect on other players. Turn off if a hat looks wrong.");
    COMPRESS: bool = ("HatTextureDiet", "Compress", true, "Also compress to DXT5 (a quarter of the bytes, slightly lossy at hard edges). With this off only the CPU copy is dropped, which is lossless and saves about half.");
    CACHE: bool = ("HatTextureDiet", "Cache", true, "Keep the compressed hats in BepInEx/cache/uts-hats, so later starts skip decoding and compressing (the first hat of a session otherwise freezes the game for several seconds). Needs Compress.");
}
#[derive(Default)]
struct Totals { loaded: Cell<u32>, cached: Cell<u32>, refused: Cell<u32>, bytes: Cell<u64>, ms: Cell<f64> }
static T: MainCell<std::cell::LazyCell<Totals>> = MainCell::new(std::cell::LazyCell::new(Totals::default));

/// What a cache file says before the pixels: "UHC1", format, width, height, mip levels, length and write time of the png, length of the pixels.
#[derive(Debug, PartialEq, Clone, Copy)]
struct Head { width: i32, height: i32, mips: i32, png: i64, written: i64 }
const HEAD: usize = 40;
const DXT5: i32 = TextureFormat::DXT5.0;
impl Head {
    fn write(&self, pixels: usize) -> Vec<u8> {
        let mut v = b"UHC1".to_vec();
        for n in [DXT5, self.width, self.height, self.mips] { v.extend(n.to_le_bytes()); }
        for n in [self.png, self.written] { v.extend(n.to_le_bytes()); }
        v.extend((pixels as i32).to_le_bytes());
        v
    }
    fn read(d: &[u8]) -> Option<Head> {
        let n = |i: usize| i32::from_le_bytes(d[i..i + 4].try_into().unwrap());
        let l = |i: usize| i64::from_le_bytes(d[i..i + 8].try_into().unwrap());
        if d.len() < HEAD || !d.starts_with(b"UHC1") || n(4) != DXT5 || n(36) as usize != d.len() - HEAD || n(8) <= 0 || n(12) <= 0 { return None; }
        Some(Head { width: n(8), height: n(12), mips: n(16), png: l(20), written: l(28) })
    }
}
/// The write time in the ticks of .NET: files of the C# version stay good.
fn ticks(m: &fs::Metadata) -> i64 { m.last_write_time() as i64 + 504_911_232_000_000_000 }
fn cache_file(png: &Path) -> PathBuf {
    let full = std::path::absolute(png).unwrap_or_else(|_| png.into()).to_string_lossy().to_lowercase();
    let hash: String = sha1(full.as_bytes())[..6].iter().map(|b| format!("{b:02X}")).collect();
    host::path(host::Dir::BepInEx).join("cache").join("uts-hats").join(format!("{}_{hash}.uhc", png.file_stem().unwrap_or_default().to_string_lossy()))
}
/// Only for the names of the cache files.
fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h = [0x67452301u32, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut d = data.to_vec();
    d.push(0x80);
    while d.len() % 64 != 56 { d.push(0); }
    d.extend((data.len() as u64 * 8).to_be_bytes());
    for block in d.chunks(64) {
        let mut w = [0u32; 80];
        for i in 0..80 { w[i] = if i < 16 { u32::from_be_bytes(block[i * 4..i * 4 + 4].try_into().unwrap()) } else { (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1) }; }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, w) in w.iter().enumerate() {
            let (f, k) = match i / 20 { 0 => (b & c | !b & d, 0x5A827999), 1 => (b ^ c ^ d, 0x6ED9EBA1), 2 => (b & c | b & d | c & d, 0x8F1BBCDC), _ => (b ^ c ^ d, 0xCA62C1D6u32) };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*w);
            (e, d, c, b, a) = (d, c, b.rotate_left(30), a, t);
        }
        for (h, v) in h.iter_mut().zip([a, b, c, d, e]) { *h = h.wrapping_add(v); }
    }
    let mut out = [0; 20];
    for (o, v) in out.chunks_mut(4).zip(h) { o.copy_from_slice(&v.to_be_bytes()); }
    out
}

/// A picture and the size of its png; the texture may have a few more columns and rows.
struct Hat { t: Texture2D, w: i32, h: i32 }
fn from_cache(file: &Path, png: &fs::Metadata) -> Option<Hat> {
    let data = fs::read(file).ok()?;
    let head = Head::read(&data);
    if head.is_some_and(|h| (h.png, h.written) != (png.len() as i64, ticks(png))) { return None; } // the png is another one now
    let made = head.and_then(|h| Some(Hat { t: guard(|| blocks::upload(h.width, h.height, h.mips > 1, TextureFormat::DXT5, &data[HEAD..])).ok().flatten()?, w: h.width, h: h.height }));
    if made.is_none() {
        T.refused.set(T.refused.get() + 1);
        if T.refused.get() <= 5 { warning!("[HatTextureDiet] cache file {} not usable, decoding the PNG.", file.display()); }
        let _ = fs::remove_file(file);
    }
    made
}
fn save(file: PathBuf, head: Head, pixels: Vec<u8>) {
    let write = move || {
        let part = file.with_extension("uhc.part");
        let mut all = head.write(pixels.len());
        all.extend(pixels);
        fs::create_dir_all(file.parent().unwrap_or(&file)).and_then(|()| fs::write(&part, all)).and_then(|()| fs::rename(&part, &file)).map_err(|e| format!("{}: {e}", file.display()))
    };
    task::spawn(async move { if let Err(e) = kit::work(write).await.and_then(|r| r) { warning!("[HatTextureDiet] cache write failed: {e}"); } });
}
/// None: there is no such picture, or it is damaged. The Other Roles leaves out the hat then.
fn load(path: &Path) -> Option<Hat> {
    let png = fs::metadata(path).ok().filter(|m| m.is_file())?;
    let cache = (COMPRESS.get() && CACHE.get()).then(|| cache_file(path));
    let cached = cache.as_ref().and_then(|f| from_cache(f, &png));
    if cached.is_some() { T.cached.set(T.cached.get() + 1); return cached; }
    let data = fs::read(path).ok()?;
    let t = Texture2D::new_Int32_Int32_TextureFormat_Boolean(2, 2, TextureFormat::ARGB32, true);
    if !ImageConversion::LoadImage_Texture2D_Array_Boolean(t, bytes(&data), false) { UObject::Destroy(t); return None; }
    let (w, h) = (t.width(), t.height());
    if !COMPRESS.get() { t.Apply_Boolean_Boolean(false, true); return Some(Hat { t, w, h }); }
    let t = blocks::pack_with(t, true, |t| {
        if let Some(f) = cache.filter(|_| t.format() == TextureFormat::DXT5) {
            save(f, Head { width: w, height: h, mips: t.mipmapCount(), png: png.len() as i64, written: ticks(&png) }, t.GetRawTextureData().slice().to_vec());
        }
    });
    Some(Hat { t, w, h })
}
// The whole sprite, as The Other Roles makes it: only here the size of the png is known
patch_tor! { SPRITE = tor::CustomHatManager::M_CreateHatSprite, (path: Str) -> (sprite: Sprite); prefix {
    if !ENABLED.get() || path.0.is_null() { return Run; }
    let start = Instant::now();
    let Some(Hat { t, w, h }) = load(&host::path(host::Dir::Game).join("TheOtherHats").join(path.to_string())) else { return Run }; // it looks into its own pictures then
    let s = Sprite::Create_Texture2D_Rect_Vector2_Single(t, Rect::new(0.0, 0.0, w as f32, h as f32), v2(0.53, 0.575), w as f32 * 0.375);
    if s.alive() { keep(t); keep(s); }
    sprite = s;
    let size = t.width() as u64 * t.height() as u64 * if t.format() == TextureFormat::DXT5 { 1 } else { 4 };
    T.bytes.set(T.bytes.get() + if t.mipmapCount() > 1 { size * 4 / 3 } else { size });
    T.ms.set(T.ms.get() + start.elapsed().as_secs_f64() * 1e3);
    T.loaded.set(T.loaded.get() + 1);
    if T.loaded.get() % 250 == 0 { info!("[HatTextureDiet] {} hat texture(s): about {} MB on the GPU, no CPU copy ({} from the cache, {} cache files refused, {:.0} ms).", T.loaded.get(), T.bytes.get() >> 20, T.cached.get(), T.refused.get(), T.ms.get()); }
    Skip
} }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hash() {
        let hex = |d: &[u8]| kit::hex(&sha1(d));
        assert_eq!(hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(hex(b""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"), "84983e441c3bd26ebaae4aa1f95129e5e54670f1");
    }
    #[test]
    fn cache_head() {
        let h = Head { width: 300, height: 375, mips: 9, png: 12345, written: 638_000_000_000_000_000 };
        let mut d = h.write(4);
        assert_eq!(d.len(), HEAD);
        assert_eq!(Head::read(&d), None); // the pixels are missing
        d.extend([1, 2, 3, 4]);
        assert_eq!(Head::read(&d), Some(h));
        d[4] = 5;
        assert_eq!((Head::read(&d), Head::read(b"UHC1")), (None, None));
    }
}
